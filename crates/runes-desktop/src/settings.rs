use super::style::*;
use anyhow::{ensure, Context, Result};
use eframe::egui::{self, *};
use rfd::FileDialog;
use runes_cli::{read_file, save};
use runes_core::runes::{
    Configuration, Dictionary, Interpretation, Movement, NamedSource, Pass, Sequence, Tokenization,
};

#[derive(serde::Serialize, serde::Deserialize)]
struct Preset<T> {
    grid_base: u8,
    configuration: T,
}

pub(super) fn encode_preset(config: &Configuration) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&Preset {
        grid_base: 1,
        configuration: config,
    })?)
}

pub(super) fn decode_preset(bytes: &[u8]) -> Result<Configuration> {
    let config = if let Ok(preset) = serde_json::from_slice::<Preset<Configuration>>(bytes) {
        ensure!(
            preset.grid_base == 1,
            "Unsupported grid numbering in preset."
        );
        preset.configuration
    } else {
        let old: Configuration =
            serde_json::from_slice(bytes).context("Choose a Runes desktop preset")?;
        old.from_zero_based_grids()?
    };
    config.validate_sequences().map_err(anyhow::Error::msg)?;
    config.validate()?;
    Ok(config)
}

pub enum Action {
    Editing,
    Apply(Box<Configuration>),
    Cancel,
}

pub struct Editor {
    draft: Configuration,
    lists: ListEdits,
    processing: bool,
    status: String,
    error: bool,
}

fn integer(ui: &mut Ui, value: &mut usize) {
    ui.add(DragValue::new(value).range(1..=1 << 23).speed(0.2));
}

type ListEdits = std::collections::HashMap<String, String>;

#[test]
fn pasted_cycles_retain_order_and_bounds() {
    assert_eq!(parse_list("123456789", true, 1, 9), Some((1..=9).collect()));
    assert_eq!(
        parse_list("7, 3,9,1,5,8,2,6,4", true, 1, 9),
        Some(vec![7, 3, 9, 1, 5, 8, 2, 6, 4])
    );
    assert_eq!(
        parse_list("17, 500, 0", false, 0, u32::MAX),
        Some(vec![17, 500, 0])
    );
    assert_eq!(parse_list("1,0", true, 1, 9), None);
    assert_eq!(parse_list("1,", true, 1, 9), None);
}

fn parse_list(text: &str, grid: bool, min: u32, max: u32) -> Option<Vec<u32>> {
    if grid {
        if let Some(values) = runes_cli::compact_grid_list(text, max) {
            return Some(values);
        }
    }
    text.split(',')
        .map(|s| {
            s.trim()
                .parse::<u32>()
                .ok()
                .filter(|v| (min..=max).contains(v))
        })
        .collect()
}

fn sequence(
    ui: &mut Ui,
    lists: &mut ListEdits,
    name: &str,
    source: &mut Sequence,
    min: u32,
    max: u32,
    sources: &[NamedSource],
) {
    ui.push_id(name, |ui| {
        ui.horizontal(|ui| {
            ui.add_sized([120., 32.], Label::new(name));
            let grid_selector = matches!(name, "Starting grid" | "Grid per hop");
            let selected = match source {
                Sequence::Fixed(_) => "Fixed",
                Sequence::Range(..) => "Random range",
                Sequence::Repeat(_) => "Repeating list",
                Sequence::Shuffle(_) => "Shuffled list",
                Sequence::ShuffledGrids => "Shuffle all grids",
                Sequence::Named { .. } => "Named sequence",
            };
            ComboBox::from_id_salt("type")
                .selected_text(selected)
                .width(149.)
                .show_ui(ui, |ui| {
                    let initial = if name == "Hop count" { 4 } else { max };
                    for label in [
                        "Fixed",
                        "Random range",
                        "Repeating list",
                        "Shuffled list",
                        "Shuffle all grids",
                        "Named sequence",
                    ] {
                        if label == "Named sequence" && sources.is_empty() {
                            continue;
                        }
                        if label == "Shuffle all grids" && !grid_selector {
                            continue;
                        }
                        if ui.selectable_label(selected == label, label).clicked()
                            && selected != label
                        {
                            lists.remove(&format!("rules/{name}"));
                            if !matches!(source, Sequence::Repeat(_) | Sequence::Shuffle(_)) {
                                lists.remove(name);
                            }
                            *source = match label {
                                "Fixed" => Sequence::Fixed(min),
                                "Random range" => Sequence::Range(min, initial),
                                "Shuffle all grids" => Sequence::ShuffledGrids,
                                "Named sequence" => Sequence::Named {
                                    name: sources[0].name.clone(),
                                    rule: Interpretation::Literal,
                                },
                                _ => {
                                    let list = match source {
                                        Sequence::Shuffle(list) | Sequence::Repeat(list) => {
                                            std::mem::take(list)
                                        }
                                        Sequence::ShuffledGrids if max <= 9 => (1..=max).collect(),
                                        _ => vec![min],
                                    };
                                    if label == "Shuffled list" {
                                        Sequence::Shuffle(list)
                                    } else {
                                        Sequence::Repeat(list)
                                    }
                                }
                            };
                        }
                    }
                });
            let number = |ui: &mut Ui, v: &mut u32| {
                ui.add(DragValue::new(v).range(min..=max).speed(0.25));
            };
            match source {
                Sequence::Named {
                    name: selected,
                    rule,
                } => {
                    ComboBox::from_id_salt("binding")
                        .selected_text(selected.as_str())
                        .width(135.)
                        .show_ui(ui, |ui| {
                            for entry in sources {
                                ui.selectable_value(selected, entry.name.clone(), &entry.name);
                            }
                        });
                    if !sources.iter().any(|s| s.name == *selected) {
                        ui.colored_label(RED, "Missing source");
                    }
                    let literal = *rule == Interpretation::Literal;
                    if ui.selectable_label(literal, "Literal").clicked() {
                        *rule = Interpretation::Literal;
                        lists.remove(&format!("rules/{name}"));
                    }
                    if ui.selectable_label(!literal, "Replace").clicked() && literal {
                        *rule = Interpretation::Replace(vec![]);
                    }
                }
                Sequence::ShuffledGrids => {
                    ui.label(format!("1–{max}  ·  shuffle once, then repeat"));
                }
                Sequence::Fixed(v) => number(ui, v),
                Sequence::Range(lo, hi) => {
                    number(ui, lo);
                    ui.label("to");
                    number(ui, hi);
                }
                Sequence::Repeat(list) | Sequence::Shuffle(list) => {
                    let text = lists.entry(name.to_owned()).or_insert_with(|| {
                        list.iter()
                            .map(u32::to_string)
                            .collect::<Vec<_>>()
                            .join(", ")
                    });
                    let field = ui.add_sized(
                        [264., 32.],
                        TextEdit::singleline(text).hint_text("Comma-separated numbers"),
                    );
                    if field.changed() {
                        // Invalid drafts must fail validation instead of applying stale values.
                        *list = parse_list(text, grid_selector, min, max).unwrap_or_default();
                    }
                    if name.starts_with("Source ")
                        && text.len() > 1
                        && text.bytes().all(|b| b.is_ascii_digit())
                    {
                        if ui.button("Split digits").clicked() {
                            *list = text.bytes().map(|b| u32::from(b - b'0')).collect();
                            *text = list
                                .iter()
                                .map(u32::to_string)
                                .collect::<Vec<_>>()
                                .join(",");
                        }
                        return;
                    }
                    if list.is_empty() || list.iter().any(|v| !(min..=max).contains(v)) {
                        ui.colored_label(RED, "Invalid list").on_hover_text(format!(
                            "Use comma-separated numbers from {min} to {max}."
                        ));
                    } else {
                        ui.label(format!("{} values", list.len()));
                    }
                }
            }
        });
        if let Sequence::Named {
            rule: Interpretation::Replace(pairs),
            ..
        } = source
        {
            ui.horizontal(|ui| {
                ui.label("Replace values");
                let text = lists.entry(format!("rules/{name}")).or_insert_with(|| {
                    pairs
                        .iter()
                        .map(|(x, y)| format!("{x}={y}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                });
                if ui
                    .add_sized(
                        [235., 28.],
                        TextEdit::singleline(text).hint_text("input=output, …"),
                    )
                    .changed()
                {
                    *pairs = runes_cli::parse_replacements(text).unwrap_or_default();
                }
                if pairs.is_empty() {
                    ui.colored_label(RED, "Enter input=output pairs");
                } else {
                    ui.label("Other values stay literal.");
                }
            });
        }
    });
}

fn source_panel(ui: &mut Ui, config: &mut Configuration, lists: &mut ListEdits) {
    let mut remove = None;
    let mut rename = None;
    ui.label(
        "Define a sequence once, then choose Named sequence below. Use commas between values.",
    );
    for (i, source) in config.sources.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                ui.label("Name");
                let old = source.name.clone();
                if ui
                    .add_sized([190., 28.], TextEdit::singleline(&mut source.name))
                    .changed()
                {
                    rename = Some((i, old, source.name.clone()));
                }
                if ui.button("Remove").clicked() {
                    remove = Some(i);
                }
            });
            sequence(
                ui,
                lists,
                &format!("Source {}", i + 1),
                &mut source.values,
                0,
                u32::MAX,
                &[],
            );
        });
    }
    if let Some((index, old, new)) = rename {
        if config
            .sources
            .iter()
            .enumerate()
            .any(|(i, s)| i != index && s.name == new)
        {
            config.sources[index].name = old;
            ui.colored_label(RED, "That name is already in use.");
            return;
        }
        let update = |s: &mut Sequence| {
            if let Sequence::Named { name, .. } = s {
                if *name == old {
                    name.clone_from(&new);
                }
            }
        };
        for seq in [
            &mut config.start,
            &mut config.hops,
            &mut config.directions,
            &mut config.distances,
        ] {
            update(seq);
        }
        if let Movement::Switch(seq) = &mut config.movement {
            update(seq);
        }
    }
    if let Some(i) = remove {
        config.sources.remove(i);
        lists.retain(|key, _| !key.starts_with("Source "));
    }
    if ui.button("+ Add sequence").clicked() {
        let mut n = config.sources.len() + 1;
        while config
            .sources
            .iter()
            .any(|s| s.name == format!("source{n}"))
        {
            n += 1;
        }
        config.sources.push(NamedSource {
            name: format!("source{n}"),
            values: Sequence::Repeat(vec![]),
        });
    }
}

fn layout_panel(ui: &mut Ui, config: &mut Configuration, lists: &mut ListEdits) {
    let layout = &mut config.layout;
    let grid_max = |c: usize, r: usize, n: usize| {
        let count = c.saturating_mul(r).saturating_mul(n);
        count.min(u32::MAX as usize) as u32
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
        for name in ["Starting grid", "Grid per hop"] {
            if lists
                .get(name)
                .is_some_and(|s| runes_cli::compact_grid_list(s, previous).is_some())
            {
                lists.remove(name);
            }
        }
        if config.start == Sequence::Range(1, previous) {
            config.start = Sequence::Range(1, max);
        }
        if config.movement == Movement::Switch(Sequence::Range(1, previous)) {
            config.movement = Movement::Switch(Sequence::Range(1, max));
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
            config.movement = Movement::Switch(Sequence::Range(1, max));
        }
    });
    ui.separator();
    CollapsingHeader::new(format!("Named sequences ({})", config.sources.len()))
        .id_salt("source-editor")
        .show(ui, |ui| source_panel(ui, config, lists));
    sequence(
        ui,
        lists,
        "Starting grid",
        &mut config.start,
        1,
        max,
        &config.sources,
    );
    if let Movement::Switch(s) = &mut config.movement {
        sequence(ui, lists, "Grid per hop", s, 1, max, &config.sources);
    }
    sequence(
        ui,
        lists,
        "Hop count",
        &mut config.hops,
        1,
        1 << 26,
        &config.sources,
    );
    sequence(
        ui,
        lists,
        "Direction",
        &mut config.directions,
        1,
        8,
        &config.sources,
    );
    sequence(
        ui,
        lists,
        "Distance",
        &mut config.distances,
        0,
        u32::MAX,
        &config.sources,
    );
    ui.label(
        RichText::new(format!(
            "Grids 1–{max}. Starting grid and hop count advance per symbol. Direction and distance advance per hop."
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
            lists: ListEdits::new(),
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
                self.draft = decode_preset(&bytes)?;
                self.lists.clear();
                self.status = "Preset loaded. Click Apply to use it.".into();
            }
        } else {
            self.draft
                .validate_sequences()
                .map_err(anyhow::Error::msg)?;
            self.draft.validate()?;
            if let Some(path) = dialog
                .set_title("Save settings as a preset")
                .set_file_name("Runes preset.json")
                .save_file()
            {
                let bytes = encode_preset(&self.draft)?;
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
                    layout_panel(ui, &mut self.draft, &mut self.lists);
                }
            });
        ui.separator();
        let color = if self.error { RED } else { GREEN };
        ui.add(Label::new(RichText::new(&self.status).color(color)).truncate())
            .on_hover_text(&self.status);
    }

    fn apply(&mut self) -> Action {
        use runes_core::Error;
        if let Err(message) = self.draft.validate_sequences() {
            self.status = message;
            self.error = true;
            return Action::Editing;
        }
        let message = match self.draft.validate() {
            Ok(()) => return Action::Apply(Box::new(self.draft.clone())),
            Err(Error::InvalidGrid) => "Each grid must contain at least two cells.",
            Err(Error::ResourceLimit) => {
                "Reduce the grid size, region count or pass settings to fit Core limits."
            }
            Err(_) => {
                "Check list values, ranges, pass order, token IDs and duplicate dictionary entries."
            }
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
