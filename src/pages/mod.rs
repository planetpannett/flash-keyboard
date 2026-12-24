//! The seven pages.

pub mod editor;
pub mod keyboard;
pub mod keys;
pub mod lights;
pub mod macros;
pub mod profiles;
pub mod screen;
pub mod settings;

use ak820::Rgb;
use eframe::egui::{self, Rounding, Sense, Stroke, Ui, Vec2};

use crate::app::{App, Page};
use crate::core::Live;
use crate::store::MAX_SAVED_COLOURS;
use crate::widgets::*;

pub const SWATCHES: [(&str, Rgb); 6] = [
    ("Amber", Rgb(0xFF, 0xB2, 0x24)),
    ("Red", Rgb(0xFF, 0x3B, 0x30)),
    ("Green", Rgb(0x2F, 0xD3, 0x6B)),
    ("Cyan", Rgb(0x22, 0xC7, 0xE6)),
    ("Blue", Rgb(0x3F, 0x7B, 0xFF)),
    ("Pink", Rgb(0xFF, 0x4F, 0xA3)),
];

impl App {
    pub fn page_ui(&mut self, ui: &mut Ui, live: &Live) {
        match self.page {
            Page::Lighting => self.lighting_page(ui),
            Page::Colours => self.colours_page(ui),
            Page::Keys => self.keys_page(ui),
            Page::Macros => self.macros_page(ui),
            Page::Screen => self.screen_page(ui, live),
            Page::Profiles if self.editor.is_some() => self.editor_page(ui),
            Page::Profiles => self.profiles_page(ui, live),
            Page::Settings => self.settings_page(ui, live),
        }
    }

    /// The six ready-made colours and the full colour picker. `on` = a plain colour is in use.
    pub fn swatches(&mut self, ui: &mut Ui, now: Rgb, on: bool) -> Option<Rgb> {
        let p = self.p;
        let mut out = None;
        ui.spacing_mut().item_spacing.x = 4.0;
        for (name, c) in SWATCHES {
            if swatch(ui, &p, col(c), on && c == now, name).clicked() {
                out = Some(c);
            }
        }
        let mut c = [now.0, now.1, now.2];
        ui.spacing_mut().interact_size = Vec2::new(44.0, 28.0);
        if ui.color_edit_button_srgb(&mut c).on_hover_text("Any colour").changed() {
            out = Some(Rgb(c[0], c[1], c[2]));
        }
        out
    }

    /// The 10 saved colours, the same everywhere. Returns a colour when one is picked.
    pub fn saved_colours(&mut self, ui: &mut Ui, now: Rgb, on: bool) -> Option<Rgb> {
        let p = self.p;
        let saved = self.core.cfg().saved_colours.clone();
        let mut out = None;
        ui.horizontal(|ui| {
            ui.label("Saved colours");
            ui.label(egui::RichText::new(format!("{} of {MAX_SAVED_COLOURS}", saved.len())).color(p.muted));
            if !saved.is_empty() && choice(ui, &p, if self.removing { "Done" } else { "Remove" }, self.removing).clicked() {
                self.removing = !self.removing;
            }
        });
        if saved.is_empty() {
            self.removing = false;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            for i in 0..MAX_SAVED_COLOURS {
                if let Some(c) = saved.get(i).copied() {
                    let hex = format!("#{c}");
                    let r = swatch(ui, &p, col(c), on && !self.removing && c == now, &if self.removing { format!("Remove {hex}") } else { hex });
                    if self.removing {
                        let light = c.0 as u32 * 3 + c.1 as u32 * 6 + c.2 as u32 > 1200;
                        let s = Stroke::new(2.0_f32, if light { egui::Color32::BLACK } else { egui::Color32::WHITE });
                        let m = r.rect.center();
                        ui.painter().line_segment([m + Vec2::splat(-5.0), m + Vec2::splat(5.0)], s);
                        ui.painter().line_segment([m + Vec2::new(5.0, -5.0), m + Vec2::new(-5.0, 5.0)], s);
                    }
                    if r.clicked() {
                        if self.removing {
                            self.core.edit(|x| {
                                x.saved_colours.remove(i);
                            });
                            self.core.say("Colour removed.", false);
                            break;
                        }
                        out = Some(c);
                    }
                    continue;
                }
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::click());
                let b = r.shrink(3.0);
                if resp.hovered() {
                    ui.painter().rect_filled(b, Rounding::same(7.0), p.field);
                }
                dashed(ui, b, p.muted);
                let s = Stroke::new(1.4_f32, p.muted);
                ui.painter().line_segment([b.center() - Vec2::X * 4.5, b.center() + Vec2::X * 4.5], s);
                ui.painter().line_segment([b.center() - Vec2::Y * 4.5, b.center() + Vec2::Y * 4.5], s);
                let resp = resp.on_hover_text("Save the current colour here");
                if resp.clicked() {
                    match self.core.edit(|x| x.save_colour(now)) {
                        Ok(()) => self.core.say("Colour saved.", false),
                        Err(e) => self.core.say(e, true),
                    }
                }
            }
        });
        out
    }
}
