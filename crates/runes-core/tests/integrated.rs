use runes_core::runes::{
    decrypt, encrypt, Configuration, Dictionary, Layout, Movement, Pass, Sequence, Tokenization,
};
use runes_core::{Error, ALPHABET};
use std::process::Command;

const KEY: [u8; 32] = [97; 32];

fn round_trip(bytes: &[u8], config: &Configuration) -> String {
    let message = encrypt(bytes, &KEY, config).unwrap();
    assert!(message.chars().all(|ch| ALPHABET.contains(ch)));
    assert_eq!(decrypt(&message, &KEY).unwrap(), bytes);
    message
}

#[test]
fn default_string_and_key_preserve_arbitrary_bytes() {
    let config = Configuration::default();
    let bytes: Vec<_> = (0..=255).cycle().take(4096).collect();
    for input in [
        &[][..],
        b"GOBLIN",
        &bytes,
        &[0; 512],
        b"\r\nstring\x00\xfe\xff\n",
    ] {
        let first = round_trip(input, &config);
        assert_ne!(first, encrypt(input, &KEY, &config).unwrap());
    }
}

#[test]
fn rectangular_regions_and_switching_use_configurable_sources() {
    let input: Vec<u8> = (0..=255).collect();
    for (width, height) in [(1, 2), (6, 6), (7, 11), (12, 15), (20, 20)] {
        for movement in [
            Movement::Continuous,
            Movement::Switch(Sequence::Repeat(vec![3, 0, 1, 6, 9])),
        ] {
            let config = Configuration {
                layout: Layout {
                    width,
                    height,
                    columns: 2,
                    rows: 3,
                    regions: 2,
                },
                start: Sequence::Repeat(vec![0, 7, 11, 3, 1]),
                hops: Sequence::Repeat(vec![7, 3, 4, 1, 2, 75]),
                directions: Sequence::Repeat(vec![1, 2, 5, 4, 6, 3, 7, 8]),
                distances: Sequence::Repeat(vec![1, 17, 2, 5, 500, 0, u32::MAX]),
                movement,
                passes: vec![],
            };
            round_trip(&input, &config);
        }
    }
}

#[test]
fn local_dictionary_and_passes_travel_inside_one_message() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("message");
    let mut dictionary: Vec<Vec<u8>> = (0..10_000u32).map(|i| i.to_le_bytes().to_vec()).collect();
    dictionary.extend([
        vec![0xff; 1025],
        "こんにちは".as_bytes().to_vec(),
        b"str".to_vec(),
        b"ing".to_vec(),
    ]);
    let config = Configuration {
        passes: vec![
            Pass::Substitute {
                dictionary: Dictionary::Bytes(dictionary),
                selection: Tokenization::Longest,
            },
            Pass::Substitute {
                dictionary: Dictionary::Tokens(vec![vec![10258, 10259]]),
                selection: Tokenization::Longest,
            },
            Pass::Representations(4097),
            Pass::Dummies { one_in: 1 },
            Pass::PadTo(17),
            Pass::Representations(101),
        ],
        ..Configuration::default()
    };
    let input = [
        b"string".as_slice(),
        "こんにちは".as_bytes(),
        &[255; 1025],
        &9999u32.to_le_bytes(),
    ]
    .concat();
    let message = round_trip(&input, &config);
    std::fs::write(&path, message).unwrap();
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "open_in_fresh_process"])
        .env("RUNES_INTEGRATED_TEST_MESSAGE", path)
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stdout)
    );
    assert!(child.stdout.windows(8).any(|s| s == b"1 passed"));
}

#[test]
fn open_in_fresh_process() {
    let Some(path) = std::env::var_os("RUNES_INTEGRATED_TEST_MESSAGE") else {
        return;
    };
    let message = std::fs::read_to_string(path).unwrap();
    let recovered = decrypt(&message, &KEY).unwrap();
    let expected = [
        b"string".as_slice(),
        "こんにちは".as_bytes(),
        &[255; 1025],
        &9999u32.to_le_bytes(),
    ]
    .concat();
    assert_eq!(recovered, expected);
}

#[test]
fn authenticate_every_glyph_and_reject_malformed_messages() {
    let text = encrypt(b"GOBLIN", &KEY, &Configuration::default()).unwrap();
    let bad = Err(Error::InvalidCiphertext);
    assert_eq!(decrypt(&text, &[0; 32]), bad);
    for (i, ch) in text.char_indices() {
        let mut altered = text.clone();
        altered.replace_range(i..i + ch.len_utf8(), if ch == 'A' { "B" } else { "A" });
        assert_eq!(decrypt(&altered, &KEY), bad);
        assert_eq!(decrypt(&text[..i], &KEY), bad);
    }
    for suffix in ["A", "AA", "\n", "💡"] {
        assert_eq!(decrypt(&format!("{text}{suffix}"), &KEY), bad);
    }
}

#[test]
fn invalid_settings_are_rejected_even_on_empty_input() {
    let invalid = |config| assert!(encrypt(b"", &KEY, &config).is_err());
    invalid(Configuration {
        start: Sequence::Fixed(9),
        ..Configuration::default()
    });
    invalid(Configuration {
        hops: Sequence::Repeat(vec![]),
        ..Configuration::default()
    });
    invalid(Configuration {
        directions: Sequence::Fixed(9),
        ..Configuration::default()
    });
    invalid(Configuration {
        distances: Sequence::Range(100, 5),
        ..Configuration::default()
    });
    let mut bad = Configuration::default();
    bad.layout.columns = usize::MAX;
    invalid(bad);
    for passes in [
        vec![Pass::PadTo(0)],
        vec![Pass::Dummies { one_in: 0 }],
        vec![Pass::Representations(u32::MAX); 3],
        vec![Pass::Substitute {
            dictionary: Dictionary::Tokens(vec![vec![256]]),
            selection: Tokenization::Longest,
        }],
        vec![Pass::Substitute {
            dictionary: Dictionary::Bytes(vec![vec![]]),
            selection: Tokenization::Variable,
        }],
    ] {
        invalid(Configuration {
            passes,
            ..Configuration::default()
        });
    }
}
