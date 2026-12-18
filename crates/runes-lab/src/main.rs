//! Research checks and timing controls for the fixed 9×9 foundation.
mod cardinal_finish;
mod kic_walk;
mod prediction;
mod profile_trial;
mod system_trial;
use runes_core::{
    Cadence, Direction, Error, Grid, GridBank, Hop, Schedule, ScheduleSeeds, Symbol, CELLS,
};
use std::{error::Error as StdError, hint::black_box, time::Instant};

// Deliberately independent of Core's line-index arithmetic. Walk to the next
// square or, on crossing the boundary, walk back to the opposite endpoint.
fn step((x, y): (i32, i32), (dx, dy): (i32, i32)) -> (i32, i32) {
    let inside = |x, y| (0..9).contains(&x) && (0..9).contains(&y);
    if inside(x + dx, y + dy) {
        return (x + dx, y + dy);
    }
    let (mut x, mut y) = (x, y);
    while inside(x - dx, y - dy) {
        x -= dx;
        y -= dy;
    }
    (x, y)
}

fn oracle(id: u8, direction: Direction, distance: u32) -> u8 {
    use Direction::*;
    let delta = match direction {
        N => (0, -1),
        NE => (1, -1),
        E => (1, 0),
        SE => (1, 1),
        S => (0, 1),
        SW => (-1, 1),
        W => (-1, 0),
        NW => (-1, -1),
    };
    let start = (i32::from(id % 9), i32::from(id / 9));
    let mut line = vec![start];
    let mut next = step(start, delta);
    while next != start {
        line.push(next);
        next = step(next, delta);
    }
    let (x, y) = line[(distance % line.len() as u32) as usize];
    (9 * y + x) as u8
}

fn canonical() -> Result<Grid, Error> {
    Grid::from_rows(&[
        "ABCDEFGHI",
        "JKLMNOPQR",
        "STUVWXYZa",
        "bcdefghij",
        "klmnopqrs",
        "tuvwxyz01",
        "23456789!",
        "#$%&*+-=?",
        "@§£¥ÆØÞæø",
    ])
}

fn check() -> Result<(), Box<dyn StdError>> {
    runes_core::selftest()?;
    let bank = GridBank::new(vec![canonical()?])?;
    let mut checked = 0_u32;
    for direction in Direction::ALL {
        for distance in (1..=18).chain([u32::MAX]) {
            let hops = [Hop {
                grid: 0,
                direction,
                distance,
            }];
            let mut visited = [false; CELLS];
            for id in 0..81 {
                let symbol = Symbol::from_id(id)?;
                let actual = bank.forward(symbol, &hops)?;
                let expected = oracle(id, direction, distance);
                if actual.id() != expected
                    || bank.inverse(actual, &hops)? != symbol
                    || visited[usize::from(actual.id())]
                {
                    return Err(
                        format!("mismatch at ID {id}, {direction:?}, distance {distance}").into(),
                    );
                }
                visited[usize::from(actual.id())] = true;
                checked += 1;
            }
        }
    }
    println!("Verified {checked} forward destinations, inverses and permutation entries.");
    Ok(())
}

fn analyze() -> Result<(), Error> {
    let bank = GridBank::new(vec![canonical()?])?;
    for direction in Direction::ALL {
        let mut fixed = 0;
        let mut orbit_lengths = std::collections::BTreeMap::new();
        let mut visited = [false; CELLS];
        let path = [Hop {
            grid: 0,
            direction,
            distance: 1,
        }];
        for id in 0..81 {
            if visited[id as usize] {
                continue;
            }
            let mut symbol = Symbol::from_id(id)?;
            let mut length = 0;
            loop {
                visited[symbol.id() as usize] = true;
                length += 1;
                symbol = bank.forward(symbol, &path)?;
                if symbol.id() == id {
                    break;
                }
            }
            if length == 1 {
                fixed += 1;
            }
            *orbit_lengths.entry(length).or_insert(0) += 1;
        }
        println!("{direction:?}: {fixed} fixed cells; cycle length -> count {orbit_lengths:?}");
    }
    // Each control samples the same 8 directions x 8 distances from A.
    // Count all choices exactly, including paths which share an endpoint.
    let start = Symbol::from_char('A')?;
    for (name, control) in [
        ("canonical", bank),
        ("seeded", GridBank::seeded(&[7; 32], 1)?),
    ] {
        let mut counts = [0u8; CELLS];
        for direction in Direction::ALL {
            for distance in 1..=8 {
                let destination = control.forward(
                    start,
                    &[Hop {
                        grid: 0,
                        direction,
                        distance,
                    }],
                )?;
                counts[destination.id() as usize] += 1;
            }
        }
        println!(
            "{name}, A, one hop: {} distinct endpoints from 64 choices, maximum multiplicity {}",
            counts.iter().filter(|&&n| n != 0).count(),
            counts.iter().max().unwrap()
        );
    }
    Ok(())
}

fn timing(rounds: usize, operation: impl FnMut(usize)) -> f64 {
    let start = Instant::now();
    (0..rounds).for_each(operation);
    start.elapsed().as_secs_f64() * 1e9 / rounds as f64
}

fn bench() -> Result<(), Error> {
    println!(
        "grid_setup_ns_per_grid {:.1}",
        timing(2048, |i| {
            black_box(Grid::from_seed(&[7; 32], i as u32).unwrap());
        })
    );
    println!("grids,hops,distance,positions,schedule_ns_per_position,forward_ns_per_hop,inverse_ns_per_hop");
    for grids in [1, 3] {
        let bank = GridBank::seeded(&[7; 32], grids)?;
        for count in [1, 4, 16] {
            for distance in [1, 997] {
                let schedule = Schedule::new(
                    ScheduleSeeds {
                        count: [1; 32],
                        select: [2; 32],
                        direction: [3; 32],
                        distance: [4; 32],
                    },
                    count..=count,
                    distance..=distance,
                    255,
                    if grids == 1 {
                        Cadence::Message
                    } else {
                        Cadence::ForcedChange
                    },
                )?;
                for positions in [64, 4096] {
                    let setup = timing(positions, |i| {
                        black_box(schedule.at(i as u64, &bank).unwrap());
                    });
                    let paths = (0..positions)
                        .map(|i| schedule.at(i as u64, &bank))
                        .collect::<Result<Vec<_>, _>>()?;
                    let id = Symbol::from_char('A')?;
                    let rounds = positions * 16;
                    let forward = timing(rounds, |i| {
                        black_box(bank.forward(black_box(id), &paths[i % positions]).unwrap());
                    }) / f64::from(count);
                    let inverse = timing(rounds, |i| {
                        black_box(bank.inverse(black_box(id), &paths[i % positions]).unwrap());
                    }) / f64::from(count);
                    println!("{grids},{count},{distance},{positions},{setup:.1},{forward:.1},{inverse:.1}");
                }
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn StdError>> {
    match std::env::args().nth(1).as_deref() {
        None | Some("check") => check()?,
        Some("analyze") => analyze()?,
        Some("bench") => bench()?,
        Some("wire-bench") => wire_bench()?,
        Some("kic-walk") => kic_walk::run()?,
        Some("paired-walks") => prediction::paired_walks()?,
        Some("profile-trial") => {
            let path = std::env::args_os().nth(2).ok_or("supply a new output CSV path")?;
            profile_trial::run(std::path::Path::new(&path))?;
        }
        Some("system-trial") => {
            let path = std::env::args_os().nth(2).ok_or("supply a new output CSV path")?;
            system_trial::run(std::path::Path::new(&path))?;
        }
        Some("sample-predictions") => {
            let path = std::env::args_os()
                .nth(2)
                .ok_or("supply a new output CSV path")?;
            prediction::collect(std::path::Path::new(&path))?;
        }
        _ => {
            return Err(
                "usage: runes-lab [check|analyze|bench|wire-bench|paired-walks|sample-predictions OUTPUT.csv|system-trial OUTPUT.csv|profile-trial OUTPUT.csv]"
                    .into(),
            )
        }
    }
    Ok(())
}

fn wire_bench() -> Result<(), Box<dyn StdError>> {
    use runes_core::{decrypt, decrypt_file, encrypt, encrypt_file, generate_key, Configuration};
    let dir = tempfile::tempdir()?;
    let key = generate_key(dir.path().join("counter"))?;
    let input = dir.path().join("input");
    let sealed = dir.path().join("sealed");
    let output = dir.path().join("output");
    let c = Configuration::default();
    let rounds = 8;
    println!(
        "preset=revision2-default samples={rounds} target={}-{}",
        std::env::consts::ARCH,
        std::env::consts::OS
    );
    println!(
        "plain_bytes,frame_bytes,encrypt_us,decrypt_us,bad_tag_us,encrypt_file_us,decrypt_file_us"
    );
    for size in [0, 64, 4096] {
        let plain = vec![42; size];
        std::fs::write(&input, &plain)?;
        let frame = encrypt(&plain, &key, &c)?;
        let mut bad = frame.clone();
        *bad.last_mut().unwrap() ^= 1;
        let seal = timing(rounds, |_| {
            black_box(encrypt(&plain, &key, &c).unwrap());
        });
        let open = timing(rounds, |_| {
            black_box(decrypt(&frame, key.key_bytes()).unwrap());
        });
        let reject = timing(rounds, |_| {
            assert_eq!(
                decrypt(&bad, key.key_bytes()),
                Err(Error::InvalidCiphertext)
            );
        });
        let write = timing(rounds, |_| encrypt_file(&input, &sealed, &key, &c).unwrap());
        let read = timing(rounds, |_| {
            decrypt_file(&sealed, &output, key.key_bytes()).unwrap()
        });
        assert_eq!(std::fs::read(&output)?, plain);
        println!(
            "{size},{},{:.1},{:.1},{:.1},{:.1},{:.1}",
            frame.len(),
            seal / 1e3,
            open / 1e3,
            reject / 1e3,
            write / 1e3,
            read / 1e3
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_destination_matches_stepwise_oracle() {
        super::check().unwrap()
    }
}
