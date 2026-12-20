use super::{digits_for, Configuration, Keys, MAX_ITEMS};
use crate::{
    grid::flank,
    schedule::{draw, stream},
    Direction, Error, Hop, WORK_LIMIT,
};
use rand_core::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    pub width: usize,
    pub height: usize,
    pub columns: usize,
    pub rows: usize,
    pub regions: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Movement {
    Continuous,
    /// Select a flat grid number per hop and carry the current symbol ID into it.
    Switch(Sequence),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sequence {
    Fixed(u32),
    Repeat(Vec<u32>),
    /// Inclusive bounds, sampled independently at each use.
    Range(u32, u32),
}

impl Sequence {
    // Called once after validating the layout. A saved list supplies choices
    // for the whole message, independently of the per-walk random streams.
    pub(super) fn message_start(&self, keys: &Keys) -> Result<u32, Error> {
        let mut rng = stream(&keys.role(b"start"), 0);
        if let Self::Repeat(list) = self {
            let n = u32::try_from(list.len()).map_err(|_| Error::ResourceLimit)?;
            return Ok(list[draw(n, || Some(rng.next_u32()))? as usize]);
        }
        self.value(0, &mut rng)
    }

    fn validate(&self, min: u32, max: u32) -> Result<(), Error> {
        let valid = |v: &u32| (min..=max).contains(v);
        let ok = match self {
            Self::Fixed(v) => valid(v),
            Self::Repeat(values) => !values.is_empty() && values.iter().all(valid),
            Self::Range(a, b) => a <= b && valid(a) && valid(b),
        };
        if ok {
            Ok(())
        } else {
            Err(Error::InvalidConfiguration)
        }
    }

    fn value(&self, index: usize, rng: &mut impl RngCore) -> Result<u32, Error> {
        match self {
            Self::Fixed(v) => Ok(*v),
            Self::Repeat(values) => Ok(values[index % values.len()]),
            Self::Range(0, u32::MAX) => Ok(rng.next_u32()),
            Self::Range(lo, hi) => Ok(lo + draw(hi - lo + 1, || Some(rng.next_u32()))?),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Geometry {
    pub cells: u64,
    pub legacy_digits: usize,
    pub ending_bits: usize,
    grids: usize,
    per_region: usize,
    width: usize,
    height: usize,
}

impl Geometry {
    pub fn new(config: &Configuration) -> Result<Self, Error> {
        let Layout {
            width,
            height,
            columns,
            rows,
            regions,
        } = config.layout;
        let mut total = 1usize;
        for n in [width, height, columns, rows, regions] {
            if n == 0 {
                return Err(Error::InvalidGrid);
            }
            total = total
                .checked_mul(n)
                .filter(|&v| v <= MAX_ITEMS)
                .ok_or(Error::ResourceLimit)?;
        }
        let cells = width * height;
        if cells < 2 {
            return Err(Error::InvalidGrid);
        }
        let grids = total / cells;
        config.start.validate(0, grids as u32 - 1)?;
        config.hops.validate(1, WORK_LIMIT as u32)?;
        config.directions.validate(1, 8)?;
        config.distances.validate(0, u32::MAX)?;
        let endpoints = match &config.movement {
            Movement::Continuous => cells * columns * rows,
            Movement::Switch(sequence) => {
                sequence.validate(0, grids as u32 - 1)?;
                cells
            }
        };
        Ok(Self {
            cells: cells as u64,
            grids,
            per_region: columns * rows,
            width: width * columns,
            height: height * rows,
            legacy_digits: digits_for(endpoints as u64, 81),
            ending_bits: match config.movement {
                Movement::Continuous => {
                    (usize::BITS - (columns * rows - 1).leading_zeros()) as usize
                }
                Movement::Switch(_) => (usize::BITS - (grids - 1).leading_zeros()) as usize,
            },
        })
    }
}

pub(super) struct Engine<'a> {
    config: &'a Configuration,
    geometry: Geometry,
    labels: Vec<u32>,
    locations: Vec<u32>,
    schedule: Zeroizing<[u8; 32]>,
    position: usize,
    hop_index: usize,
    path: Vec<Hop>,
}

impl<'a> Engine<'a> {
    pub fn new(
        config: &'a Configuration,
        keys: &Keys,
        geometry: Geometry,
        count: usize,
    ) -> Result<Self, Error> {
        if count > WORK_LIMIT / digits_for(geometry.cells, 81) {
            return Err(Error::ResourceLimit);
        }
        let cells = geometry.cells as usize;
        let mut labels = Vec::with_capacity(cells * geometry.grids);
        let mut locations = vec![0; cells * geometry.grids];
        let seed = keys.role(b"grid");
        for grid in 0..geometry.grids {
            let mut rng = stream(&seed, grid as u64);
            let base = labels.len();
            labels.extend(0..cells as u32);
            let arrangement = &mut labels[base..];
            for i in (1..cells).rev() {
                let j = draw(i as u32 + 1, || Some(rng.next_u32()))?;
                arrangement.swap(i, j as usize);
            }
            for (cell, &label) in arrangement.iter().enumerate() {
                locations[base + label as usize] = cell as u32;
            }
        }
        Ok(Self {
            config,
            geometry,
            labels,
            locations,
            schedule: keys.role(b"walk"),
            position: 0,
            hop_index: 0,
            path: Vec::new(),
        })
    }

    fn next_path(&mut self) -> Result<usize, Error> {
        let mut rng = stream(&self.schedule, self.position as u64);
        let start = match &self.config.start {
            Sequence::Fixed(grid) => *grid,
            // Only legacy messages retain per-position starting sequences.
            legacy => legacy.value(self.position, &mut rng)?,
        } as usize;
        let count = self.config.hops.value(self.position, &mut rng)? as usize;
        if count > WORK_LIMIT - self.hop_index || count > WORK_LIMIT / std::mem::size_of::<Hop>() {
            return Err(Error::ResourceLimit);
        }
        self.path.clear();
        for i in self.hop_index..self.hop_index + count {
            let grid = match &self.config.movement {
                Movement::Continuous => start,
                Movement::Switch(sequence) => sequence.value(i, &mut rng)? as usize,
            };
            let direction = Direction::ALL[self.config.directions.value(i, &mut rng)? as usize - 1];
            let distance = self.config.distances.value(i, &mut rng)?;
            self.path.push(Hop {
                grid,
                direction,
                distance,
            });
        }
        self.position += 1;
        self.hop_index += count;
        Ok(start)
    }

    fn locate(&self, grid: usize, id: u32) -> usize {
        self.locations[grid * self.geometry.cells as usize + id as usize] as usize
    }

    fn label(&self, grid: usize, cell: usize) -> u32 {
        self.labels[grid * self.geometry.cells as usize + cell]
    }

    fn region_position(&self, start: usize, cell: usize) -> usize {
        let layout = &self.config.layout;
        let tile = start % self.geometry.per_region;
        let x = tile % layout.columns * layout.width + cell % layout.width;
        let y = tile / layout.columns * layout.height + cell / layout.width;
        y * self.geometry.width + x
    }

    fn walk(&self, mut cell: usize, inverse: bool) -> usize {
        let layout = &self.config.layout;
        let continuous = matches!(self.config.movement, Movement::Continuous);
        let (width, height) = if continuous {
            (self.geometry.width, self.geometry.height)
        } else {
            (layout.width, layout.height)
        };
        for step in 0..self.path.len() {
            let index = if inverse {
                self.path.len() - 1 - step
            } else {
                step
            };
            let hop = &self.path[index];
            let direction = if inverse {
                hop.direction.opposite()
            } else {
                hop.direction
            };
            cell = flank(cell, width, height, direction, hop.distance);
            if !continuous && step + 1 < self.path.len() {
                let next = if inverse { index - 1 } else { index + 1 };
                cell = self.locate(self.path[next].grid, self.label(hop.grid, cell));
            }
        }
        cell
    }

    fn split_position(&self, position: usize) -> (usize, usize) {
        let layout = &self.config.layout;
        let x = position % self.geometry.width;
        let y = position / self.geometry.width;
        let tile = y / layout.height * layout.columns + x / layout.width;
        let local = (y % layout.height) * layout.width + x % layout.width;
        (tile, local)
    }

    /// Return the landing symbol and the private grid identifier separately.
    pub fn encrypt_digit(&mut self, id: u32) -> Result<(u32, usize), Error> {
        let start = self.next_path()?;
        let initial = self.locate(start, id);
        let cell = match self.config.movement {
            Movement::Continuous => self.region_position(start, initial),
            Movement::Switch(_) => self.locate(self.path[0].grid, self.label(start, initial)),
        };
        let end = self.walk(cell, false);
        match self.config.movement {
            Movement::Continuous => {
                let (tile, local) = self.split_position(end);
                let grid = start - start % self.geometry.per_region + tile;
                Ok((self.label(grid, local), tile))
            }
            Movement::Switch(_) => {
                let grid = self.path.last().ok_or(Error::InvalidConfiguration)?.grid;
                Ok((self.label(grid, end), grid))
            }
        }
    }

    pub fn decrypt_digit(&mut self, digits: &[u8], ending: Option<usize>) -> Result<u32, Error> {
        let start = self.next_path()?;
        let value = digits.iter().fold(0usize, |v, &d| v * 81 + d as usize);
        let end = if let Some(grid) = ending {
            if value >= self.geometry.cells as usize {
                return Err(Error::InvalidCiphertext);
            }
            match self.config.movement {
                Movement::Continuous if grid < self.geometry.per_region => {
                    let flat = start - start % self.geometry.per_region + grid;
                    self.region_position(flat, self.locate(flat, value as u32))
                }
                Movement::Switch(_) if self.path.last().is_some_and(|hop| hop.grid == grid) => {
                    self.locate(grid, value as u32)
                }
                _ => return Err(Error::InvalidCiphertext),
            }
        } else {
            // Revision 1 stored the row-major cell itself.
            let capacity = match self.config.movement {
                Movement::Continuous => self.geometry.width * self.geometry.height,
                Movement::Switch(_) => self.geometry.cells as usize,
            };
            if value >= capacity {
                return Err(Error::InvalidCiphertext);
            }
            value
        };
        let initial = self.walk(end, true);
        let local = match self.config.movement {
            Movement::Continuous => {
                let (tile, local) = self.split_position(initial);
                if tile != start % self.geometry.per_region {
                    return Err(Error::InvalidCiphertext);
                }
                local
            }
            Movement::Switch(_) => self.locate(start, self.label(self.path[0].grid, initial)),
        };
        Ok(self.label(start, local))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn east_from_middle_grid_reads_the_right_grids_label_in_the_same_region() {
        let mut config = Configuration {
            start: Sequence::Fixed(13),
            hops: Sequence::Fixed(1),
            directions: Sequence::Fixed(3),
            distances: Sequence::Fixed(9),
            ..Configuration::default()
        };
        config.layout.regions = 2;
        let geometry = Geometry::new(&config).unwrap();
        let keys = Keys::new(&[5; 32], &[9; 19]);
        let mut forward = Engine::new(&config, &keys, geometry, 81).unwrap();
        let mut inverse = Engine::new(&config, &keys, geometry, 81).unwrap();
        for cell in 0..81 {
            let input = forward.label(13, cell);
            let expected = forward.label(14, cell);
            let (label, tile) = forward.encrypt_digit(input).unwrap();
            assert_eq!((label, tile), (expected, 5));
            assert_eq!(
                inverse.decrypt_digit(&[label as u8], Some(tile)).unwrap(),
                input
            );
        }
    }
}
