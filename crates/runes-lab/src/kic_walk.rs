//! Local stdin bridge for the Lab notation resolver. No keys or paths in argv.
use runes_core::{
    decode_bytes, encode_bytes, Direction, Error, Grid, GridBank, Hop, Symbol, MAX_GRIDS, MAX_HOPS,
};
use std::io::{self, Read, Write};

fn byte(input: &mut impl Read) -> io::Result<u8> {
    let mut value = [0];
    input.read_exact(&mut value)?;
    Ok(value[0])
}

fn word(input: &mut impl Read) -> io::Result<u32> {
    let mut value = [0; 4];
    input.read_exact(&mut value)?;
    Ok(u32::from_le_bytes(value))
}

pub(super) fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = io::stdin().lock();
    let (inverse, raw_digits) = match byte(&mut input)? {
        0 => (false, false),
        1 => (true, false),
        2 => (false, true),
        3 => (true, true),
        _ => return Err(Error::InvalidConfiguration.into()),
    };
    let grid_count = usize::from(byte(&mut input)?);
    let count = word(&mut input)? as usize;
    if !(1..=MAX_GRIDS).contains(&grid_count) || count > 1 << 20 || !count.is_multiple_of(2) {
        return Err(Error::InvalidConfiguration.into());
    }
    let mut grids = Vec::new();
    for _ in 0..grid_count {
        let mut seed = [0; 32];
        input.read_exact(&mut seed)?;
        grids.push(Grid::from_seed(&seed, 0)?);
    }
    let bank = GridBank::new(grids.clone())?;
    let mut data = vec![
        0;
        if inverse || raw_digits {
            count
        } else {
            count / 2
        }
    ];
    input.read_exact(&mut data)?;
    let mut symbols = if inverse {
        Vec::with_capacity(count)
    } else if raw_digits {
        data.iter()
            .copied()
            .map(Symbol::from_id)
            .collect::<Result<_, _>>()?
    } else {
        encode_bytes(&data)?
    };
    let mut cells = Vec::new();
    let mut path = Vec::with_capacity(MAX_HOPS);
    for i in 0..count {
        let hops = usize::from(byte(&mut input)?);
        if !(1..=MAX_HOPS).contains(&hops) {
            return Err(Error::InvalidHopCount.into());
        }
        path.clear();
        let mut end_grid = 0;
        for _ in 0..hops {
            end_grid = usize::from(byte(&mut input)?);
            if end_grid >= grid_count {
                return Err(Error::InvalidGridIndex.into());
            }
            let direction = *Direction::ALL
                .get(usize::from(byte(&mut input)?))
                .ok_or(Error::InvalidDirectionMask)?;
            let distance = word(&mut input)?;
            // RINS zero consumes a grid selection but preserves the carried ID.
            if distance != 0 {
                path.push(Hop {
                    grid: end_grid,
                    direction,
                    distance,
                });
            }
        }
        let grid = grids[end_grid].cells();
        if inverse {
            let id = *grid.get(usize::from(data[i])).ok_or(Error::InvalidId)?;
            let end = Symbol::from_id(id)?;
            symbols.push(if path.is_empty() {
                end
            } else {
                bank.inverse(end, &path)?
            });
        } else {
            let start = symbols[i];
            let end = if path.is_empty() {
                start
            } else {
                bank.forward(start, &path)?
            };
            let cell = grid
                .iter()
                .position(|&id| id == end.id())
                .ok_or(Error::InvalidId)?;
            cells.push(cell as u8);
        }
    }
    if input.read(&mut [0])? != 0 {
        return Err(Error::InvalidConfiguration.into());
    }
    let output = if inverse && raw_digits {
        symbols.into_iter().map(Symbol::id).collect()
    } else if inverse {
        decode_bytes(&symbols)?
    } else {
        cells
    };
    io::stdout().lock().write_all(&output)?;
    Ok(())
}
