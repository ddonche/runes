use super::*;
use crate::{grid::flank, Direction};

#[test]
fn named_configuration_recovers_the_original_source_and_rules() {
    let named = |rule| Sequence::Named {
        name: "route".into(),
        rule,
    };
    let config = Configuration {
        sources: vec![NamedSource {
            name: "route".into(),
            values: Sequence::Repeat(vec![17, 500, 2, 9000, 43, 1]),
        }],
        distances: named(Interpretation::Literal),
        hops: named(Interpretation::Replace(vec![(9000, 3), (500, 5)])),
        ..Configuration::default()
    };
    let input = b"GOBLIN\0\xff";
    let key = [13; 32];
    let ciphertext = encrypt(input, &key, &config).unwrap();
    let opened = message::open(&ciphertext, &key).unwrap();
    assert_eq!(&opened.record[..2], &[3, 2]);
    assert_eq!(message::parse(&opened.record).unwrap().0, config);
    assert_eq!(decrypt(&ciphertext, &key).unwrap(), input);
    let mut old = opened.record.to_vec();
    old[0] = 2;
    assert!(message::parse(&old).is_err());
}

#[test]
fn landing_labels_are_the_payload_and_grid_ids_are_protected() {
    // With no preprocessing a byte 17 becomes the two spatial digits A, R.
    // A complete eastward loop must emit AR even on a shuffled grid.
    let key = [42; 32];
    for start in [
        Sequence::Fixed(4),
        Sequence::Range(3, 5),
        Sequence::Repeat(vec![4, 5, 3]),
        Sequence::Shuffle(vec![3, 5, 4]),
        Sequence::ShuffledGrids,
    ] {
        let config = Configuration {
            start,
            hops: Sequence::Fixed(1),
            directions: Sequence::Fixed(3),
            distances: Sequence::Fixed(27),
            passes: vec![],
            ..Configuration::default()
        };
        let text = encrypt(&[17; 12], &key, &config).unwrap();
        let opened = message::open(&text, &key).unwrap();
        let (resolved, ends) = message::parse(&opened.record).unwrap();
        assert_eq!(resolved, config);
        let grids: Vec<_> = (0..24)
            .map(|i| message::read_grid(ends.unwrap(), i, 4) + 1)
            .collect();
        match config.start {
            Sequence::Named { .. } => unreachable!(),
            Sequence::Fixed(_) => assert_eq!(grids, [4; 24]),
            Sequence::Range(..) => assert!(grids.iter().all(|g| (3..=5).contains(g))),
            Sequence::Repeat(_) => assert_eq!(grids, [4, 5, 3].repeat(8)),
            Sequence::Shuffle(_) => {
                assert_eq!(grids, grids[..3].repeat(8));
                let mut cycle = grids[..3].to_vec();
                cycle.sort();
                assert_eq!(cycle, [3, 4, 5]);
            }
            Sequence::ShuffledGrids => {
                assert_eq!(grids[..15], grids[9..]);
                let mut cycle = grids[..9].to_vec();
                cycle.sort();
                assert_eq!(cycle, (1..=9).collect::<Vec<_>>());
            }
        }
        assert_eq!(opened.payload, [0, 17].repeat(12));
        assert_eq!(decrypt(&text, &key).unwrap(), [17; 12]);
    }
}

#[test]
fn default_record_has_a_cycle_recipe_and_one_private_grid_per_walk() {
    let key = [23; 32];
    let text = encrypt(&[0], &key, &Configuration::default()).unwrap();
    let opened = message::open(&text, &key).unwrap();
    assert!(matches!(opened.record.as_slice(), [3, 0, _, 0..=8]));
    assert_eq!(opened.payload.len(), 3);
    assert_eq!(decrypt(&text, &key).unwrap(), [0]);
}

#[test]
fn grid_fields_pack_across_byte_boundaries_and_reject_bad_padding() {
    for bits in 0..=22 {
        let mut record = vec![2, 0, 4];
        let fields = message::append_grids(&mut record, 37, bits).unwrap();
        let value = |i: usize| ((i * 0x12345) ^ 0x3fffff) & ((1 << bits) - 1);
        for i in 0..37 {
            message::write_grid(fields, i, bits, value(i));
        }
        message::validate_grids(fields, 37, bits).unwrap();
        for i in 0..37 {
            assert_eq!(message::read_grid(fields, i, bits), value(i));
        }
        assert_eq!(&record[..3], &[2, 0, 4]);
    }
    assert!(message::validate_grids(&[0xf0], 1, 4).is_err());
    assert!(message::append_grids(&mut Vec::new(), 1 << 25, 4).is_err());
}

#[test]
fn exact_instruction_only_vector_from_node_crypto_and_lab_placement() {
    // Independently sealed [1,0] with the six raw spatial digits in associated data.
    let expected = "h£SæpOÞX5=R%hwhJ-!luSt+£H=rPOIDU$øRMjUgtAÆÞDCT§ANA+MctynG";
    let cells = [8, 80, 0, 3, 0, 12];
    let key = [0x55; 32];
    let salt = [0x77; 19];
    let keys = Keys::new(&key, &salt);
    let config = Configuration::revision_one();
    let record = vec![1, 0];
    assert_eq!(
        message::seal(&keys, &salt, record, &cells).unwrap(),
        expected
    );
    let message::Opened {
        record, payload, ..
    } = message::open(expected, &key).unwrap();
    let (recovered, ends) = message::parse(&record).unwrap();
    assert!(ends.is_none());
    assert_eq!(recovered, config);
    assert_eq!(payload, cells);
}

#[test]
fn region_lines_wrap_across_outer_edges_and_cross_internal_seams() {
    let se = Direction::SE;
    let first = flank(8, 18, 9, se, 1);
    assert_eq!(first, 18 + 9);
    let end = flank(first, 18, 9, Direction::N, 2);
    assert_eq!(end, 8 * 18 + 9);
    assert_eq!(flank(18 + 17, 18, 9, se, 1), 16);
    assert_eq!(flank(0, 18, 9, Direction::W, 1), 17);
    assert_eq!(flank(11, 6, 6, se, 1), 4); // L -> E
    for (width, height) in [(1, 7), (13, 1), (18, 9), (7, 23), (27, 27)] {
        for direction in Direction::ALL {
            for start in 0..width * height {
                for distance in [0, 1, 17, 500, u32::MAX] {
                    let end = flank(start, width, height, direction, distance);
                    assert!(end < width * height);
                    assert_eq!(
                        flank(end, width, height, direction.opposite(), distance),
                        start
                    );
                }
            }
        }
    }
}

#[test]
fn overlapping_entries_and_multi_layer_ids_are_reversible() {
    let keys = Keys::new(&[7; 32], &[3; 19]);
    let entries = Dictionary::Bytes(vec![b"st".to_vec(), b"str".to_vec(), b"ing".to_vec()]);
    let first = Pass::Substitute {
        dictionary: entries.clone(),
        selection: Tokenization::Longest,
    };
    let second = Pass::Substitute {
        dictionary: Dictionary::Tokens(vec![vec![257, 258]]),
        selection: Tokenization::Longest,
    };
    let codec = symbolic::Codec::new(&[first, second]).unwrap();
    let encoded = codec.encode(b"stringst", &keys).unwrap();
    assert_eq!(encoded, [259, 256]);
    assert_eq!(codec.decode(encoded).unwrap(), b"stringst");

    let variable = symbolic::Codec::new(&[Pass::Substitute {
        dictionary: entries,
        selection: Tokenization::Variable,
    }])
    .unwrap();
    let mut first_ids = std::collections::BTreeSet::new();
    for i in 0..64 {
        let keys = Keys::new(&[9; 32], &[i; 19]);
        let tokens = variable.encode(b"string", &keys).unwrap();
        first_ids.insert(tokens[0]);
        assert_eq!(variable.decode(tokens).unwrap(), b"string");
    }
    assert_eq!(first_ids.into_iter().collect::<Vec<_>>(), [115, 256, 257]);
}

#[test]
fn authenticated_invalid_endpoints_and_unknown_records_fail_closed() {
    let key = [2; 32];
    for (i, (record, digits)) in [
        (vec![1, 0], vec![9, 0, 0, 0, 0, 0]), // 729 is outside the region
        (vec![1, 0], vec![0, 0]),
        (vec![2, 0], vec![]),                 // missing message start
        (vec![2, 0, 9], vec![]),              // invalid start
        (vec![2, 0, 0, 0], vec![0; 3]),       // missing grid
        (vec![2, 0, 0, 0, 0x10], vec![0; 3]), // nonzero padding
        (vec![2, 0, 0, 0x0f, 0], vec![0; 3]), // invalid ending grid
        (vec![2, 0, 0, 0, 0, 0], vec![0; 3]), // surplus grid data
        (vec![2, 1, 10, 0, 0], vec![]),       // truncated custom config
        (vec![3, 0], vec![0; 3]),             // missing ending grids
        (vec![4, 0], vec![]),
        (vec![1, 1, 0], vec![]),
    ]
    .into_iter()
    .enumerate()
    {
        let salt = [i as u8; 19];
        let keys = Keys::new(&key, &salt);
        let packet = message::seal(&keys, &salt, record, &digits).unwrap();
        assert_eq!(decrypt(&packet, &key), Err(Error::InvalidCiphertext));
    }
}
