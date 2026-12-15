use runes_core::{decrypt_file, encrypt_file, generate_key, Configuration, Error};
use std::{fs, io::Write, time::Instant};

#[test]
#[ignore = "full-size file trial; run in release mode"]
fn full_size_file_boundaries() {
    let directory = tempfile::tempdir().unwrap();
    let path = |name: &str| directory.path().join(name);
    let key = generate_key(path("counter")).unwrap();
    for (max_hops, mib) in [(4, 8), (1, 32)] {
        let config = Configuration {
            hops_max: max_hops,
            ..Configuration::default()
        };
        let size: usize = mib << 20;
        let input: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
        fs::write(path("plain"), &input).unwrap();
        let start = Instant::now();
        encrypt_file(path("plain"), path("frame"), &key, &config).unwrap();
        assert_eq!(
            fs::metadata(path("frame")).unwrap().len(),
            (94 + 2 * size) as u64
        );
        let encrypted = start.elapsed();
        let start = Instant::now();
        decrypt_file(path("frame"), path("opened"), key.key_bytes()).unwrap();
        let decrypted = start.elapsed();
        assert!(fs::read(path("opened")).unwrap() == input);
        println!("{mib} MiB encrypted in {encrypted:?}, decrypted in {decrypted:?}");

        fs::OpenOptions::new()
            .append(true)
            .open(path("plain"))
            .unwrap()
            .write_all(&[0])
            .unwrap();
        fs::write(path("prior"), b"existing destination").unwrap();
        assert_eq!(
            encrypt_file(path("plain"), path("prior"), &key, &config),
            Err(Error::ResourceLimit)
        );
        assert_eq!(fs::read(path("prior")).unwrap(), b"existing destination");
    }
}
