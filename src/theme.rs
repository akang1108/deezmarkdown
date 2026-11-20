use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
    Visuals,
};

const BACKGROUND: Color32 = Color32::from_rgb(0x16, 0x17, 0x1b);
const SURFACE: Color32 = Color32::from_rgb(0x1d, 0x1f, 0x25);
const BORDER: Color32 = Color32::from_rgb(0x2a, 0x2d, 0x35);
const TEXT: Color32 = Color32::from_rgb(0xd7, 0xda, 0xe0);
const ACCENT: Color32 = Color32::from_rgb(0x7c, 0x9c, 0xff);

pub const PANEL_MARGIN: i8 = 20;
pub const BODY_SIZE: f32 = 16.0;
pub const CODE_SIZE: f32 = 14.0;

pub const fn text() -> Color32 {
    TEXT
}

pub const fn muted() -> Color32 {
    Color32::from_rgb(0x6b, 0x71, 0x80)
}

pub const fn quote_text() -> Color32 {
    Color32::from_rgb(0x9a, 0xa0, 0xad)
}

pub const fn accent() -> Color32 {
    ACCENT
}

pub const fn caret() -> Color32 {
    Color32::from_rgb(0xc0, 0xde, 0xff)
}

pub const fn border() -> Color32 {
    BORDER
}

pub const fn background() -> Color32 {
    BACKGROUND
}

pub fn search_match() -> Color32 {
    Color32::from_rgba_unmultiplied(0xe5, 0xc0, 0x7b, 0x66)
}

pub const fn code_background() -> Color32 {
    Color32::from_rgb(0x24, 0x27, 0x2f)
}

/// Font family for body text in the given weight/slant.
pub fn family(bold: bool, italic: bool) -> FontFamily {
    match (bold, italic) {
        (false, false) => FontFamily::Proportional,
        (true, false) => FontFamily::Name("bold".into()),
        (false, true) => FontFamily::Name("italic".into()),
        (true, true) => FontFamily::Name("bold_italic".into()),
    }
}

fn install_fonts(ctx: &egui::Context) {
    const FACES: [(&str, &[u8]); 4] = [
        ("inter", include_bytes!("../assets/fonts/Inter-Regular.otf")),
        (
            "inter-bold",
            include_bytes!("../assets/fonts/Inter-Bold.otf"),
        ),
        (
            "inter-italic",
            include_bytes!("../assets/fonts/Inter-Italic.otf"),
        ),
        (
            "inter-bold-italic",
            include_bytes!("../assets/fonts/Inter-BoldItalic.otf"),
        ),
    ];

    let mut fonts = FontDefinitions::default();
    for (name, bytes) in FACES {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    }

    // Egui's built-in fonts stay behind Inter as fallbacks for glyphs it lacks (emoji, symbols).
    let fallbacks = fonts.families[&FontFamily::Proportional].clone();
    for (family, face) in [
        (FontFamily::Proportional, "inter"),
        (self::family(true, false), "inter-bold"),
        (self::family(false, true), "inter-italic"),
        (self::family(true, true), "inter-bold-italic"),
    ] {
        let mut chain = vec![face.to_owned()];
        chain.extend(fallbacks.iter().cloned());
        fonts.families.insert(family, chain);
    }
    ctx.set_fonts(fonts);
}

/// Applies the app-wide dark look; the whole UI is styled from this one place.
pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_theme(egui::Theme::Dark);

    let mut visuals = Visuals::dark();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = BACKGROUND;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = ACCENT.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);
    visuals.code_bg_color = SURFACE;
    // The editor paints its own, shorter caret; egui's spans the full (tall) line.
    visuals.text_cursor.stroke = Stroke::NONE;
    ctx.set_visuals_of(egui::Theme::Dark, visuals);

    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(26.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(14.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new(12.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(14.0, FontFamily::Monospace),
            ),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    });
}

pub const fn surface() -> Color32 {
    SURFACE
}
