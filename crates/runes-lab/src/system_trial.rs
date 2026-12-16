//! End-to-end tests with disposable keys, real frames and synthetic documents.
use runes_core::{
    decrypt, decrypt_file, encrypt, encrypt_file, generate_key, Cadence, Configuration, Error,
};
use std::{
    error::Error as StdError,
    fs,
    io::{BufWriter, Write},
    path::Path,
};

pub(super) fn text_pair() -> [Vec<u8>; 2] {
    let a = "Shift handover — Monday\r\nThe blue crate arrived at the north depot this morning. Please send the inventory sheet to Maya before noon.\r\n";
    let b = "Kitchen notes — Friday\r\nThe soup needs fresh herbs and a little more salt. Please leave the bread covered until the evening service.\r\n";
    let len = a.len().max(b.len());
    [a, b].map(|s| {
        let mut bytes = s.as_bytes().to_vec();
        bytes.resize(len, b' ');
        bytes
    })
}

pub(super) fn image_pair() -> [Vec<u8>; 2] {
    // Two 16x16 binary grayscale images with the same PGM header.
    [false, true].map(|vertical| {
        let mut bytes = b"P5\n16 16\n255\n".to_vec();
        for y in 0..16 {
            for x in 0..16 {
                bytes.push(if vertical { x * 17 } else { y * 17 });
            }
        }
        bytes
    })
}

// The observer sees the public frame and the two possible documents.
fn matches(frame: &[u8], candidates: &[Vec<u8>; 2]) -> [usize; 2] {
    payload_matches(&frame[62..frame.len() - 32], candidates)
}

pub(super) fn payload_matches(payload: &[u8], candidates: &[Vec<u8>; 2]) -> [usize; 2] {
    std::array::from_fn(|index| {
        let digits = candidates[index]
            .iter()
            .flat_map(|&byte| [byte / 81, byte % 81]);
        assert_eq!(2 * candidates[index].len(), payload.len());
        digits.zip(payload).filter(|(a, b)| a == *b).count()
    })
}

pub(super) fn run(path: &Path) -> Result<(), Box<dyn StdError>> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("input");
    let sealed = dir.path().join("sealed");
    let opened = dir.path().join("opened");
    let mut out = BufWriter::new(fs::File::create_new(path)?);
    writeln!(out,"key_index,profile,document,nonce,plain_bytes,frame_bytes,matches_a,matches_b,tie_coin,actual")?;
    let default = Configuration::default();
    let deep = Configuration {
        grids: 8,
        hops_min: 4,
        hops_max: 12,
        distance_max: 24,
        cadence: Cadence::ForcedChange,
        ..default
    };
    let docs = [("text", text_pair()), ("pgm", image_pair())];
    for trial in 0..128 {
        let key = generate_key(dir.path().join(trial.to_string()))?;
        let mut nonce = 0u128;
        for (profile, config) in [("default", default), ("deep", deep)] {
            for (document, candidates) in &docs {
                let mut bits = [0; 1];
                getrandom::getrandom(&mut bits).map_err(|_| "trial randomness unavailable")?;
                let actual = usize::from(bits[0] & 1);
                let tie = (bits[0] >> 1) & 1;
                let message = &candidates[actual];
                fs::write(&input, message)?;
                encrypt_file(&input, &sealed, &key, &config)?;
                let frame = fs::read(&sealed)?;
                assert_eq!(&frame[38..54], &nonce.to_le_bytes());
                assert_eq!(frame.len(), 94 + 2 * message.len());
                let [a, b] = matches(&frame, candidates);
                decrypt_file(&sealed, &opened, key.key_bytes())?;
                assert_eq!(fs::read(&opened)?, *message);
                assert_eq!(decrypt(&frame, key.key_bytes())?, *message);
                let again = encrypt(message, &key, &config)?;
                assert_eq!(&again[38..54], &(nonce + 1).to_le_bytes());
                assert_ne!(frame, again);
                fs::write(&sealed, &again)?;
                decrypt_file(&sealed, &opened, key.key_bytes())?;
                assert_eq!(fs::read(&opened)?, *message);
                fs::write(&opened, b"existing destination")?;
                assert_eq!(
                    decrypt_file(&sealed, &opened, &[42; 32]),
                    Err(Error::InvalidCiphertext)
                );
                assert_eq!(fs::read(&opened)?, b"existing destination");
                let mut damaged = frame;
                damaged[62] = (damaged[62] + 1) % 81;
                fs::write(&sealed, &damaged)?;
                assert_eq!(
                    decrypt_file(&sealed, &opened, key.key_bytes()),
                    Err(Error::InvalidCiphertext)
                );
                assert_eq!(fs::read(&opened)?, b"existing destination");
                writeln!(
                    out,
                    "{trial},{profile},{document},{nonce},{},{},{a},{b},{tie},{actual}",
                    message.len(),
                    damaged.len()
                )?;
                nonce += 2;
            }
        }
    }
    out.flush()?;
    Ok(())
}
