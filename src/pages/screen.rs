//! The picture on the keyboard's screen: preview, position, speed and long GIFs.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ak820::screen::MAX_FRAMES;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Rounding, Sense, Stroke, TextureHandle, Ui, Vec2};

use crate::app::{two, App};
use crate::core::Live;
use crate::picture::{self, Decoded};
use crate::platform;
use crate::store::{LongGif, Picture};
use crate::theme::bold;
use crate::widgets::*;

const MAX_ZOOM: f32 = 4.0;

type Slot = Arc<Mutex<Option<Result<Arc<Decoded>, String>>>>;

#[derive(Default)]
pub struct ScreenPage {
    /// The picture being shown, decoded in the background.
    open: Option<(String, Slot)>,
    tex: Option<(TextureHandle, (usize, [u32; 3]))>,
    /// Milliseconds into the GIF, and when that last moved.
    clock: f64,
    clock_at: f64,
    thumbs: HashMap<String, Thumb>,
    picked: Slot2,
}

type Slot2 = Arc<Mutex<Option<Result<Picture, String>>>>;

impl ScreenPage {
    /// Let go of the decoded picture.
    pub fn release(&mut self) {
        self.open = None;
        self.tex = None;
    }
}

enum Thumb {
    Loading(Slot),
    Ready(TextureHandle),
    Failed,
}

fn load(ctx: &egui::Context, path: std::path::PathBuf, first: bool) -> Slot {
    let slot: Slot = Arc::default();
    let (s, ctx) = (slot.clone(), ctx.clone());
    std::thread::spawn(move || {
        let r = picture::decode(&path, first).map(Arc::new);
        *s.lock().unwrap() = Some(r);
        ctx.request_repaint();
    });
    slot
}

fn texture(ctx: &egui::Context, name: &str, img: &image::RgbImage) -> TextureHandle {
    let c = egui::ColorImage::from_rgb([img.width() as usize, img.height() as usize], img);
    ctx.load_texture(name, c, egui::TextureOptions::LINEAR)
}

impl App {
    fn picture_added(&mut self, pic: Picture) {
        if let Some(e) = &mut self.editor {
            e.picture = Some(pic);
        } else {
            self.core.edit(|c| c.picture = Some(pic));
            self.core.say("Not sent yet. Press Send to keyboard when you're ready.", false);
        }
    }

    /// Open the file window without freezing the app.
    pub fn choose_picture(&mut self, ctx: &egui::Context) {
        let (slot, store, ctx) = (self.screen.picked.clone(), self.core.store().clone(), ctx.clone());
        std::thread::spawn(move || {
            if let Some(f) = platform::pick_picture() {
                *slot.lock().unwrap() = Some(store.add_picture(&f));
                ctx.request_repaint();
            }
        });
    }

    /// Pictures picked in the file window or dropped on the app.
    pub fn incoming_pictures(&mut self, ctx: &egui::Context) {
        let got = self.screen.picked.lock().unwrap().take();
        match got {
            Some(Ok(p)) => self.picture_added(p),
            Some(Err(e)) => self.core.say(e, true),
            None => {}
        }
        if let Some(f) = ctx.input(|i| i.raw.dropped_files.iter().find_map(|f| f.path.clone())) {
            // Copying a big file can take a while: not on the window's thread.
            let (slot, store, ctx) = (self.screen.picked.clone(), self.core.store().clone(), ctx.clone());
            std::thread::spawn(move || {
                *slot.lock().unwrap() = Some(store.add_picture(&f));
                ctx.request_repaint();
            });
        }
    }

    /// First frame of a picture, for lists.
    pub fn thumb(&mut self, ui: &mut Ui, pic: Option<&Picture>, size: f32) {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        let round = Rounding::same(8.0);
        ui.painter().rect(r, round, Color32::from_rgb(5, 7, 11), Stroke::new(1.0_f32, self.p.line));
        let Some(pic) = pic else { return };
        let key = format!("{}{:?}", pic.file, [pic.crop.zoom, pic.crop.x, pic.crop.y]);
        let path = self.core.store().picture_path(&pic.file);
        let t = self.screen.thumbs.entry(key.clone()).or_insert_with(|| Thumb::Loading(load(ui.ctx(), path, true)));
        if let Thumb::Loading(s) = t {
            let done = s.lock().unwrap().take();
            match done {
                Some(Ok(d)) => *t = Thumb::Ready(texture(ui.ctx(), &key, &picture::render(&d.frames[0], pic))),
                Some(Err(_)) => *t = Thumb::Failed,
                None => {}
            }
        }
        if let Thumb::Ready(h) = t {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            egui::Image::new((h.id(), r.size())).rounding(round).uv(uv).paint_at(ui, r.shrink(1.0));
        }
    }

    pub fn screen_page(&mut self, ui: &mut Ui, live: &Live) {
        let p = self.p;
        let before = self.core.cfg().picture.clone();
        let mut pic = before.clone();
        // Decode when a different picture is chosen.
        let decoded: Option<Result<Arc<Decoded>, String>> = match &pic {
            Some(x) => {
                if self.screen.open.as_ref().is_none_or(|(f, _)| *f != x.file) {
                    let path = self.core.store().picture_path(&x.file);
                    self.screen.open = Some((x.file.clone(), load(ui.ctx(), path, false)));
                    self.screen.tex = None;
                    self.screen.clock = 0.0;
                }
                self.screen.open.as_ref().and_then(|(_, s)| s.lock().unwrap().clone())
            }
            None => None,
        };
        let rate = self.core.cfg().secs_per_block;
        let mut pic2 = pic.clone();
        let d2 = decoded.clone();
        two(
            ui,
            self,
            |app, ui| {
                card(ui, &p, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.vertical_centered(|ui| {
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(244.0), Sense::click_and_drag());
                        ui.painter().rect_filled(r, Rounding::same(20.0), Color32::from_rgb(5, 7, 11));
                        let inner = r.shrink(10.0);
                        match (&mut pic, &decoded) {
                            (Some(x), Some(Ok(d))) => {
                                app.preview(ui, inner, x, d);
                                if resp.dragged() && resp.drag_delta() != Vec2::ZERO {
                                    let img = &d.frames[0];
                                    let (w, h) = img.dimensions();
                                    let (_, _, side) = x.crop.rect(w, h);
                                    let k = side / inner.width();
                                    let c = x.crop.clamped(w, h);
                                    x.crop.x = c.x - resp.drag_delta().x * k / w as f32;
                                    x.crop.y = c.y - resp.drag_delta().y * k / h as f32;
                                    x.crop = x.crop.clamped(w, h);
                                }
                                let wheel = if resp.hovered() { ui.input(|i| i.raw_scroll_delta.y) } else { 0.0 };
                                if wheel != 0.0 {
                                    x.crop.zoom = (x.crop.zoom * (1.0 + wheel / 400.0)).clamp(1.0, MAX_ZOOM);
                                }
                                resp.on_hover_cursor(egui::CursorIcon::Grab);
                            }
                            (_, Some(Err(e))) => {
                                ui.put(inner, egui::Label::new(RichText::new(e).color(Color32::WHITE)).wrap());
                            }
                            (Some(_), None) => {
                                ui.put(inner, egui::Spinner::new());
                            }
                            (None, _) => {
                                ui.put(inner, egui::Label::new(RichText::new("Drop a picture or GIF here").color(Color32::from_rgb(0xA3, 0xAF, 0xC4))));
                            }
                        }
                        if pic.is_some() {
                            muted(ui, &p, "Drag to move the picture, scroll to zoom.");
                        }
                        ui.horizontal(|ui| {
                            let w = if pic.is_some() { 268.0 } else { 190.0 };
                            ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                            if let Some(x) = &mut pic {
                                if button(ui, &p, "Centre").clicked() {
                                    x.crop = Default::default();
                                }
                            }
                            if button(ui, &p, "Choose a picture or GIF").clicked() {
                                app.choose_picture(ui.ctx());
                            }
                        });
                    });
                    ui.separator();
                    row(ui, "Keyboard screen", |ui| {
                        if button(ui, &p, "Show the clock").on_hover_text("Sets the clock to the PC's time and shows it").clicked() && live.conn.ready() {
                            app.core.send_clock();
                        }
                        if button(ui, &p, "Show my picture").clicked() && live.conn.ready() {
                            app.core.show_picture();
                        }
                    });
                    muted(ui, &p, "You can use both on the dongle or the cable. Show my picture is still being tested. If nothing changes, press Fn + Del on the keyboard instead.");
                });
            },
            |app, ui| {
                card(ui, &p, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    if let Some(x) = &mut pic2 {
                        let n = match &d2 {
                            Some(Ok(d)) => d.frames.len(),
                            _ => 0,
                        };
                        ui.add(egui::Label::new(RichText::new(&x.name).font(bold(14.0))).truncate());
                        if n > 1 {
                            muted(ui, &p, format!("{n} frames"));
                        }
                        let zoom = format!("{:.1}×", x.crop.zoom);
                        slider(ui, "Zoom", &mut x.crop.zoom, 1.0..=MAX_ZOOM, 0.1, &zoom);
                        if n > 1 {
                            let s = format!("{}×", x.speed);
                            slider(ui, "Speed", &mut x.speed, 0.5..=2.0, 0.25, &s);
                        }
                        if n > MAX_FRAMES {
                            ui.separator();
                            ui.label(format!("The keyboard holds {MAX_FRAMES} frames, so this GIF is too long. Choose what to do:"));
                            ui.horizontal_wrapped(|ui| {
                                for (l, t) in [(LongGif::Section, "Keep a section"), (LongGif::Whole, "Keep it all, less smooth")] {
                                    if choice(ui, &p, t, x.long == l).clicked() {
                                        x.long = l;
                                    }
                                }
                            });
                            if x.long == LongGif::Section {
                                let max = n - MAX_FRAMES;
                                let mut v = (x.start.min(max) + 1) as f32;
                                let s = format!("{v}");
                                if slider(ui, "Start at", &mut v, 1.0..=(max + 1) as f32, 1.0, &s).changed() {
                                    x.start = v as usize - 1;
                                    app.screen.clock = 0.0;
                                }
                                let a = x.start.min(max) + 1;
                                muted(ui, &p, format!("Using frames {a} to {} of {n}.", a + MAX_FRAMES - 1));
                            } else {
                                muted(ui, &p, format!("Using {MAX_FRAMES} frames spread across the whole GIF."));
                            }
                        }
                        if n > 0 {
                            ui.separator();
                            row(ui, "Time to send", |ui| {
                                ui.label(RichText::new(picture::how_long(n.min(MAX_FRAMES), rate)).font(bold(14.0)));
                            });
                        }
                        muted(ui, &p, "Sending a new picture may replace the one already on the keyboard.");
                    } else {
                        muted(ui, &p, "Choose a picture or GIF and its settings show here.");
                    }
                });
            },
        );
        // Both cards edit the same picture: take whichever changed.
        let after = if pic != before { pic } else { pic2 };
        if after != before && after.is_some() {
            self.core.edit(|c| c.picture = after);
        }
    }

    /// Play the picture exactly as the keyboard will.
    fn preview(&mut self, ui: &mut Ui, r: Rect, pic: &Picture, d: &Decoded) {
        let frames = picture::chosen(&d.ms, pic);
        let total: u32 = frames.iter().map(|f| f.1).sum();
        let mut i = frames[0].0;
        if total > 0 {
            self.screen.clock += crate::app::elapsed(ui.ctx(), &mut self.screen.clock_at) * 1000.0;
            let mut t = (self.screen.clock % total as f64) as u32;
            for (f, ms) in &frames {
                i = *f;
                if t < *ms {
                    // People watch this next to the keyboard, so it keeps its speed behind other windows too.
                    crate::app::animate(ui.ctx(), (*ms - t).max(1) as u64, 0);
                    break;
                }
                t -= ms;
            }
        }
        let key = (i, [pic.crop.zoom, pic.crop.x, pic.crop.y].map(f32::to_bits));
        if self.screen.tex.as_ref().is_none_or(|(_, k)| *k != key) {
            let img = picture::render(&d.frames[i], pic);
            let c = egui::ColorImage::from_rgb([img.width() as usize, img.height() as usize], &img);
            match &mut self.screen.tex {
                Some((h, k)) => {
                    h.set(c, egui::TextureOptions::LINEAR);
                    *k = key;
                }
                None => self.screen.tex = Some((ui.ctx().load_texture("preview", c, egui::TextureOptions::LINEAR), key)),
            }
        }
        if let Some((h, _)) = &self.screen.tex {
            egui::Image::new((h.id(), r.size())).rounding(Rounding::same(10.0)).paint_at(ui, r);
        }
    }
}
