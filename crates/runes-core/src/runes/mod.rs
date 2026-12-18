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
mod spatial;
mod symbolic;
#[cfg(test)]
mod tests;

use crate::{Error, WORK_LIMIT};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::Zeroizing;

pub use spatial::{Layout, Movement, Sequence};
pub use symbolic::{Dictionary, Pass, Tokenization};

const DOMAIN: &[u8] = b"RunesCore/KIC/1/";
// Budget a 64 MiB working array of u64 token IDs. Wire and walk work are checked separately.
const MAX_ITEMS: usize = WORK_LIMIT / std::mem::size_of::<u64>();

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Configuration {
    pub layout: Layout,
    pub movement: Movement,
    /// Flat grid number, in region order then row-major grid order.
    pub start: Sequence,
    pub hops: Sequence,
    /// 1 through 8 clockwise from north.
    pub directions: Sequence,
    pub distances: Sequence,
    pub passes: Vec<Pass>,
}

impl Default for Configuration {
    fn default() -> Self {
        Self::revision_one()
    }
}

impl Configuration {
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
            layout: Layout {
                width: 9,
                height: 9,
                columns: 3,
                rows: 3,
                regions: 1,
            },
            movement: Movement::Continuous,
            start: Sequence::Range(0, 8),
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
    let record = message::serialize(config)?;
    let codec = symbolic::Codec::new(&config.passes)?;
    let tokens = codec.encode(plaintext, &keys)?;
    let digits = digits_for(codec.vocabulary, layout.cells);
    let count = tokens
        .len()
        .checked_mul(digits)
        .ok_or(Error::ResourceLimit)?;
    let mut engine = spatial::Engine::new(config, &keys, layout, count)?;
    let mut endpoints = Vec::with_capacity(count * layout.endpoint_digits);
    for mut token in tokens {
        let mut positions = [0u32; 64];
        for digit in positions[..digits].iter_mut().rev() {
            *digit = (token % layout.cells) as u32;
            token /= layout.cells;
        }
        for &digit in &positions[..digits] {
            engine.encrypt_digit(digit, &mut endpoints)?;
        }
    }
    message::seal(&keys, &salt, record, &endpoints)
}

/// Authenticate before parsing instructions or running the inverse transformations.
pub fn decrypt(message: &str, key: &[u8; 32]) -> Result<Vec<u8>, Error> {
    open(message, key).map_err(|_| Error::InvalidCiphertext)
}

fn open(message: &str, key: &[u8; 32]) -> Result<Vec<u8>, Error> {
    let (keys, config, endpoints) = message::open(message, key)?;
    let layout = spatial::Geometry::new(&config)?;
    let codec = symbolic::Codec::new(&config.passes)?;
    let digits = digits_for(codec.vocabulary, layout.cells);
    let stride = digits * layout.endpoint_digits;
    if !endpoints.len().is_multiple_of(stride) || endpoints.len() / stride > MAX_ITEMS {
        return Err(Error::InvalidCiphertext);
    }
    let mut engine = spatial::Engine::new(
        &config,
        &keys,
        layout,
        endpoints.len() / layout.endpoint_digits,
    )?;
    let mut tokens = Vec::with_capacity(endpoints.len() / stride);
    for chunk in endpoints.chunks_exact(stride) {
        let mut token = 0u64;
        for cell in chunk.chunks_exact(layout.endpoint_digits) {
            let digit = engine.decrypt_digit(cell)?;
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
