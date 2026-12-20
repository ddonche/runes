#![forbid(unsafe_code)]
//! File and key operations shared by the two native Runes applications.
use anyhow::{ensure, Context, Result};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};
use tempfile::NamedTempFile;
use zeroize::Zeroizing;

pub const MAX_PLAINTEXT: u64 = 8 << 20;
// Core accepts up to 2^26 glyphs, each one or two UTF-8 bytes.
pub const MAX_CIPHERTEXT: u64 = 128 << 20;

/// Shared by the desktop editor and CLI. Core checks duplicate inputs
/// and validates the resulting values against the bound parameter.
pub fn parse_replacements(text: &str) -> Result<Vec<(u32, u32)>> {
    text.split(',')
        .map(|entry| {
            let (from, to) = entry
                .split_once('=')
                .context("Use input=output pairs separated by commas")?;
            Ok((
                from.trim().parse().context("invalid replacement input")?,
                to.trim().parse().context("invalid replacement output")?,
            ))
        })
        .collect()
}

/// With exactly nine grids the nine-digit shorthand is unambiguous.
pub fn compact_grid_list(value: &str, grids: u32) -> Option<Vec<u32>> {
    let value = value.trim();
    (grids == 9 && value.len() == 9 && value.bytes().all(|b| (b'1'..=b'9').contains(&b)))
        .then(|| value.bytes().map(|b| u32::from(b - b'0')).collect())
}

pub fn generate_key() -> Result<Zeroizing<[u8; 32]>> {
    let mut key = Zeroizing::new([0; 32]);
    getrandom::getrandom(key.as_mut())
        .map_err(|_| anyhow::anyhow!("system randomness unavailable"))?;
    Ok(key)
}

pub fn read_limited(reader: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= limit,
        "input exceeds the {limit}-byte limit"
    );
    Ok(bytes)
}

pub fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let file = File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    read_limited(file, limit).with_context(|| format!("cannot read {}", path.display()))
}

pub fn read_key(path: &Path) -> Result<Zeroizing<[u8; 32]>> {
    let mut file =
        File::open(path).with_context(|| format!("cannot open key {}", path.display()))?;
    let mut key = Zeroizing::new([0; 32]);
    file.read_exact(key.as_mut())
        .context("expected a 32-byte Runes key")?;
    ensure!(
        file.read(&mut [0])? == 0,
        "expected exactly 32 bytes in the key file"
    );
    Ok(key)
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let directory = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = NamedTempFile::new_in(directory)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

pub fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    write_new(path, bytes)
        .with_context(|| format!("cannot create {} (choose a new filename)", path.display()))
}
