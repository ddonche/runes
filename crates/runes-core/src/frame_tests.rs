use super::*;
use rand_chacha::ChaCha20Rng;
use rand_core::{RngCore, SeedableRng};

fn bytes(hex: &str) -> Vec<u8> {
    hex.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn fixture(c: &Configuration, data: &[u8]) -> Vec<u8> {
    seal(
        data,
        &std::array::from_fn(|i| i as u8),
        c,
        &std::array::from_fn(|i| i as u8),
    )
    .unwrap()
}

#[test]
fn independent_complete_frames() {
    selftest().unwrap();
    let key = std::array::from_fn(|i| i as u8);
    let one = Configuration {
        grids: 1,
        hops_max: 1,
        directions: 0x55,
        distance_max: 1,
        ..Default::default()
    };
    for (config, data, hex) in [
        (
            Configuration::default(),
            &[0u8, 255][..],
            concat!(
                "52554e53010101000200090000000900000003000000010000000800000001010403ff000000",
                "000102030405060708090a0b0c0d0e0f04000000000000004d2c0c3b",
                "e9b7997434989d0b3c41addc67dba64f14c6ffebe3408951ea7c872651396bc2"
            ),
        ),
        (
            one,
            &b"A"[..],
            concat!(
                "52554e5301010100020009000000090000000100000001000000010000000101010355000000",
                "000102030405060708090a0b0c0d0e0f02000000000000000b32",
                "f75b5bc0041b27790a1f7bf2983e7d83955bfc9025487aa16a4d697a34533b52"
            ),
        ),
    ] {
        let expected = bytes(hex);
        assert_eq!(fixture(&config, data), expected);
        assert_eq!(decrypt(&expected, &key).unwrap(), data);
    }
}

#[test]
fn rfc_primitive_vectors() {
    // RFC 5869 appendix A.1, RFC 4231 case 1 and RFC 8439 section 2.3.2.
    let salt: Vec<_> = (0..13).collect();
    let (prk, hk) = Hkdf::<Sha256>::extract(Some(&salt), &[0x0b; 22]);
    assert_eq!(
        &prk[..],
        bytes("077709362c2e32df0ddc3f0dc47bba6390b6c73bb50f9c3122ec844ad7c2b3e5")
    );
    let mut okm = [0; 42];
    hk.expand(&(0xf0..=0xf9).collect::<Vec<_>>(), &mut okm)
        .unwrap();
    assert_eq!(
        &okm[..],
        bytes(
            "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
        )
    );
    let mut mac = Hmac::<Sha256>::new_from_slice(&[0x0b; 20]).unwrap();
    mac.update(b"Hi There");
    mac.verify_slice(&bytes(
        "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
    ))
    .unwrap();
    let mut rng = ChaCha20Rng::from_seed(std::array::from_fn(|i| i as u8));
    rng.set_stream(0x4a000000);
    rng.set_word_pos(((0x09000000u128 << 32) + 1) * 16);
    let mut block = [0; 64];
    rng.fill_bytes(&mut block);
    assert_eq!(
        &block[..],
        bytes(concat!(
            "10f1e7e4d13b5915500fdd1fa32071c4c7d1f4c733c068030422aa9ac3d46c4e",
            "d2826446079faa0914c2d705d98b02a2b5129cd1de164eb9cbd083e8a2503c4e"
        ))
    );
}

#[test]
fn framing_rejects_each_truncation_mutation_and_trailing_data() {
    let frame = fixture(&Configuration::default(), b"abcd");
    let key = std::array::from_fn(|i| i as u8);
    for end in 0..frame.len() {
        assert_eq!(decrypt(&frame[..end], &key), Err(Error::InvalidCiphertext));
    }
    for i in 0..frame.len() {
        for bit in 0..8 {
            let mut bad = frame.clone();
            bad[i] ^= 1 << bit;
            assert_eq!(decrypt(&bad, &key), Err(Error::InvalidCiphertext));
        }
    }
    let mut extra = frame.clone();
    extra.push(0);
    assert_eq!(decrypt(&extra, &key), Err(Error::InvalidCiphertext));
    assert_eq!(decrypt(&frame, &[0; 32]), Err(Error::InvalidCiphertext));
}

#[test]
fn verified_decoder_checks_ids_codec_and_connectivity() {
    let key = std::array::from_fn(|i| i as u8);
    let nonce = std::array::from_fn(|i| i as u8);
    let config = Configuration::default();
    let context = config.context();
    let keys = Keys::new(&key, &nonce, &context);
    let (bank, schedule) = keys.spatial(&config).unwrap();
    let mut frame = fixture(&config, b"a");
    let tag_at = HEADER + 2;
    // Check both sides of 81*3+12=255 and malformed raw IDs.
    for (digits, result) in [
        ([3, 12], Ok(vec![255])),
        ([3, 13], Err(Error::InvalidCiphertext)),
        ([80, 80], Err(Error::InvalidCiphertext)),
    ] {
        let coded = digits.map(|id| Symbol::from_id(id).unwrap());
        let payload = schedule.forward(&coded, &bank).unwrap();
        frame[HEADER..tag_at].copy_from_slice(&[payload[0].id(), payload[1].id()]);
        let tag = keys.mac(&frame[..tag_at]).finalize().into_bytes();
        frame[tag_at..].copy_from_slice(&tag);
        assert_eq!(decrypt(&frame, &key), result);
    }
    for id in 81..=255 {
        frame[HEADER] = id;
        let tag = keys.mac(&frame[..tag_at]).finalize().into_bytes();
        frame[tag_at..].copy_from_slice(&tag);
        assert_eq!(decrypt(&frame, &key), Err(Error::InvalidCiphertext));
    }
    let single_direction = Configuration {
        directions: 1,
        ..config
    };
    let signed = fixture(&single_direction, b"");
    assert_eq!(decrypt(&signed, &key), Err(Error::InvalidCiphertext));
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("authenticated-invalid");
    let dest = dir.path().join("output");
    std::fs::write(&input, &frame).unwrap();
    std::fs::write(&dest, b"original").unwrap();
    assert_eq!(
        crate::decrypt_file(input, &dest, &key),
        Err(Error::InvalidCiphertext)
    );
    assert_eq!(std::fs::read(dest).unwrap(), b"original");
}

#[test]
fn bounded_header_checks_require_no_payload_allocation() {
    for hops in [1, 4, 63, 64] {
        let c = Configuration {
            hops_max: hops,
            ..Default::default()
        };
        let mut header: [u8; HEADER] = fixture(&c, b"")[..HEADER].try_into().unwrap();
        let limit = ((1u64 << 26) / u64::from(hops)) & !1;
        header[54..].copy_from_slice(&limit.to_le_bytes());
        assert_eq!(inspect(&header).unwrap().1 as u64, limit);
        for invalid in [limit + 1, limit + 2, u64::MAX] {
            header[54..].copy_from_slice(&invalid.to_le_bytes());
            assert!(matches!(inspect(&header), Err(Error::InvalidCiphertext)));
        }
    }
}
