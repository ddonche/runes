//! Functional conformance for the API used by Runes Desktop. Deliberately
//! separate from the foundation and earlier KIC research implementations.
use runes_core::runes::{
    decrypt, encrypt, Configuration, Dictionary, Layout, Movement, Pass, Sequence, Tokenization,
};
use runes_core::Error;
use sha2::{Digest, Sha256};
use std::{fs, process::Command};

// Public compatibility fixtures only. Never use these bytes as a live key.
fn fixture_key() -> [u8; 32] {
    std::array::from_fn(|i| i as u8)
}

#[test]
fn revision_three_desktop_defaults_are_pinned() {
    // Assert each field independently of the implementation's Default.
    let expected = Configuration {
        sources: vec![],
        layout: Layout {
            width: 9,
            height: 9,
            columns: 3,
            rows: 3,
            regions: 1,
        },
        movement: Movement::Continuous,
        start: Sequence::ShuffledGrids,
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
    };
    assert_eq!(Configuration::default(), expected);
    expected.validate().unwrap();
    assert_eq!(
        runes_core::ALPHABET,
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!#$%&*+-=?@§£¥ÆØÞæø"
    );
    let words = include_str!("../../runes-core/src/runes/english-v1.txt");
    // Normalize checkout line endings. The built-in dictionary splits on ASCII whitespace.
    let digest = Sha256::digest(words.replace("\r\n", "\n").as_bytes());
    assert_eq!(
        format!("{digest:X}"),
        "9BD6CC970B64B3266664024ABC58A37BF798469767B42A9E793DF0EF629BC860"
    );
}

#[test]
fn published_messages_open_with_only_the_fixture_key() {
    for (fixture, count, expected) in [
        (
            include_str!("../../runes-core/tests/integrated-v1.txt"),
            3,
            "GOBLIN",
        ),
        (
            include_str!("../../runes-core/tests/integrated-v2.txt"),
            2,
            "GOBLIN",
        ),
        (
            include_str!("../../runes-core/tests/integrated-v3.txt"),
            3,
            "GOBLIN SAY HELLO",
        ),
    ] {
        assert_eq!(fixture.lines().count(), count);
        for message in fixture.lines() {
            assert_eq!(
                decrypt(message, &fixture_key()).unwrap(),
                expected.as_bytes()
            );
        }
    }
}

fn composite() -> Configuration {
    Configuration {
        sources: vec![],
        layout: Layout {
            width: 7,
            height: 11,
            columns: 2,
            rows: 3,
            regions: 2,
        },
        movement: Movement::Switch(Sequence::Repeat(vec![1, 12, 6, 7])),
        start: Sequence::Repeat(vec![7, 3, 9, 1, 5, 8, 2, 6, 4]),
        hops: Sequence::Repeat(vec![3, 1, 4, 2, 7]),
        directions: Sequence::Repeat(vec![1, 5, 3, 8, 2, 6, 4, 7]),
        distances: Sequence::Repeat(vec![17, 500, 3, 92, 1, 235, 0, u32::MAX]),
        passes: vec![
            Pass::Substitute {
                dictionary: Dictionary::Bytes(vec![b"str".to_vec(), b"ing".to_vec()]),
                selection: Tokenization::Longest,
            },
            Pass::Substitute {
                dictionary: Dictionary::Tokens(vec![vec![256, 257]]),
                selection: Tokenization::Variable,
            },
            Pass::Representations(3),
            Pass::Dummies { one_in: 2 },
            Pass::PadTo(17),
        ],
    }
}

fn corpus() -> Vec<Vec<u8>> {
    vec![
        vec![],
        b"GOBLIN SAY HELLO".to_vec(),
        "string string\r\n\tø e\u{301} é 星 🦊  "
            .as_bytes()
            .to_vec(),
        (0..=255).collect(),
        b"\xff\x00string\x80\r\n\0".repeat(19),
    ]
}

#[test]
fn exact_recovery_and_key_rejection() {
    let configs = [
        Configuration::default(),
        composite(),
        Configuration {
            movement: Movement::Continuous,
            start: Sequence::ShuffledGrids,
            ..composite()
        },
    ];
    for config in &configs {
        config.validate().unwrap();
        for input in corpus() {
            let message = encrypt(&input, &fixture_key(), config).unwrap();
            assert_eq!(decrypt(&message, &fixture_key()).unwrap(), input);
            assert_eq!(
                decrypt(&message, &[0x5a; 32]),
                Err(Error::InvalidCiphertext)
            );
        }
    }
}

#[test]
#[ignore = "requires the extracted Windows CLI from 33b98c0 in RUNES_AUDIT_CLI"]
fn packaged_cli_and_lab_exchange_complete_messages() {
    let cli =
        std::path::PathBuf::from(std::env::var_os("RUNES_AUDIT_CLI").expect("set RUNES_AUDIT_CLI"))
            .canonicalize()
            .unwrap();
    let digest = Sha256::digest(fs::read(&cli).unwrap());
    assert_eq!(
        format!("{digest:X}"),
        "B6099A385E059CBE3D7F1EE1DA1BA21DEA651813E496563983A075E06C5EE862"
    );
    let dir = tempfile::tempdir().unwrap();
    let key = fixture_key();
    fs::write(dir.path().join("fixture.key"), key).unwrap();
    let invoke = |operation: &str, file: &str| {
        let result = Command::new(&cli)
            .current_dir(dir.path())
            .args([operation, "-k", "fixture.key", "-i", file])
            .output()
            .unwrap();
        assert!(result.status.success(), "packaged CLI {operation} failed");
        result.stdout
    };
    for input in corpus() {
        fs::write(dir.path().join("input"), &input).unwrap();
        let incoming = String::from_utf8(invoke("encrypt", "input")).unwrap();
        assert_eq!(decrypt(&incoming, &key).unwrap(), input);
        for config in [Configuration::default(), composite()] {
            let message = encrypt(&input, &key, &config).unwrap();
            fs::write(dir.path().join("message"), message).unwrap();
            assert_eq!(invoke("decrypt", "message"), input);
        }
    }
}
