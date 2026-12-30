//! The drawing of the keyboard.

use ak820::lighting::{Direction, Lighting, Mode};
use eframe::egui::text::LayoutJob;
use eframe::egui::{Align, Align2, Color32, FontId, Galley, Pos2, Rect, Rounding, Sense, Stroke, Ui, Vec2, WidgetInfo, WidgetType};

use crate::layout::{self, DIAL, LAYOUT, SCREEN, SIZE};
use crate::theme::{regular, Palette};
use crate::widgets::{col, mix};

/// How tall the drawing may be, so the whole page fits the window.
pub fn room_id() -> eframe::egui::Id {
    eframe::egui::Id::new("keyboard room")
}
/// How tall it was drawn, if this page has one.
pub fn used_id() -> eframe::egui::Id {
    eframe::egui::Id::new("keyboard used")
}

pub struct Look {
    /// Light under the key and how strong it is (0..1).
    pub light: Option<(Color32, f32)>,
    pub selected: bool,
    pub changed: bool,
    pub locked: bool,
    /// Types what is printed on it, whatever the layout.
    pub printed: bool,
    /// What the key does now, if it was changed: short, for the key itself, and in full.
    pub does: Option<(String, String)>,
}

/// Draw the keyboard; returns the key that was clicked (or painted over while dragging).
pub fn draw(ui: &mut Ui, p: &Palette, look: impl Fn(&str, f32, f32, f32) -> Look, drag: bool, mark: bool) -> Option<&'static str> {
    let mut hit = None;
    crate::widgets::card(ui, p, |ui| {
        let w = ui.available_width().min(1120.0).min(ui.data(|d| d.get_temp::<f32>(room_id())).unwrap_or(330.0).max(120.0) * SIZE.0 / SIZE.1);
        let u = w / SIZE.0;
        let (all, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), u * SIZE.1), Sense::hover());
        ui.data_mut(|d| d.insert_temp(used_id(), all.height()));
        let o = Pos2::new(all.center().x - w / 2.0, all.top());
        let size = (u * 0.25).clamp(7.0, 15.0);
        // Where it only matters which key is which, show what is printed on them (US).
        let uk = mark && crate::platform::windows_layout_is_uk();
        for &(key, label, x, y, kw) in LAYOUT {
            let r = Rect::from_min_size(o + Vec2::new(x, y) * u, Vec2::new(kw * u - 4.0, u * 0.94 - 2.0));
            let k = look(key, x, y, kw);
            let resp = ui.interact(r, ui.id().with(key), if drag { Sense::click_and_drag() } else { Sense::click() });
            let name = if label.is_empty() { "Space" } else { label };
            resp.widget_info(|| WidgetInfo::selected(WidgetType::Button, !k.locked, k.selected, name));
            let (mut fill, mut line, mut text) = (p.key, p.line, p.text);
            if let Some((c, a)) = k.light {
                fill = mix(p.key, c, a);
                line = mix(p.line, c, (a * 1.8).min(1.0));
            } else if k.changed {
                (fill, line, text) = (p.accent_bg, p.accent_text, p.accent_text);
            }
            if k.locked {
                (fill, text) = (p.card, mix(p.card, p.muted, 0.6));
            }
            if resp.hovered() && !k.locked {
                line = p.text;
            }
            let round = Rounding::same(6.0);
            ui.painter().rect(r, round, fill, Stroke::new(1.0_f32, line));
            if k.selected {
                ui.painter().rect_stroke(r.expand(1.0), Rounding::same(7.0), Stroke::new(2.0_f32, p.accent_text));
            }
            if let Some((short, full)) = &k.does {
                // The new job in the middle, what is printed on the key small in the corner.
                let printed = match layout::symbols(key, false) {
                    Some((up, low)) => format!("{up} {low}"),
                    None => name.to_string(),
                };
                let corner = u >= 40.0;
                if corner {
                    ui.painter().text(r.min + Vec2::new(5.0, 3.0), Align2::LEFT_TOP, &printed, regular(size * 0.68), p.muted);
                }
                let room = Vec2::new(r.width() - 6.0, r.height() - if corner { size * 0.68 + 6.0 } else { 4.0 });
                let g = fitted(ui, short, size * 0.95, room, text);
                let mid = Pos2::new(r.center().x, r.bottom() - 2.0 - room.y / 2.0);
                ui.painter().galley(mid - Vec2::new(0.0, g.size().y / 2.0), g, text);
                resp.clone().on_hover_text(format!("{printed} now does: {full}"));
            } else if let Some((up, low)) = layout::symbols(key, uk && !k.printed) {
                // On UK some keys type something other than what is printed on them.
                let c = if mark && Some((up, low)) != layout::symbols(key, false) && !k.changed { p.accent_text } else { text };
                for (s, dy) in [(up, -0.19), (low, 0.2)] {
                    ui.painter().text(r.center() + Vec2::new(0.0, u * dy), Align2::CENTER_CENTER, s, regular(size * 0.92), c);
                }
            } else {
                let f: FontId = regular(if label.len() > 5 { size * 0.88 } else { size });
                ui.painter().text(r.center(), Align2::CENTER_CENTER, label, f, text);
            }
            let over = drag && ui.input(|i| i.pointer.primary_down() && i.pointer.interact_pos().is_some_and(|q| r.contains(q)));
            if let (true, Some((up, low))) = (uk && !k.printed && k.does.is_none() && layout::symbols(key, true) != layout::symbols(key, false), layout::symbols(key, false)) {
                resp.clone().on_hover_text(format!("Printed on the key: {up} and {low}"));
            }
            if resp.clicked() || (over && ui.ui_contains_pointer()) {
                hit = Some(key);
            }
        }
        // The keyboard's own little screen.
        let s = Rect::from_min_size(o + Vec2::new(SCREEN.0, SCREEN.1) * u, Vec2::new(u - 4.0, u * 0.97 - 2.0));
        ui.painter().rect_filled(s, Rounding::same(6.0), Color32::from_rgb(5, 7, 11));
        ui.painter().text(s.center(), Align2::CENTER_CENTER, clock(), regular(size * 0.85), Color32::from_rgb(0xEE, 0xF2, 0xF9));
        ui.painter().rect_stroke(s, Rounding::same(6.0), Stroke::new(1.0_f32, p.line));
        ui.interact(s, ui.id().with("screen"), Sense::hover()).on_hover_text("The screen. Change it on the Screen page.");
        // The volume dial, with a ridged edge like the real one.
        let (c, rad) = (o + Vec2::new(DIAL.0, DIAL.1) * u - Vec2::new(2.0, 1.0), DIAL.2 * u - 2.0);
        ui.painter().circle(c, rad, p.key, Stroke::new(1.0_f32, p.muted));
        for i in 0..36 {
            let d = Vec2::angled(i as f32 * std::f32::consts::TAU / 36.0);
            ui.painter().line_segment([c + d * rad * 0.9, c + d * rad], Stroke::new(1.0_f32, p.muted));
        }
        ui.painter().circle(c, rad * 0.8, p.card, Stroke::new(1.0_f32, p.line));
        ui.interact(Rect::from_center_size(c, Vec2::splat(rad * 2.0)), ui.id().with("dial"), Sense::hover())
            .on_hover_text("Volume dial. Turn it for volume, press it to mute. This can't be changed.");
    });
    hit
}

/// Text made small enough for a key: up to two lines, cut short with … as a last resort.
fn fitted(ui: &Ui, text: &str, size: f32, room: Vec2, colour: Color32) -> std::sync::Arc<Galley> {
    let mut size = size;
    loop {
        let mut job = LayoutJob::simple(text.to_string(), regular(size), colour, room.x);
        job.halign = Align::Center;
        job.wrap.max_rows = 2;
        let g = ui.fonts(|f| f.layout_job(job));
        // A word split over two lines is harder to read than a smaller one.
        let split = g.rows.iter().take(g.rows.len().saturating_sub(1)).any(|r| !r.ends_with_newline && !r.glyphs.last().is_some_and(|c| c.chr == ' '));
        if size <= 7.0 || (!g.elided && !split && g.size().y <= room.y) {
            return g;
        }
        size -= 0.5;
    }
}

fn clock() -> String {
    let t = ak820::actions::now();
    format!("{:02}:{:02}", t.hour, t.minute)
}

/// Roughly what an effect looks like on one key at time `t`.
pub fn effect(l: &Lighting, x: f32, y: f32, w: f32, t: f32) -> Option<(Color32, f32)> {
    if l.mode == Mode::Off || l.brightness == 0 {
        return None;
    }
    let (cx, cy) = (x + w / 2.0, y);
    let t = if matches!(l.direction, Direction::Left | Direction::Up) { -t } else { t };
    let dist = (cx - 8.0).hypot((cy - 2.6) * 1.6);
    let side = (cx - 8.0).abs();
    let rnd = ((cx * 12.9 + cy * 78.2).sin() * 43758.5).abs().fract();
    let phase = match l.mode {
        Mode::Rolling => cx / 9.0,
        Mode::Tilt => (cx + cy * 1.5) / 9.0,
        Mode::Flowing => (cx + cy * 3.0) / 10.0,
        Mode::Scrolling => cy / 4.0,
        Mode::Falling => cy / 3.0 + (cx * 7.0).sin() * 0.4,
        Mode::Ripples => dist / 5.0,
        Mode::Explode => dist / 4.0,
        Mode::Outward => dist / 7.0,
        Mode::Launch => dist / 6.0,
        Mode::Rotating => (cy - 2.6).atan2(cx - 8.0) / std::f32::consts::TAU,
        Mode::Shuttle => side / 6.0,
        Mode::Pulsating => side / 9.0,
        Mode::Spectrum | Mode::Breath | Mode::Static => 0.0,
        _ => rnd,
    };
    let wave = |p: f32| 0.15 + 0.85 * ((p - t) * std::f32::consts::PI).cos().abs();
    let caps = l.mode.caps();
    let rainbow = !caps.color || (l.rainbow && l.mode != Mode::Static);
    let a = match l.mode {
        Mode::Breath => 0.25 + 0.75 * (t * 2.0).cos().abs(),
        Mode::Static | Mode::Spectrum | Mode::Colourful => 1.0,
        Mode::Glittering | Mode::SingleOn | Mode::SingleOff => wave(phase),
        _ if !rainbow => wave(phase),
        _ => 1.0,
    };
    let c = if rainbow {
        let c = col(ak820::actions::hsv(phase - t));
        mix(c, Color32::WHITE, 0.12)
    } else {
        col(l.color)
    };
    Some((c, a * (0.14 + l.brightness as f32 * 0.0375)))
}
