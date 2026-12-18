use super::{Keys, MAX_ITEMS};
use crate::{
    schedule::{draw, stream},
    Error, WORK_LIMIT,
};
use rand_core::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dictionary {
    /// Immutable vocabulary distributed with this revision.
    EnglishV1,
    /// Literal byte sequences, including UTF-8 and binary strings.
    Bytes(Vec<Vec<u8>>),
    /// Sequences of IDs from the immediately preceding layer.
    Tokens(Vec<Vec<u64>>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tokenization {
    Longest,
    /// Choose uniformly between a literal and all matching prefixes.
    Variable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pass {
    Substitute {
        dictionary: Dictionary,
        selection: Tokenization,
    },
    Representations(u32),
    /// Insert a distinct dummy after each token with probability 1 / one_in.
    Dummies {
        one_in: u32,
    },
    /// Append distinct pad tokens to a multiple of this many tokens.
    PadTo(u32),
}

fn byte_ids(bytes: &[u8]) -> Vec<u64> {
    bytes.iter().copied().map(u64::from).collect()
}

impl Dictionary {
    fn entries(&self) -> Vec<Vec<u64>> {
        match self {
            Self::EnglishV1 => include_str!("english-v1.txt")
                .split_ascii_whitespace()
                .map(|word| byte_ids(word.as_bytes()))
                .chain([&b"  "[..], b"\r\n", b"\n\n", b", ", b". ", b": ", b"\t\t"].map(byte_ids))
                .collect(),
            Self::Bytes(entries) => entries.iter().map(|s| byte_ids(s)).collect(),
            Self::Tokens(entries) => entries.clone(),
        }
    }
}

// A prefix trie shares overlapping entries. Every terminal names its expansion
// by declaration order, independent of hash iteration order.
struct Trie {
    edges: HashMap<(usize, u64), usize>,
    terminals: HashMap<usize, usize>,
    entries: Vec<Vec<u64>>,
}

impl Trie {
    fn new(entries: Vec<Vec<u64>>, prior: u64) -> Result<Self, Error> {
        let mut edges = HashMap::new();
        let mut terminals = HashMap::new();
        for (index, entry) in entries.iter().enumerate() {
            if entry.is_empty() {
                return Err(Error::InvalidConfiguration);
            }
            let mut node = 0;
            for &id in entry {
                if id >= prior {
                    return Err(Error::InvalidConfiguration);
                }
                let next = edges.len() + 1;
                node = *edges.entry((node, id)).or_insert(next);
            }
            if terminals.insert(node, index).is_some() {
                return Err(Error::InvalidConfiguration);
            }
        }
        Ok(Self {
            edges,
            terminals,
            entries,
        })
    }

    fn substitute(
        &self,
        tokens: &[u64],
        prior: u64,
        selection: Tokenization,
        rng: &mut impl RngCore,
        budget: &mut usize,
    ) -> Result<Vec<u64>, Error> {
        let mut output = Vec::with_capacity(tokens.len());
        let mut offset = 0;
        while offset < tokens.len() {
            let mut node = 0;
            let mut chosen = None;
            let mut choices = 1;
            for &id in &tokens[offset..] {
                charge(budget, 1)?;
                let Some(&next) = self.edges.get(&(node, id)) else {
                    break;
                };
                node = next;
                if let Some(&index) = self.terminals.get(&node) {
                    choices += 1;
                    // Reservoir sampling includes the original literal as choice one.
                    if selection == Tokenization::Longest
                        || draw(choices, || Some(rng.next_u32()))? == 0
                    {
                        chosen = Some(index);
                    }
                }
            }
            if let Some(index) = chosen {
                output.push(prior + index as u64);
                offset += self.entries[index].len();
            } else {
                output.push(tokens[offset]);
                offset += 1;
            }
        }
        Ok(output)
    }

    fn expand(&self, tokens: &[u64], prior: u64) -> Result<Vec<u64>, Error> {
        let mut output = Vec::with_capacity(tokens.len());
        for &token in tokens {
            let expansion = if token < prior {
                std::slice::from_ref(&token)
            } else {
                &self.entries[(token - prior) as usize]
            };
            if expansion.len() > MAX_ITEMS - output.len() {
                return Err(Error::ResourceLimit);
            }
            output.extend_from_slice(expansion);
        }
        Ok(output)
    }
}

fn charge(budget: &mut usize, work: usize) -> Result<(), Error> {
    *budget = budget.checked_sub(work).ok_or(Error::ResourceLimit)?;
    Ok(())
}

enum Operation {
    Substitute(Trie, Tokenization),
    Aliases(u32),
    Dummy(u32),
    Pad(usize),
}

struct Stage {
    prior: u64,
    operation: Operation,
}

pub(super) struct Codec {
    stages: Vec<Stage>,
    pub vocabulary: u64,
}

impl Codec {
    pub fn new(passes: &[Pass]) -> Result<Self, Error> {
        let mut stages = Vec::new();
        let mut prior = 256u64;
        let mut dictionary_budget = MAX_ITEMS;
        for pass in passes {
            let (operation, size) = match pass {
                Pass::Substitute {
                    dictionary,
                    selection,
                } => {
                    let entries = dictionary.entries();
                    if entries.is_empty() {
                        return Err(Error::InvalidConfiguration);
                    }
                    for entry in &entries {
                        charge(&mut dictionary_budget, entry.len())?;
                    }
                    let size = prior.checked_add(entries.len() as u64);
                    (
                        Operation::Substitute(Trie::new(entries, prior)?, *selection),
                        size,
                    )
                }
                Pass::Representations(n) if *n != 0 => {
                    (Operation::Aliases(*n), prior.checked_mul(u64::from(*n)))
                }
                Pass::Dummies { one_in } if *one_in != 0 => {
                    (Operation::Dummy(*one_in), prior.checked_add(1))
                }
                Pass::PadTo(n) if *n != 0 && *n as usize <= MAX_ITEMS => {
                    (Operation::Pad(*n as usize), prior.checked_add(1))
                }
                _ => return Err(Error::InvalidConfiguration),
            };
            stages.push(Stage { prior, operation });
            prior = size.ok_or(Error::ResourceLimit)?;
        }
        Ok(Self {
            stages,
            vocabulary: prior,
        })
    }

    pub fn encode(&self, bytes: &[u8], keys: &Keys) -> Result<Vec<u64>, Error> {
        let mut tokens = byte_ids(bytes);
        let mut budget = WORK_LIMIT;
        let seed = keys.role(b"symbolic");
        for (index, Stage { prior, operation }) in self.stages.iter().enumerate() {
            let mut rng = stream(&seed, index as u64);
            charge(&mut budget, tokens.len())?;
            match operation {
                Operation::Substitute(trie, selection) => {
                    tokens = trie.substitute(&tokens, *prior, *selection, &mut rng, &mut budget)?;
                }
                Operation::Aliases(count) => {
                    for token in &mut tokens {
                        *token += prior * u64::from(draw(*count, || Some(rng.next_u32()))?);
                    }
                }
                Operation::Dummy(one_in) => {
                    let mut out = Vec::with_capacity(tokens.len());
                    for token in tokens {
                        out.push(token);
                        if draw(*one_in, || Some(rng.next_u32()))? == 0 {
                            out.push(*prior);
                        }
                        if out.len() > MAX_ITEMS {
                            return Err(Error::ResourceLimit);
                        }
                    }
                    tokens = out;
                }
                Operation::Pad(block) => {
                    let size = tokens.len().next_multiple_of(*block);
                    if size > MAX_ITEMS {
                        return Err(Error::ResourceLimit);
                    }
                    tokens.resize(size, *prior);
                }
            }
            charge(&mut budget, tokens.len())?;
        }
        Ok(tokens)
    }

    pub fn decode(&self, mut tokens: Vec<u64>) -> Result<Vec<u8>, Error> {
        let mut budget = WORK_LIMIT;
        for Stage { prior, operation } in self.stages.iter().rev() {
            charge(&mut budget, tokens.len())?;
            match operation {
                Operation::Substitute(trie, _) => tokens = trie.expand(&tokens, *prior)?,
                Operation::Aliases(_) => tokens.iter_mut().for_each(|t| *t %= prior),
                Operation::Dummy(_) => tokens.retain(|id| id != prior),
                Operation::Pad(block) => {
                    let size = tokens.len();
                    if !size.is_multiple_of(*block) {
                        return Err(Error::InvalidCiphertext);
                    }
                    while tokens.last() == Some(prior) {
                        tokens.pop();
                    }
                    if size - tokens.len() >= *block || tokens.contains(prior) {
                        return Err(Error::InvalidCiphertext);
                    }
                }
            }
            charge(&mut budget, tokens.len())?;
        }
        tokens
            .into_iter()
            .map(|v| u8::try_from(v).map_err(|_| Error::InvalidCiphertext))
            .collect()
    }
}
