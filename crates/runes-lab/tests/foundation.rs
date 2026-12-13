use runes_core::*;

const ROWS: [&str; SIDE] = [
    "ABCDEFGHI",
    "JKLMNOPQR",
    "STUVWXYZa",
    "bcdefghij",
    "klmnopqrs",
    "tuvwxyz01",
    "23456789!",
    "#$%&*+-=?",
    "@§£¥ÆØÞæø",
];

fn hop(grid: usize, direction: Direction, distance: u32) -> Hop {
    Hop {
        grid,
        direction,
        distance,
    }
}

#[test]
fn f1_and_boundaries() {
    let bank = GridBank::new(vec![Grid::from_rows(&ROWS).unwrap()]).unwrap();
    for ((input, expected), direction) in "GOBLIN".chars().zip("ÞGCVRV".chars()).zip(Direction::ALL)
    {
        let hops = [hop(0, direction, 1)];
        let source = Symbol::from_char(input).unwrap();
        let dest = bank.forward(source, &hops).unwrap();
        assert_eq!(dest.character(), expected);
        assert_eq!(bank.inverse(dest, &hops), Ok(source));
    }
    let r = Symbol::from_char('R').unwrap();
    assert_eq!(
        bank.forward(r, &[hop(0, Direction::SE, 1)])
            .unwrap()
            .character(),
        'H'
    );
    assert_eq!(
        bank.forward(r, &[hop(0, Direction::SE, 1), hop(0, Direction::NW, 1)]),
        Ok(r)
    );
    let a = Symbol::from_char('A').unwrap();
    let n = hop(0, Direction::NE, 1);
    let e = hop(0, Direction::E, 1);
    assert_ne!(bank.forward(a, &[e, n]), bank.forward(a, &[n, e]));
}

#[test]
fn f2_and_all_bytes() {
    let bytes = [0, 9, 10, 32, 64, 80, 81, 255];
    let ids: Vec<_> = encode_bytes(&bytes)
        .unwrap()
        .into_iter()
        .map(Symbol::id)
        .collect();
    assert_eq!(ids, [0, 0, 0, 9, 0, 10, 0, 32, 0, 64, 0, 80, 1, 0, 3, 12]);
    let all: Vec<_> = (0..=255).collect();
    for data in [all.as_slice(), &[], "a\0\t\r\n 🐉".as_bytes()] {
        assert_eq!(decode_bytes(&encode_bytes(data).unwrap()).unwrap(), data);
    }
    for a in 0..81 {
        for b in 0..81 {
            let digits = [Symbol::from_id(a).unwrap(), Symbol::from_id(b).unwrap()];
            let value = u16::from(a) * 81 + u16::from(b);
            assert_eq!(
                decode_bytes(&digits),
                u8::try_from(value)
                    .map(|v| vec![v])
                    .map_err(|_| Error::InvalidByteEncoding)
            );
        }
    }
    assert_eq!(Symbol::from_id(81), Err(Error::InvalidId));
    assert_eq!(
        decode_bytes(&[Symbol::from_id(0).unwrap()]),
        Err(Error::InvalidByteEncoding)
    );
}

#[test]
fn same_line_distances_combine_and_diagonal_walks_preserve_parity() {
    let bank = GridBank::new(vec![Grid::from_rows(&ROWS).unwrap()]).unwrap();
    for id in 0..81 {
        let start = Symbol::from_id(id).unwrap();
        for dir in Direction::ALL {
            let path = [hop(0, dir, 37), hop(0, dir.opposite(), 12)];
            let end = bank.forward(start, &path).unwrap();
            assert_eq!(bank.forward(start, &[hop(0, dir, 25)]), Ok(end));
            if matches!(
                dir,
                Direction::NE | Direction::NW | Direction::SE | Direction::SW
            ) {
                let parity = |cell: u8| (cell / 9 + cell % 9) % 2;
                assert_eq!(parity(id), parity(end.id()));
            }
        }
    }
}

fn seed(hex: &str) -> [u8; 32] {
    std::array::from_fn(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
}

fn f3_seeds() -> ScheduleSeeds {
    // Public Phase 2 vector's HKDF outputs, computed separately using HMAC-SHA-256.
    ScheduleSeeds {
        count: seed("863d9db25ab06191c8f0ea7e3479e10b0905e853498f60bef7b2c99755164bd5"),
        select: seed("0ef56a34fda23b1e89d972267d0aceb92e4970da5e24567014166930bcd9230c"),
        direction: seed("f54515e3eaac6640c944fe530ee6a47a3325f11d0c55051805b88fed05bc6a78"),
        distance: seed("37aef4585a284575553a7dcb41a531f8b001747cb1406367437c483631706417"),
    }
}

#[test]
fn f3_seeded_schedules_intermediates_and_payload() {
    use Direction::*;
    let bank = GridBank::seeded(
        &seed("467dbbe6ab98f6ab5f8f92bceeecbaf06ccd9d7b7cef63d536b32fe27dbdddc5"),
        3,
    )
    .unwrap();
    let schedule = Schedule::new(f3_seeds(), 1..=4, 1..=8, 255, Cadence::Hop).unwrap();
    let traces: [&[(usize, Direction, u32, u8)]; 4] = [
        &[(2, SE, 1, 60), (0, N, 2, 79), (1, W, 8, 77)],
        &[(0, W, 1, 41), (1, N, 1, 21), (2, SE, 8, 44)],
        &[
            (0, S, 6, 35),
            (0, SW, 4, 45),
            (1, NE, 5, 35),
            (0, NW, 5, 12),
        ],
        &[(1, S, 1, 76), (0, E, 4, 8), (2, NE, 6, 59)],
    ];
    let input = encode_bytes(&[0, 255]).unwrap();
    // Visit in reverse order to expose hidden mutable state shared across positions.
    for pos in (0..4).rev() {
        let hops = schedule.at(pos as u64, &bank).unwrap();
        assert_eq!(hops.len(), traces[pos].len());
        let mut current = input[pos];
        for (actual, &(g, dir, distance, id)) in hops.iter().zip(traces[pos]) {
            assert_eq!(*actual, hop(g, dir, distance));
            current = bank.forward(current, &[*actual]).unwrap();
            assert_eq!(current.id(), id);
        }
        assert_eq!(bank.inverse(current, &hops), Ok(input[pos]));
    }
    let transformed = schedule.forward(&input, &bank).unwrap();
    assert_eq!(
        transformed.iter().map(|s| s.id()).collect::<Vec<_>>(),
        [0x4d, 0x2c, 0x0c, 0x3b]
    );
    assert_eq!(schedule.inverse(&transformed, &bank).unwrap(), input);
}

#[test]
fn rejects_invalid_arrangements_and_paths() {
    assert!(matches!(
        Grid::from_rows(&ROWS[..8]),
        Err(Error::InvalidGrid)
    ));
    for (row, err) in [
        ("ABCDEFGH", Error::InvalidGrid),
        ("ABCDEFGHII", Error::InvalidGrid),
        ("ABCDEFGHA", Error::DuplicateCharacter),
        ("ABCDEFGH ", Error::UnknownCharacter),
    ] {
        let mut rows = ROWS;
        rows[0] = row;
        assert!(matches!(Grid::from_rows(&rows),Err(e) if e==err));
    }
    assert!(matches!(
        Grid::from_words(|| None),
        Err(Error::SamplingExhausted)
    ));
    assert!(matches!(
        GridBank::seeded(&[0; 32], 33),
        Err(Error::InvalidGridCount)
    ));
    assert!(matches!(
        GridBank::new(vec![]),
        Err(Error::InvalidGridCount)
    ));
    let bank = GridBank::seeded(&[0; 32], 1).unwrap();
    let a = Symbol::from_id(0).unwrap();
    assert_eq!(bank.forward(a, &[]), Err(Error::InvalidHopCount));
    assert_eq!(
        bank.inverse(a, &[hop(0, Direction::N, 1); 65]),
        Err(Error::InvalidHopCount)
    );
    assert_eq!(
        bank.forward(a, &[hop(1, Direction::N, 1)]),
        Err(Error::InvalidGridIndex)
    );
    assert_eq!(
        bank.inverse(a, &[hop(0, Direction::N, 0)]),
        Err(Error::InvalidDistance)
    );
    for (h, d, mask, err) in [
        (0, 1, 255, Error::InvalidHopCount),
        (65, 1, 255, Error::InvalidHopCount),
        (1, 0, 255, Error::InvalidDistance),
        (1, 1, 0, Error::InvalidDirectionMask),
    ] {
        assert!(matches!(Schedule::new(f3_seeds(),h..=h,d..=d,mask,Cadence::Hop),Err(e) if e==err));
    }
    let forced = Schedule::new(f3_seeds(), 1..=1, 1..=1, 1, Cadence::ForcedChange).unwrap();
    assert_eq!(forced.forward(&[], &bank), Err(Error::InvalidGridCount));
}

#[test]
fn cadence_and_seed_sweep() {
    for value in 0..8 {
        let bank = GridBank::seeded(&[value; 32], 3).unwrap();
        for cadence in [
            Cadence::Message,
            Cadence::Round,
            Cadence::Position,
            Cadence::Hop,
            Cadence::ForcedChange,
        ] {
            let schedule = Schedule::new(f3_seeds(), 64..=64, 1..=u32::MAX, 0x81, cadence).unwrap();
            let mut first = None;
            for i in 0..12 {
                let list = schedule.at(i, &bank).unwrap();
                assert_eq!(list.len(), 64);
                assert!(list.iter().all(
                    |h| matches!(h.direction, Direction::N | Direction::NW) && h.distance >= 1
                ));
                match cadence {
                    Cadence::ForcedChange => {
                        assert!(list.windows(2).all(|w| w[0].grid != w[1].grid))
                    }
                    Cadence::Hop => {}
                    _ => assert!(list.iter().all(|h| h.grid == list[0].grid)),
                }
                if matches!(cadence, Cadence::Message | Cadence::Round) {
                    assert_eq!(*first.get_or_insert(list[0].grid), list[0].grid);
                }
                let s = Symbol::from_id(i as u8).unwrap();
                assert_eq!(bank.inverse(bank.forward(s, &list).unwrap(), &list), Ok(s));
            }
        }
    }
}
