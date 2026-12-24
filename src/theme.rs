//! Colours and fonts from the approved design.

use eframe::egui::{self, Color32, FontData, FontFamily, FontId, Rounding, Stroke, TextStyle};

#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub side: Color32,
    pub card: Color32,
    pub line: Color32,
    pub key: Color32,
    pub text: Color32,
    pub muted: Color32,
    /// Amber behind dark text: main buttons, sliders, ticks.
    pub accent: Color32,
    pub on_accent: Color32,
    /// Amber as text.
    pub accent_text: Color32,
    pub accent_bg: Color32,
    pub ok: Color32,
    pub bad: Color32,
    pub field: Color32,
}

const fn c(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const DARK: Palette = Palette {
    dark: true,
    bg: c(0x0B0F17),
    side: c(0x0F1520),
    card: c(0x141B28),
    line: c(0x283348),
    key: c(0x1A2232),
    text: c(0xEEF2F9),
    muted: c(0xA3AFC4),
    accent: c(0xFFB224),
    on_accent: c(0x1B1300),
    accent_text: c(0xFFC04D),
    accent_bg: c(0x33270E),
    ok: c(0x5FD6A0),
    bad: c(0xFF9B8F),
    field: c(0x1C2537),
};

pub const LIGHT: Palette = Palette {
    dark: false,
    bg: c(0xF3F5F9),
    side: c(0xE9EDF4),
    card: c(0xFFFFFF),
    line: c(0xCBD3E0),
    key: c(0xFFFFFF),
    text: c(0x121826),
    muted: c(0x4C5870),
    accent: c(0xFFB224),
    on_accent: c(0x1B1300),
    accent_text: c(0x7A4B00),
    accent_bg: c(0xFFE9BF),
    ok: c(0x0B6B43),
    bad: c(0xB3261E),
    field: c(0xF3F5F9),
};

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    let fallback = f.families[&FontFamily::Proportional].clone();
    let mut add = |name: &str, family: FontFamily, data: &'static [u8]| {
        f.font_data.insert(name.into(), FontData::from_static(data));
        let mut list = vec![name.to_string()];
        list.extend(fallback.iter().cloned());
        f.families.insert(family, list);
    };
    add("inter", FontFamily::Proportional, include_bytes!("../assets/fonts/Inter-Regular.otf"));
    add("inter-medium", FontFamily::Name("medium".into()), include_bytes!("../assets/fonts/Inter-Medium.otf"));
    add("inter-bold", FontFamily::Name("bold".into()), include_bytes!("../assets/fonts/Inter-SemiBold.otf"));
    add("grotesk", FontFamily::Name("display".into()), include_bytes!("../assets/fonts/SpaceGrotesk-SemiBold.ttf"));
    ctx.set_fonts(f);
}

pub fn apply(ctx: &egui::Context, p: &Palette) {
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0_f32, p.line);
    v.window_rounding = Rounding::same(12.0);
    v.menu_rounding = Rounding::same(8.0);
    v.extreme_bg_color = p.field;
    v.faint_bg_color = p.field;
    v.override_text_color = Some(p.text);
    v.hyperlink_color = p.accent_text;
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0_f32, p.on_accent);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    let r = Rounding::same(8.0);
    for (w, fill, line) in [
        (&mut v.widgets.noninteractive, p.card, p.line),
        (&mut v.widgets.inactive, p.field, p.line),
        (&mut v.widgets.hovered, p.field, p.muted),
        (&mut v.widgets.active, p.accent_bg, p.accent_text),
        (&mut v.widgets.open, p.field, p.accent_text),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0_f32, line);
        w.fg_stroke = Stroke::new(1.0_f32, p.text);
        w.rounding = r;
        w.expansion = 0.0;
    }
    // Slider rail and handle.
    v.widgets.inactive.bg_fill = if p.dark { c(0x3A465E) } else { c(0xB9C3D4) };
    let mut s = (*ctx.style()).clone();
    s.visuals = v;
    s.interaction.selectable_labels = false;
    s.spacing.item_spacing = egui::vec2(8.0, 8.0);
    s.spacing.button_padding = egui::vec2(14.0, 7.0);
    s.spacing.interact_size.y = 36.0;
    s.spacing.combo_height = 340.0;
    s.text_styles.insert(TextStyle::Body, regular(14.0));
    s.text_styles.insert(TextStyle::Button, regular(14.0));
    s.text_styles.insert(TextStyle::Small, regular(13.0));
    s.text_styles.insert(TextStyle::Heading, display(26.0));
    ctx.set_style(s);
}
