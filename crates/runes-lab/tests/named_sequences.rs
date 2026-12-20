//! Public integrated API, without an alternate schedule resolver.
use runes_core::runes::{
    decrypt, encrypt, Configuration, Interpretation, Movement, NamedSource, Sequence,
};
use runes_core::Error;

fn source(values: Sequence) -> NamedSource {
    NamedSource {
        name: "a".into(),
        values,
    }
}

fn binding(rule: Interpretation) -> Sequence {
    Sequence::Named {
        name: "a".into(),
        rule,
    }
}

#[test]
fn two_consumers_accept_long_lists_and_multidigit_values() {
    let raw: Vec<_> = [17, 500, 2, 9000, 43, 1]
        .into_iter()
        .cycle()
        .take(721)
        .collect();
    for values in [
        Sequence::Repeat(raw.clone()),
        Sequence::Shuffle(raw.clone()),
        Sequence::Range(0, 9),
        Sequence::Fixed(17),
    ] {
        let config = Configuration {
            sources: vec![source(values)],
            directions: binding(Interpretation::Replace(vec![
                (17, 1),
                (500, 2),
                (9000, 3),
                (43, 4),
                (0, 5),
                (9, 6),
            ])),
            distances: binding(Interpretation::Literal),
            movement: Movement::Switch(Sequence::ShuffledGrids),
            ..Configuration::default()
        };
        let key = [3; 32];
        let bytes = (0..=255).collect::<Vec<_>>().repeat(5);
        let message = encrypt(&bytes, &key, &config).unwrap();
        assert_eq!(decrypt(&message, &key).unwrap(), bytes);
    }
}

#[test]
fn invalid_sources_and_partial_rules_fail_even_for_empty_input() {
    let settings = Configuration {
        sources: vec![source(Sequence::Range(0, 9))],
        directions: binding(Interpretation::Replace(vec![(0, 2), (9, 3)])),
        ..Configuration::default()
    };
    settings.validate().unwrap();
    for sources in [
        vec![],
        vec![source(Sequence::Fixed(7)); 2],
        vec![source(Sequence::Repeat(vec![]))],
        vec![source(binding(Interpretation::Literal))],
        vec![source(Sequence::Range(0, u32::MAX))],
        vec![source(Sequence::Range(9, 0))],
    ] {
        let config = Configuration {
            sources,
            ..settings.clone()
        };
        assert_eq!(
            encrypt(b"", &[0; 32], &config),
            Err(Error::InvalidConfiguration)
        );
    }
    for rule in [
        vec![],
        vec![(0, 2)],
        vec![(0, 1), (9, 2), (9, 3)],
        vec![(0, 1), (9, 0)],
    ] {
        let config = Configuration {
            directions: binding(Interpretation::Replace(rule)),
            ..settings.clone()
        };
        assert_eq!(config.validate(), Err(Error::InvalidConfiguration));
    }
}

#[test]
fn complete_unsigned_range_is_a_valid_distance_generator() {
    let config = Configuration {
        sources: vec![source(Sequence::Range(0, u32::MAX))],
        distances: binding(Interpretation::Literal),
        ..Configuration::default()
    };
    config.validate().unwrap();
    let message = encrypt(b"exact", &[1; 32], &config).unwrap();
    assert_eq!(decrypt(&message, &[1; 32]).unwrap(), b"exact");
}
