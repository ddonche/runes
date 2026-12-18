use super::{name, settings::Editor, App, Page};
use crate::style::*;
use anyhow::{Context, Result};
use eframe::egui::*;
use rfd::FileDialog;

fn pane(ui: &mut Ui, area: Rect, id: &str) -> Ui {
    let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(area));
    child.set_clip_rect(area);
    child
}

fn text_area(ui: &mut Ui, area: Rect, id: &str, text: &mut dyn TextBuffer, hint: &str) -> bool {
    let mut child = pane(ui, area, id);
    let mut changed = false;
    ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            // Avoid laying out millions of glyphs for large messages. The backing
            // buffer, Copy and Use as input always retain the full string.
            if text.as_str().len() > 64 * 1024 {
                ui.colored_label(GREEN, "Preview only. Actions use the entire message.");
                let prefix: String = text.as_str().chars().take(4096).collect();
                ui.add(Label::new(RichText::new(prefix).size(17.)).wrap());
                return;
            }
            let edit = TextEdit::multiline(text)
                .id_salt(id)
                .frame(false)
                .margin(0)
                .desired_width(f32::INFINITY)
                .min_size(vec2(0., area.height()))
                .font(FontId::proportional(17.))
                .text_color(INK)
                .hint_text(RichText::new(hint).color(Color32::from_rgb(128, 143, 140)));
            changed = ui.add(edit).changed();
        });
    changed
}

fn motif(p: &Painter, center: Pos2, symbol: Icon) {
    // The line winds through a grid of points and disappears behind the lock.
    let mut route = Vec::new();
    for (x, y) in [
        (-5., 1.),
        (-3., -1.),
        (-2., -1.),
        (0., 1.),
        (2., -1.),
        (3., 0.),
        (5., -2.),
    ] {
        route.push(center + vec2(x, y) * 16.);
    }
    p.add(Shape::line(
        route,
        Stroke::new(1.7, Color32::from_rgb(157, 207, 191)),
    ));
    for x in -6..=6 {
        for y in -3..=3 {
            let pos = center + vec2(x as f32, y as f32) * 16.;
            if pos.distance(center) < 102. {
                p.circle_filled(pos, 1.55, Color32::from_rgb(198, 219, 213));
            }
        }
    }
    for point in [vec2(-5., 1.), vec2(-3., -1.), vec2(2., -1.), vec2(5., -2.)] {
        p.circle_filled(center + point * 16., 3., Color32::from_rgb(85, 166, 141));
    }
    p.circle_filled(center, 35., WHITE);
    p.circle_filled(center, 30., MINT);
    icon(p, center, 26., symbol, GREEN);
}

impl App {
    fn header(&mut self, ui: &mut Ui, width: f32) {
        let p = ui.painter().clone();
        p.rect_filled(rect(0., 0., width, 77.), 0, WHITE);
        p.hline(0.0..=width, 76., Stroke::new(1., LINE));
        p.image(
            self.logo.id(),
            rect(32., 18., 40., 40.),
            rect(0., 0., 1., 1.),
            WHITE,
        );
        p.text(pos2(83., 37.), Align2::LEFT_CENTER, "Runes", bold(28.), INK);
        p.vline(194., 23.0..=53., Stroke::new(1., LINE));
        for (page, label, icon, x) in [
            (Page::Text, "Text", Icon::Text, 218.),
            (Page::Files, "Files", Icon::File, 306.),
        ] {
            let selected = self.page == page;
            let tab = button(
                ui,
                rect(x, 17., 82., 42.),
                label,
                icon,
                if selected { Tone::Plain } else { Tone::Quiet },
            );
            if selected {
                p.rect_filled(rect(x + 8., 73., 66., 3.), 1, GREEN);
            }
            if tab.clicked() {
                self.switch_page(page);
            }
        }
        if button(
            ui,
            rect(width - 211., 18., 179., 40.),
            "Advanced settings",
            Icon::Settings,
            Tone::Outline,
        )
        .clicked()
        {
            self.advanced = Some(Editor::new(&self.config));
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, frame: &eframe::Frame, width: f32) {
        let y = 103.;
        let p = ui.painter().clone();
        p.rect_filled(
            rect(32., y, 231., 46.),
            10,
            Color32::from_rgb(227, 234, 232),
        );
        for (mode, label, symbol, x) in [
            (true, "Encrypt", Icon::Lock, 36.),
            (false, "Decrypt", Icon::Open, 148.),
        ] {
            if button(
                ui,
                rect(x, y + 4., 111., 38.),
                label,
                symbol,
                if mode == self.encrypt {
                    Tone::Selected
                } else {
                    Tone::Quiet
                },
            )
            .clicked()
                && mode != self.encrypt
            {
                self.encrypt = mode;
                if self.page == Page::Text {
                    self.output = None;
                }
                self.note(if self.active.is_none() {
                    "Generate or import a key to get started."
                } else if mode {
                    "Ready to encrypt."
                } else {
                    "Ready to decrypt with the selected key."
                });
            }
        }
        let right = width - 32.;
        let left = (right - 554.).max(285.);
        let key_width = right - left - 285.;
        panel(&p, rect(left, y + 2., key_width, 42.), 8, WHITE, LINE);
        icon(&p, pos2(left + 21., y + 23.), 19., Icon::Key, GREEN);
        let current = self.active;
        let label = current
            .map(|i| name(&self.keys[i].path))
            .unwrap_or_else(|| "Select a key".into());
        let mut field =
            ui.new_child(UiBuilder::new().max_rect(rect(left + 34., y + 6., key_width - 40., 34.)));
        field.style_mut().visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        let menu = ComboBox::from_id_salt("key list")
            .width(key_width - 40.)
            .truncate()
            .selected_text(RichText::new(label).color(if current.is_some() { INK } else { MUTED }))
            .show_ui(&mut field, |ui| {
                if self.keys.is_empty() {
                    ui.label("No keys open yet");
                }
                let mut chosen = None;
                for (i, key) in self.keys.iter().enumerate() {
                    if ui
                        .selectable_label(current == Some(i), name(&key.path))
                        .on_hover_text(key.path.display().to_string())
                        .clicked()
                    {
                        chosen = Some(i);
                    }
                }
                if let Some(i) = chosen {
                    self.active = Some(i);
                    self.note("Key selected.");
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Import key…").clicked() {
                    ui.close_menu();
                    let result = self.import_key(frame);
                    self.report(result);
                }
                if current.is_some() && ui.button("Save key as…").clicked() {
                    ui.close_menu();
                    let result = self.save_key(frame, false);
                    self.report(result);
                }
            });
        if let Some(i) = current {
            menu.response
                .on_hover_text(self.keys[i].path.display().to_string());
        }
        if button(
            ui,
            rect(right - 276., y + 2., 39., 42.),
            "",
            Icon::Save,
            Tone::Outline,
        )
        .on_hover_text("Save a copy of the selected key")
        .clicked()
        {
            if current.is_none() {
                self.report(Err(anyhow::anyhow!("Select a key to save a copy.")));
            } else {
                let result = self.save_key(frame, false);
                self.report(result);
            }
        }
        if button(
            ui,
            rect(right - 229., y + 2., 115., 42.),
            "Import key",
            Icon::Import,
            Tone::Outline,
        )
        .clicked()
        {
            let result = self.import_key(frame);
            self.report(result);
        }
        if button(
            ui,
            rect(right - 106., y + 2., 106., 42.),
            "New key",
            Icon::Plus,
            Tone::Outline,
        )
        .on_hover_text("Generate and save a new key")
        .clicked()
        {
            let result = self.save_key(frame, true);
            self.report(result);
        }
    }

    fn paste(&mut self) -> Result<()> {
        let text = arboard::Clipboard::new()?
            .get_text()
            .context("Copy text to the clipboard first")?;
        self.input = text;
        self.output = None;
        self.note("Pasted from the clipboard.");
        Ok(())
    }

    fn copy(&mut self) -> Result<()> {
        let text = self
            .output
            .as_deref()
            .context("Run the operation first to create output.")?;
        arboard::Clipboard::new()?.set_text(text)?;
        self.note("Copied to the clipboard.");
        Ok(())
    }

    fn texts(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let width = (r.width() - 20.) / 2.;
        for input in [true, false] {
            let x = if input {
                r.left()
            } else {
                r.left() + width + 20.
            };
            let y = r.top();
            let card = rect(x, y, width, r.height());
            panel(&p, card, 13, WHITE, LINE);
            let plain = self.encrypt == input;
            p.text(
                pos2(x + 21., y + 29.),
                Align2::LEFT_CENTER,
                if plain { "Plaintext" } else { "Ciphertext" },
                bold(18.),
                INK,
            );
            p.hline(x + 1.0..=card.right() - 1., y + 58., Stroke::new(1., LINE));
            let action = rect(card.right() - 100., y + 11., 86., 36.);
            let area = rect(x + 21., y + 78., width - 42., r.height() - 133.);
            let bottom = card.bottom() - 26.;
            if input {
                if button(ui, action, "Paste", Icon::Paste, Tone::Plain).clicked() {
                    let result = self.paste();
                    self.report(result);
                }
                let hint = if plain {
                    "Type or paste your message here…"
                } else {
                    "Paste your Runes ciphertext here…"
                };
                if text_area(ui, area, "input", &mut self.input, hint) {
                    self.output = None;
                    self.note(if self.active.is_some() {
                        "Ready."
                    } else {
                        "Generate or import a key to get started."
                    });
                }
                if !self.input.is_empty()
                    && button(
                        ui,
                        rect(card.right() - 93., bottom - 16., 80., 32.),
                        "Clear",
                        Icon::X,
                        Tone::Quiet,
                    )
                    .clicked()
                {
                    self.input.clear();
                    self.output = None;
                    self.note("Cleared.");
                }
            } else {
                ui.add_enabled_ui(self.output.is_some(), |ui| {
                    if button(ui, action, "Copy", Icon::Copy, Tone::Plain).clicked() {
                        let result = self.copy();
                        self.report(result);
                    }
                });
                if let Some(mut text) = self.output.as_deref() {
                    text_area(ui, area, "output", &mut text, "");
                    if button(
                        ui,
                        rect(card.right() - 154., bottom - 16., 140., 32.),
                        "Use as input",
                        Icon::Swap,
                        Tone::Plain,
                    )
                    .clicked()
                    {
                        self.input = self.output.take().unwrap();
                        self.encrypt = !self.encrypt;
                        self.note(if self.encrypt {
                            "Ready to encrypt."
                        } else {
                            "Ready to decrypt."
                        });
                    }
                } else {
                    let center = area.center() - vec2(0., 21.);
                    motif(&p, center, if plain { Icon::Open } else { Icon::Lock });
                    p.text(
                        center + vec2(0., 70.),
                        Align2::CENTER_CENTER,
                        if plain {
                            "Decrypted text will appear here"
                        } else {
                            "Encrypted text will appear here"
                        },
                        FontId::proportional(15.),
                        MUTED,
                    );
                }
            }
            let count = if input {
                self.input.chars().count()
            } else {
                self.output.as_deref().unwrap_or("").chars().count()
            };
            p.text(
                pos2(x + 21., bottom),
                Align2::LEFT_CENTER,
                if count == 1 {
                    "1 character".to_owned()
                } else {
                    format!("{count} characters")
                },
                FontId::proportional(13.5),
                MUTED,
            );
        }
    }

    fn files(&mut self, ui: &mut Ui, frame: &eframe::Frame, r: Rect) {
        let p = ui.painter().clone();
        panel(&p, r, 13, WHITE, LINE);
        let center = r.center();
        let (title, detail, action) = if let Some(path) = &self.file {
            (
                name(path),
                path.display().to_string(),
                "Choose another file",
            )
        } else {
            (
                "Drop a file here".into(),
                "Choose a single file to encrypt or a .runes message to decrypt.".into(),
                "Browse files",
            )
        };
        motif(
            &p,
            center - vec2(0., 76.),
            if self.file.is_some() {
                Icon::File
            } else {
                Icon::Upload
            },
        );
        for (text, offset, font, color) in [
            (title, -2., bold(22.), INK),
            (detail, 30., FontId::proportional(15.), MUTED),
        ] {
            let mut child = pane(
                ui,
                rect(
                    r.left() + 25.,
                    center.y + offset - 14.,
                    r.width() - 50.,
                    28.,
                ),
                &offset.to_string(),
            );
            child.with_layout(
                Layout::centered_and_justified(Direction::LeftToRight),
                |ui| {
                    ui.add(Label::new(RichText::new(text).font(font).color(color)).truncate());
                },
            );
        }
        if button(
            ui,
            rect(center.x - 100., center.y + 62., 200., 42.),
            action,
            Icon::File,
            Tone::Outline,
        )
        .clicked()
        {
            if let Some(path) = FileDialog::new()
                .set_parent(frame)
                .set_title("Choose a file")
                .pick_file()
            {
                let result = self.choose_file(path);
                self.report(result);
            }
        }
        if self.file.is_some()
            && button(
                ui,
                rect(r.right() - 111., r.top() + 14., 96., 35.),
                "Remove",
                Icon::X,
                Tone::Quiet,
            )
            .clicked()
        {
            self.file = None;
            self.note("Choose a file.");
        }
    }

    pub(super) fn workspace(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let size = ui.available_size();
        let (w, h) = (size.x, size.y);
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let busy = self.job.is_some();
        if busy {
            ui.disable();
        }
        self.header(ui, w);
        self.toolbar(ui, frame, w);
        let r = rect(32., 172., w - 64., h - 274.);
        match self.page {
            Page::Text => self.texts(ui, r),
            Page::Files => self.files(ui, frame, r),
        }
        let label = match (self.page, self.encrypt) {
            (Page::Text, true) => "Encrypt text",
            (Page::Text, false) => "Decrypt text",
            (Page::Files, true) => "Encrypt file",
            (Page::Files, false) => "Decrypt file",
        };
        let action = rect(w - 228., h - 77., 196., 49.);
        if button(ui, action, label, Icon::Arrow, Tone::Solid).clicked() {
            let result = self.begin(&ctx, frame);
            self.report(result);
        }
        let y = h - 52.;
        if busy {
            ui.put(rect(32., y - 10., 20., 20.), Spinner::new().color(GREEN));
        } else {
            icon(
                &p,
                pos2(42., y),
                18.,
                if self.error { Icon::Alert } else { Icon::Check },
                if self.error { RED } else { GREEN },
            );
        }
        let mut child = pane(ui, rect(60., y - 27., w - 308., 54.), "status");
        child.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.add(
                Label::new(RichText::new(&self.status).size(15.).color(if self.error {
                    RED
                } else {
                    MUTED
                }))
                .truncate(),
            )
            .on_hover_text(&self.status);
        });
        if !busy && self.advanced.is_none() && ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let overlay = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("drop")));
            panel(&overlay, r, 13, MINT, GREEN);
            overlay.text(
                r.center(),
                Align2::CENTER_CENTER,
                "Drop a file to open it in Files",
                bold(22.),
                GREEN,
            );
        }
    }
}
