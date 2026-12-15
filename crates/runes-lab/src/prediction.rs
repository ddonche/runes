//! Public chosen-input experiment. Only synthetic zero bytes enter the wire API.
use hkdf::Hkdf;
use runes_core::{
    decrypt, encrypt, generate_key, Configuration, Direction, GridBank, Hop, Schedule,
    ScheduleSeeds, Symbol,
};
use sha2::Sha256;
use std::{
    error::Error,
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

const KEYS: usize = 120;
const KNOWN: usize = 32;
const PLAIN: [u8; 80] = [0; 80];

/// Synthetic paired control. Pin every hop to the first selected grid of that
/// position, then replay the exact same directions and distances with switching.
pub(super) fn paired_walks() -> Result<(), Box<dyn Error>> {
    use sha2::Digest;
    let c = Configuration::default();
    let mut counts = [[0usize; 4]; 4];
    let input = Symbol::from_id(0)?;
    for trial in 0u32..256 {
        let seed = |role: &[u8]| -> [u8; 32] {
            Sha256::new()
                .chain_update(b"Runes Lab paired walks v1")
                .chain_update(trial.to_le_bytes())
                .chain_update(role)
                .finalize()
                .into()
        };
        let bank = GridBank::seeded(&seed(b"grid"), c.grids as usize)?;
        let seeds = ScheduleSeeds {
            count: seed(b"count"),
            select: seed(b"select"),
            direction: seed(b"dir"),
            distance: seed(b"dist"),
        };
        let schedule = Schedule::new(seeds, 1..=4, 1..=8, 255, c.cadence)?;
        for position in 0..256 {
            let mut path = schedule.at(position, &bank)?;
            let first = path[0];
            let row = &mut counts[path.len() - 1];
            row[0] += 1;
            row[1] += usize::from(bank.forward(input, &path[..1])? == input);
            row[3] += usize::from(bank.forward(input, &path)? == input);
            for hop in &mut path {
                hop.grid = first.grid;
            }
            row[2] += usize::from(bank.forward(input, &path)? == input);
        }
    }
    println!("hops,positions,returns_first_hop,returns_pinned,returns_switching_enabled");
    for (i, [n, first, pinned, switching]) in counts.into_iter().enumerate() {
        println!("{},{n},{first},{pinned},{switching}", i + 1);
    }
    Ok(())
}

fn profiles() -> [(&'static str, Configuration); 5] {
    let default = Configuration::default();
    let one = Configuration {
        grids: 1,
        hops_max: 1,
        ..default
    };
    [
        (
            "cardinal",
            Configuration {
                directions: 0x55,
                distance_max: 1,
                ..one
            },
        ),
        (
            "compass",
            Configuration {
                distance_max: 1,
                ..one
            },
        ),
        ("distances", one),
        (
            "hops",
            Configuration {
                grids: 1,
                ..default
            },
        ),
        ("preset", default),
    ]
}

// Reconstruct the synthetic reference traces on the evaluator side only.
// The observer receives no grid, root key, derived seeds, or position traces.
fn trace_scores(
    frame: &[u8],
    key: &[u8; 32],
    c: &Configuration,
) -> Result<(usize, usize), Box<dyn Error>> {
    let hk = Hkdf::<Sha256>::new(Some(&frame[38..54]), key);
    let role = |name: &[u8]| {
        let mut seed = [0; 32];
        hk.expand_multi_info(
            &[b"RunesCore", &frame[4..38], &[name.len() as u8], name],
            &mut seed,
        )
        .unwrap();
        seed
    };
    let bank = GridBank::seeded(&role(b"grid"), c.grids as usize)?;
    let seeds = ScheduleSeeds {
        count: role(b"count"),
        select: role(b"select"),
        direction: role(b"dir"),
        distance: role(b"dist"),
    };
    let schedule = Schedule::new(
        seeds,
        1..=c.hops_max,
        1..=c.distance_max,
        c.directions,
        c.cadence,
    )?;
    let input = Symbol::from_id(0)?;
    let guess = [Hop {
        grid: 0,
        direction: Direction::N,
        distance: 1,
    }];
    let mut north = 0;
    let mut exact = 0;
    for (pos, &dest) in frame[62..frame.len() - 32].iter().enumerate() {
        let path = schedule.at(pos as u64, &bank)?;
        if bank.forward(input, &path)?.id() != dest {
            return Err("reference schedule disagrees with wire payload".into());
        }
        if pos >= KNOWN {
            north += usize::from(path[0].direction == Direction::N);
            exact += usize::from(path == guess);
        }
    }
    Ok((north, exact))
}

pub(super) fn collect(path: &Path) -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let mut writer = BufWriter::new(File::create_new(path)?);
    writeln!(
        writer,
        "key_index,profile,nonce,north_hits,path_hits,payload_hex"
    )?;
    for i in 0..KEYS {
        let key = generate_key(dir.path().join(i.to_string()))?;
        for (nonce, (name, c)) in profiles().into_iter().enumerate() {
            let frame = encrypt(&PLAIN, &key, &c)?;
            assert_eq!(frame[38..54], (nonce as u128).to_le_bytes());
            assert_eq!(decrypt(&frame, key.key_bytes())?, PLAIN);
            let (north, exact) = trace_scores(&frame, key.key_bytes(), &c)?;
            write!(writer, "{i},{name},{nonce},{north},{exact},")?;
            for byte in &frame[62..frame.len() - 32] {
                write!(writer, "{byte:02x}")?;
            }
            writeln!(writer)?;
        }
    }
    writer.flush()?;
    Ok(())
}
