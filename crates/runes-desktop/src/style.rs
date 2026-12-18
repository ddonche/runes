use eframe::egui::*;

pub const BG: Color32 = Color32::from_rgb(244, 247, 246);
pub const INK: Color32 = Color32::from_rgb(26, 43, 43);
pub const MUTED: Color32 = Color32::from_rgb(90, 110, 109);
pub const LINE: Color32 = Color32::from_rgb(215, 225, 222);
pub const GREEN: Color32 = Color32::from_rgb(10, 110, 87);
pub const MINT: Color32 = Color32::from_rgb(227, 244, 237);
pub const RED: Color32 = Color32::from_rgb(174, 54, 44);
pub const WHITE: Color32 = Color32::WHITE;

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let folder =
        std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into()))
            .join("Fonts");
    for file in [
        "segoeui.ttf",
        "seguisb.ttf",
        "msyh.ttc",
        "YuGothM.ttc",
        "malgun.ttf",
        "seguisym.ttf",
    ] {
        if let Ok(bytes) = std::fs::read(folder.join(file)) {
            fonts
                .font_data
                .insert(file.into(), FontData::from_owned(bytes).into());
            let normal = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
            match file {
                "segoeui.ttf" => normal.insert(0, file.into()),
                "seguisb.ttf" => {}
                _ => normal.push(file.into()),
            }
        }
    }
    let mut emphasis = fonts.families[&FontFamily::Proportional].clone();
    if fonts.font_data.contains_key("seguisb.ttf") {
        emphasis.insert(0, "seguisb.ttf".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), emphasis);
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Light);
    ctx.all_styles_mut(|s| {
        s.visuals = Visuals::light();
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles.insert(TextStyle::Button, bold(15.));
        s.text_styles.insert(TextStyle::Heading, bold(23.));
        s.spacing.item_spacing = vec2(9., 9.);
        s.spacing.button_padding = vec2(12., 7.);
        s.spacing.interact_size.y = 32.;
        s.visuals.override_text_color = Some(INK);
        s.visuals.panel_fill = WHITE;
        s.visuals.window_fill = WHITE;
        s.visuals.extreme_bg_color = WHITE;
        s.visuals.selection.bg_fill = Color32::from_rgb(180, 226, 208);
        s.visuals.selection.stroke = Stroke::new(1., GREEN);
        s.visuals.widgets.inactive.weak_bg_fill = WHITE;
        s.visuals.widgets.inactive.bg_fill = WHITE;
        s.visuals.widgets.inactive.bg_stroke = Stroke::new(1., LINE);
        s.visuals.widgets.hovered.weak_bg_fill = MINT;
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1., GREEN);
        s.visuals.widgets.active.weak_bg_fill = MINT;
        s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., LINE);
    });
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn panel(p: &Painter, r: Rect, radius: u8, fill: Color32, line: Color32) {
    p.rect(r, radius, fill, Stroke::new(1., line), StrokeKind::Inside);
}

#[derive(Clone, Copy)]
pub enum Icon {
    Text,
    File,
    Settings,
    Key,
    Plus,
    Save,
    Import,
    Lock,
    Open,
    Paste,
    Copy,
    Arrow,
    Swap,
    X,
    Check,
    Alert,
    Upload,
}

pub fn icon(p: &Painter, center: Pos2, size: f32, kind: Icon, color: Color32) {
    let point = |x: f32, y: f32| center + vec2(x - 12., y - 12.) * (size / 24.);
    let stroke = Stroke::new((size / 12.).max(1.3), color);
    let line = |path: &[(f32, f32)]| {
        p.add(Shape::line(
            path.iter().map(|&(x, y)| point(x, y)).collect(),
            stroke,
        ));
    };
    let outline = |x, y, x2, y2| {
        p.rect_stroke(
            Rect::from_min_max(point(x, y), point(x2, y2)),
            2,
            stroke,
            StrokeKind::Middle,
        );
    };
    match kind {
        Icon::Text => {
            line(&[(3., 7.), (3., 4.), (21., 4.), (21., 7.)]);
            line(&[(12., 4.), (12., 20.)]);
            line(&[(8., 20.), (16., 20.)]);
        }
        Icon::File => {
            line(&[
                (14., 2.),
                (5., 2.),
                (5., 22.),
                (20., 22.),
                (20., 8.),
                (14., 2.),
                (14., 8.),
                (20., 8.),
            ]);
            line(&[(9., 13.), (16., 13.)]);
            line(&[(9., 17.), (14., 17.)]);
        }
        Icon::Settings => {
            for (y, x) in [(5., 8.), (12., 16.), (19., 9.)] {
                line(&[(2., y), (x - 2.5, y)]);
                line(&[(x + 2.5, y), (22., y)]);
                p.circle_stroke(point(x, y), size * 0.103, stroke);
            }
        }
        Icon::Key => {
            p.circle_stroke(point(7.5, 15.5), size * 0.19, stroke);
            line(&[(11., 12.), (21., 2.), (23., 4.)]);
            line(&[(17., 6.), (20., 9.)]);
        }
        Icon::Plus => {
            line(&[(4., 12.), (20., 12.)]);
            line(&[(12., 4.), (12., 20.)]);
        }
        Icon::Save | Icon::Import => {
            line(&[(3., 15.), (3., 21.), (21., 21.), (21., 15.)]);
            line(&[(12., 2.), (12., 15.)]);
            if matches!(kind, Icon::Save) {
                line(&[(6., 9.), (12., 15.), (18., 9.)]);
            } else {
                line(&[(6., 8.), (12., 2.), (18., 8.)]);
            }
        }
        Icon::Lock | Icon::Open => {
            outline(4., 10., 20., 22.);
            line(&[
                (7., 10.),
                (7., 6.),
                (8., 3.5),
                (10., 2.),
                (14., 2.),
                (16., 3.5),
                (17., 6.),
                (17., if matches!(kind, Icon::Lock) { 10. } else { 6. }),
            ]);
            line(&[(12., 15.), (12., 18.)]);
        }
        Icon::Paste => {
            outline(8., 2., 16., 7.);
            line(&[
                (8., 4.),
                (4., 4.),
                (4., 22.),
                (20., 22.),
                (20., 4.),
                (16., 4.),
            ]);
        }
        Icon::Copy => {
            outline(8., 8., 21., 21.);
            line(&[(4., 16.), (3., 16.), (3., 3.), (16., 3.), (16., 5.)]);
        }
        Icon::Arrow => {
            line(&[(2., 12.), (21., 12.)]);
            line(&[(14., 5.), (21., 12.), (14., 19.)]);
        }
        Icon::Swap => {
            line(&[(3., 7.), (21., 7.), (16., 2.)]);
            line(&[(21., 17.), (3., 17.), (8., 22.)]);
        }
        Icon::X => {
            line(&[(6., 6.), (18., 18.)]);
            line(&[(6., 18.), (18., 6.)]);
        }
        Icon::Check | Icon::Alert => {
            p.circle_stroke(center, size * 0.43, stroke);
            if matches!(kind, Icon::Check) {
                line(&[(7., 12.), (11., 16.), (17., 9.)]);
            } else {
                line(&[(12., 6.), (12., 13.)]);
                p.circle_filled(point(12., 17.), 1.2, color);
            }
        }
        Icon::Upload => {
            line(&[(3., 16.), (3., 21.), (21., 21.), (21., 16.)]);
            line(&[(12., 16.), (12., 3.)]);
            line(&[(6., 9.), (12., 3.), (18., 9.)]);
        }
    }
}

#[derive(Clone, Copy)]
pub enum Tone {
    Solid,
    Outline,
    Quiet,
    Selected,
    Plain,
}

pub fn button(ui: &mut Ui, r: Rect, label: &str, symbol: Icon, tone: Tone) -> Response {
    let response = ui
        .allocate_rect(r, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hot = response.hovered() || response.has_focus();
    let (mut fill, border, text) = match tone {
        Tone::Solid => (
            if hot {
                Color32::from_rgb(5, 85, 70)
            } else {
                GREEN
            },
            GREEN,
            WHITE,
        ),
        Tone::Outline => (WHITE, LINE, INK),
        Tone::Quiet => (Color32::TRANSPARENT, Color32::TRANSPARENT, MUTED),
        Tone::Plain => (Color32::TRANSPARENT, Color32::TRANSPARENT, GREEN),
        Tone::Selected => (WHITE, LINE, GREEN),
    };
    if hot && !matches!(tone, Tone::Solid) {
        fill = MINT;
    }
    let p = ui.painter();
    panel(
        p,
        r,
        8,
        fill,
        if response.has_focus() { GREEN } else { border },
    );
    let font = bold(if matches!(tone, Tone::Solid) {
        16.
    } else {
        14.5
    });
    let galley = p.layout_no_wrap(label.to_owned(), font, text);
    let x = r.center().x - (galley.size().x + if label.is_empty() { 0. } else { 8. }) / 2.;
    icon(p, pos2(x, r.center().y), 17., symbol, text);
    p.galley(
        pos2(x + 17., r.center().y - galley.size().y / 2.),
        galley,
        text,
    );
    response
}
