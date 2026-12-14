//! Single-authority counter on a local filesystem with OS locks and durable flushes.
use crate::Error;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::{
    fs::{File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

pub struct EncryptionKey {
    key: Zeroizing<[u8; 32]>,
    state: PathBuf,
}

/// Create a fresh random key and a new counter file. Only this constructor
/// initializes a counter. Store the exported key separately in secret storage.
pub fn generate_key(path: impl AsRef<Path>) -> Result<EncryptionKey, Error> {
    let mut key = Zeroizing::new([0u8; 32]);
    getrandom::getrandom(key.as_mut()).map_err(|_| Error::RandomSource)?;
    let mut file = OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(path.as_ref())
        .map_err(|_| Error::NonceState)?;
    file.lock().map_err(|_| Error::NonceState)?;
    write_state(&mut file, &key, 0, false)?;
    let state = path
        .as_ref()
        .canonicalize()
        .map_err(|_| Error::NonceState)?;
    Ok(EncryptionKey { key, state })
}

impl EncryptionKey {
    /// Reopen the existing authority. A missing, damaged or mismatched file is an error.
    pub fn open(key: [u8; 32], path: impl AsRef<Path>) -> Result<Self, Error> {
        let state = path
            .as_ref()
            .canonicalize()
            .map_err(|_| Error::NonceState)?;
        let handle = Self {
            key: Zeroizing::new(key),
            state,
        };
        handle.locked_state()?;
        Ok(handle)
    }

    pub fn key_bytes(&self) -> &[u8; 32] {
        &self.key
    }

    pub(crate) fn is_state_path(&self, path: &Path) -> bool {
        path.canonicalize().is_ok_and(|p| p == self.state)
    }

    fn locked_state(&self) -> Result<(File, u128, bool), Error> {
        // A distinct open is necessary even for simultaneous callers in one process.
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.state)
            .map_err(|_| Error::NonceState)?;
        file.lock().map_err(|_| Error::NonceState)?;
        let mut record = [0u8; 49];
        if file.metadata().map_err(|_| Error::NonceState)?.len() != 49 {
            return Err(Error::NonceState);
        }
        file.read_exact(&mut record)
            .map_err(|_| Error::NonceState)?;
        let (data, tag) = record.split_at(17);
        state_mac(&self.key, data)
            .verify_slice(tag)
            .map_err(|_| Error::NonceState)?;
        let next = u128::from_le_bytes(data[..16].try_into().unwrap());
        if data[16] > 1 || (data[16] == 1 && next != u128::MAX) {
            return Err(Error::NonceState);
        }
        Ok((file, next, data[16] == 1))
    }

    pub(crate) fn reserve(&self) -> Result<[u8; 16], Error> {
        let (mut file, next, exhausted) = self.locked_state()?;
        if exhausted {
            return Err(Error::NonceExhausted);
        }
        write_state(
            &mut file,
            &self.key,
            next.saturating_add(1),
            next == u128::MAX,
        )?;
        Ok(next.to_le_bytes())
    }
}

fn state_mac(key: &[u8; 32], data: &[u8]) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("valid HMAC key");
    mac.update(b"RunesCore nonce authority v1");
    mac.update(data);
    mac
}

fn write_state(file: &mut File, key: &[u8; 32], next: u128, exhausted: bool) -> Result<(), Error> {
    let mut record = [0u8; 49];
    record[..16].copy_from_slice(&next.to_le_bytes());
    record[16] = u8::from(exhausted);
    let tag = state_mac(key, &record[..17]).finalize().into_bytes();
    record[17..].copy_from_slice(&tag);
    file.seek(SeekFrom::Start(0))
        .and_then(|_| file.write_all(&record))
        .and_then(|_| file.sync_all())
        .map_err(|_| Error::NonceState)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn final_nonce_is_issued_exactly_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("counter");
        let key = generate_key(&path).unwrap();
        let (mut file, _, _) = key.locked_state().unwrap();
        write_state(&mut file, key.key_bytes(), u128::MAX, false).unwrap();
        drop(file);
        assert_eq!(key.reserve().unwrap(), [255; 16]);
        let reopened = EncryptionKey::open(*key.key_bytes(), path).unwrap();
        assert_eq!(reopened.reserve(), Err(Error::NonceExhausted));
    }

    #[test]
    fn a_valid_restored_snapshot_demonstrates_the_rollback_limit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("counter");
        let key = generate_key(&path).unwrap();
        let old_record = std::fs::read(&path).unwrap();
        let first = key.reserve().unwrap();
        std::fs::write(&path, old_record).unwrap();
        let restored = EncryptionKey::open(*key.key_bytes(), &path).unwrap();
        assert_eq!(restored.reserve().unwrap(), first);
    }
}
