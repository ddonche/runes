use crate::{Direction, Error, GridBank, Hop, Symbol, MAX_HOPS};
use rand_chacha::ChaCha20Rng;
use rand_core::{RngCore, SeedableRng};
use std::ops::RangeInclusive;

/// Phase 1 uses round zero only. The ChaCha state words after the key are
/// [counter, 0, low(address), high(address)], as in Core §3. Each bounded
/// shuffle or hop list consumes far less than one 32-bit counter space.
pub(crate) fn stream(seed: &[u8; 32], address: u64) -> ChaCha20Rng {
    let mut rng = ChaCha20Rng::from_seed(*seed);
    rng.set_stream(address);
    rng
}

pub(crate) fn draw(n: u32, mut next: impl FnMut() -> Option<u32>) -> Result<u32, Error> {
    if n == 1 {
        return Ok(0);
    }
    let range = 1_u64 << 32;
    let threshold = range - range % u64::from(n);
    for _ in 0..128 {
        let word = next().ok_or(Error::SamplingExhausted)?;
        if u64::from(word) < threshold {
            return Ok(word % n);
        }
    }
    Err(Error::SamplingExhausted)
}

fn sample(rng: &mut ChaCha20Rng, n: u32) -> Result<u32, Error> {
    draw(n, || Some(rng.next_u32()))
}

/// Explicit role seeds for deterministic research fixtures.
pub struct ScheduleSeeds {
    pub count: [u8; 32],
    pub select: [u8; 32],
    pub direction: [u8; 32],
    pub distance: [u8; 32],
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Cadence {
    Message,
    Round,
    Position,
    Hop,
    ForcedChange,
}

pub struct Schedule {
    seeds: ScheduleSeeds,
    hops: RangeInclusive<u8>,
    distances: RangeInclusive<u32>,
    directions: Vec<Direction>,
    cadence: Cadence,
}

impl Schedule {
    /// Transform a complete sequence; every encoded position starts its own walk.
    pub fn forward(&self, symbols: &[Symbol], bank: &GridBank) -> Result<Vec<Symbol>, Error> {
        self.transform(symbols, bank, GridBank::forward)
    }

    pub fn inverse(&self, symbols: &[Symbol], bank: &GridBank) -> Result<Vec<Symbol>, Error> {
        self.transform(symbols, bank, GridBank::inverse)
    }

    fn transform(
        &self,
        symbols: &[Symbol],
        bank: &GridBank,
        walk: fn(&GridBank, Symbol, &[Hop]) -> Result<Symbol, Error>,
    ) -> Result<Vec<Symbol>, Error> {
        if symbols.len() > crate::WORK_LIMIT / usize::from(*self.hops.end()) {
            return Err(Error::ResourceLimit);
        }
        if self.cadence == Cadence::ForcedChange && bank.grid_count() < 2 {
            return Err(Error::InvalidGridCount);
        }
        let mut output = Vec::new();
        output
            .try_reserve_exact(symbols.len())
            .map_err(|_| Error::ResourceLimit)?;
        for (position, &symbol) in symbols.iter().enumerate() {
            let hops = self.at(position as u64, bank)?;
            output.push(walk(bank, symbol, &hops)?);
        }
        Ok(output)
    }

    pub fn new(
        seeds: ScheduleSeeds,
        hops: RangeInclusive<u8>,
        distances: RangeInclusive<u32>,
        direction_mask: u8,
        cadence: Cadence,
    ) -> Result<Self, Error> {
        if hops.is_empty() || *hops.start() == 0 || usize::from(*hops.end()) > MAX_HOPS {
            return Err(Error::InvalidHopCount);
        }
        if distances.is_empty() || *distances.start() == 0 {
            return Err(Error::InvalidDistance);
        }
        if direction_mask == 0 {
            return Err(Error::InvalidDirectionMask);
        }
        let directions = Direction::ALL
            .into_iter()
            .filter(|d| direction_mask & (1 << (*d as u8)) != 0)
            .collect();
        Ok(Self {
            seeds,
            hops,
            distances,
            directions,
            cadence,
        })
    }

    /// Regenerate a position's forward list independently of all other positions.
    pub fn at(&self, position: u64, bank: &GridBank) -> Result<Vec<Hop>, Error> {
        let grid_count = bank.grid_count() as u32;
        if self.cadence == Cadence::ForcedChange && grid_count < 2 {
            return Err(Error::InvalidGridCount);
        }
        let grid_address = match self.cadence {
            Cadence::Message | Cadence::Round => 0,
            _ => position,
        };
        let mut select = stream(&self.seeds.select, grid_address);
        let mut dir = stream(&self.seeds.direction, position);
        let mut dist = stream(&self.seeds.distance, position);
        let mut count = stream(&self.seeds.count, position);
        let count = u32::from(*self.hops.start())
            + sample(
                &mut count,
                u32::from(self.hops.end() - self.hops.start() + 1),
            )?;
        let mut grid = sample(&mut select, grid_count)?;
        let mut result = Vec::with_capacity(count as usize);
        for j in 0..count {
            if j > 0 {
                match self.cadence {
                    Cadence::Hop => grid = sample(&mut select, grid_count)?,
                    Cadence::ForcedChange => {
                        let t = sample(&mut select, grid_count - 1)?;
                        grid = t + u32::from(t >= grid);
                    }
                    _ => {}
                }
            }
            let direction =
                self.directions[sample(&mut dir, self.directions.len() as u32)? as usize];
            let distance = self.distances.start()
                + sample(&mut dist, self.distances.end() - self.distances.start() + 1)?;
            result.push(Hop {
                grid: grid as usize,
                direction,
                distance,
            });
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejection_boundary_and_budget() {
        let mut words = [0xffff_fffc, 0xffff_fffb].into_iter();
        assert_eq!(draw(6, || words.next()), Ok(5));
        assert_eq!(draw(1, || panic!("singleton consumed a word")), Ok(0));
        let mut draws = 0;
        assert_eq!(
            draw(6, || {
                draws += 1;
                Some(u32::MAX)
            }),
            Err(Error::SamplingExhausted)
        );
        assert_eq!(draws, 128);
    }
}
