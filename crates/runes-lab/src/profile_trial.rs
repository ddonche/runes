use crate::{
    cardinal_finish,
    system_trial::{image_pair, payload_matches, text_pair},
};
use runes_core::{decrypt_file, encrypt_file, generate_key, Cadence, Configuration};
use std::{
    error::Error,
    fs,
    io::{BufWriter, Write},
    path::Path,
};

fn settings() -> [(&'static str, Configuration); 7] {
    let c = Configuration::default();
    [
        ("default", c),
        ("grids8", Configuration { grids: 8, ..c }),
        ("min4", Configuration { hops_min: 4, ..c }),
        ("max12", Configuration { hops_max: 12, ..c }),
        (
            "distance24",
            Configuration {
                distance_max: 24,
                ..c
            },
        ),
        (
            "stay",
            Configuration {
                cadence: Cadence::Position,
                ..c
            },
        ),
        (
            "switch",
            Configuration {
                cadence: Cadence::ForcedChange,
                ..c
            },
        ),
    ]
}

pub(super) fn run(path: &Path) -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("plain");
    let sealed = dir.path().join("sealed");
    let opened = dir.path().join("opened");
    let docs = [("text", text_pair()), ("pgm", image_pair())];
    let mut out = BufWriter::new(fs::File::create_new(path)?);
    writeln!(
        out,
        "key_index,document,profile,nonce,plain_bytes,matches_a,matches_b,tie_coin,actual"
    )?;
    for i in 0..128 {
        let key = generate_key(dir.path().join(i.to_string()))?;
        let mut nonce = 0u128;
        for (doc, candidates) in &docs {
            let mut bits = [0];
            getrandom::getrandom(&mut bits).map_err(|_| "trial randomness unavailable")?;
            let actual = usize::from(bits[0] & 1);
            let tie = (bits[0] >> 1) & 1;
            let plain = &candidates[actual];
            fs::write(&input, plain)?;
            for (profile, c) in settings() {
                encrypt_file(&input, &sealed, &key, &c)?;
                decrypt_file(&sealed, &opened, key.key_bytes())?;
                assert_eq!(&fs::read(&opened)?, plain);
                let core = fs::read(&sealed)?;
                assert_eq!(core[38..54], nonce.to_le_bytes());
                let mut record = |name: &str, frame: &[u8]| -> std::io::Result<()> {
                    let [a, b] = payload_matches(&frame[62..62 + 2 * plain.len()], candidates);
                    writeln!(
                        out,
                        "{i},{doc},{name},{nonce},{},{a},{b},{tie},{actual}",
                        plain.len()
                    )
                };
                record(profile, &core)?;
                if profile == "default" {
                    let experiment = cardinal_finish::finish(&core, key.key_bytes())?;
                    fs::write(&sealed, &experiment)?;
                    let stored = fs::read(&sealed)?;
                    assert_eq!(&cardinal_finish::open(&stored, key.key_bytes())?, plain);
                    record("cardinal_finish", &stored)?;
                }
                nonce += 1;
            }
        }
    }
    out.flush()?;
    Ok(())
}
