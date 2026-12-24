//! Small pieces every page uses.

use ak820::Rgb;
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Response, RichText, Rounding, Sense, Shape, Stroke, Ui, Vec2};

use crate::theme::{bold, medium, regular, Palette};

pub fn col(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}
pub fn rgb(c: Color32) -> Rgb {
    Rgb(c.r(), c.g(), c.b())
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

pub fn card<R>(ui: &mut Ui, p: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.line))
        .rounding(Rounding::same(12.0))
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(bold(15.0)));
}
pub fn muted(ui: &mut Ui, p: &Palette, text: impl Into<String>) -> Response {
    ui.add(egui::Label::new(RichText::new(text.into()).font(regular(13.0)).color(p.muted)).wrap())
}

pub fn button(ui: &mut Ui, p: &Palette, text: &str) -> Response {
    let b = egui::Button::new(RichText::new(text).font(medium(14.0)).color(p.text)).fill(p.card).min_size(Vec2::new(0.0, 36.0));
    ui.add(b)
}
pub fn primary(ui: &mut Ui, p: &Palette, text: &str) -> Response {
    let b = egui::Button::new(RichText::new(text).font(bold(14.0)).color(p.on_accent))
        .fill(p.accent)
        .stroke(Stroke::new(1.0_f32, p.accent))
        .min_size(Vec2::new(0.0, 36.0));
    ui.add(b)
}
/// A choice in a group: amber when picked.
pub fn choice(ui: &mut Ui, p: &Palette, text: &str, on: bool) -> Response {
    ui.add(choice_button(p, text, on))
}
pub fn choice_button<'a>(p: &Palette, text: &str, on: bool) -> egui::Button<'a> {
    let (fill, line, fg) = if on { (p.accent_bg, p.accent_text, p.accent_text) } else { (p.card, p.line, p.text) };
    egui::Button::new(RichText::new(text).font(regular(13.0)).color(fg)).fill(fill).stroke(Stroke::new(1.0_f32, line)).min_size(Vec2::new(0.0, 32.0))
}

fn tick_box(ui: &Ui, p: &Palette, r: Rect, on: bool, hover: bool) {
    let line = if on { p.accent } else if hover { p.accent_text } else { p.muted };
    ui.painter().rect(r, Rounding::same(5.0), if on { p.accent } else { p.field }, Stroke::new(1.0_f32, line));
    if on {
        let at = |x: f32, y: f32| r.min + Vec2::new(x, y) * r.width();
        ui.painter().add(Shape::line(vec![at(0.24, 0.52), at(0.43, 0.70), at(0.77, 0.32)], Stroke::new(2.2_f32, p.on_accent)));
    }
}

/// Tick box with the text after it.
pub fn check(ui: &mut Ui, p: &Palette, on: &mut bool, text: &str) -> bool {
    let w = ui.available_width();
    let g = ui.painter().layout(text.into(), regular(14.0), p.text, w - 32.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 32.0, g.size().y.max(28.0)), Sense::click());
    let b = Rect::from_center_size(Pos2::new(r.left() + 10.0, r.center().y), Vec2::splat(20.0));
    tick_box(ui, p, b, *on, resp.hovered());
    ui.painter().galley(Pos2::new(r.left() + 30.0, r.center().y - g.size().y / 2.0), g, p.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, text));
    if resp.clicked() {
        *on = !*on;
    }
    resp.clicked()
}

/// A settings row: text on the left, tick box on the right.
pub fn check_row(ui: &mut Ui, p: &Palette, text: &str, on: &mut bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), Sense::click());
    ui.painter().text(Pos2::new(r.left(), r.center().y), Align2::LEFT_CENTER, text, regular(14.0), p.text);
    let b = Rect::from_center_size(Pos2::new(r.right() - 11.0, r.center().y), Vec2::splat(20.0));
    tick_box(ui, p, b, *on, resp.hovered());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, text));
    if resp.clicked() {
        *on = !*on;
    }
    resp.clicked()
}

/// A settings row with something on the right.
pub fn row(ui: &mut Ui, text: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(36.0);
        ui.label(text);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add);
    });
}

pub fn combo<T: PartialEq + Copy>(ui: &mut Ui, id: &str, width: f32, value: &mut T, items: &[(T, &str)]) -> bool {
    let now = items.iter().find(|(v, _)| v == value).map(|x| x.1).unwrap_or("");
    let before = *value;
    egui::ComboBox::from_id_salt(id).width(width).height(360.0).selected_text(now).show_ui(ui, |ui| {
        for (v, name) in items {
            menu_item(ui, value, *v, name);
        }
    });
    *value != before
}

/// A line in a drop-down. Picked lines get dark text on amber.
pub fn menu_item<T: PartialEq>(ui: &mut Ui, value: &mut T, v: T, name: &str) {
    let on = *value == v;
    let mut t = RichText::new(name);
    if on {
        t = t.color(ui.visuals().selection.stroke.color);
    }
    if ui.selectable_label(on, t).clicked() {
        *value = v;
    }
}

/// Label, slider, value.
pub fn slider(ui: &mut Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>, step: f64, show: &str) -> Response {
    ui.horizontal(|ui| {
        ui.set_min_height(32.0);
        let (r, _) = ui.allocate_exact_size(Vec2::new(108.0, 20.0), Sense::hover());
        ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, label, regular(14.0), ui.visuals().text_color());
        ui.spacing_mut().slider_width = (ui.available_width() - 62.0).max(60.0);
        let r = ui.add(egui::Slider::new(value, range).step_by(step).show_value(false));
        ui.label(show);
        r
    })
    .inner
}

pub fn swatch(ui: &mut Ui, p: &Palette, c: Color32, on: bool, name: &str) -> Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
    ui.painter().rect(r.shrink(3.0), Rounding::same(7.0), c, Stroke::new(1.0_f32, p.line));
    if on || resp.hovered() {
        ui.painter().rect_stroke(r.shrink(0.5), Rounding::same(9.0), Stroke::new(if on { 2.0_f32 } else { 1.0_f32 }, p.text));
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    resp.on_hover_text(name)
}

pub fn dashed(ui: &Ui, r: Rect, c: Color32) {
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    ui.painter().extend(Shape::dashed_line(&pts, Stroke::new(1.0_f32, c), 4.0, 3.0));
}

/// An amber message bar. Returns true if its button was pressed.
pub fn banner(ui: &mut Ui, p: &Palette, text: &str, buttons: impl FnOnce(&mut Ui)) {
    egui::Frame::none().fill(p.accent_bg).rounding(Rounding::same(10.0)).inner_margin(egui::Margin::symmetric(16.0, 10.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
            let s = Stroke::new(1.8_f32, p.accent_text);
            let at = |x: f32, y: f32| r.min + Vec2::new(x, y) * 20.0;
            ui.painter().add(Shape::closed_line(vec![at(0.5, 0.06), at(0.02, 0.92), at(0.98, 0.92)], s));
            ui.painter().line_segment([at(0.5, 0.38), at(0.5, 0.62)], s);
            ui.painter().circle_filled(at(0.5, 0.77), 1.3, p.accent_text);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                buttons(ui);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(text).font(medium(14.0)).color(p.accent_text)).wrap());
                });
            });
        });
    });
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Light,
    Palette,
    Keys,
    Play,
    Picture,
    Copy,
    Settings,
}

pub fn icon(ui: &Ui, i: Icon, r: Rect, c: Color32) {
    let s = Stroke::new(1.6_f32, c);
    let k = r.width() / 24.0;
    let at = |x: f32, y: f32| r.min + Vec2::new(x, y) * k;
    let q = ui.painter();
    let line = |v: &[(f32, f32)]| {
        q.add(Shape::line(v.iter().map(|(x, y)| at(*x, *y)).collect(), s));
    };
    let boxed = |x: f32, y: f32, w: f32, h: f32| q.rect_stroke(Rect::from_min_size(at(x, y), Vec2::new(w, h) * k), Rounding::same(1.5 * k), s);
    let dot = |x: f32, y: f32| q.circle_filled(at(x, y), 1.2 * k, c);
    match i {
        Icon::Light => {
            q.circle_stroke(at(12.0, 9.0), 6.0 * k, s);
            line(&[(9.5, 18.0), (14.5, 18.0)]);
            line(&[(10.5, 21.0), (13.5, 21.0)]);
        }
        Icon::Palette => {
            q.circle_stroke(at(12.0, 12.0), 9.0 * k, s);
            for (x, y) in [(8.0, 11.0), (11.0, 7.5), (15.5, 8.5), (14.5, 15.0)] {
                dot(x, y);
            }
        }
        Icon::Keys => {
            boxed(2.5, 6.0, 19.0, 12.0);
            for x in [7.0, 12.0, 17.0] {
                dot(x, 10.0);
            }
            line(&[(8.0, 14.5), (16.0, 14.5)]);
        }
        Icon::Play => {
            q.add(Shape::closed_line(vec![at(6.0, 4.0), at(20.0, 12.0), at(6.0, 20.0)], s));
        }
        Icon::Picture => {
            boxed(3.0, 5.0, 18.0, 14.0);
            line(&[(3.5, 16.0), (9.0, 11.0), (13.0, 15.0), (16.0, 12.0), (20.5, 16.0)]);
            dot(16.0, 8.8);
        }
        Icon::Copy => {
            boxed(8.0, 8.0, 12.5, 12.5);
            line(&[(4.0, 16.0), (4.0, 4.0), (16.0, 4.0)]);
        }
        Icon::Settings => {
            line(&[(3.5, 7.0), (20.5, 7.0)]);
            line(&[(3.5, 17.0), (20.5, 17.0)]);
            line(&[(15.0, 4.0), (15.0, 10.0)]);
            line(&[(9.0, 14.0), (9.0, 20.0)]);
        }
    }
}
