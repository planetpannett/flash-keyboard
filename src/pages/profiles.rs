//! The list of saved profiles.

use eframe::egui::{self, RichText, Ui};

use super::editor::Editor;
use super::lights::effect_name;
use super::SWATCHES;
use crate::app::App;
use crate::core::Live;
use crate::platform;
use crate::store::Profile;
use crate::theme::bold;
use crate::widgets::*;
use ak820::lighting::Mode;

/// "Rolling, rainbow, key changes"
pub fn look(p: &Profile) -> String {
    let l = &p.lighting;
    let mut s = effect_name(l.mode).to_string();
    if l.mode != Mode::Off {
        if !l.mode.caps().color || (l.rainbow && l.mode != Mode::Static) {
            s += ", rainbow";
        } else {
            s += ", ";
            s += &SWATCHES.iter().find(|x| x.1 == l.color).map(|x| x.0.to_lowercase()).unwrap_or_else(|| "own colour".into());
        }
    }
    if p.colours.is_some() {
        s += ", own key colours";
    }
    if p.keys.is_some() {
        s += ", key changes";
    }
    s
}

impl App {
    pub fn profiles_page(&mut self, ui: &mut Ui, live: &Live) {
        let p = self.p;
        let (list, active) = {
            let c = self.core.cfg();
            (c.profiles.clone(), c.active.clone())
        };
        card(ui, &p, |ui| {
            if list.is_empty() {
                muted(ui, &p, "No profiles saved yet. Make one below.");
            }
            ui.spacing_mut().item_spacing.y = 8.0;
            let h = self.list_height(ui, 50.0);
            egui::ScrollArea::vertical().id_salt("profiles").max_height(h).show(ui, |ui| {
                for (i, x) in list.iter().enumerate() {
                    ui.push_id(i, |ui| {
                        ui.horizontal(|ui| {
                            self.thumb(ui, x.picture.as_ref(), 72.0);
                            ui.add_space(8.0);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let used = active.as_ref() == Some(&x.name);
                                let b = if used { button(ui, &p, "In use") } else { primary(ui, &p, "Use") };
                                if b.on_hover_text(if used { "Send this profile again" } else { "Switch to this profile" }).clicked() && !live.busy {
                                    if live.conn.ready() {
                                        self.lights_due = None;
                                        self.core.use_profile(&x.name);
                                    } else {
                                        self.core.say(live.conn.text(), true);
                                    }
                                }
                                if self.confirm_delete.as_ref() == Some(&x.name) {
                                    if button(ui, &p, "Keep").clicked() {
                                        self.confirm_delete = None;
                                    }
                                    if button(ui, &p, "Yes, delete").clicked() {
                                        self.core.edit(|c| {
                                            c.profiles.remove(i);
                                            if c.active.as_ref() == Some(&x.name) {
                                                c.active = None;
                                            }
                                        });
                                        self.confirm_delete = None;
                                        self.core.say(format!("{} deleted.", x.name), false);
                                    }
                                } else {
                                    if button(ui, &p, "Delete").clicked() {
                                        self.confirm_delete = Some(x.name.clone());
                                    }
                                    if button(ui, &p, "Edit").clicked() {
                                        self.editor = Some(Editor::edit(&self.core.cfg(), i));
                                    }
                                }
                                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        ui.add(egui::Label::new(RichText::new(&x.name).font(bold(16.0))).truncate());
                                        ui.add(egui::Label::new(RichText::new(look(x)).color(p.muted)).truncate());
                                        let t = x.picture.as_ref().map(|q| q.name.as_str()).unwrap_or("Keeps the picture on the keyboard");
                                        ui.add(egui::Label::new(RichText::new(t).color(p.muted)).truncate());
                                    });
                                });
                            });
                        });
                    });
                    ui.separator();
                }
            });
            ui.horizontal(|ui| {
                if primary(ui, &p, "New profile").clicked() {
                    self.editor = Some(Editor::new(&self.core.cfg()));
                }
                if button(ui, &p, "Import").clicked() {
                    let (core, ctx) = (self.core.clone(), ui.ctx().clone());
                    std::thread::spawn(move || {
                        if let Some(f) = platform::pick_import() {
                            let store = core.store().clone();
                            // Read the file first, so the window never waits for the disk.
                            let mut copy = core.cfg().clone();
                            let had = copy.profiles.len();
                            let r = store.import(&f, &mut copy);
                            if r.is_ok() {
                                core.edit(|c| c.add_profiles(copy.profiles.split_off(had)));
                            }
                            match r {
                                Ok(1) => core.say("1 profile added.", false),
                                Ok(n) => core.say(format!("{n} profiles added."), false),
                                Err(e) => core.say(e, true),
                            }
                            ctx.request_repaint();
                        }
                    });
                }
                if !list.is_empty() && button(ui, &p, "Export").on_hover_text("Save all your profiles and their pictures to one file").clicked() {
                    let (core, ctx) = (self.core.clone(), ui.ctx().clone());
                    std::thread::spawn(move || {
                        if let Some(f) = platform::pick_export() {
                            let list = core.cfg().profiles.clone();
                            match core.store().export(&list, &f) {
                                Ok(()) => core.say("Profiles exported.", false),
                                Err(e) => core.say(e, true),
                            }
                            ctx.request_repaint();
                        }
                    });
                }
            });
        });
    }
}
