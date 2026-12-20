//! Fixed acceptance tests for the authenticated-message API in Baseline 1.
//! These checks only report recovery and rejection outcomes.
use runes_core::runes::{decrypt, encrypt, Configuration, Movement, Sequence};
use runes_core::Error;
use sha2::{Digest, Sha256};

const RANDOM: &[u8] = include_bytes!("../../../research/baseline-1/fixtures/random.bin");
const IMAGE: &[u8] = include_bytes!("../../../research/baseline-1/fixtures/gradient.pgm");

fn check(config: Configuration) {
    config.validate().unwrap();
    let key = std::array::from_fn(|i| i as u8);
    let wrong_key = [0x5a; 32];
    let repeated = b"string ".repeat(64);
    let fixtures: [(&str, &[u8]); 6] = [
        (
            "english",
            b"The last train left the station before the rain began.\r\n",
        ),
        (
            "multilingual",
            "Good morning. Bonjour. 早安。 مرحباً. नमस्ते। e\u{301} 🌙\n".as_bytes(),
        ),
        ("repetitive", &repeated),
        ("random_bytes", RANDOM),
        ("zero_filled", &[0; 256]),
        ("binary_pgm", IMAGE),
    ];
    for (name, input) in fixtures {
        let message = encrypt(input, &key, &config).unwrap();
        let mut changed = message.clone();
        let last = changed.pop().unwrap();
        let truncated = &message[..changed.len()];
        changed.push(if last == 'A' { 'B' } else { 'A' });
        let accepted = decrypt(&message, &key).as_deref() == Ok(input);
        let wrong = decrypt(&message, &wrong_key) == Err(Error::InvalidCiphertext);
        let modified = decrypt(&changed, &key) == Err(Error::InvalidCiphertext);
        let short = decrypt(truncated, &key) == Err(Error::InvalidCiphertext);
        let extra = decrypt(&format!("{message}A"), &key) == Err(Error::InvalidCiphertext);
        println!(
            "{name} input_sha256={:x} exact={accepted} reject_wrong_key={wrong} reject_changed={modified} reject_short={short} reject_extra={extra}",
            Sha256::digest(input)
        );
        assert!(accepted && wrong && modified && short && extra, "{name}");
    }
}

#[test]
fn default_integrity() {
    check(Configuration::default());
}

#[test]
fn switching_integrity() {
    check(Configuration {
        movement: Movement::Switch(Sequence::ShuffledGrids),
        ..Configuration::default()
    });
}
