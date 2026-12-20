//! Integrated experimental Runes. Only the shared key and one string are needed to open.
//!
//! ```
//! use runes_core::runes::{encrypt, decrypt, Configuration};
//! let mut key = [0; 32];
//! getrandom::getrandom(&mut key).unwrap();
//! let message = encrypt(b"GOBLIN\x00\xff", &key, &Configuration::default())?;
//! assert_eq!(decrypt(&message, &key)?, b"GOBLIN\x00\xff");
//! # Ok::<(), runes_core::Error>(())
//! ```
mod message;
mod named;
mod spatial;
mod symbolic;
#[cfg(test)]
mod tests;

use crate::{Error, WORK_LIMIT};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::Zeroizing;

pub use named::{Interpretation, NamedSource};
pub use spatial::{Layout, Movement, Sequence};
pub use symbolic::{Dictionary, Pass, Tokenization};

const DOMAIN: &[u8] = b"RunesCore/KIC/1/";
// Budget a 64 MiB working array of u64 token IDs. Wire and walk work are checked separately.
const MAX_ITEMS: usize = WORK_LIMIT / std::mem::size_of::<u64>();

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Configuration {
    pub layout: Layout,
    pub movement: Movement,
    /// One-based grid sequence, advanced once per spatial symbol.
    pub start: Sequence,
    pub hops: Sequence,
    /// 1 through 8 clockwise from north.
    pub directions: Sequence,
    pub distances: Sequence,
    pub passes: Vec<Pass>,
    /// Original, unmodified sources shared by named sequence bindings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<NamedSource>,
}

impl Default for Configuration {
    fn default() -> Self {
        Self::revision_three()
    }
}

impl Configuration {
    fn revision_three() -> Self {
        Self {
            start: Sequence::ShuffledGrids,
            ..Self::revision_one()
        }
    }

    /// Convert the zero-based grid references in a legacy configuration.
    pub fn from_zero_based_grids(mut self) -> Result<Self, Error> {
        self.start.upgrade_grid_numbers()?;
        if let Movement::Switch(sequence) = &mut self.movement {
            sequence.upgrade_grid_numbers()?;
        }
        Ok(self)
    }

    /// Validate a preset using the same layout, record and vocabulary checks as encryption.
    pub fn validate(&self) -> Result<(), Error> {
        spatial::Geometry::new(self)?;
        message::serialize(self)?;
        symbolic::Codec::new(&self.passes)?;
        Ok(())
    }

    // Record [1, 0] always expands to this preset, even if future defaults change.
    fn revision_one() -> Self {
        Self {
            sources: vec![],
            layout: Layout {
                width: 9,
                height: 9,
                columns: 3,
                rows: 3,
                regions: 1,
            },
            movement: Movement::Continuous,
            start: Sequence::Range(1, 9),
            hops: Sequence::Range(1, 4),
            directions: Sequence::Range(1, 8),
            distances: Sequence::Range(1, u32::MAX),
            passes: vec![
                Pass::Substitute {
                    dictionary: Dictionary::EnglishV1,
                    selection: Tokenization::Variable,
                },
                Pass::Representations(4),
            ],
        }
    }
}

struct Keys(Hkdf<Sha256>);

impl Keys {
    fn new(key: &[u8; 32], salt: &[u8]) -> Self {
        Self(Hkdf::new(Some(salt), key))
    }

    fn role(&self, role: &[u8]) -> Zeroizing<[u8; 32]> {
        let mut seed = Zeroizing::new([0; 32]);
        self.0
            .expand_multi_info(&[DOMAIN, role], seed.as_mut())
            .expect("32-byte HKDF output");
        seed
    }
}

/// Produce one authenticated string using fresh per-message randomness.
pub fn encrypt(plaintext: &[u8], key: &[u8; 32], config: &Configuration) -> Result<String, Error> {
    if plaintext.len() > MAX_ITEMS {
        return Err(Error::ResourceLimit);
    }
    let mut salt = [0; 19];
    getrandom::getrandom(&mut salt).map_err(|_| Error::RandomSource)?;
    let keys = Keys::new(key, &salt);
    let layout = spatial::Geometry::new(config)?;
    let mut record = message::serialize(config)?;
    let codec = symbolic::Codec::new(&config.passes)?;
    let tokens = codec.encode(plaintext, &keys)?;
    let digits = digits_for(codec.vocabulary, layout.cells);
    let count = tokens
        .len()
        .checked_mul(digits)
        .ok_or(Error::ResourceLimit)?;
    let mut engine = spatial::Engine::new(config, &keys, layout, count)?;
    let ends = message::append_grids(&mut record, count, layout.ending_bits)?;
    let width = digits_for(layout.cells, 81);
    let mut payload = vec![0; count * width];
    let mut symbols = payload.chunks_exact_mut(width).enumerate();
    for mut token in tokens {
        let mut positions = [0u32; 64];
        for digit in positions[..digits].iter_mut().rev() {
            *digit = (token % layout.cells) as u32;
            token /= layout.cells;
        }
        for &digit in &positions[..digits] {
            let (mut label, grid) = engine.encrypt_digit(digit)?;
            let (index, symbol) = symbols.next().ok_or(Error::InvalidConfiguration)?;
            message::write_grid(ends, index, layout.ending_bits, grid);
            // A standard grid emits its landing character directly. Larger
            // grids may require more than one glyph to name a symbol.
            for ch in symbol.iter_mut().rev() {
                *ch = (label % 81) as u8;
                label /= 81;
            }
        }
    }
    message::seal(&keys, &salt, record, &payload)
}

/// Authenticate before parsing instructions or running the inverse transformations.
pub fn decrypt(message: &str, key: &[u8; 32]) -> Result<Vec<u8>, Error> {
    open(message, key).map_err(|_| Error::InvalidCiphertext)
}

fn open(message: &str, key: &[u8; 32]) -> Result<Vec<u8>, Error> {
    let message::Opened {
        keys,
        record,
        payload,
    } = message::open(message, key)?;
    let (config, ends) = message::parse(&record)?;
    let layout = spatial::Geometry::new(&config)?;
    let codec = symbolic::Codec::new(&config.passes)?;
    let digits = digits_for(codec.vocabulary, layout.cells);
    let width = if ends.is_some() {
        digits_for(layout.cells, 81)
    } else {
        layout.legacy_digits
    };
    let stride = digits * width;
    if !payload.len().is_multiple_of(stride) || payload.len() / stride > MAX_ITEMS {
        return Err(Error::InvalidCiphertext);
    }
    let count = payload.len() / width;
    if let Some(data) = ends {
        message::validate_grids(data, count, layout.ending_bits)?;
    }
    let mut engine = spatial::Engine::new(&config, &keys, layout, count)?;
    let mut tokens = Vec::with_capacity(payload.len() / stride);
    for (index, chunk) in payload.chunks_exact(stride).enumerate() {
        let mut token = 0u64;
        for (j, symbol) in chunk.chunks_exact(width).enumerate() {
            let grid =
                ends.map(|data| message::read_grid(data, index * digits + j, layout.ending_bits));
            let digit = engine.decrypt_digit(symbol, grid)?;
            token = token
                .checked_mul(layout.cells)
                .and_then(|v| v.checked_add(digit as u64))
                .ok_or(Error::InvalidCiphertext)?;
        }
        if token >= codec.vocabulary {
            return Err(Error::InvalidCiphertext);
        }
        tokens.push(token);
    }
    codec.decode(tokens)
}

fn digits_for(count: u64, base: u64) -> usize {
    let mut max = count - 1;
    let mut digits = 1;
    while max >= base {
        max /= base;
        digits += 1;
    }
    digits
}
