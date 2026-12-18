use super::*;
use crate::{grid::flank, Direction};

#[test]
fn exact_instruction_only_vector_from_node_crypto_and_lab_placement() {
    // Independently sealed [1,0] with the six raw spatial digits in associated data.
    let expected = "h£SæpOÞX5=R%hwhJ-!luSt+£H=rPOIDU$øRMjUgtAÆÞDCT§ANA+MctynG";
    let cells = [8, 80, 0, 3, 0, 12];
    let key = [0x55; 32];
    let salt = [0x77; 19];
    let keys = Keys::new(&key, &salt);
    let config = Configuration::default();
    let record = message::serialize(&config).unwrap();
    assert_eq!(record, [1, 0]);
    assert_eq!(
        message::seal(&keys, &salt, record, &cells).unwrap(),
        expected
    );
    let (_, recovered, payload) = message::open(expected, &key).unwrap();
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
        (vec![2, 0], vec![]),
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
