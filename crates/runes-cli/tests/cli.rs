use runes_core::runes::{decrypt, encrypt, Configuration};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

fn run(dir: &Path, args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_runes"))
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn success(dir: &Path, args: &[&str], input: &[u8]) -> Vec<u8> {
    let output = run(dir, args, input);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn rejected(dir: &Path, args: &[&str], input: &[u8]) {
    let output = run(dir, args, input);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn reusable_sources_across_independent_processes() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    success(dir, &["keygen", "-o", "shared.key"], &[]);
    let input = b"string\r\n\0\xff";
    let message = success(
        dir,
        &[
            "encrypt",
            "-k",
            "shared.key",
            "--source",
            "phone=digits:8675309",
            "--source",
            "roll=1..4",
            "--start",
            "@roll:literal",
            "--hops",
            "@roll:literal",
            "--switch",
            "@phone:0=5",
            "--directions",
            "@phone:0=3,9=2",
            "--distances",
            "@phone:literal",
        ],
        input,
    );
    assert_eq!(
        success(dir, &["decrypt", "-k", "shared.key"], &message),
        input
    );
    for rule in [
        "@phone",
        "@phone:literal",
        "@phone:9=2",
        "@phone:0=2,0=4,9=1",
        "@absent:literal",
    ] {
        rejected(
            dir,
            &[
                "encrypt",
                "-k",
                "shared.key",
                "--source",
                "phone=digits:8675309",
                "--directions",
                rule,
            ],
            &[],
        );
    }
}

#[test]
fn grid_cycles_and_shuffles_work_in_separate_processes() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    success(dir, &["keygen", "-o", "shared.key"], &[]);
    for start in [
        "123456789",
        "7,3,9,1,5,8,2,6,4",
        "shuffle:9,5,1",
        "auto",
        "9",
    ] {
        let input = b"GOBLIN SAY HELLO";
        let sealed = success(
            dir,
            &[
                "encrypt",
                "-k",
                "shared.key",
                "--start",
                start,
                "--hops",
                "3,1,4,2,7",
                "--directions",
                "shuffle:N,S,W,E",
                "--distances",
                "17,500,3,92,1,235",
            ],
            input,
        );
        assert_eq!(
            success(dir, &["decrypt", "-k", "shared.key"], &sealed),
            input
        );
    }
}

#[test]
fn saved_key_reuse_pipes_text_and_direct_core_compatibility() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    assert!(success(dir, &["keygen"], &[]).is_empty());
    let key: [u8; 32] = fs::read(dir.join("runes.key")).unwrap().try_into().unwrap();
    let text = "GOBLIN 日本語 🗝\r\n";
    let bytes = success(dir, &["encrypt", "-k", "runes.key", "--text", text], &[]);
    let message = std::str::from_utf8(&bytes).unwrap();
    assert_eq!(decrypt(message, &key).unwrap(), text.as_bytes());
    assert_eq!(
        success(dir, &["decrypt", "-k", "runes.key", "--text", message], &[]),
        text.as_bytes()
    );
    let from_core = encrypt(b"\0\xff\xfe", &key, &Configuration::default()).unwrap();
    assert_eq!(
        success(dir, &["decrypt", "-k", "runes.key"], from_core.as_bytes()),
        b"\0\xff\xfe"
    );
    let binary: Vec<u8> = (0..=255).cycle().take(8192).collect();
    for input in [&[][..], binary.as_slice()] {
        let message = success(
            dir,
            &[
                "encrypt",
                "-k",
                "runes.key",
                "-i",
                "-",
                "-o",
                "-",
                "--grid",
                "7x11",
                "--region",
                "2x1",
                "--regions",
                "2",
                "--start",
                "1,3",
                "--switch",
                "1,2,4",
                "--hops",
                "7,3,4,1,2",
                "--directions",
                "N,NE,E,SE,S,SW,W,NW",
                "--distances",
                "1,17,2,5,500,0",
                "--pass",
                "none",
            ],
            input,
        );
        assert_eq!(
            success(dir, &["decrypt", "-k", "runes.key"], &message),
            input
        );
    }
}

#[test]
fn another_directory_needs_only_key_and_message() {
    let sender = tempfile::tempdir().unwrap();
    let dir = sender.path();
    let settings = dir.join("my settings");
    fs::create_dir(&settings).unwrap();
    fs::write(settings.join("words.txt"), "str\r\ning\r\nこんにちは\r\n").unwrap();
    fs::write(settings.join("bytes.json"), "[[0,255],[128,129]]").unwrap();
    fs::write(settings.join("pairs.json"), "[[256,257]]").unwrap();
    fs::write(
        settings.join("custom.json"),
        r#"{
      "grid":"12x7","region":"2x3","regions":2,"start":"1..12","hops":"0",
      "directions":"1..8","distances":"0..4294967295",
      "passes":["dict-longest:words.txt","tokens-longest:pairs.json","bytes:bytes.json",
                "representations:4097","dummies:2","pad:32"]
    }"#,
    )
    .unwrap();
    let original = ["string こんにちは".as_bytes(), &[0, 255, 128, 129, 13, 10]].concat();
    fs::write(dir.join("input data.bin"), &original).unwrap();
    success(dir, &["keygen", "-o", "shared.key"], &[]);
    let args = [
        "encrypt",
        "-k",
        "shared.key",
        "-i",
        "input data.bin",
        "-o",
        "packet",
        "-c",
        "my settings/custom.json",
        "--hops",
        "1..7",
    ];
    assert!(success(dir, &args, &[]).is_empty());
    let receiver = tempfile::tempdir().unwrap();
    for name in ["shared.key", "packet"] {
        fs::copy(dir.join(name), receiver.path().join(name)).unwrap();
    }
    drop(sender);
    let output = success(
        receiver.path(),
        &[
            "decrypt",
            "-k",
            "shared.key",
            "-i",
            "packet",
            "-o",
            "opened",
        ],
        &[],
    );
    assert!(output.is_empty());
    assert_eq!(fs::read(receiver.path().join("opened")).unwrap(), original);
}

#[test]
fn failures_preserve_files_and_emit_no_plaintext() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    success(dir, &["keygen", "-o", "secret"], &[]);
    let key = fs::read(dir.join("secret")).unwrap();
    rejected(dir, &["keygen", "-o", "secret"], &[]);
    rejected(dir, &["encrypt", "-k", "secret", "-o", "secret"], b"secret");
    assert_eq!(fs::read(dir.join("secret")).unwrap(), key);
    let mut message = success(dir, &["encrypt", "-k", "secret"], b"private");
    success(dir, &["keygen", "-o", "wrong"], &[]);
    rejected(dir, &["decrypt", "-k", "wrong", "-o", "output"], &message);
    assert!(!dir.join("output").exists());
    message.pop();
    rejected(dir, &["decrypt", "-k", "secret"], &message);
    for len in [0, 31, 33] {
        fs::write(dir.join("bad"), vec![0; len]).unwrap();
        rejected(dir, &["encrypt", "-k", "bad"], &[]);
    }
    for (option, value) in [
        ("--pass", "pad:0"),
        ("--grid", "0x1"),
        ("--directions", "UP"),
        ("--start", "0"),
        ("--start", "10"),
        ("--start", "shuffle:1,0,3"),
        ("--hops", "5..1"),
        ("--distances", "1,,2"),
        ("--pass", "unknown"),
    ] {
        rejected(dir, &["encrypt", "-k", "secret", option, value], &[]);
    }
    fs::write(dir.join("bad.json"), r#"{"typo":true}"#).unwrap();
    rejected(dir, &["encrypt", "-k", "secret", "-c", "bad.json"], &[]);
}
