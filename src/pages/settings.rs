//! Keyboard settings, app settings and About.

use ak820::profile::{FnMode, SleepTime};
use eframe::egui::{self, RichText, Ui, Vec2};

use crate::app::{two, App};
use crate::core::Live;
use crate::platform;
use crate::store::ThemeChoice;
use crate::theme::{display, regular};
use crate::update;
use crate::widgets::*;

const GITHUB: &str = "https://github.com/planetpannett/flash-keyboard";

impl App {
    pub fn settings_page(&mut self, ui: &mut Ui, _live: &Live) {
        let p = self.p;
        two(
            ui,
            self,
            |app, ui| {
                card(ui, &p, |ui| {
                    ui.set_min_height(300.0);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    heading(ui, "Keyboard");
                    let (before, before_sleep) = {
                        let c = app.core.cfg();
                        (c.system, c.app_sleep)
                    };
                    let (mut s, mut app_sleep) = (before, before_sleep);
                    row(ui, "Sleep after", |ui| {
                        let mut v = (s.sleep, app_sleep.filter(|_| s.sleep == SleepTime::Min30));
                        let items = [
                            ((SleepTime::Min1, None), "1 minute"),
                            ((SleepTime::Min5, None), "5 minutes"),
                            ((SleepTime::Min30, Some(10)), "10 minutes"),
                            ((SleepTime::Min30, Some(15)), "15 minutes"),
                            ((SleepTime::Min30, Some(20)), "20 minutes"),
                            ((SleepTime::Min30, None), "30 minutes"),
                            ((SleepTime::Never, None), "Never"),
                        ];
                        if combo(ui, "sleep", 160.0, &mut v, &items) {
                            (s.sleep, app_sleep) = v;
                        }
                    });
                    if app_sleep.is_some() && s.sleep == SleepTime::Min30 {
                        muted(ui, &p, "Flash Keyboard must be running for this one, in the tray is fine. Otherwise it's 30 minutes.");
                    }
                    row(ui, "Fn key", |ui| {
                        combo(ui, "fn", 160.0, &mut s.fn_mode, &[(FnMode::Hold, "Hold"), (FnMode::Toggle, "Press on and off")]);
                    });
                    row(ui, "Key response level", |ui| {
                        combo(ui, "response", 160.0, &mut s.response, &[(1, "1 (fastest)"), (2, "2 (default)"), (3, "3"), (4, "4"), (5, "5 (slowest)")]);
                    });
                    check_row(ui, &p, "Block the Windows key", &mut s.block_win);
                    check_row(ui, &p, "Block Alt + Tab", &mut s.block_alt_tab);
                    check_row(ui, &p, "Block Alt + F4", &mut s.block_alt_f4);
                    if s != before || app_sleep != before_sleep {
                        app.core.edit(|c| (c.system, c.app_sleep) = (s, app_sleep));
                        app.core.say("Not sent yet. Press Send to keyboard when you're ready.", false);
                    }
                    row(ui, "Factory reset", |ui| {
                        muted(ui, &p, "Hold Fn + Space for 3 to 5 seconds");
                    });
                });
            },
            |app, ui| {
                card(ui, &p, |ui| {
                    ui.set_min_height(300.0);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    heading(ui, "App");
                    let theme = app.core.cfg().theme;
                    row(ui, "Appearance", |ui| {
                        for (t, n) in [(ThemeChoice::Dark, "Dark"), (ThemeChoice::Light, "Light"), (ThemeChoice::Auto, "Auto")] {
                            if choice(ui, &p, n, theme == t).clicked() {
                                app.core.edit(|c| c.theme = t);
                            }
                        }
                    });
                    let (mut start, mut tray, mut clock) = {
                        let c = app.core.cfg();
                        (c.start_with_windows, c.keep_in_tray, c.clock_on_start)
                    };
                    if check_row(ui, &p, "Start with Windows", &mut start) {
                        app.core.edit(|c| c.start_with_windows = start);
                        let core = app.core.clone();
                        std::thread::spawn(move || {
                            if !core.demo() && !platform::set_autostart(start) {
                                core.edit(|c| c.start_with_windows = !start);
                                core.say("Windows wouldn't save that setting.", true);
                            }
                        });
                    }
                    if check_row(ui, &p, "Keep running in the tray when closed", &mut tray) {
                        app.core.edit(|c| c.keep_in_tray = tray);
                    }
                    if check_row(ui, &p, "Set the screen clock when the app starts", &mut clock) {
                        app.core.edit(|c| c.clock_on_start = clock);
                    }
                    if clock {
                        muted(ui, &p, "The keyboard's screen shows the clock after this, not your picture.");
                    }
                });
            },
        );
        card(ui, &p, |ui| {
            ui.horizontal(|ui| {
                ui.image((self.logo.id(), Vec2::splat(72.0)));
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.label(RichText::new("Flash Keyboard").font(display(20.0)));
                    muted(ui, &p, format!("Version {}, for the Ajazz AK820 Pro", env!("CARGO_PKG_VERSION")));
                    if ui.link(RichText::new("github.com/planetpannett/flash-keyboard").color(p.accent_text)).clicked() {
                        update::open_url(GITHUB);
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.vertical(|ui| {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
                            let found = self.up.found.as_ref().map(|r| r.version.clone());
                            if let Some(v) = found.filter(|_| !self.up.downloading) {
                                if primary(ui, &p, &format!("Install version {v}")).clicked() {
                                    self.install_update(ui.ctx());
                                }
                            } else if primary(ui, &p, "Check for updates").clicked() && !self.up.downloading {
                                self.check_updates(ui.ctx());
                            }
                            let t = if self.up.text.is_empty() { "Not checked yet" } else { &self.up.text };
                            ui.label(RichText::new(t).font(regular(13.0)).color(p.muted));
                        });
                    });
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                let mut on = self.core.cfg().check_updates;
                if check(ui, &p, &mut on, "Check for updates when the app starts") {
                    self.core.edit(|c| c.check_updates = on);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("Built by Claude. Keyboard code based on ak820-rs by deddroid (MIT).").font(regular(13.0)).color(p.muted));
                });
            });
        });
    }
}
