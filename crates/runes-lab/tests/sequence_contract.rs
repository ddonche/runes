//! Functional checks for the shipped integrated API. No alternative resolver.
use runes_core::runes::{decrypt, encrypt, Configuration, Movement, Sequence};
use runes_core::Error;

fn recover(config: Configuration) {
    let key = std::array::from_fn(|i| i as u8);
    let input = b"GOBLIN SAY HELLO\r\n\x00\xff";
    config.validate().unwrap();
    let ciphertext = encrypt(input, &key, &config).unwrap();
    assert_eq!(decrypt(&ciphertext, &key).unwrap(), input);
}

#[test]
fn same_valid_list_can_be_copied_into_all_five_fields() {
    // Separate literal copies do not constitute a shared source binding.
    let list = Sequence::Repeat(vec![8, 6, 7, 5, 3, 1, 2]);
    recover(Configuration {
        start: list.clone(),
        movement: Movement::Switch(list.clone()),
        hops: list.clone(),
        directions: list.clone(),
        distances: list,
        ..Configuration::default()
    });
}

#[test]
fn different_lengths_and_counts_above_four_round_trip() {
    recover(Configuration {
        start: Sequence::Repeat(vec![7, 3, 9, 1, 5, 8, 2, 6, 4]),
        movement: Movement::Switch(Sequence::Repeat(vec![3, 7, 2])),
        hops: Sequence::Repeat(vec![12, 3, 7, 19, 2]),
        directions: Sequence::Repeat(vec![1, 2, 3, 4, 5, 6, 7, 8]),
        distances: Sequence::Repeat(vec![17, 500, 2, 9000, 43, 1]),
        ..Configuration::default()
    });
}

#[test]
fn seven_literal_digits_are_valid_distances() {
    recover(Configuration {
        distances: Sequence::Repeat(vec![8, 6, 7, 5, 3, 0, 9]),
        ..Configuration::default()
    });
}

#[test]
fn v3_rejects_out_of_domain_literals_without_remapping() {
    for invalid in [
        Configuration {
            start: Sequence::Repeat(vec![9, 0]),
            ..Configuration::default()
        },
        Configuration {
            movement: Movement::Switch(Sequence::Repeat(vec![9, 0])),
            ..Configuration::default()
        },
        Configuration {
            hops: Sequence::Repeat(vec![9, 0]),
            ..Configuration::default()
        },
        Configuration {
            directions: Sequence::Repeat(vec![8, 0]),
            ..Configuration::default()
        },
        Configuration {
            directions: Sequence::Repeat(vec![8, 9]),
            ..Configuration::default()
        },
    ] {
        assert_eq!(invalid.validate(), Err(Error::InvalidConfiguration));
    }
}
