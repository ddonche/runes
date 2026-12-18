use crate::schedule::{draw, stream};
use crate::{Error, Symbol, CELLS, MAX_GRIDS, MAX_HOPS, SIDE};
use rand_core::RngCore;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Direction {
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
    NW,
}

impl Direction {
    pub const ALL: [Self; 8] = [
        Self::N,
        Self::NE,
        Self::E,
        Self::SE,
        Self::S,
        Self::SW,
        Self::W,
        Self::NW,
    ];

    pub fn opposite(self) -> Self {
        Self::ALL[(self as usize + 4) % 8]
    }

    fn delta(self) -> (i32, i32) {
        [
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
        ][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hop {
    pub grid: usize,
    pub direction: Direction,
    pub distance: u32,
}

#[derive(Clone)]
pub struct Grid {
    cells: [u8; CELLS],
    positions: [u8; CELLS],
}

impl Grid {
    /// Parse exactly nine rows of nine Unicode scalars each.
    pub fn from_rows(rows: &[&str]) -> Result<Self, Error> {
        if rows.len() != SIDE {
            return Err(Error::InvalidGrid);
        }
        let mut cells = [0; CELLS];
        for (row, chunk) in rows.iter().zip(cells.chunks_exact_mut(SIDE)) {
            if row.chars().count() != SIDE {
                return Err(Error::InvalidGrid);
            }
            for (slot, ch) in chunk.iter_mut().zip(row.chars()) {
                *slot = Symbol::from_char(ch)?.id();
            }
        }
        Self::from_cells(cells)
    }

    pub(crate) fn from_cells(cells: [u8; CELLS]) -> Result<Self, Error> {
        let mut positions = [u8::MAX; CELLS];
        for (index, &id) in cells.iter().enumerate() {
            let pos = &mut positions[usize::from(id)];
            if *pos != u8::MAX {
                return Err(Error::DuplicateCharacter);
            }
            *pos = index as u8;
        }
        Ok(Self { cells, positions })
    }

    pub fn from_seed(seed: &[u8; 32], grid_index: u32) -> Result<Self, Error> {
        let mut words = stream(seed, u64::from(grid_index));
        Self::from_words(|| Some(words.next_u32()))
    }

    /// Fisher–Yates from a synthetic tape of raw little-endian word values.
    pub fn from_words(mut next: impl FnMut() -> Option<u32>) -> Result<Self, Error> {
        let mut cells = std::array::from_fn(|i| i as u8);
        for j in (1..CELLS).rev() {
            let target = draw((j + 1) as u32, &mut next)?;
            cells.swap(j, target as usize);
        }
        Self::from_cells(cells)
    }

    pub fn cells(&self) -> &[u8; CELLS] {
        &self.cells
    }

    pub(crate) fn apply(&self, symbol: Symbol, direction: Direction, distance: u32) -> Symbol {
        let index = usize::from(self.positions[usize::from(symbol.id())]);
        let destination = flank(index, SIDE, SIDE, direction, distance);
        Symbol(self.cells[destination])
    }
}

/// Cycle on the maximal finite line, including diagonals of length one.
pub(crate) fn flank(
    index: usize,
    width: usize,
    height: usize,
    direction: Direction,
    distance: u32,
) -> usize {
    let (x, y) = ((index % width) as i32, (index / width) as i32);
    let (dx, dy) = direction.delta();
    let room = |coordinate: i32, delta: i32, extent: usize| match delta {
        -1 => coordinate,
        1 => extent as i32 - 1 - coordinate,
        _ => i32::MAX,
    };
    let ahead = room(x, dx, width).min(room(y, dy, height));
    let behind = room(x, -dx, width).min(room(y, -dy, height));
    let length = (ahead + behind + 1) as u32;
    let offset = ((behind as u32 + distance % length) % length) as i32 - behind;
    (y + offset * dy) as usize * width + (x + offset * dx) as usize
}

pub struct GridBank(Vec<Grid>);

impl GridBank {
    pub fn new(grids: Vec<Grid>) -> Result<Self, Error> {
        if !(1..=MAX_GRIDS).contains(&grids.len()) {
            return Err(Error::InvalidGridCount);
        }
        Ok(Self(grids))
    }

    pub fn seeded(seed: &[u8; 32], count: usize) -> Result<Self, Error> {
        if !(1..=MAX_GRIDS).contains(&count) {
            return Err(Error::InvalidGridCount);
        }
        let grids = (0..count)
            .map(|g| Grid::from_seed(seed, g as u32))
            .collect::<Result<_, _>>()?;
        Ok(Self(grids))
    }

    pub fn grid_count(&self) -> usize {
        self.0.len()
    }

    /// Apply the supplied hops to one occurrence. Each grid locates the current ID anew.
    pub fn forward(&self, symbol: Symbol, hops: &[Hop]) -> Result<Symbol, Error> {
        self.walk(symbol, hops, false)
    }

    pub fn inverse(&self, symbol: Symbol, hops: &[Hop]) -> Result<Symbol, Error> {
        self.walk(symbol, hops, true)
    }

    fn walk(&self, mut current: Symbol, hops: &[Hop], inverse: bool) -> Result<Symbol, Error> {
        if !(1..=MAX_HOPS).contains(&hops.len()) {
            return Err(Error::InvalidHopCount);
        }
        for index in 0..hops.len() {
            let (hop, direction) = if inverse {
                let hop = &hops[hops.len() - 1 - index];
                (hop, hop.direction.opposite())
            } else {
                let hop = &hops[index];
                (hop, hop.direction)
            };
            if hop.distance == 0 {
                return Err(Error::InvalidDistance);
            }
            let grid = self.0.get(hop.grid).ok_or(Error::InvalidGridIndex)?;
            current = grid.apply(current, direction, hop.distance);
        }
        Ok(current)
    }
}
