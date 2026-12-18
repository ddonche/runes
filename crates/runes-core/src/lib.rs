//! The integrated Runes cipher is available in [`runes`].
//! The original 9×9 byte API authenticates the header and spatial payload.
//! The following example uses a temporary nonce authority for a fresh key.
//!
//! ```
//! use runes_core::{generate_key, encrypt, decrypt, Configuration};
//! let directory = tempfile::tempdir()?;
//! let key = generate_key(directory.path().join("counter"))?;
//! let frame = encrypt(b"GOBLIN", &key, &Configuration::default())?;
//! assert_eq!(decrypt(&frame, key.key_bytes())?, b"GOBLIN");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Raw spatial primitives accept explicit research seeds and produce unauthenticated symbols.
//!
//! ```
//! use runes_core::{decode_bytes, encode_bytes, Cadence, GridBank, Schedule, ScheduleSeeds};
//! let bank = GridBank::seeded(&[0; 32], 3)?;
//! let seeds = ScheduleSeeds {
//!     count: [1; 32], select: [2; 32], direction: [3; 32], distance: [4; 32],
//! };
//! let schedule = Schedule::new(seeds, 1..=4, 1..=8, 255, Cadence::Hop)?;
//! let output = schedule.forward(&encode_bytes(b"GOBLIN\n")?, &bank)?;
//! assert_eq!(decode_bytes(&schedule.inverse(&output, &bank)?)?, b"GOBLIN\n");
//! # Ok::<(), runes_core::Error>(())
//! ```
#![forbid(unsafe_code)]

mod authority;
mod files;
mod frame;
mod grid;
mod profile;
pub mod runes;
mod schedule;

pub use authority::{generate_key, EncryptionKey};
pub use files::{decrypt_file, encrypt_file};
pub use frame::{decrypt, encrypt, selftest};
pub use profile::{validate_configuration, Configuration};

pub use grid::{Direction, Grid, GridBank, Hop};
pub use schedule::{Cadence, Schedule, ScheduleSeeds};

pub const SIDE: usize = 9;
pub const CELLS: usize = SIDE * SIDE;
pub const ALPHABET: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!#$%&*+-=?@§£¥ÆØÞæø";
pub const MAX_GRIDS: usize = 32;
pub const MAX_HOPS: usize = 64;
const WORK_LIMIT: usize = 1 << 26;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    UnknownCharacter,
    InvalidId,
    InvalidGrid,
    DuplicateCharacter,
    InvalidGridCount,
    InvalidGridIndex,
    InvalidHopCount,
    InvalidDistance,
    InvalidDirectionMask,
    InvalidByteEncoding,
    SamplingExhausted,
    ResourceLimit,
    InvalidConfiguration,
    InvalidCiphertext,
    NonceState,
    NonceExhausted,
    RandomSource,
    FileIo,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Runes error: {self:?}")
    }
}
impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Symbol(u8);

impl Symbol {
    pub fn from_id(id: u8) -> Result<Self, Error> {
        if usize::from(id) < CELLS {
            Ok(Self(id))
        } else {
            Err(Error::InvalidId)
        }
    }

    pub fn from_char(ch: char) -> Result<Self, Error> {
        ALPHABET
            .chars()
            .position(|c| c == ch)
            .map(|i| Self(i as u8))
            .ok_or(Error::UnknownCharacter)
    }

    pub fn id(self) -> u8 {
        self.0
    }

    pub fn character(self) -> char {
        ALPHABET
            .chars()
            .nth(usize::from(self.0))
            .expect("validated symbol")
    }
}

/// Each byte yields exactly two symbols in high-digit, low-digit order.
pub fn encode_bytes(bytes: &[u8]) -> Result<Vec<Symbol>, Error> {
    if bytes.len() > WORK_LIMIT / 2 {
        return Err(Error::ResourceLimit);
    }
    let mut symbols = Vec::new();
    symbols
        .try_reserve_exact(bytes.len() * 2)
        .map_err(|_| Error::ResourceLimit)?;
    for &byte in bytes {
        symbols.extend([Symbol(byte / 81), Symbol(byte % 81)]);
    }
    Ok(symbols)
}

pub fn decode_bytes(symbols: &[Symbol]) -> Result<Vec<u8>, Error> {
    if symbols.len() > WORK_LIMIT {
        return Err(Error::ResourceLimit);
    }
    let pairs = symbols.chunks_exact(2);
    if !pairs.remainder().is_empty() {
        return Err(Error::InvalidByteEncoding);
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(pairs.len())
        .map_err(|_| Error::ResourceLimit)?;
    for pair in pairs {
        let value = u16::from(pair[0].0) * 81 + u16::from(pair[1].0);
        bytes.push(u8::try_from(value).map_err(|_| Error::InvalidByteEncoding)?);
    }
    Ok(bytes)
}
