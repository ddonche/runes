use super::style::*;
use anyhow::{ensure, Context, Result};
use eframe::egui::{self, *};
use rfd::FileDialog;
use runes_cli::{read_file, save};
use runes_core::runes::{Configuration, Dictionary, Movement, Pass, Sequence, Tokenization};

pub enum Action {
    Editing,
    Apply(Box<Configuration>),
    Cancel,
}

pub struct Editor {
    draft: Configuration,
    processing: bool,
    status: String,
    error: bool,
}

fn integer(ui: &mut Ui, value: &mut usize) {
    ui.add(DragValue::new(value).range(1..=1 << 23).speed(0.2));
}

fn sequence(ui: &mut Ui, name: &str, source: &mut Sequence, min: u32, max: u32) {
    ui.push_id(name, |ui| {
        ui.horizontal(|ui| {
            ui.add_sized([120., 32.], Label::new(name));
            let list_label = if name == "Starting grid" {
                "Pick one from list"
            } else {
                "Repeating list"
            };
            let selected = match source {
                Sequence::Fixed(_) => "Fixed",
                Sequence::Range(..) => "Random range",
                Sequence::Repeat(_) => list_label,
            };
            ComboBox::from_id_salt("type")
                .selected_text(selected)
                .width(149.)
                .show_ui(ui, |ui| {
                    let initial = if name == "Hop count" { 4 } else { max };
                    for (label, new) in [
                        ("Fixed", Sequence::Fixed(min)),
                        ("Random range", Sequence::Range(min, initial)),
                        (list_label, Sequence::Repeat(vec![min])),
                    ] {
                        if ui.selectable_label(selected == label, label).clicked()
                            && selected != label
                        {
                            *source = new;
                        }
                    }
                });
            let number = |ui: &mut Ui, v: &mut u32| {
                ui.add(DragValue::new(v).range(min..=max).speed(0.25));
            };
            match source {
                Sequence::Fixed(v) => number(ui, v),
                Sequence::Range(lo, hi) => {
                    number(ui, lo);
                    ui.label("to");
                    number(ui, hi);
                }
                Sequence::Repeat(list) => {
                    ScrollArea::horizontal()
                        .id_salt("sequence")
                        .max_width(255.)
                        .show(ui, |ui| {
                            for v in list.iter_mut() {
                                number(ui, v);
                            }
                        });
                    if ui
                        .small_button("+")
                        .on_hover_text("Append a value")
                        .clicked()
                    {
                        list.push(min);
                    }
                    if ui
                        .add_enabled(list.len() > 1, Button::new("−").small())
                        .on_hover_text("Remove last value")
                        .clicked()
                    {
                        list.pop();
                    }
                }
            }
        });
    });
}

fn layout_panel(ui: &mut Ui, config: &mut Configuration) {
    let layout = &mut config.layout;
    let grid_max = |c: usize, r: usize, n: usize| {
        let count = c.saturating_mul(r).saturating_mul(n);
        count.saturating_sub(1).min(u32::MAX as usize) as u32
    };
    let previous = grid_max(layout.columns, layout.rows, layout.regions);
    ui.horizontal_wrapped(|ui| {
        ui.label("Grid cells");
        integer(ui, &mut layout.width);
        ui.label("×");
        integer(ui, &mut layout.height);
        ui.separator();
        ui.label("Grids per region");
        integer(ui, &mut layout.columns);
        ui.label("×");
        integer(ui, &mut layout.rows);
        ui.separator();
        ui.label("Regions");
        integer(ui, &mut layout.regions);
    });
    let max = grid_max(layout.columns, layout.rows, layout.regions);
    if previous != max {
        if config.start == Sequence::Range(0, previous) {
            config.start = Sequence::Range(0, max);
        }
        if config.movement == Movement::Switch(Sequence::Range(0, previous)) {
            config.movement = Movement::Switch(Sequence::Range(0, max));
        }
    }
    ui.horizontal(|ui| {
        ui.label("Movement");
        let continuous = matches!(config.movement, Movement::Continuous);
        if ui
            .selectable_label(continuous, "Continuous region")
            .clicked()
        {
            config.movement = Movement::Continuous;
        }
        if ui
            .selectable_label(!continuous, "Switch grids per hop")
            .clicked()
            && continuous
        {
            config.movement = Movement::Switch(Sequence::Range(0, max));
        }
    });
    ui.separator();
    sequence(ui, "Starting grid", &mut config.start, 0, max);
    if let Movement::Switch(s) = &mut config.movement {
        sequence(ui, "Grid per hop", s, 0, max);
    }
    sequence(ui, "Hop count", &mut config.hops, 1, 1 << 26);
    sequence(ui, "Direction", &mut config.directions, 1, 8);
    sequence(ui, "Distance", &mut config.distances, 0, u32::MAX);
    ui.label(
        RichText::new(format!(
            "One starting grid per message. Choose a grid from 0 to {max}, or draw once from a range or list."
        ))
        .color(MUTED),
    );
    ui.label(
        RichText::new("1 N     2 NE     3 E     4 SE     5 S     6 SW     7 W     8 NW")
            .color(GREEN),
    );
}

fn dictionary(frame: &eframe::Frame, kind: &str) -> Result<Option<Pass>> {
    let Some(path) = FileDialog::new()
        .set_parent(frame)
        .set_title("Choose a dictionary")
        .pick_file()
    else {
        return Ok(None);
    };
    let bytes = read_file(&path, 8 << 20)?;
    let dictionary = match kind {
        "text" => Dictionary::Bytes(
            std::str::from_utf8(&bytes)
                .context("Choose a UTF-8 word list")?
                .trim_start_matches('\u{feff}')
                .lines()
                .filter(|s| !s.is_empty())
                .map(|s| s.as_bytes().to_vec())
                .collect(),
        ),
        "bytes" => Dictionary::Bytes(
            serde_json::from_slice(&bytes).context("Expected a JSON list of byte sequences")?,
        ),
        _ => Dictionary::Tokens(
            serde_json::from_slice(&bytes).context("Expected a JSON list of token sequences")?,
        ),
    };
    Ok(Some(Pass::Substitute {
        dictionary,
        selection: Tokenization::Variable,
    }))
}

fn passes_panel(ui: &mut Ui, frame: &eframe::Frame, passes: &mut Vec<Pass>) -> Result<()> {
    ui.label(
        RichText::new("Passes run from top to bottom. Remove all passes for literal bytes.")
            .color(MUTED),
    );
    let count = passes.len();
    let mut change = None;
    for (i, pass) in passes.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                match pass {
                    Pass::Substitute {
                        dictionary,
                        selection,
                    } => {
                        let description = match dictionary {
                            Dictionary::EnglishV1 => "English dictionary".into(),
                            Dictionary::Bytes(items) => {
                                format!("Custom dictionary · {} entries", items.len())
                            }
                            Dictionary::Tokens(items) => {
                                format!("Token dictionary · {} entries", items.len())
                            }
                        };
                        ui.label(description);
                        ComboBox::from_id_salt("match")
                            .width(139.)
                            .selected_text(if *selection == Tokenization::Variable {
                                "Variable"
                            } else {
                                "Longest match"
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(selection, Tokenization::Variable, "Variable");
                                ui.selectable_value(
                                    selection,
                                    Tokenization::Longest,
                                    "Longest match",
                                );
                            });
                    }
                    Pass::Representations(n) => {
                        ui.label("Representations per token");
                        ui.add(DragValue::new(n).range(1..=u32::MAX));
                    }
                    Pass::Dummies { one_in } => {
                        ui.label("Dummy insertion • 1 in");
                        ui.add(DragValue::new(one_in).range(1..=u32::MAX));
                        ui.label("tokens");
                    }
                    Pass::PadTo(n) => {
                        ui.label("Pad to a multiple of");
                        ui.add(DragValue::new(n).range(1..=1 << 23));
                        ui.label("tokens");
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Remove").clicked() {
                        change = Some((i, i));
                    }
                    if ui
                        .add_enabled(i + 1 < count, Button::new("↓"))
                        .on_hover_text("Move down")
                        .clicked()
                    {
                        change = Some((i, i + 1));
                    }
                    if ui
                        .add_enabled(i > 0, Button::new("↑"))
                        .on_hover_text("Move up")
                        .clicked()
                    {
                        change = Some((i, i - 1));
                    }
                });
            });
            ui.separator();
        });
    }
    if let Some((from, to)) = change {
        if from == to {
            passes.remove(from);
        } else {
            passes.swap(from, to);
        }
    }
    let mut import = None;
    ui.menu_button("+  Add pass", |ui| {
        for (label, pass) in [
            (
                "English dictionary",
                Pass::Substitute {
                    dictionary: Dictionary::EnglishV1,
                    selection: Tokenization::Variable,
                },
            ),
            ("Multiple representations", Pass::Representations(4)),
            ("Dummy insertion", Pass::Dummies { one_in: 8 }),
            ("Padding", Pass::PadTo(32)),
        ] {
            if ui.button(label).clicked() {
                passes.push(pass);
                ui.close_menu();
            }
        }
        ui.separator();
        for (label, kind) in [
            ("Word list (.txt)…", "text"),
            ("Byte sequences (.json)…", "bytes"),
            ("Token sequences (.json)…", "tokens"),
        ] {
            if ui.button(label).clicked() {
                import = Some(kind);
                ui.close_menu();
            }
        }
    });
    if let Some(kind) = import {
        if let Some(pass) = dictionary(frame, kind)? {
            passes.push(pass);
        }
    }
    Ok(())
}

impl Editor {
    pub fn new(config: &Configuration) -> Self {
        Self {
            draft: config.clone(),
            processing: false,
            status: String::new(),
            error: false,
        }
    }

    fn preset(&mut self, frame: &eframe::Frame, load: bool) -> Result<()> {
        let dialog = FileDialog::new()
            .set_parent(frame)
            .add_filter("Runes desktop preset", &["json"]);
        if load {
            if let Some(path) = dialog.set_title("Load a preset").pick_file() {
                let bytes = read_file(&path, 128 << 20)?;
                let config: Configuration =
                    serde_json::from_slice(&bytes).context("Choose a Runes desktop preset")?;
                config.validate()?;
                self.draft = config;
                self.status = "Preset loaded. Click Apply to use it.".into();
            }
        } else {
            self.draft.validate()?;
            if let Some(path) = dialog
                .set_title("Save settings as a preset")
                .set_file_name("Runes preset.json")
                .save_file()
            {
                let bytes = serde_json::to_vec(&self.draft)?;
                ensure!(
                    bytes.len() <= 128 << 20,
                    "This preset exceeds the file limit."
                );
                save(&path, &bytes)?;
                self.status = "Preset saved.".into();
            }
        }
        self.error = false;
        Ok(())
    }

    fn report(&mut self, result: Result<()>) {
        if let Err(error) = result {
            self.status = format!("{error:#}");
            self.error = true;
        }
    }

    fn controls(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        ui.set_width(690.);
        ui.horizontal(|ui| {
            ui.heading("Advanced settings");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                for (label, load) in [("Save preset…", false), ("Load preset…", true)] {
                    if ui.button(label).clicked() {
                        let result = self.preset(frame, load);
                        self.report(result);
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.processing, false, "Grids & movement");
            ui.selectable_value(&mut self.processing, true, "Preprocessing");
        });
        ui.separator();
        let height = (ui.ctx().screen_rect().height() - 280.).clamp(175., 367.);
        ScrollArea::vertical()
            .id_salt(self.processing)
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.processing {
                    let result = passes_panel(ui, frame, &mut self.draft.passes);
                    self.report(result);
                } else {
                    layout_panel(ui, &mut self.draft);
                }
            });
        ui.separator();
        let color = if self.error { RED } else { GREEN };
        ui.add(Label::new(RichText::new(&self.status).color(color)).truncate())
            .on_hover_text(&self.status);
    }

    fn apply(&mut self) -> Action {
        use runes_core::Error;
        let message = match self.draft.validate() {
            Ok(()) => return Action::Apply(Box::new(self.draft.clone())),
            Err(Error::InvalidGrid) => "Each grid must contain at least two cells.",
            Err(Error::ResourceLimit) => {
                "Reduce the grid size, region count or pass settings to fit Core limits."
            }
            Err(_) => "Check range order, pass order, token IDs and duplicate dictionary entries.",
        };
        self.error = true;
        self.status = message.into();
        Action::Editing
    }

    pub fn show(&mut self, ctx: &egui::Context, frame: &eframe::Frame) -> Action {
        let mut action = Action::Editing;
        let panel = Frame::new().fill(WHITE).corner_radius(16).inner_margin(24);
        let response = Modal::new(Id::new("settings"))
            .frame(panel)
            .show(ctx, |ui| {
                self.controls(ui, frame);
                ui.horizontal(|ui| {
                    if ui.button("Restore defaults").clicked() {
                        *self = Self::new(&Configuration::default());
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let apply =
                            Button::new(RichText::new("Apply settings").color(WHITE)).fill(GREEN);
                        if ui.add(apply).clicked() {
                            action = self.apply();
                        }
                        if ui.button("Cancel").clicked() {
                            action = Action::Cancel;
                        }
                    });
                });
            });
        if response.should_close() {
            Action::Cancel
        } else {
            action
        }
    }
}
