#![windows_subsystem = "windows"]
#![forbid(unsafe_code)]

mod settings;
mod style;
#[cfg(test)]
mod tests;
mod workspace;

use anyhow::{bail, ensure, Context, Result};
use eframe::egui::{self, ColorImage, TextureHandle};
use rfd::FileDialog;
use runes_cli::{generate_key, read_file, read_key, save, MAX_CIPHERTEXT, MAX_PLAINTEXT};
use runes_core::runes::{self, Configuration};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
};
use zeroize::Zeroizing;

const MARK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mark.rgba"));

fn main() {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1030., 690.])
            .with_min_inner_size([830., 550.])
            .with_drag_and_drop(true)
            .with_icon(egui::IconData {
                rgba: MARK.to_vec(),
                width: 64,
                height: 64,
            }),
        centered: true,
        ..Default::default()
    };
    if let Err(error) = eframe::run_native(
        "Runes",
        options,
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    ) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Runes could not start")
            .set_description(error.to_string())
            .show();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Text,
    Files,
}

enum Input {
    Text(String),
    File {
        source: PathBuf,
        destination: PathBuf,
    },
}
enum Output {
    Text(String),
    File(PathBuf),
}

fn transform(
    input: Input,
    key: &[u8; 32],
    encrypt: bool,
    config: &Configuration,
) -> Result<Output> {
    let (bytes, destination) = match input {
        Input::Text(s) => (s.into_bytes(), None),
        Input::File {
            source,
            destination,
        } => {
            let limit = if encrypt {
                MAX_PLAINTEXT
            } else {
                MAX_CIPHERTEXT
            };
            (read_file(&source, limit)?, Some(destination))
        }
    };
    let transformed = if encrypt {
        runes::encrypt(&bytes, key, config)
            .context("Cannot encrypt. Check the file size and settings")?
            .into_bytes()
    } else {
        let message =
            std::str::from_utf8(&bytes).context("Choose a Runes ciphertext file to decrypt")?;
        runes::decrypt(message, key)
            .context("Cannot decrypt. Check the selected key and the complete ciphertext")?
    };
    if let Some(path) = destination {
        save(&path, &transformed)?;
        Ok(Output::File(path))
    } else {
        Ok(Output::Text(String::from_utf8(transformed).context(
            "Binary content detected. Use Files to save the original bytes",
        )?))
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

struct Secret {
    path: PathBuf,
    bytes: Zeroizing<[u8; 32]>,
}

struct App {
    logo: TextureHandle,
    page: Page,
    encrypt: bool,
    other_page_encrypt: bool,
    keys: Vec<Secret>,
    active: Option<usize>,
    input: String,
    output: Option<String>,
    file: Option<PathBuf>,
    config: Configuration,
    advanced: Option<settings::Editor>,
    status: String,
    error: bool,
    job: Option<Receiver<Result<Output>>>,
}

impl App {
    fn new(ctx: &egui::Context) -> Self {
        style::install(ctx);
        Self {
            logo: ctx.load_texture(
                "Runes",
                ColorImage::from_rgba_unmultiplied([64, 64], MARK),
                Default::default(),
            ),
            page: Page::Text,
            encrypt: true,
            other_page_encrypt: true,
            keys: vec![],
            active: None,
            input: String::new(),
            output: None,
            file: None,
            config: Configuration::default(),
            advanced: None,
            status: "Generate or import a key to get started.".into(),
            error: false,
            job: None,
        }
    }

    fn note(&mut self, message: impl Into<String>) {
        self.status = message.into();
        self.error = false;
    }

    fn switch_page(&mut self, page: Page) {
        if self.page != page {
            std::mem::swap(&mut self.encrypt, &mut self.other_page_encrypt);
            self.page = page;
            self.note(if self.active.is_none() {
                "Generate or import a key to get started."
            } else if page == Page::Files && self.file.is_none() {
                "Choose a file or drop it here."
            } else {
                "Ready."
            });
        }
    }

    fn report(&mut self, result: Result<()>) {
        if let Err(error) = result {
            self.status = format!("{error:#}");
            self.error = true;
        }
    }

    fn select_key(&mut self, path: PathBuf, bytes: Zeroizing<[u8; 32]>) {
        self.keys.retain(|key| key.path != path);
        self.active = Some(self.keys.len());
        self.keys.push(Secret { path, bytes });
        self.note("Key selected. Ready to use.");
    }

    fn import_key(&mut self, frame: &eframe::Frame) -> Result<()> {
        let dialog = FileDialog::new()
            .set_parent(frame)
            .set_title("Open a Runes key")
            .add_filter("Runes keys", &["key"])
            .add_filter("All files", &["*"]);
        if let Some(path) = dialog.pick_file() {
            let key = read_key(&path)?;
            self.select_key(path, key);
        }
        Ok(())
    }

    fn save_key(&mut self, frame: &eframe::Frame, new: bool) -> Result<()> {
        let title = if new {
            "Save a new secret key"
        } else {
            "Save a copy of the selected key"
        };
        let dialog = FileDialog::new()
            .set_parent(frame)
            .set_title(title)
            .add_filter("Runes keys", &["key"])
            .set_file_name("Runes.key");
        if let Some(path) = dialog.save_file() {
            let key = if new {
                generate_key()?
            } else {
                self.keys[self.active.context("Select a key first")?]
                    .bytes
                    .clone()
            };
            save(&path, key.as_ref())?;
            self.select_key(path, key);
            self.note("Key saved and selected. Keep this file private.");
        }
        Ok(())
    }

    fn choose_file(&mut self, path: PathBuf) -> Result<()> {
        ensure!(path.is_file(), "Choose a single file instead of a folder.");
        self.switch_page(Page::Files);
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("runes"))
        {
            self.encrypt = false;
        }
        self.file = Some(path);
        self.note(if self.active.is_none() {
            "Generate or import a key to get started."
        } else if self.encrypt {
            "File selected. Ready to encrypt."
        } else {
            "File selected. Ready to decrypt."
        });
        Ok(())
    }

    fn begin(&mut self, ctx: &egui::Context, frame: &eframe::Frame) -> Result<()> {
        let selected = self.active.context("Generate or import a key first.")?;
        let key = self.keys[selected].bytes.clone();
        let encrypt = self.encrypt;
        let input = match self.page {
            Page::Text => {
                ensure!(!self.input.is_empty(), "Type or paste some text first.");
                self.output = None;
                Input::Text(self.input.clone())
            }
            Page::Files => {
                let source = self
                    .file
                    .clone()
                    .context("Choose a file or drop one into the window.")?;
                if self.keys.iter().any(|k| k.path == source) {
                    bail!("Choose a data file. This is an open key file.");
                }
                let suggestion = if encrypt {
                    format!("{}.runes", name(&source))
                } else if source
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("runes"))
                {
                    format!(
                        "Recovered-{}",
                        source.file_stem().unwrap_or_default().to_string_lossy()
                    )
                } else {
                    format!("Recovered-{}", name(&source))
                };
                let dialog = FileDialog::new()
                    .set_parent(frame)
                    .set_file_name(suggestion)
                    .set_title(if encrypt {
                        "Save encrypted file"
                    } else {
                        "Save recovered file"
                    });
                let Some(destination) = dialog.save_file() else {
                    return Ok(());
                };
                ensure!(
                    !destination.exists(),
                    "Choose a new output filename. The selected file already exists."
                );
                Input::File {
                    source,
                    destination,
                }
            }
        };
        let config = self.config.clone();
        let (tx, rx) = mpsc::channel();
        let repaint = ctx.clone();
        std::thread::Builder::new()
            .name("Runes processing".into())
            .spawn(move || {
                let _ = tx.send(transform(input, &key, encrypt, &config));
                repaint.request_repaint();
            })?;
        self.job = Some(rx);
        self.note(if encrypt {
            "Encrypting…"
        } else {
            "Decrypting…"
        });
        Ok(())
    }

    fn check_job(&mut self) {
        let Some(rx) = &self.job else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err(anyhow::anyhow!("Processing stopped. Try again."))
            }
        };
        self.job = None;
        match result {
            Ok(Output::Text(text)) => {
                self.output = Some(text);
                self.note(if self.encrypt {
                    "Text encrypted. Your ciphertext is ready."
                } else {
                    "Message authenticated and decrypted."
                });
            }
            Ok(Output::File(path)) => self.note(format!("Saved to {}", path.display())),
            Err(error) => self.report(Err(error)),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.check_job();
        if self.job.is_none() && self.advanced.is_none() {
            let dropped = ctx.input(|i| i.raw.dropped_files.clone());
            if !dropped.is_empty() {
                let result = match dropped.as_slice() {
                    [file] => file
                        .path
                        .clone()
                        .context("Drop a local file here.")
                        .and_then(|p| self.choose_file(p)),
                    _ => Err(anyhow::anyhow!("Drop one file at a time.")),
                };
                self.report(result);
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(style::BG))
            .show(ctx, |ui| {
                self.workspace(ui, frame);
            });
        if let Some(editor) = &mut self.advanced {
            match editor.show(ctx, frame) {
                settings::Action::Apply(config) => {
                    self.config = *config;
                    self.advanced = None;
                    self.note("Settings applied to future encryptions.");
                }
                settings::Action::Cancel => self.advanced = None,
                settings::Action::Editing => {}
            }
        }
    }
}
