use runes_core::{
    decrypt, decrypt_file, encrypt, encrypt_file, generate_key, validate_configuration, Cadence,
    Configuration, EncryptionKey, Error,
};
use std::{fs, path::PathBuf, process::Command};
use tempfile::tempdir;

fn nonce(frame: &[u8]) -> u128 {
    u128::from_le_bytes(frame[38..54].try_into().unwrap())
}

#[test]
fn bytes_and_profile_boundaries() {
    let dir = tempdir().unwrap();
    let key = generate_key(dir.path().join("counter")).unwrap();
    let input: Vec<u8> = (0..=255).collect();
    let defaults = Configuration::default();
    for (i, cadence) in [
        Cadence::Message,
        Cadence::Round,
        Cadence::Position,
        Cadence::Hop,
        Cadence::ForcedChange,
    ]
    .into_iter()
    .enumerate()
    {
        let c = Configuration {
            cadence,
            ..defaults
        };
        let frame = encrypt(&input, &key, &c).unwrap();
        assert_eq!(frame.len(), 94 + 2 * input.len());
        assert_eq!(nonce(&frame), i as u128);
        assert_eq!(decrypt(&frame, key.key_bytes()).unwrap(), input);
    }
    for c in [
        Configuration {
            directions: 0xaa,
            ..defaults
        },
        Configuration {
            distance_min: 9,
            distance_max: 9,
            directions: 0x55,
            ..defaults
        },
        Configuration {
            grids: 1,
            cadence: Cadence::ForcedChange,
            ..defaults
        },
        Configuration {
            hops_max: 65,
            ..defaults
        },
    ] {
        assert_eq!(encrypt(b"", &key, &c), Err(Error::InvalidConfiguration));
    }
    validate_configuration(&Configuration {
        distance_min: u32::MAX - 1,
        distance_max: u32::MAX,
        ..defaults
    })
    .unwrap();
    let empty = encrypt(b"", &key, &defaults).unwrap();
    assert_eq!(empty.len(), 94);
    assert_eq!(nonce(&empty), 5);
    assert_eq!(decrypt(&empty, key.key_bytes()).unwrap(), b"");
}

#[test]
fn atomic_file_publication_and_reopen() {
    let dir = tempdir().unwrap();
    let state = dir.path().join("state");
    let path = dir.path().join("data");
    let dest = dir.path().join("output");
    let key = generate_key(&state).unwrap();
    let c = Configuration::default();
    let message = b"\x00 \r\n\xff\x00";
    fs::write(&path, message).unwrap();
    encrypt_file(&path, &path, &key, &c).unwrap();
    assert_eq!(nonce(&fs::read(&path).unwrap()), 0);
    decrypt_file(&path, &path, key.key_bytes()).unwrap();
    assert_eq!(fs::read(&path).unwrap(), message);
    assert_eq!(
        encrypt_file(&path, &state, &key, &c),
        Err(Error::NonceState)
    );
    let reopened = EncryptionKey::open(*key.key_bytes(), &state).unwrap();
    let mut frame = encrypt(b"second", &reopened, &c).unwrap();
    assert_eq!(nonce(&frame), 1);
    fs::write(&dest, b"prior content").unwrap();
    frame[62] ^= 1;
    fs::write(&path, &frame).unwrap();
    assert_eq!(
        decrypt_file(&path, &dest, key.key_bytes()),
        Err(Error::InvalidCiphertext)
    );
    assert_eq!(fs::read(&dest).unwrap(), b"prior content");
    fs::write(&path, &frame[..12]).unwrap();
    assert_eq!(
        decrypt_file(&path, &dest, key.key_bytes()),
        Err(Error::InvalidCiphertext)
    );
    assert_eq!(fs::read(&dest).unwrap(), b"prior content");
    assert!(encrypt_file(&path, dir.path(), &key, &c).is_err());
    assert_eq!(nonce(&encrypt(b"", &key, &c).unwrap()), 3); // Failed publication burned 2.
}

#[test]
fn missing_corrupt_and_unrelated_authorities_fail_closed() {
    let dir = tempdir().unwrap();
    let state = dir.path().join("state");
    let a = generate_key(&state).unwrap();
    assert!(matches!(generate_key(&state), Err(Error::NonceState)));
    let b = generate_key(dir.path().join("other")).unwrap();
    assert!(matches!(
        EncryptionKey::open(*b.key_bytes(), &state),
        Err(Error::NonceState)
    ));
    let mut record = fs::read(&state).unwrap();
    record[0] ^= 1;
    for damaged in [&record[..], &record[..16], &[]] {
        fs::write(&state, damaged).unwrap();
        assert_eq!(
            encrypt(b"", &a, &Configuration::default()),
            Err(Error::NonceState)
        );
    }
    fs::remove_file(&state).unwrap();
    assert!(matches!(
        EncryptionKey::open(*a.key_bytes(), &state),
        Err(Error::NonceState)
    ));
    assert_eq!(
        encrypt(b"", &a, &Configuration::default()),
        Err(Error::NonceState)
    );
}

#[test]
fn reservation_worker() {
    let Some(root) = std::env::var_os("RUNES_TEST_AUTHORITY_DIR") else {
        return;
    };
    let root = PathBuf::from(root);
    let secret = fs::read(root.join("test-key")).unwrap().try_into().unwrap();
    let key = EncryptionKey::open(secret, root.join("state")).unwrap();
    let frame = encrypt(b"", &key, &Configuration::default()).unwrap();
    let id = std::env::var("RUNES_TEST_WORKER_ID").unwrap();
    fs::write(root.join(id), nonce(&frame).to_le_bytes()).unwrap();
    // Exit without running destructors after a reservation.
    std::process::exit(0);
}

#[test]
fn independent_processes_never_share_a_reservation() {
    let dir = tempdir().unwrap();
    let key = generate_key(dir.path().join("state")).unwrap();
    fs::write(dir.path().join("test-key"), key.key_bytes()).unwrap();
    let mut workers = Vec::new();
    for i in 0..8 {
        workers.push(
            Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "reservation_worker"])
                .env("RUNES_TEST_AUTHORITY_DIR", dir.path())
                .env("RUNES_TEST_WORKER_ID", i.to_string())
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap(),
        );
    }
    for worker in &mut workers {
        assert!(worker.wait().unwrap().success());
    }
    let mut used: Vec<_> = (0..8)
        .map(|i| {
            u128::from_le_bytes(
                fs::read(dir.path().join(i.to_string()))
                    .unwrap()
                    .try_into()
                    .unwrap(),
            )
        })
        .collect();
    used.sort_unstable();
    assert_eq!(used, (0..8).collect::<Vec<_>>());
    assert_eq!(
        nonce(&encrypt(b"", &key, &Configuration::default()).unwrap()),
        8
    );
}
