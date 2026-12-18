//! One self-contained message with an ephemeral shared key.
use runes_core::runes::{decrypt, encrypt, Configuration};

fn main() -> Result<(), runes_core::Error> {
    let mut key = [0; 32];
    getrandom::getrandom(&mut key).map_err(|_| runes_core::Error::RandomSource)?;
    let text = std::env::args().nth(1).unwrap_or_else(|| "GOBLIN".into());
    let message = encrypt(text.as_bytes(), &key, &Configuration::default())?;
    println!("{message}");
    let recovered = decrypt(&message, &key)?;
    assert_eq!(recovered, text.as_bytes());
    println!("{}", String::from_utf8_lossy(&recovered));
    Ok(())
}
