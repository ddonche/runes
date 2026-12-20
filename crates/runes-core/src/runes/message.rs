//! KIC framing. The protected instructions contain configuration and ending grids.
use super::{Configuration, Keys, Sequence, DOMAIN};
use crate::{schedule::draw, Error, ALPHABET, WORK_LIMIT};
use bincode::Options;
use hmac::{Hmac, Mac};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};
use sha2::Sha256;
use zeroize::Zeroizing;

const MAX_CONFIG: usize = 8 << 20;
// The existing three-byte length includes the authentication tag.
const MAX_SEALED: usize = 0xff_ffff;
const SALT_DIGITS: usize = 24;
const LENGTH_DIGITS: usize = 4;
const TAG: usize = 16;

fn codec() -> impl Options {
    bincode::DefaultOptions::new()
        .with_limit(MAX_CONFIG as u64)
        .reject_trailing_bytes()
}

pub(super) fn serialize(config: &Configuration) -> Result<Vec<u8>, Error> {
    if *config == Configuration::revision_three() {
        return Ok(vec![3, 0]);
    }
    // Preserve the exact seven-field layout for all existing presets.
    let legacy = config.sources.is_empty();
    let mut bytes = vec![3, if legacy { 1 } else { 2 }, 0, 0, 0];
    if legacy {
        codec().serialize_into(
            &mut bytes,
            &(
                &config.layout,
                &config.movement,
                &config.start,
                &config.hops,
                &config.directions,
                &config.distances,
                &config.passes,
            ),
        )
    } else {
        codec().serialize_into(&mut bytes, config)
    }
    .map_err(|_| Error::ResourceLimit)?;
    let len = bytes.len() - 5;
    if len > MAX_CONFIG {
        return Err(Error::ResourceLimit);
    }
    bytes[2..5].copy_from_slice(&(len as u32).to_le_bytes()[..3]);
    Ok(bytes)
}

pub(super) fn parse(record: &[u8]) -> Result<(Configuration, Option<&[u8]>), Error> {
    let custom = |data: &[u8]| -> Result<Configuration, Error> {
        if data.len() > MAX_CONFIG {
            return Err(Error::InvalidCiphertext);
        }
        let (layout, movement, start, hops, directions, distances, passes) = codec()
            .deserialize(data)
            .map_err(|_| Error::InvalidCiphertext)?;
        Ok(Configuration {
            layout,
            movement,
            start,
            hops,
            directions,
            distances,
            passes,
            sources: vec![],
        })
    };
    match record {
        [1, 0] => Ok((Configuration::revision_one(), None)),
        [1, 1, data @ ..] => Ok((custom(data)?.from_zero_based_grids()?, None)),
        [2, 0, start, ends @ ..] if *start < 9 => {
            let mut config = Configuration::revision_one();
            config.start = Sequence::Fixed(u32::from(*start) + 1);
            Ok((config, Some(ends)))
        }
        [3, 0, ends @ ..] => Ok((Configuration::revision_three(), Some(ends))),
        [version @ (2 | 3), kind @ (1 | 2), a, b, c, data @ ..] => {
            let size = u32::from_le_bytes([*a, *b, *c, 0]) as usize;
            let (encoded, ends) = data
                .split_at_checked(size)
                .ok_or(Error::InvalidCiphertext)?;
            let mut config = if *kind == 2 {
                if *version != 3 || encoded.len() > MAX_CONFIG {
                    return Err(Error::InvalidCiphertext);
                }
                let extended: Configuration = codec()
                    .deserialize(encoded)
                    .map_err(|_| Error::InvalidCiphertext)?;
                if extended.sources.is_empty() {
                    return Err(Error::InvalidCiphertext);
                }
                extended
            } else {
                custom(encoded)?
            };
            if *version == 2 {
                if !matches!(config.start, Sequence::Fixed(_)) {
                    return Err(Error::InvalidCiphertext);
                }
                config = config.from_zero_based_grids()?;
            }
            Ok((config, Some(ends)))
        }
        _ => Err(Error::InvalidCiphertext),
    }
}

// Grid IDs use the minimum fixed bit width. Pack from the low bit upward.
// A one-grid region needs no extra bytes, even for a nonempty message.
pub(super) fn append_grids(
    record: &mut Vec<u8>,
    count: usize,
    bits: usize,
) -> Result<&mut [u8], Error> {
    let start = record.len();
    let bytes = count
        .checked_mul(bits)
        .ok_or(Error::ResourceLimit)?
        .div_ceil(8);
    if bytes > MAX_SEALED - TAG - start {
        return Err(Error::ResourceLimit);
    }
    record.resize(start + bytes, 0);
    Ok(&mut record[start..])
}

pub(super) fn write_grid(out: &mut [u8], index: usize, bits: usize, mut id: usize) {
    let offset = index * bits;
    let mut used = offset % 8;
    for byte in &mut out[offset / 8..(offset + bits).div_ceil(8)] {
        *byte |= (id << used) as u8;
        id >>= 8 - used;
        used = 0;
    }
    debug_assert_eq!(id, 0);
}

pub(super) fn validate_grids(data: &[u8], count: usize, bits: usize) -> Result<(), Error> {
    let used = count.checked_mul(bits).ok_or(Error::InvalidCiphertext)?;
    if data.len() != used.div_ceil(8) || (used % 8 != 0 && data[used / 8] >> (used % 8) != 0) {
        return Err(Error::InvalidCiphertext);
    }
    Ok(())
}

pub(super) fn read_grid(data: &[u8], index: usize, bits: usize) -> usize {
    let offset = index * bits;
    let mut id = 0usize;
    for &byte in data[offset / 8..(offset + bits).div_ceil(8)].iter().rev() {
        id = (id << 8) | byte as usize;
    }
    (id >> (offset % 8)) & ((1 << bits) - 1)
}

// Same big-endian radix conversion as Lab, up to 19 bytes per block.
fn width(n: usize) -> usize {
    // For 0..19 bytes the minimum digit counts are ceil(8*n / log2(81)).
    const WIDTHS: [usize; 19] = [
        0, 2, 3, 4, 6, 7, 8, 9, 11, 12, 13, 14, 16, 17, 18, 19, 21, 22, 23,
    ];
    n / 19 * 24 + WIDTHS[n % 19]
}

fn convert(input: &[u8], from: u32, output: &mut [u8], to: u32) -> Result<(), Error> {
    output.fill(0);
    for &digit in input {
        let mut carry = u32::from(digit);
        for place in output.iter_mut().rev() {
            carry += u32::from(*place) * from;
            *place = (carry % to) as u8;
            carry /= to;
        }
        if carry != 0 {
            return Err(Error::InvalidCiphertext);
        }
    }
    Ok(())
}

fn pack(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let mut digits = vec![0; width(bytes.len())];
    for (block, out) in bytes.chunks(19).zip(digits.chunks_mut(24)) {
        convert(block, 256, out, 81)?;
    }
    Ok(digits)
}

fn unpack(digits: &[u8], size: usize) -> Result<Vec<u8>, Error> {
    if digits.len() != width(size) {
        return Err(Error::InvalidCiphertext);
    }
    let mut bytes = vec![0; size];
    for (block, out) in digits.chunks(24).zip(bytes.chunks_mut(19)) {
        convert(block, 81, out, 256)?;
    }
    Ok(bytes)
}

// Reproduce the Lab partial Fisher-Yates placement from key, salt and body length.
fn slots(keys: &Keys, size: usize) -> impl FnMut() -> Result<usize, Error> {
    let mut pool: Vec<u32> = (0..size as u32).collect();
    let mut mac =
        Hmac::<Sha256>::new_from_slice(keys.role(b"placement").as_ref()).expect("HMAC key");
    mac.update(&(size as u32).to_le_bytes());
    let mut counter = 0u32;
    let mut block = [0; 32];
    let mut index = 32;
    move || {
        if pool.is_empty() {
            return Err(Error::InvalidCiphertext);
        }
        let choice = draw(pool.len() as u32, || {
            if index == 32 {
                let mut current = mac.clone();
                current.update(&counter.to_le_bytes());
                block.copy_from_slice(&current.finalize().into_bytes());
                counter += 1;
                index = 0;
            }
            index += 4;
            Some(u32::from_le_bytes(
                block[index - 4..index].try_into().unwrap(),
            ))
        })?;
        Ok(pool.swap_remove(choice as usize) as usize)
    }
}

fn protection(keys: &Keys, salt: &[u8]) -> (LessSafeKey, Nonce) {
    let key = UnboundKey::new(&CHACHA20_POLY1305, keys.role(b"instructions").as_ref())
        .expect("32-byte key");
    (
        LessSafeKey::new(key),
        Nonce::assume_unique_for_key(salt[..12].try_into().unwrap()),
    )
}

fn associated(salt: &[u8], length: &[u8], endpoints: &[u8]) -> Aad<Vec<u8>> {
    Aad::from([DOMAIN, salt, length, endpoints].concat())
}

pub(super) fn seal(
    keys: &Keys,
    salt: &[u8],
    mut record: Vec<u8>,
    endpoints: &[u8],
) -> Result<String, Error> {
    let size = record.len() + TAG;
    if size > MAX_SEALED {
        return Err(Error::ResourceLimit);
    }
    let length = (size as u32).to_le_bytes();
    let body_len = LENGTH_DIGITS + width(size) + endpoints.len();
    if body_len + SALT_DIGITS > WORK_LIMIT {
        return Err(Error::ResourceLimit);
    }
    let (cipher, nonce) = protection(keys, salt);
    cipher
        .seal_in_place_append_tag(
            nonce,
            associated(salt, &length[..3], endpoints),
            &mut record,
        )
        .map_err(|_| Error::InvalidConfiguration)?;
    let mut body = vec![255; body_len];
    let mut next = slots(keys, body_len);
    for digit in pack(&length[..3])?.into_iter().chain(pack(&record)?) {
        body[next()?] = digit;
    }
    drop(next);
    let mut cells = endpoints.iter();
    let alphabet: Vec<_> = ALPHABET.chars().collect();
    let mut message = String::with_capacity(SALT_DIGITS + body_len);
    for id in pack(salt)?.into_iter().chain(body) {
        let digit = if id == 255 {
            *cells.next().ok_or(Error::InvalidConfiguration)?
        } else {
            id
        };
        message.push(alphabet[digit as usize]);
    }
    Ok(message)
}

pub(super) struct Opened {
    pub keys: Keys,
    pub record: Zeroizing<Vec<u8>>,
    pub payload: Vec<u8>,
}

pub(super) fn open(message: &str, key: &[u8; 32]) -> Result<Opened, Error> {
    if message.len() > 2 * WORK_LIMIT {
        return Err(Error::ResourceLimit);
    }
    let mut alphabet = [255u8; 256];
    for (index, ch) in ALPHABET.chars().enumerate() {
        alphabet[ch as usize] = index as u8;
    }
    let mut digits = Vec::new();
    for ch in message.chars() {
        let digit = *alphabet.get(ch as usize).ok_or(Error::InvalidCiphertext)?;
        if digit == 255 || digits.len() >= WORK_LIMIT {
            return Err(Error::InvalidCiphertext);
        }
        digits.push(digit);
    }
    if digits.len() < SALT_DIGITS + LENGTH_DIGITS + width(TAG + 2) {
        return Err(Error::InvalidCiphertext);
    }
    let (prefix, body) = digits.split_at_mut(SALT_DIGITS);
    let salt = unpack(prefix, 19)?;
    let keys = Keys::new(key, &salt);
    let body_len = body.len();
    let mut next = slots(&keys, body_len);
    let mut take = |count: usize| -> Result<Vec<u8>, Error> {
        let mut extracted = Vec::with_capacity(count);
        for _ in 0..count {
            extracted.push(std::mem::replace(&mut body[next()?], 255));
        }
        Ok(extracted)
    };
    let length = unpack(&take(LENGTH_DIGITS)?, 3)?;
    let size = u32::from_le_bytes([length[0], length[1], length[2], 0]) as usize;
    if !(TAG + 2..=MAX_SEALED).contains(&size) || width(size) + LENGTH_DIGITS > body_len {
        return Err(Error::InvalidCiphertext);
    }
    let mut record = Zeroizing::new(unpack(&take(width(size))?, size)?);
    drop(next);
    let endpoints: Vec<_> = body.iter().copied().filter(|&v| v != 255).collect();
    let (cipher, nonce) = protection(&keys, &salt);
    cipher
        .open_in_place(nonce, associated(&salt, &length, &endpoints), &mut record)
        .map_err(|_| Error::InvalidCiphertext)?;
    record.truncate(size - TAG);
    Ok(Opened {
        keys,
        record,
        payload: endpoints,
    })
}
