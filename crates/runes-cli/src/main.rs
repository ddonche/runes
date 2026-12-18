#![forbid(unsafe_code)]

mod settings;

use anyhow::{bail, ensure, Context, Result};
use clap::{Args, Parser, Subcommand};
use runes_core::runes;
use settings::Settings;
use std::{
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};
use tempfile::NamedTempFile;
use zeroize::Zeroizing;

const MAX_PLAINTEXT: u64 = 8 << 20;
// Core accepts up to 2^26 glyphs, each one or two UTF-8 bytes.
const MAX_CIPHERTEXT: u64 = 128 << 20;

#[derive(Parser)]
#[command(
    name = "runes",
    version,
    about = "Runes spatial cipher for text, files and pipes",
    after_help = "Try: runes keygen -o my.key\n     runes encrypt -k my.key --text GOBLIN -o note.runes\n     runes decrypt -k my.key -i note.runes"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Generate a random 32-byte shared key in a new file.
    Keygen {
        #[arg(short, long, value_name = "FILE", default_value = "runes.key")]
        output: PathBuf,
    },
    /// Encrypt bytes into one self-contained UTF-8 message.
    Encrypt {
        #[command(flatten)]
        io: Streams,
        /// Read encryption settings from a JSON file. Flags override its settings.
        #[arg(short, long, value_name = "FILE")]
        config: Option<PathBuf>,
        #[command(flatten)]
        settings: Box<Settings>,
    },
    /// Authenticate and decrypt one message. All settings come from that message.
    Decrypt {
        #[command(flatten)]
        io: Streams,
    },
}

#[derive(Args)]
struct Streams {
    /// Raw 32-byte key file created by keygen.
    #[arg(short, long, value_name = "FILE")]
    key: PathBuf,
    /// Read a file instead of stdin. Use - for stdin.
    #[arg(short, long, value_name = "FILE", conflicts_with = "text")]
    input: Option<PathBuf>,
    /// Use this exact UTF-8 string as input.
    #[arg(short, long, allow_hyphen_values = true)]
    text: Option<String>,
    /// Write a new file instead of stdout. Use - for stdout.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,
}

fn read_limited(reader: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= limit,
        "input exceeds the {limit}-byte limit"
    );
    Ok(bytes)
}

fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let file = File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    read_limited(file, limit).with_context(|| format!("cannot read {}", path.display()))
}

fn read_key(path: &Path) -> Result<Zeroizing<[u8; 32]>> {
    let mut file =
        File::open(path).with_context(|| format!("cannot open key {}", path.display()))?;
    let mut key = Zeroizing::new([0; 32]);
    file.read_exact(key.as_mut())
        .context("expected a 32-byte Runes key")?;
    ensure!(
        file.read(&mut [0])? == 0,
        "expected exactly 32 bytes in the key file"
    );
    Ok(key)
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let directory = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = NamedTempFile::new_in(directory)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

fn save(path: &Path, bytes: &[u8]) -> Result<()> {
    write_new(path, bytes)
        .with_context(|| format!("cannot create {} (choose a new filename)", path.display()))
}

impl Streams {
    fn read(&mut self, limit: u64) -> Result<Vec<u8>> {
        if let Some(text) = self.text.take() {
            ensure!(
                text.len() as u64 <= limit,
                "input exceeds the {limit}-byte limit"
            );
            return Ok(text.into_bytes());
        }
        match self.input.as_deref() {
            Some(path) if path != Path::new("-") => read_file(path, limit),
            _ => read_limited(io::stdin().lock(), limit).context("cannot read stdin"),
        }
    }

    fn write(&self, bytes: &[u8]) -> Result<()> {
        match self.output.as_deref() {
            Some(path) if path != Path::new("-") => save(path, bytes),
            _ => {
                let mut stdout = io::stdout().lock();
                stdout.write_all(bytes)?;
                stdout.flush()?;
                Ok(())
            }
        }
    }
}

fn run(command: Command) -> Result<()> {
    match command {
        Command::Keygen { output } => {
            if output == Path::new("-") {
                bail!("keygen requires a new key file");
            }
            let mut key = Zeroizing::new([0; 32]);
            getrandom::getrandom(key.as_mut())
                .map_err(|_| anyhow::anyhow!("system randomness unavailable"))?;
            save(&output, key.as_ref())?;
            eprintln!("Created {}", output.display());
            Ok(())
        }
        Command::Encrypt {
            mut io,
            config,
            settings,
        } => {
            let key = read_key(&io.key)?;
            let configuration = settings.resolve(config.as_deref())?;
            let bytes = io.read(MAX_PLAINTEXT)?;
            let message =
                runes::encrypt(&bytes, &key, &configuration).context("encryption failed")?;
            io.write(message.as_bytes())
        }
        Command::Decrypt { mut io } => {
            let key = read_key(&io.key)?;
            let message = String::from_utf8(io.read(MAX_CIPHERTEXT)?)
                .context("expected UTF-8 Runes ciphertext")?;
            let bytes =
                runes::decrypt(&message, &key).context("cannot open message with this key")?;
            io.write(&bytes)
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("runes: {error:#}");
            ExitCode::FAILURE
        }
    }
}
