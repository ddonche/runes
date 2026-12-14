use crate::frame::{inspect, HEADER, TAG};
use crate::{decrypt, encrypt, validate_configuration, Configuration, EncryptionKey, Error};
use std::{
    fs::File,
    io::{self, Read, Write},
    path::Path,
};
use tempfile::NamedTempFile;

fn snapshot(mut input: File, limit: usize) -> Result<Vec<u8>, Error> {
    let mut result = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let count = input.read(&mut buf).map_err(|_| Error::FileIo)?;
        if count == 0 {
            return Ok(result);
        }
        if count > limit - result.len() {
            return Err(Error::ResourceLimit);
        }
        result
            .try_reserve(count)
            .map_err(|_| Error::ResourceLimit)?;
        result.extend_from_slice(&buf[..count]);
    }
}

fn publish(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = NamedTempFile::new_in(dir).map_err(|_| Error::FileIo)?;
    temp.write_all(bytes)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|_| Error::FileIo)?;
    temp.persist(path).map_err(|_| Error::FileIo)?;
    Ok(())
}

pub fn encrypt_file(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    key: &EncryptionKey,
    c: &Configuration,
) -> Result<(), Error> {
    validate_configuration(c)?;
    if key.is_state_path(output.as_ref()) {
        return Err(Error::NonceState);
    }
    let file = File::open(input).map_err(|_| Error::FileIo)?;
    let bytes = snapshot(file, c.max_payload() / 2)?;
    publish(output.as_ref(), &encrypt(&bytes, key, c)?)
}

pub fn decrypt_file(
    input: impl AsRef<Path>,
    output: impl AsRef<Path>,
    key: &[u8; 32],
) -> Result<(), Error> {
    let mut file = File::open(input).map_err(|_| Error::FileIo)?;
    let mut header = [0; HEADER];
    file.read_exact(&mut header).map_err(read_error)?;
    let (_, b) = inspect(&header)?;
    let total = HEADER + b + TAG;
    if file.metadata().map_err(|_| Error::FileIo)?.len() != total as u64 {
        return Err(Error::InvalidCiphertext);
    }
    let mut frame = Vec::new();
    frame
        .try_reserve_exact(total)
        .map_err(|_| Error::ResourceLimit)?;
    frame.extend_from_slice(&header);
    frame.resize(total, 0);
    file.read_exact(&mut frame[HEADER..]).map_err(read_error)?;
    if file.read(&mut [0]).map_err(read_error)? != 0 {
        return Err(Error::InvalidCiphertext);
    }
    drop(file);
    publish(output.as_ref(), &decrypt(&frame, key)?)
}

fn read_error(e: io::Error) -> Error {
    if e.kind() == io::ErrorKind::UnexpectedEof {
        Error::InvalidCiphertext
    } else {
        Error::FileIo
    }
}
