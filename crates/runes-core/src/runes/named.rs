//! Reusable numeric sources. Each binding has a private cursor over the
//! same raw values. Interpretation happens after sampling or shuffling.
use super::{Configuration, Keys, Movement, Sequence, MAX_ITEMS};
use crate::{schedule::stream, Error, WORK_LIMIT};
use rand_chacha::ChaCha20Rng;
use rand_core::RngCore;
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamedSource {
    pub name: String,
    /// Fixed, Repeat, Shuffle or inclusive Range. No nested references.
    pub values: Sequence,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Interpretation {
    Literal,
    /// One simultaneous substitution. Unlisted inputs are literal.
    Replace(Vec<(u32, u32)>),
}

impl Interpretation {
    fn table(&self) -> Result<BTreeMap<u32, u32>, Error> {
        let mut table = BTreeMap::new();
        if let Self::Replace(pairs) = self {
            if pairs.is_empty() || pairs.len() > MAX_ITEMS {
                return Err(Error::InvalidConfiguration);
            }
            for &(input, output) in pairs {
                if table.insert(input, output).is_some() {
                    return Err(Error::InvalidConfiguration);
                }
            }
        }
        Ok(table)
    }
}

impl Configuration {
    fn source(&self, name: &str) -> Result<&Sequence, Error> {
        self.sources
            .iter()
            .find(|s| s.name == name)
            .map(|s| &s.values)
            .ok_or(Error::InvalidConfiguration)
    }

    /// Check sequence bindings with field-specific feedback for settings editors.
    pub fn validate_sequences(&self) -> Result<(), String> {
        let grids = self
            .layout
            .columns
            .checked_mul(self.layout.rows)
            .and_then(|n| n.checked_mul(self.layout.regions))
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or("Check the number of grids.")?;
        let mut names = BTreeSet::new();
        for source in &self.sources {
            if source.name.trim().is_empty() || !names.insert(&source.name) {
                return Err("Give every sequence a unique, nonempty name.".into());
            }
            source
                .values
                .validate(0, u32::MAX)
                .map_err(|_| format!("Check the list or range for '{}'.", source.name))?;
        }
        let check = |field: &str, seq: &Sequence, min: u32, max: u32, grid: bool| {
            let bounds = || {
                format!("{field} requires values from {min} to {max}. Check the list, range or replacements.")
            };
            let Sequence::Named { name, rule } = seq else {
                return if grid && *seq == Sequence::ShuffledGrids {
                    Ok(())
                } else {
                    seq.validate(min, max).map_err(|_| bounds())
                };
            };
            let raw = self
                .source(name)
                .map_err(|_| format!("{field} refers to a missing sequence. Choose a source."))?;
            let table = rule
                .table()
                .map_err(|_| format!("{field} needs input=output pairs with unique inputs."))?;
            let valid = |x: u32| (min..=max).contains(&x);
            let accepts = |x: &u32| valid(*table.get(x).unwrap_or(x));
            if !table.values().copied().all(valid) {
                return Err(bounds());
            }
            let ok = match raw {
                Sequence::Fixed(x) => accepts(x),
                Sequence::Repeat(xs) | Sequence::Shuffle(xs) => xs.iter().all(accepts),
                Sequence::Range(lo, hi) => {
                    // Check full coverage without enumerating a 32-bit range.
                    let overlap =
                        (u64::from(max.min(*hi)) + 1).saturating_sub(u64::from(min.max(*lo)));
                    let covered =
                        table.range(*lo..=*hi).filter(|(x, _)| !valid(**x)).count() as u64;
                    overlap + covered == u64::from(*hi) + 1 - u64::from(*lo)
                }
                _ => false,
            };
            if ok {
                Ok(())
            } else {
                Err(bounds())
            }
        };
        check("Starting grid", &self.start, 1, grids, true)?;
        if let Movement::Switch(seq) = &self.movement {
            check("Grid per hop", seq, 1, grids, true)?;
        }
        check("Hop count", &self.hops, 1, WORK_LIMIT as u32, false)?;
        check("Direction", &self.directions, 1, 8, false)?;
        check("Distance", &self.distances, 0, u32::MAX, false)
    }
}

pub(super) struct Prepared<'a> {
    raw: Cow<'a, Sequence>,
    replacements: BTreeMap<u32, u32>,
    generator: Option<Box<ChaCha20Rng>>,
}

impl<'a> Prepared<'a> {
    pub fn new(
        config: &'a Configuration,
        seq: &'a Sequence,
        keys: &Keys,
        role: &[u8],
        grids: usize,
    ) -> Result<Self, Error> {
        if let Sequence::Named { name, rule } = seq {
            let source = config.source(name)?;
            let role = format!("cycle/named/{name}");
            // Each consumer reads once per index, in order, starting at zero.
            // Equal names give identical streams without sharing mutable state.
            let generator = matches!(source, Sequence::Range(..))
                .then(|| Box::new(stream(&keys.role(role.as_bytes()), 0)));
            Ok(Self {
                raw: source.prepare(keys, role.as_bytes(), 0)?,
                replacements: rule.table()?,
                generator,
            })
        } else {
            Ok(Self {
                raw: seq.prepare(keys, role, grids)?,
                replacements: BTreeMap::new(),
                generator: None,
            })
        }
    }

    pub fn value(&mut self, index: usize, walk: &mut impl RngCore) -> Result<u32, Error> {
        let raw = if let Some(generator) = &mut self.generator {
            self.raw.value(index, generator.as_mut())?
        } else {
            self.raw.value(index, walk)?
        };
        Ok(self.replacements.get(&raw).copied().unwrap_or(raw))
    }
}
