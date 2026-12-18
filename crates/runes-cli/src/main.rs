#![forbid(unsafe_code)]

mod settings;

use anyhow::{bail, ensure, Context, Result};
use clap::{Args, Parser, Subcommand};
use runes_cli::{
    generate_key, read_file, read_key, read_limited, save, MAX_CIPHERTEXT, MAX_PLAINTEXT,
};
use runes_core::runes;
use settings::Settings;
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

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
            let key = generate_key()?;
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
