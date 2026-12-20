use crate::read_file;
use anyhow::{bail, ensure, Context, Result};
use clap::Args;
use runes_core::runes::{
    Configuration, Dictionary, Interpretation, Movement, NamedSource, Pass, Sequence, Tokenization,
};
use serde::Deserialize;
use std::path::Path;

const MAX_SETTINGS: u64 = 8 << 20;

#[derive(Args, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[command(next_help_heading = "Encryption settings")]
pub(crate) struct Settings {
    /// Reusable NAME=SEQ, e.g. steps=1,2,5 or rolls=1..8. Bind with @NAME:literal or @NAME:INPUT=OUTPUT,...
    #[arg(long = "source", value_name = "NAME=SEQ")]
    sources: Vec<String>,
    /// Cells per grid, e.g. 9x9.
    #[arg(long, value_name = "WIDTHxHEIGHT")]
    grid: Option<String>,
    /// Grids per continuous region, e.g. 3x3.
    #[arg(long, value_name = "COLSxROWS")]
    region: Option<String>,
    /// Number of regions.
    #[arg(long)]
    regions: Option<usize>,
    /// Starting grid per symbol. Auto shuffles grids 1..N once and cycles. Lists repeat.
    #[arg(long, value_name = "SEQ")]
    start: Option<String>,
    /// Switch grids per hop using a sequence or auto. Use off for continuous flanking.
    #[arg(long, value_name = "SEQ")]
    switch: Option<String>,
    /// Hops per symbol. Use a fixed value, 1..4, 7,3,4,1,2 or shuffle:7,3,4,1,2.
    #[arg(long, value_name = "SEQ")]
    hops: Option<String>,
    /// Direction per hop, e.g. N,NE,E,SE,S,SW,W,NW or 1..8.
    #[arg(long, value_name = "SEQ")]
    directions: Option<String>,
    /// Steps per hop, e.g. 1,17,2,5,500. Zero is allowed.
    #[arg(long, value_name = "SEQ")]
    distances: Option<String>,
    /// Repeat in order. Replaces default passes. Choices: english, dict:FILE, bytes:FILE,
    /// tokens:FILE, representations:N, dummies:N, pad:N or none. Add -longest to a
    /// dictionary name for longest matching, e.g. dict-longest:words.txt.
    #[arg(long = "pass", value_name = "SPEC")]
    passes: Vec<String>,
}

fn dimensions(value: &str) -> Result<(usize, usize)> {
    let (x, y) = value
        .split_once(['x', 'X'])
        .context("expected two dimensions such as 9x9")?;
    let pair = (x.parse()?, y.parse()?);
    ensure!(pair.0 > 0 && pair.1 > 0, "dimensions must be positive");
    Ok(pair)
}

fn sequence(value: &str, field: &str, min: u32, max: u32) -> Result<Sequence> {
    if let Some(binding) = value.strip_prefix('@') {
        ensure!(
            field != "source",
            "A source cannot reference another source"
        );
        let (name, rule) = binding
            .split_once(':')
            .context("Specify @name:literal or @name:input=output,...")?;
        let rule = if rule == "literal" {
            Interpretation::Literal
        } else {
            Interpretation::Replace(runes_cli::parse_replacements(rule)?)
        };
        return Ok(Sequence::Named {
            name: name.to_owned(),
            rule,
        });
    }
    let number = |s: &str| -> Result<u32> {
        let s = s.trim();
        let compass = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
        let id = if field == "directions" {
            compass.iter().position(|name| name.eq_ignore_ascii_case(s))
        } else {
            None
        };
        let n = match id {
            Some(index) => index as u32 + 1,
            None => s
                .parse()
                .with_context(|| format!("invalid {field} sequence"))?,
        };
        ensure!(
            (min..=max).contains(&n),
            "{field} must be within {min}..{max}"
        );
        Ok(n)
    };
    if let Some(list) = value.strip_prefix("shuffle:") {
        Ok(Sequence::Shuffle(
            list.split(',').map(number).collect::<Result<_>>()?,
        ))
    } else if let Some((lo, hi)) = value.split_once("..") {
        let (lo, hi) = (number(lo)?, number(hi)?);
        ensure!(lo <= hi, "reversed range for {field}");
        Ok(Sequence::Range(lo, hi))
    } else if value.contains(',') {
        Ok(Sequence::Repeat(
            value.split(',').map(number).collect::<Result<_>>()?,
        ))
    } else {
        Ok(Sequence::Fixed(number(value)?))
    }
}

fn grid_sequence(value: &str, field: &str, last: u32) -> Result<Sequence> {
    if value == "shuffle" || (value == "auto" && field == "start") {
        Ok(Sequence::ShuffledGrids)
    } else if value == "auto" {
        Ok(Sequence::Range(1, last))
    } else if let Some(list) = runes_cli::compact_grid_list(value, last) {
        Ok(Sequence::Repeat(list))
    } else {
        sequence(value, field, 1, last)
    }
}

fn parse_pass(spec: &str, base: &Path) -> Result<Pass> {
    // Split once to preserve Windows drive letters inside paths.
    let (name, argument) = spec.split_once(':').unwrap_or((spec, ""));
    let count = || -> Result<u32> {
        let n = argument
            .parse()
            .context("expected a positive pass parameter")?;
        ensure!(n > 0, "pass parameter must be positive");
        Ok(n)
    };
    match name {
        "representations" => return Ok(Pass::Representations(count()?)),
        "dummies" => return Ok(Pass::Dummies { one_in: count()? }),
        "pad" => return Ok(Pass::PadTo(count()?)),
        _ => {}
    }
    let (kind, selection) = match name.strip_suffix("-longest") {
        Some(kind) => (kind, Tokenization::Longest),
        None => (name, Tokenization::Variable),
    };
    let dictionary = match kind {
        "english" if !spec.contains(':') => Dictionary::EnglishV1,
        "dict" | "bytes" | "tokens" => {
            ensure!(!argument.is_empty(), "missing dictionary path");
            let bytes = read_file(&base.join(argument), MAX_SETTINGS)?;
            match kind {
                "bytes" => Dictionary::Bytes(serde_json::from_slice(&bytes)?),
                "tokens" => Dictionary::Tokens(serde_json::from_slice(&bytes)?),
                _ => {
                    let text =
                        std::str::from_utf8(&bytes).context("expected a UTF-8 dictionary")?;
                    let entries = text
                        .trim_start_matches('\u{feff}')
                        .lines()
                        .filter(|line| !line.is_empty())
                        .map(|line| line.as_bytes().to_vec())
                        .collect();
                    Dictionary::Bytes(entries)
                }
            }
        }
        _ => bail!("unknown pass (use encrypt --help for choices)"),
    };
    Ok(Pass::Substitute {
        dictionary,
        selection,
    })
}

impl Settings {
    pub(crate) fn resolve(self, file: Option<&Path>) -> Result<Configuration> {
        let saved: Self = if let Some(path) = file {
            let bytes = read_file(path, MAX_SETTINGS)?;
            serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes))
                .with_context(|| format!("invalid settings in {}", path.display()))?
        } else {
            Self::default()
        };
        let mut config = Configuration::default();
        let sources = if self.sources.is_empty() {
            saved.sources
        } else {
            self.sources
        };
        for declaration in sources {
            let (name, spec) = declaration
                .split_once('=')
                .context("Expected --source NAME=SEQ")?;
            ensure!(!name.contains(':'), "Source name cannot contain a colon");
            let values = if let Some(digits) = spec.strip_prefix("digits:") {
                ensure!(
                    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()),
                    "Expected decimal digits"
                );
                Sequence::Repeat(digits.bytes().map(|b| u32::from(b - b'0')).collect())
            } else {
                sequence(spec, "source", 0, u32::MAX)?
            };
            config.sources.push(NamedSource {
                name: name.to_owned(),
                values,
            });
        }
        let layout = &mut config.layout;
        if let Some(grid) = self.grid.or(saved.grid) {
            (layout.width, layout.height) = dimensions(&grid).context("invalid grid")?;
        }
        if let Some(region) = self.region.or(saved.region) {
            (layout.columns, layout.rows) = dimensions(&region).context("invalid region")?;
        }
        if let Some(regions) = self.regions.or(saved.regions) {
            layout.regions = regions;
        }
        let last = layout
            .columns
            .checked_mul(layout.rows)
            .and_then(|n| n.checked_mul(layout.regions))
            .filter(|&n| n > 0)
            .and_then(|n| u32::try_from(n).ok())
            .context("invalid number of grids")?;
        config.start = grid_sequence(
            self.start.or(saved.start).as_deref().unwrap_or("auto"),
            "start",
            last,
        )?;
        if let Some(selection) = self.switch.or(saved.switch) {
            if selection != "off" {
                config.movement = Movement::Switch(grid_sequence(&selection, "switch", last)?);
            }
        }
        if let Some(hops) = self.hops.or(saved.hops) {
            config.hops = sequence(&hops, "hops", 1, u32::MAX)?;
        }
        if let Some(directions) = self.directions.or(saved.directions) {
            config.directions = sequence(&directions, "directions", 1, 8)?;
        }
        if let Some(distances) = self.distances.or(saved.distances) {
            config.distances = sequence(&distances, "distances", 0, u32::MAX)?;
        }
        let (passes, base) = if self.passes.is_empty() {
            (
                saved.passes,
                file.and_then(Path::parent).unwrap_or(Path::new(".")),
            )
        } else {
            (self.passes, Path::new("."))
        };
        if passes == ["none"] {
            config.passes.clear();
        } else if !passes.is_empty() {
            config.passes = passes
                .iter()
                .enumerate()
                .map(|(i, spec)| {
                    parse_pass(spec, base)
                        .with_context(|| format!("invalid preprocessing pass {}", i + 1))
                })
                .collect::<Result<_>>()?;
        }
        config.validate_sequences().map_err(anyhow::Error::msg)?;
        Ok(config)
    }
}
