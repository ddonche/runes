use crate::{
    decode_bytes, encode_bytes, validate_configuration, Configuration, EncryptionKey, Error,
    GridBank, Schedule, ScheduleSeeds, Symbol,
};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use zeroize::Zeroizing;

pub(crate) const HEADER: usize = 62;
pub(crate) const TAG: usize = 32;

struct Keys<'a> {
    hkdf: Hkdf<Sha256>,
    context: &'a [u8; 34],
}
impl<'a> Keys<'a> {
    fn new(key: &[u8; 32], nonce: &[u8; 16], context: &'a [u8; 34]) -> Self {
        Self {
            hkdf: Hkdf::new(Some(nonce), key),
            context,
        }
    }
    fn role(&self, label: &[u8]) -> [u8; 32] {
        let mut out = [0; 32];
        self.hkdf
            .expand_multi_info(
                &[b"RunesCore", self.context, &[label.len() as u8], label],
                &mut out,
            )
            .expect("32-byte HKDF output");
        out
    }
    fn mac(&self, bytes: &[u8]) -> Hmac<Sha256> {
        let secret = Zeroizing::new(self.role(b"mac"));
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_ref()).expect("valid HMAC key");
        mac.update(bytes);
        mac
    }
    fn spatial(&self, c: &Configuration) -> Result<(GridBank, Schedule), Error> {
        let bank = GridBank::seeded(&self.role(b"grid"), c.grids as usize)?;
        let seeds = ScheduleSeeds {
            count: self.role(b"count"),
            select: self.role(b"select"),
            direction: self.role(b"dir"),
            distance: self.role(b"dist"),
        };
        Ok((
            bank,
            Schedule::new(
                seeds,
                c.hops_min..=c.hops_max,
                c.distance_min..=c.distance_max,
                c.directions,
                c.cadence,
            )?,
        ))
    }
}

pub fn encrypt(
    plaintext: &[u8],
    key: &EncryptionKey,
    config: &Configuration,
) -> Result<Vec<u8>, Error> {
    validate_configuration(config)?;
    if plaintext.len() > config.max_payload() / 2 {
        return Err(Error::ResourceLimit);
    }
    seal(plaintext, key.key_bytes(), config, &key.reserve()?)
}

// Only called after validation or with built-in known-answer inputs.
fn seal(
    plaintext: &[u8],
    key: &[u8; 32],
    config: &Configuration,
    nonce: &[u8; 16],
) -> Result<Vec<u8>, Error> {
    let context = config.context();
    let keys = Keys::new(key, nonce, &context);
    let (bank, schedule) = keys.spatial(config)?;
    let payload = schedule.forward(&encode_bytes(plaintext)?, &bank)?;
    let mut frame = Vec::new();
    frame
        .try_reserve_exact(HEADER + payload.len() + TAG)
        .map_err(|_| Error::ResourceLimit)?;
    frame.extend_from_slice(b"RUNS");
    frame.extend_from_slice(&context);
    frame.extend_from_slice(nonce);
    frame.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    frame.extend(payload.into_iter().map(Symbol::id));
    let tag = keys.mac(&frame).finalize().into_bytes();
    frame.extend_from_slice(&tag);
    Ok(frame)
}

pub(crate) fn inspect(header: &[u8; HEADER]) -> Result<(Configuration, usize), Error> {
    if &header[..4] != b"RUNS" {
        return Err(Error::InvalidCiphertext);
    }
    let c = Configuration::parse(header[4..38].try_into().unwrap())
        .map_err(|_| Error::InvalidCiphertext)?;
    let b = u64::from_le_bytes(header[54..].try_into().unwrap());
    if !b.is_multiple_of(2) || b > c.max_payload() as u64 {
        return Err(Error::InvalidCiphertext);
    }
    Ok((c, b as usize))
}

pub fn decrypt(frame: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, Error> {
    let header: &[u8; HEADER] = frame
        .get(..HEADER)
        .ok_or(Error::InvalidCiphertext)?
        .try_into()
        .unwrap();
    let (c, b) = inspect(header)?;
    if frame.len() != HEADER + b + TAG {
        return Err(Error::InvalidCiphertext);
    }
    let (signed, tag) = frame.split_at(HEADER + b);
    let keys = Keys::new(
        key,
        header[38..54].try_into().unwrap(),
        header[4..38].try_into().unwrap(),
    );
    keys.mac(signed)
        .verify_slice(tag)
        .map_err(|_| Error::InvalidCiphertext)?;
    validate_configuration(&c).map_err(|_| Error::InvalidCiphertext)?;
    let (bank, schedule) = keys.spatial(&c).map_err(|_| Error::InvalidCiphertext)?;
    let mut symbols = Vec::new();
    symbols
        .try_reserve_exact(b)
        .map_err(|_| Error::ResourceLimit)?;
    for &id in &signed[HEADER..] {
        symbols.push(Symbol::from_id(id).map_err(|_| Error::InvalidCiphertext)?);
    }
    let plain = schedule
        .inverse(&symbols, &bank)
        .map_err(|_| Error::InvalidCiphertext)?;
    decode_bytes(&plain).map_err(|_| Error::InvalidCiphertext)
}

/// Exercise the published F3 frame without exposing caller-selected nonces.
pub fn selftest() -> Result<(), Error> {
    let key = std::array::from_fn(|i| i as u8);
    let frame = seal(
        &[0, 255],
        &key,
        &Configuration::default(),
        &std::array::from_fn(|i| i as u8),
    )?;
    const EXPECTED: &[u8] = &[
        0x4d, 0x2c, 0x0c, 0x3b, 0xe9, 0xb7, 0x99, 0x74, 0x34, 0x98, 0x9d, 0x0b, 0x3c, 0x41, 0xad,
        0xdc, 0x67, 0xdb, 0xa6, 0x4f, 0x14, 0xc6, 0xff, 0xeb, 0xe3, 0x40, 0x89, 0x51, 0xea, 0x7c,
        0x87, 0x26, 0x51, 0x39, 0x6b, 0xc2,
    ];
    if &frame[HEADER..] != EXPECTED || decrypt(&frame, &key)? != [0, 255] {
        return Err(Error::InvalidCiphertext);
    }
    Ok(())
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;
