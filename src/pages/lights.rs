//! Lighting and Key colours.

use ak820::lighting::{Direction, Lighting, Mode};
use ak820::Rgb;
use eframe::egui::{Align, Layout, Ui};

use super::keyboard::{self, Look};
use super::{brightness, speed};
use crate::app::{two, App};
use crate::layout::LAYOUT;
use crate::widgets::*;

pub const EFFECTS: [(Mode, &str); 20] = [
    (Mode::Off, "Off"),
    (Mode::Static, "Solid"),
    (Mode::Breath, "Breathing"),
    (Mode::Spectrum, "Spectrum"),
    (Mode::Rolling, "Rolling"),
    (Mode::Scrolling, "Scrolling"),
    (Mode::Ripples, "Ripples"),
    (Mode::Explode, "Explode"),
    (Mode::Falling, "Falling"),
    (Mode::Glittering, "Glittering"),
    (Mode::Outward, "Outward"),
    (Mode::Rotating, "Rotating"),
    (Mode::Launch, "Launch"),
    (Mode::Flowing, "Flowing"),
    (Mode::Pulsating, "Pulsating"),
    (Mode::Tilt, "Tilt"),
    (Mode::Shuttle, "Shuttle"),
    (Mode::SingleOn, "Single on"),
    (Mode::SingleOff, "Single off"),
    (Mode::Colourful, "Colourful"),
];

pub fn effect_name(m: Mode) -> &'static str {
    EFFECTS.iter().find(|x| x.0 == m).map(|x| x.1).unwrap_or("Own key colours")
}

/// Keep the direction one the effect can use.
pub fn fix_direction(l: &mut Lighting) {
    l.direction = match l.mode.direction_axis() {
        Some(a) => l.direction.on_axis(a),
        None => Direction::default(),
    };
}

impl App {
    pub fn lighting_page(&mut self, ui: &mut Ui) {
        let p = self.p;
        let before = self.core.cfg().lighting;
        let mut l = before;
        let moving = l.speed > 0 && !matches!(l.mode, Mode::Off | Mode::Static) && l.brightness > 0;
        if moving {
            self.t += crate::app::elapsed(ui.ctx(), &mut self.t_at) as f32 * l.speed as f32 * 0.4;
            crate::app::animate(ui.ctx(), 33, 100);
        }
        let t = self.t;
        keyboard::draw(
            ui,
            &p,
            |_, x, y, w| Look { light: keyboard::effect(&before, x, y, w, t), selected: false, changed: false, locked: false, printed: true, swap: None, does: None },
            false,
            false,
        );
        let mut l2 = l;
        two(
            ui,
            self,
            |_, ui| {
                card(ui, &p, |ui| {
                    ui.set_min_height(278.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    heading(ui, "Effect");
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = eframe::egui::vec2(6.0, 6.0);
                        for (m, name) in EFFECTS {
                            // Whole buttons only: never split one over two lines.
                            if choice(ui, &p, name, l.mode == m).clicked() {
                                l.mode = m;
                            }
                        }
                    });
                    if l.mode.caps().color && l.mode != Mode::Static {
                        check_row(ui, &p, "Rainbow", &mut l.rainbow);
                    } else if !l.mode.caps().color && l.mode != Mode::Off {
                        muted(ui, &p, "This effect always uses every colour.");
                    }
                    if let Some(axis) = l.mode.direction_axis() {
                        row(ui, "Direction", |ui| {
                            let items: Vec<(Direction, &str)> = axis
                                .directions()
                                .into_iter()
                                .map(|d| {
                                    let n = match d {
                                        Direction::Left => "Left",
                                        Direction::Right => "Right",
                                        Direction::Up => "Up",
                                        Direction::Down => "Down",
                                    };
                                    (d, n)
                                })
                                .collect();
                            let mut d = l.direction.on_axis(axis);
                            if combo(ui, "direction", 150.0, &mut d, &items) {
                                l.direction = d;
                            }
                        });
                    }
                });
            },
            |app, ui| {
                card(ui, &p, |ui| {
                    ui.set_min_height(278.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    let caps = l2.mode.caps();
                    let plain = !l2.rainbow || l2.mode == Mode::Static;
                    let mut pick = None;
                    ui.horizontal(|ui| {
                        ui.set_min_height(34.0);
                        ui.label("Colour");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add_space((ui.available_width() - 262.0).max(0.0));
                                pick = app.swatches(ui, l2.color, plain);
                            });
                        });
                    });
                    pick = app.saved_colours(ui, l2.color, plain).or(pick);
                    if let Some(c) = pick {
                        l2.color = c;
                        l2.rainbow = false;
                    }
                    brightness(ui, &mut l2);
                    if caps.color {
                        if !plain {
                            muted(ui, &p, "Turn Rainbow off to change the colour strength.");
                        } else if app.colour_strength(ui) {
                            app.lights_changed();
                        }
                    }
                    if caps.speed {
                        speed(ui, &mut l2);
                    }
                });
            },
        );
        l2.mode = l.mode;
        l2.direction = l.direction;
        if l.rainbow != before.rainbow {
            l2.rainbow = l.rainbow;
        }
        fix_direction(&mut l2);
        if l2 != before {
            self.core.edit(|c| c.lighting = l2);
            self.lights_changed();
        }
    }

    pub fn colours_page(&mut self, ui: &mut Ui) {
        let p = self.p;
        let (now, colours) = {
            let c = self.core.cfg();
            (c.lighting.color, c.colours.clone())
        };
        let brush = self.brush.unwrap_or(now);
        let hit = keyboard::draw(
            ui,
            &p,
            |k, _, _, _| Look {
                light: colours.get(k).filter(|c| **c != Rgb(0, 0, 0)).map(|c| (col(*c), 0.55)),
                selected: false,
                changed: false,
                locked: false,
                printed: true,
                swap: None, does: None,
            },
            true,
            false,
        );
        if let Some(k) = hit.filter(|k| colours.get(*k) != Some(&brush)) {
            self.core.edit(|c| c.colours.insert(k.to_string(), brush));
        }
        let mut pick = None;
        card(ui, &p, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.horizontal_wrapped(|ui| {
                ui.set_min_height(36.0);
                heading(ui, "Paint with");
                pick = self.swatches(ui, brush, true);
                ui.add_space(12.0);
                ui.spacing_mut().item_spacing.x = 8.0;
                if button(ui, &p, "WASD and arrows").clicked() {
                    self.core.edit(|c| {
                        for k in ["w", "a", "s", "d", "up", "left", "down", "right"] {
                            c.colours.insert(k.into(), brush);
                        }
                    });
                }
                if button(ui, &p, "Fill all").clicked() {
                    self.core.edit(|c| c.colours = LAYOUT.iter().map(|k| (k.0.to_string(), brush)).collect());
                }
                if button(ui, &p, "Clear").clicked() {
                    self.core.edit(|c| c.colours.clear());
                }
            });
            pick = self.saved_colours(ui, brush, true).or(pick);
            let mut l = self.core.cfg().lighting;
            let mut changed = false;
            ui.columns(2, |c| {
                let mut b = l.brightness.max(1) as f32;
                if slider(&mut c[0], "Brightness", &mut b, 1.0..=10.0, 1.0, &l.brightness.max(1).to_string()).changed() {
                    l.brightness = b.round() as u8;
                    self.core.edit(|c| c.lighting.brightness = l.brightness);
                    changed = true;
                }
                changed |= self.colour_strength(&mut c[1]);
            });
            if changed {
                self.core.say("Not sent yet. Press Send to keyboard when you're ready.", false);
            }
            muted(ui, &p, "Keys without a colour stay dark. Choosing an effect on the Lighting page replaces these colours on the keyboard.");
        });
        if pick.is_some() {
            self.brush = pick;
        }
    }
}
