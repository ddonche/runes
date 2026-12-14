use crate::{Cadence, Direction, Error, Grid, Symbol, MAX_GRIDS, MAX_HOPS, WORK_LIMIT};
pub(crate) const VERSION: [u8; 6] = [1, 1, 1, 0, 2, 0];

#[derive(Clone, Copy)]
pub struct Configuration {
    pub grids: u32,
    pub distance_min: u32,
    pub distance_max: u32,
    pub hops_min: u8,
    pub hops_max: u8,
    pub cadence: Cadence,
    pub directions: u8,
}
impl Default for Configuration {
    fn default() -> Self {
        Self {
            grids: 3,
            distance_min: 1,
            distance_max: 8,
            hops_min: 1,
            hops_max: 4,
            cadence: Cadence::Hop,
            directions: 255,
        }
    }
}

impl Configuration {
    pub(crate) fn context(self) -> [u8; 34] {
        let mut p = [0u8; 34];
        p[..6].copy_from_slice(&VERSION);
        for (dst, value) in p[6..26].chunks_exact_mut(4).zip([
            9,
            9,
            self.grids,
            self.distance_min,
            self.distance_max,
        ]) {
            dst.copy_from_slice(&value.to_le_bytes());
        }
        p[26..31].copy_from_slice(&[
            1,
            self.hops_min,
            self.hops_max,
            self.cadence as u8,
            self.directions,
        ]);
        p
    }
    pub(crate) fn parse(p: &[u8; 34]) -> Result<Self, Error> {
        let word = |i: usize| u32::from_le_bytes(p[i..i + 4].try_into().unwrap());
        if p[..6] != VERSION || word(6) != 9 || word(10) != 9 || p[26] != 1 || p[31..] != [0; 3] {
            return Err(Error::InvalidConfiguration);
        }
        let cadence = match p[29] {
            0 => Cadence::Message,
            1 => Cadence::Round,
            2 => Cadence::Position,
            3 => Cadence::Hop,
            4 => Cadence::ForcedChange,
            _ => return Err(Error::InvalidConfiguration),
        };
        let c = Self {
            grids: word(14),
            distance_min: word(18),
            distance_max: word(22),
            hops_min: p[27],
            hops_max: p[28],
            cadence,
            directions: p[30],
        };
        c.bounds()?;
        Ok(c)
    }

    fn bounds(&self) -> Result<(), Error> {
        if !(1..=MAX_GRIDS as u32).contains(&self.grids)
            || self.distance_min == 0
            || self.distance_min > self.distance_max
            || self.hops_min == 0
            || self.hops_min > self.hops_max
            || self.hops_max as usize > MAX_HOPS
            || self.directions == 0
            || (self.cadence == Cadence::ForcedChange && self.grids < 2)
        {
            return Err(Error::InvalidConfiguration);
        }
        Ok(())
    }

    pub(crate) fn max_payload(&self) -> usize {
        WORK_LIMIT / usize::from(self.hops_max)
    }
}

pub fn validate_configuration(c: &Configuration) -> Result<(), Error> {
    c.bounds()?;
    let stride = if c.distance_min == c.distance_max {
        c.distance_min
    } else {
        1
    };
    if stride == 1 && c.directions & 0x44 != 0 && c.directions & 0x11 != 0 {
        return Ok(());
    }
    let cells = std::array::from_fn(|i| i as u8);
    let grid = Grid::from_cells(cells)?;
    let mut seen = [false; 81];
    seen[0] = true;
    let mut pending = vec![Symbol::from_id(0)?];
    while let Some(s) = pending.pop() {
        for dir in Direction::ALL {
            if c.directions & (1 << dir as u8) == 0 {
                continue;
            }
            let next = grid.apply(s, dir, stride);
            let entry = &mut seen[next.id() as usize];
            if !*entry {
                *entry = true;
                pending.push(next);
            }
        }
    }
    if seen.into_iter().all(|v| v) {
        Ok(())
    } else {
        Err(Error::InvalidConfiguration)
    }
}
