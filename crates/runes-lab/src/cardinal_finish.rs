//! Lab-only cardinal finish on an authenticated Core prefix, paired with its control.
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use runes_core::{decrypt, Cadence, Direction, Error, GridBank, Schedule, ScheduleSeeds, Symbol};
use sha2::Sha256;

const HEADER: usize = 62;
const TAG: usize = 32;
const MAGIC: &[u8; 4] = b"RLC1";
const DOMAIN: &[u8] = b"RunesLab/cardinal-finish/v1";

struct Roles<'a> {
    hk: Hkdf<Sha256>,
    context: &'a [u8],
}

impl<'a> Roles<'a> {
    fn new(key: &[u8; 32], header: &'a [u8]) -> Self {
        Self {
            hk: Hkdf::new(Some(&header[38..54]), key),
            context: &header[4..38],
        }
    }

    fn seed(&self, domain: &[u8], role: &[u8]) -> [u8; 32] {
        let mut out = [0; 32];
        self.hk
            .expand_multi_info(&[domain, self.context, &[role.len() as u8], role], &mut out)
            .expect("fixed HKDF output");
        out
    }

    fn axis(&self, direction: Direction, label: &[u8]) -> Result<Schedule, Error> {
        // Fixed count, direction and grid require no draws. Only distance varies.
        let seeds = ScheduleSeeds {
            count: [0; 32],
            select: [0; 32],
            direction: [0; 32],
            distance: self.seed(DOMAIN, label),
        };
        Schedule::new(seeds, 1..=1, 1..=9, 1 << direction as u8, Cadence::Message)
    }

    fn transform(&self, payload: &mut [u8], inverse: bool) -> Result<(), Error> {
        // Core grid 0 is shared by both axes regardless of where the prefix ended.
        let bank = GridBank::seeded(&self.seed(b"RunesCore", b"grid"), 1)?;
        let east = self.axis(Direction::E, b"east")?;
        let south = self.axis(Direction::S, b"south")?;
        for (i, id) in payload.iter_mut().enumerate() {
            let hops = [east.at(i as u64, &bank)?[0], south.at(i as u64, &bank)?[0]];
            let source = Symbol::from_id(*id).map_err(|_| Error::InvalidCiphertext)?;
            *id = if inverse {
                bank.inverse(source, &hops)?
            } else {
                bank.forward(source, &hops)?
            }
            .id();
        }
        Ok(())
    }

    fn mac(&self, data: &[u8]) -> Hmac<Sha256> {
        let mut mac = Hmac::new_from_slice(&self.seed(DOMAIN, b"mac")).expect("fixed HMAC key");
        mac.update(data);
        mac
    }
}

fn payload_end(frame: &[u8], magic: &[u8; 4], tags: usize) -> Result<usize, Error> {
    if frame.len() < HEADER + tags * TAG || &frame[..4] != magic {
        return Err(Error::InvalidCiphertext);
    }
    let count = u64::from_le_bytes(frame[54..HEADER].try_into().unwrap());
    // Research envelope cap. Check declared length before any proportional work.
    if count > 65536
        || !count.is_multiple_of(2)
        || count != (frame.len() - HEADER - tags * TAG) as u64
    {
        return Err(Error::InvalidCiphertext);
    }
    Ok(HEADER + count as usize)
}

// The only caller passes a frame just generated and opened by Core for this challenge.
pub(super) fn finish(core: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, Error> {
    let end = payload_end(core, b"RUNS", 1)?;
    let roles = Roles::new(key, core);
    let mut frame = core.to_vec();
    frame[..4].copy_from_slice(MAGIC);
    roles.transform(&mut frame[HEADER..end], false)?;
    let tag = roles.mac(&frame).finalize().into_bytes();
    frame.extend_from_slice(&tag);
    Ok(frame)
}

pub(super) fn open(frame: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, Error> {
    let end = payload_end(frame, MAGIC, 2)?;
    let roles = Roles::new(key, frame);
    let (signed, tag) = frame.split_at(end + TAG);
    roles
        .mac(signed)
        .verify_slice(tag)
        .map_err(|_| Error::InvalidCiphertext)?;
    let mut core = signed.to_vec();
    roles.transform(&mut core[HEADER..end], true)?;
    core[..4].copy_from_slice(b"RUNS");
    decrypt(&core, key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use runes_core::{Grid, Hop};

    #[test]
    fn independent_fixture_and_authentication_boundaries() {
        fn hex(s: &str) -> Vec<u8> {
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                .collect()
        }
        let core = hex(concat!(
            "52554e53010101000200090000000900000003000000010000000800000001010403ff000000",
            "000102030405060708090a0b0c0d0e0f04000000000000004d2c0c3b",
            "e9b7997434989d0b3c41addc67dba64f14c6ffebe3408951ea7c872651396bc2"
        ));
        let key = std::array::from_fn(|i| i as u8);
        let mut expected = core.clone();
        expected[..4].copy_from_slice(b"RLC1");
        expected[62..66].copy_from_slice(&[0x15, 0x34, 0x29, 0x16]);
        expected.extend(hex(
            "ee39635cfe5c6a5fd658309864fab28f11fdf7f02212649ba25b26c9b09b6411",
        ));
        assert_eq!(finish(&core, &key).unwrap(), expected);
        assert_eq!(open(&expected, &key).unwrap(), [0, 255]);
        assert_eq!(open(&core, &key), Err(Error::InvalidCiphertext));
        assert_eq!(decrypt(&expected, &key), Err(Error::InvalidCiphertext));
        assert_eq!(open(&expected, &[0; 32]), Err(Error::InvalidCiphertext));
        for i in 0..expected.len() {
            let mut changed = expected.clone();
            changed[i] ^= 1;
            assert_eq!(open(&changed, &key), Err(Error::InvalidCiphertext));
            assert_eq!(open(&expected[..i], &key), Err(Error::InvalidCiphertext));
        }
        expected.push(0);
        assert_eq!(open(&expected, &key), Err(Error::InvalidCiphertext));
    }

    #[test]
    fn every_start_reaches_every_destination_once_and_inverts() {
        for gridseed in [0, 1, 57] {
            let bank = GridBank::seeded(&[gridseed; 32], 1).unwrap();
            for id in 0..81 {
                let source = Symbol::from_id(id).unwrap();
                let mut count = [0; 81];
                for horizontal in 1..=9 {
                    for vertical in 1..=9 {
                        let hops = [
                            Hop {
                                grid: 0,
                                direction: Direction::E,
                                distance: horizontal,
                            },
                            Hop {
                                grid: 0,
                                direction: Direction::S,
                                distance: vertical,
                            },
                        ];
                        let target = bank.forward(source, &hops).unwrap();
                        count[target.id() as usize] += 1;
                        assert_eq!(bank.inverse(target, &hops).unwrap(), source);
                    }
                }
                assert_eq!(count, [1; 81]);
            }
        }
    }

    #[test]
    fn changing_grid_between_axes_can_confine_all_outputs_to_one_column() {
        let original = Grid::from_seed(&[9; 32], 0).unwrap();
        let rows: Vec<String> = (0..9)
            .map(|y| {
                (0..9)
                    .map(|x| {
                        Symbol::from_id(original.cells()[9 * x + y])
                            .unwrap()
                            .character()
                    })
                    .collect()
            })
            .collect();
        let transpose =
            Grid::from_rows(&rows.iter().map(String::as_str).collect::<Vec<_>>()).unwrap();
        let bank = GridBank::new(vec![original, transpose]).unwrap();
        let mut counts = [0; 81];
        for x in 1..=9 {
            for y in 1..=9 {
                let hops = [
                    Hop {
                        grid: 0,
                        direction: Direction::E,
                        distance: x,
                    },
                    Hop {
                        grid: 1,
                        direction: Direction::S,
                        distance: y,
                    },
                ];
                let dest = bank.forward(Symbol::from_id(0).unwrap(), &hops).unwrap();
                counts[dest.id() as usize] += 1;
            }
        }
        assert_eq!(counts.iter().filter(|&&n| n == 9).count(), 9);
    }
}
