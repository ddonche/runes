use super::{digits_for, named::Prepared, Configuration, Interpretation, Keys, MAX_ITEMS};
use crate::{
    grid::flank,
    schedule::{draw, stream},
    Direction, Error, Hop, WORK_LIMIT,
};
use rand_core::RngCore;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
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
    /// Select a one-based grid number per hop and carry the current symbol ID into it.
    Switch(Sequence),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sequence {
    Fixed(u32),
    Repeat(Vec<u32>),
    /// Inclusive bounds, sampled independently at each use.
    Range(u32, u32),
    /// Shuffle this list once per message, then repeat the resulting order.
    Shuffle(Vec<u32>),
    /// Shuffle all grids once per message. Valid only for grid selectors.
    ShuffledGrids,
    /// Reference one source without consuming any other binding's cursor.
    Named {
        name: String,
        rule: Interpretation,
    },
}

impl Sequence {
    pub(super) fn upgrade_grid_numbers(&mut self) -> Result<(), Error> {
        let increment = |n: &mut u32| {
            *n = n.checked_add(1).ok_or(Error::InvalidConfiguration)?;
            Ok(())
        };
        match self {
            Self::Fixed(n) => increment(n),
            Self::Range(lo, hi) => {
                increment(lo)?;
                increment(hi)
            }
            Self::Repeat(list) => list.iter_mut().try_for_each(increment),
            _ => Err(Error::InvalidConfiguration),
        }
    }

    pub(super) fn prepare(
        &self,
        keys: &Keys,
        role: &[u8],
        grids: usize,
    ) -> Result<Cow<'_, Self>, Error> {
        let mut values = match self {
            Self::ShuffledGrids => (1..=grids as u32).collect(),
            Self::Shuffle(list) => list.clone(),
            _ => return Ok(Cow::Borrowed(self)),
        };
        let mut rng = stream(&keys.role(role), 0);
        for i in (1..values.len()).rev() {
            let j = draw(i as u32 + 1, || Some(rng.next_u32()))? as usize;
            values.swap(i, j);
        }
        Ok(Cow::Owned(Self::Repeat(values)))
    }

    pub(super) fn validate(&self, min: u32, max: u32) -> Result<(), Error> {
        let valid = |v: &u32| (min..=max).contains(v);
        let ok = match self {
            Self::Fixed(v) => valid(v),
            Self::Repeat(values) | Self::Shuffle(values) => {
                !values.is_empty() && values.len() <= MAX_ITEMS && values.iter().all(valid)
            }
            Self::Range(a, b) => a <= b && valid(a) && valid(b),
            Self::ShuffledGrids | Self::Named { .. } => false,
        };
        if ok {
            Ok(())
        } else {
            Err(Error::InvalidConfiguration)
        }
    }

    pub(super) fn value(&self, index: usize, rng: &mut impl RngCore) -> Result<u32, Error> {
        match self {
            Self::Fixed(v) => Ok(*v),
            Self::Repeat(values) => Ok(values[index % values.len()]),
            Self::Range(0, u32::MAX) => Ok(rng.next_u32()),
            Self::Range(lo, hi) => Ok(lo + draw(hi - lo + 1, || Some(rng.next_u32()))?),
            Self::Shuffle(_) | Self::ShuffledGrids | Self::Named { .. } => {
                Err(Error::InvalidConfiguration)
            }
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
        config
            .validate_sequences()
            .map_err(|_| Error::InvalidConfiguration)?;
        let endpoints = match &config.movement {
            Movement::Continuous => cells * columns * rows,
            Movement::Switch(_) => cells,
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
    starts: Prepared<'a>,
    hops: Prepared<'a>,
    directions: Prepared<'a>,
    distances: Prepared<'a>,
    switches: Option<Prepared<'a>>,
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
            starts: Prepared::new(config, &config.start, keys, b"cycle/start", geometry.grids)?,
            hops: Prepared::new(config, &config.hops, keys, b"cycle/hops", 0)?,
            directions: Prepared::new(config, &config.directions, keys, b"cycle/directions", 0)?,
            distances: Prepared::new(config, &config.distances, keys, b"cycle/distances", 0)?,
            switches: match &config.movement {
                Movement::Continuous => None,
                Movement::Switch(seq) => Some(Prepared::new(
                    config,
                    seq,
                    keys,
                    b"cycle/switch",
                    geometry.grids,
                )?),
            },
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
        let start = self.starts.value(self.position, &mut rng)? as usize - 1;
        let count = self.hops.value(self.position, &mut rng)? as usize;
        if count > WORK_LIMIT - self.hop_index || count > WORK_LIMIT / std::mem::size_of::<Hop>() {
            return Err(Error::ResourceLimit);
        }
        self.path.clear();
        for i in self.hop_index..self.hop_index + count {
            let grid = match &mut self.switches {
                None => start,
                Some(sequence) => sequence.value(i, &mut rng)? as usize - 1,
            };
            let direction = Direction::ALL[self.directions.value(i, &mut rng)? as usize - 1];
            let distance = self.distances.value(i, &mut rng)?;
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
    use super::super::NamedSource;
    use super::*;

    fn bind(rule: Interpretation) -> Sequence {
        Sequence::Named {
            name: "sample".into(),
            rule,
        }
    }

    #[test]
    fn shared_values_use_independent_symbol_and_hop_indices() {
        // Fixture choices only. No mapping is built into the resolver.
        let config = Configuration {
            sources: vec![NamedSource {
                name: "sample".into(),
                values: Sequence::Repeat(vec![8, 6, 7, 5, 3, 0, 9]),
            }],
            start: bind(Interpretation::Replace(vec![(0, 2)])),
            movement: Movement::Switch(bind(Interpretation::Replace(vec![(0, 3)]))),
            hops: bind(Interpretation::Replace(vec![(0, 4)])),
            directions: bind(Interpretation::Replace(vec![(0, 5), (9, 6)])),
            distances: bind(Interpretation::Literal),
            ..Configuration::default()
        };
        let layout = Geometry::new(&config).unwrap();
        let keys = Keys::new(&[7; 32], &[5; 19]);
        let mut engine = Engine::new(&config, &keys, layout, 14).unwrap();
        let mut i = 0;
        for pos in 0..14 {
            assert_eq!(
                engine.next_path().unwrap() + 1,
                [8, 6, 7, 5, 3, 2, 9][pos % 7]
            );
            assert_eq!(engine.path.len(), [8, 6, 7, 5, 3, 4, 9][pos % 7]);
            for step in &engine.path {
                assert_eq!(step.grid + 1, [8, 6, 7, 5, 3, 3, 9][i % 7]);
                assert_eq!(
                    step.direction,
                    Direction::ALL[[8, 6, 7, 5, 3, 5, 6][i % 7] - 1]
                );
                assert_eq!(step.distance, [8, 6, 7, 5, 3, 0, 9][i % 7]);
                i += 1;
            }
        }
    }

    #[test]
    fn shared_generators_replay_the_same_prefix_at_different_rates() {
        for values in [
            Sequence::Range(1, 9),
            Sequence::Shuffle(vec![1, 5, 2, 8, 6, 3, 9]),
        ] {
            let config = Configuration {
                sources: vec![NamedSource {
                    name: "sample".into(),
                    values,
                }],
                start: bind(Interpretation::Literal),
                hops: Sequence::Repeat(vec![3, 1, 2]),
                distances: bind(Interpretation::Literal),
                ..Configuration::default()
            };
            let layout = Geometry::new(&config).unwrap();
            let keys = Keys::new(&[9; 32], &[1; 19]);
            let mut engine = Engine::new(&config, &keys, layout, 100).unwrap();
            let mut distances = vec![];
            for i in 0..100 {
                let start = engine.next_path().unwrap() + 1;
                distances.extend(engine.path.iter().map(|h| h.distance as usize));
                assert_eq!(start, distances[i]);
            }
        }
    }

    #[test]
    fn goblin_say_hello_cycles_starts_and_counts_by_symbol_and_moves_by_hop() {
        // The spaces in this spatial-symbol trace separate words. The byte
        // interface handles actual spaces losslessly in a separate test.
        let symbols = b"GOBLINSAYHELLO";
        let counts = [3, 1, 4, 2, 7];
        let directions = [1, 5, 3, 8, 2, 6, 4, 7];
        let distances = [17, 500, 3, 92, 1, 235];
        for expected in [
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 1, 2, 3, 4, 5],
            [7, 3, 9, 1, 5, 8, 2, 6, 4, 7, 3, 9, 1, 5],
        ] {
            let config = Configuration {
                start: Sequence::Repeat(expected[..9].to_vec()),
                hops: Sequence::Repeat(counts.to_vec()),
                directions: Sequence::Repeat(directions.to_vec()),
                distances: Sequence::Repeat(distances.to_vec()),
                ..Configuration::default()
            };
            let geometry = Geometry::new(&config).unwrap();
            let keys = Keys::new(&[8; 32], &[3; 19]);
            let mut forward = Engine::new(&config, &keys, geometry, symbols.len()).unwrap();
            let mut inverse = Engine::new(&config, &keys, geometry, symbols.len()).unwrap();
            let mut hop = 0;
            for (i, &symbol) in symbols.iter().enumerate() {
                let digit = u32::from(symbol - b'A');
                let (landing, grid) = forward.encrypt_digit(digit).unwrap();
                assert_eq!(forward.path.len(), counts[i % counts.len()] as usize);
                for step in &forward.path {
                    assert_eq!(step.grid + 1, expected[i] as usize);
                    assert_eq!(
                        step.direction,
                        Direction::ALL[directions[hop % directions.len()] as usize - 1]
                    );
                    assert_eq!(step.distance, distances[hop % distances.len()]);
                    hop += 1;
                }
                assert_eq!(
                    inverse.decrypt_digit(&[landing as u8], Some(grid)).unwrap(),
                    digit
                );
            }
        }
    }

    #[test]
    fn auto_cycle_covers_each_grid_once_and_replays_across_regions() {
        for (columns, rows, regions) in [(1, 1, 1), (3, 3, 1), (2, 3, 2)] {
            let mut config = Configuration::default();
            config.layout.columns = columns;
            config.layout.rows = rows;
            config.layout.regions = regions;
            let geometry = Geometry::new(&config).unwrap();
            let n = columns * rows * regions;
            let order = |salt| {
                let keys = Keys::new(&[1; 32], &[salt; 19]);
                let mut engine = Engine::new(&config, &keys, geometry, 3 * n).unwrap();
                (0..3 * n)
                    .map(|_| engine.next_path().unwrap() + 1)
                    .collect::<Vec<_>>()
            };
            let starts = order(1);
            assert_eq!(starts, order(1));
            assert_eq!(starts, starts[..n].repeat(3));
            let mut sorted = starts[..n].to_vec();
            sorted.sort();
            assert_eq!(sorted, (1..=n).collect::<Vec<_>>());
            if n > 1 {
                assert_ne!(starts, order(2));
            }
        }
    }

    #[test]
    fn east_from_middle_grid_reads_the_right_grids_label_in_the_same_region() {
        let mut config = Configuration {
            start: Sequence::Fixed(14),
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
