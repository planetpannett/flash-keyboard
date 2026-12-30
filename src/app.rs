//! The window: title bar, menu, bottom bar and the messages above each page.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Align2, Color32, Layout, Pos2, Rect, RichText, Rounding, Sense, Stroke, Ui, Vec2};

use crate::core::{Conn, Core, Live};
use crate::pages::{editor::Editor, keys::KeysPage, macros::MacrosPage, screen::ScreenPage};
use crate::store::{Store, ThemeChoice};
use crate::theme::{self, bold, display, medium, regular, Palette};
use crate::update;
use crate::widgets::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Lighting,
    Colours,
    Keys,
    Macros,
    Screen,
    Profiles,
    Settings,
}

pub const PAGES: [(Page, &str, Icon, &str); 7] = [
    (Page::Lighting, "Lighting", Icon::Light, "Changes show on the keyboard straight away."),
    (Page::Colours, "Key colours", Icon::Palette, "Pick a colour, then click the keys you want it on."),
    (Page::Keys, "Keys", Icon::Keys, "Click a key, then choose what it does."),
    (Page::Macros, "Macros", Icon::Play, "Record a set of key presses and play them with one key."),
    (Page::Screen, "Screen", Icon::Picture, "Put your own picture or GIF on the keyboard screen."),
    (Page::Profiles, "Profiles", Icon::Copy, "Save a picture or GIF with your lighting, then switch both in one click."),
    (Page::Settings, "Settings", Icon::Settings, "How the keyboard and this app behave."),
];

pub enum Event {
    Update(Result<Option<update::Release>, String>),
    Updating(Result<(), String>),
}

#[derive(Default)]
pub struct UpdateState {
    pub checking: bool,
    pub found: Option<update::Release>,
    pub text: String,
    pub downloading: bool,
}

pub struct App {
    pub core: Core,
    pub p: Palette,
    applied: Option<Palette>,
    pub page: Page,
    /// When to send lighting: a moment after the last change, once the mouse is let go.
    pub lights_due: Option<Instant>,
    pub removing: bool,
    /// Windows is changing layout.
    pub switching: Arc<std::sync::atomic::AtomicBool>,
    /// Colour being painted with on the Key colours page.
    pub brush: Option<ak820::Rgb>,
    pub t: f32,
    /// When `t` last moved.
    pub t_at: f64,
    view: Rect,
    /// Height for the keyboard drawing on each page.
    room: std::collections::HashMap<u8, f32>,
    pub keys: KeysPage,
    pub macros: MacrosPage,
    pub screen: ScreenPage,
    pub editor: Option<Editor>,
    pub confirm_delete: Option<String>,
    pub up: UpdateState,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    pub logo: egui::TextureHandle,
    small_logo: egui::TextureHandle,
    /// Set by `--shot`: save a picture of each page and close (used for the README).
    shots: Option<Shots>,
    quitting: bool,
    #[cfg(windows)]
    tray: Option<crate::tray::TrayHandle>,
    #[cfg(windows)]
    hide_after: u8,
}

pub struct Start {
    pub store: Store,
    pub demo: Option<Conn>,
    pub shots: Option<std::path::PathBuf>,
    pub page: Page,
    pub hidden: bool,
}

struct Shots {
    dir: std::path::PathBuf,
    todo: Vec<(&'static str, Page, bool)>,
    frames: u32,
    asked: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, start: Start) -> Self {
        let ctx = cc.egui_ctx.clone();
        theme::install_fonts(&ctx);
        let c2 = ctx.clone();
        let core = Core::start(start.store, start.demo, Arc::new(move || c2.request_repaint()));
        let tex = |name: &str, n: usize, b: &[u8]| {
            ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied([n, n], b), egui::TextureOptions::LINEAR)
        };
        let logo = tex("logo", 128, include_bytes!("../assets/logo_128.rgba"));
        let small_logo = tex("small", 64, include_bytes!("../assets/small_64.rgba"));
        let (tx, rx) = channel();
        #[cfg(windows)]
        let tray = {
            use crate::tray::TrayEvent;
            let (c, ctx2) = (core.clone(), ctx.clone());
            crate::tray::start(Arc::new(move |e: TrayEvent| match e {
                TrayEvent::Open => {
                    crate::platform::show_app_window(true);
                    ctx2.request_repaint();
                }
                TrayEvent::Profile(n) => c.use_profile(&n),
                TrayEvent::Undo => c.undo(),
                TrayEvent::Exit => {
                    c.flush();
                    std::process::exit(0)
                }
            }))
        };
        #[cfg(windows)]
        if let Some(t) = tray.clone() {
            // On its own thread, because the window doesn't update while it is hidden.
            let c = core.clone();
            std::thread::spawn(move || {
                let mut last = None;
                let mut seen = u64::MAX;
                loop {
                    seen = c.wait_for_change(seen, Duration::from_secs(60));
                    let status = c.live().conn.text();
                    let m = {
                        let c = c.cfg();
                        crate::tray::TrayMenu {
                            status,
                            profiles: c.profiles.iter().map(|p| p.name.clone()).collect(),
                            active: c.active.clone(),
                            can_undo: !c.undo.is_empty(),
                        }
                    };
                    if last.as_ref() != Some(&m) {
                        t.set_menu(m.clone());
                        last = Some(m);
                    }
                    // At most a few times a second, however fast things change.
                    std::thread::sleep(Duration::from_millis(200));
                }
            });
        }
        let mut app = App {
            p: theme::DARK,
            applied: None,
            page: start.page,
            lights_due: None,
            removing: false,
            switching: Default::default(),
            brush: None,
            t: 0.0,
            t_at: 0.0,
            view: Rect::NOTHING,
            room: Default::default(),
            keys: KeysPage::default(),
            macros: MacrosPage::default(),
            screen: ScreenPage::default(),
            editor: None,
            confirm_delete: None,
            up: UpdateState::default(),
            tx,
            rx,
            logo,
            small_logo,
            shots: start.shots.map(|dir| Shots {
                dir,
                todo: vec![
                    ("lighting", Page::Lighting, false),
                    ("key-colours", Page::Colours, false),
                    ("keys", Page::Keys, false),
                    ("macros", Page::Macros, false),
                    ("screen", Page::Screen, false),
                    ("profiles", Page::Profiles, false),
                    ("profile-editor", Page::Profiles, true),
                    ("settings", Page::Settings, false),
                ],
                frames: 0,
                asked: false,
            }),
            quitting: false,
            #[cfg(windows)]
            tray,
            #[cfg(windows)]
            hide_after: if start.hidden { 2 } else { 0 },
            core,
        };
        if app.core.cfg().check_updates && !app.core.demo() {
            app.check_updates(&ctx);
        }
        app
    }

    /// Height left in the window below this point, keeping `below` free, for lists that scroll
    /// inside their card so the page itself doesn't.
    pub fn list_height(&self, ui: &Ui, below: f32) -> f32 {
        (self.view.bottom() - 34.0 - ui.cursor().top() - below).max(96.0)
    }

    pub fn check_updates(&mut self, ctx: &egui::Context) {
        if self.up.checking {
            return;
        }
        self.up.checking = true;
        self.up.text = "Checking…".into();
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Event::Update(update::check()));
            ctx.request_repaint();
        });
    }

    pub fn install_update(&mut self, ctx: &egui::Context) {
        let Some(rel) = self.up.found.clone() else { return };
        self.up.downloading = true;
        self.up.text = "Downloading…".into();
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Event::Updating(update::download_and_run(&rel)));
            ctx.request_repaint();
        });
    }

    fn events(&mut self) {
        while let Ok(e) = self.rx.try_recv() {
            match e {
                Event::Update(r) => {
                    self.up.checking = false;
                    match r {
                        Ok(Some(rel)) => {
                            self.up.text = format!("Version {} is available.", rel.version);
                            self.up.found = Some(rel);
                        }
                        Ok(None) => self.up.text = "You have the latest version.".into(),
                        Err(e) => self.up.text = e,
                    }
                }
                Event::Updating(r) => {
                    self.up.downloading = false;
                    self.up.text = r.err().unwrap_or_else(|| "The installer is opening.".into());
                }
            }
        }
    }

    /// Call after any lighting change.
    pub fn lights_changed(&mut self) {
        self.lights_due = Some(Instant::now() + Duration::from_millis(350));
    }

    fn send_due_lights(&mut self, ctx: &egui::Context) {
        let Some(at) = self.lights_due else { return };
        let now = Instant::now();
        if now >= at && !ctx.input(|i| i.pointer.any_down()) {
            self.lights_due = None;
            self.core.send_lighting();
        } else {
            ctx.request_repaint_after(Duration::from_millis(60).max(at.saturating_duration_since(now)));
        }
    }

    fn close(&mut self, ctx: &egui::Context) {
        #[cfg(windows)]
        if self.tray.is_some() && self.core.cfg().keep_in_tray {
            crate::platform::show_app_window(false);
            // A long GIF takes a lot of memory; load it again when the window comes back.
            self.screen.release();
            return;
        }
        self.quitting = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn title_bar(&mut self, ctx: &egui::Context) {
        let p = self.p;
        egui::TopBottomPanel::top("title").exact_height(48.0).show_separator_line(false).frame(egui::Frame::none().fill(p.side)).show(ctx, |ui| {
            let r = ui.max_rect();
            ui.painter().hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, p.line));
            let drag = Rect::from_min_max(r.min, Pos2::new(r.right() - 138.0, r.bottom()));
            let resp = ui.interact(drag, ui.id().with("drag"), Sense::click_and_drag());
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            if resp.double_clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
            } else if resp.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            ui.painter().image(self.small_logo.id(), Rect::from_center_size(Pos2::new(r.left() + 28.0, r.center().y), Vec2::splat(26.0)), uv, Color32::WHITE);
            ui.painter().text(Pos2::new(r.left() + 50.0, r.center().y), Align2::LEFT_CENTER, "Flash Keyboard", display(16.0), p.text);
            for (i, name) in ["Close", "Maximise", "Minimise"].iter().enumerate() {
                let b = Rect::from_min_size(Pos2::new(r.right() - 46.0 * (i as f32 + 1.0), r.top()), Vec2::new(46.0, 47.0));
                let resp = ui.interact(b, ui.id().with(name), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, *name));
                if resp.hovered() {
                    ui.painter().rect_filled(b, Rounding::ZERO, if i == 0 { Color32::from_rgb(0xC4, 0x2B, 0x1C) } else { p.line });
                }
                let s = Stroke::new(1.2_f32, if i == 0 && resp.hovered() { Color32::WHITE } else { p.text });
                let (c, k) = (b.center(), 5.0);
                let q = ui.painter();
                match i {
                    0 => {
                        q.line_segment([c + Vec2::new(-k, -k), c + Vec2::new(k, k)], s);
                        q.line_segment([c + Vec2::new(k, -k), c + Vec2::new(-k, k)], s);
                    }
                    1 if max => {
                        q.rect_stroke(Rect::from_min_size(c + Vec2::new(-k, -k + 2.0), Vec2::splat(8.0)), Rounding::ZERO, s);
                        q.line_segment([c + Vec2::new(-k + 2.0, -k), c + Vec2::new(k, -k)], s);
                        q.line_segment([c + Vec2::new(k, -k), c + Vec2::new(k, k - 2.0)], s);
                    }
                    1 => {
                        q.rect_stroke(Rect::from_center_size(c, Vec2::splat(9.5)), Rounding::ZERO, s);
                    }
                    _ => {
                        q.line_segment([c + Vec2::new(-k, 0.0), c + Vec2::new(k, 0.0)], s);
                    }
                }
                if resp.clicked() {
                    match i {
                        0 => self.close(ctx),
                        1 => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max)),
                        _ => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                    }
                }
            }
        });
    }

    fn menu_bar(&mut self, ctx: &egui::Context, live: &Live) {
        let p = self.p;
        let f = egui::Frame::none().fill(p.side).inner_margin(egui::Margin::symmetric(12.0, 14.0));
        egui::SidePanel::left("menu").exact_width(190.0).resizable(false).show_separator_line(false).frame(f).show(ctx, |ui| {
            let full = ui.max_rect().expand2(Vec2::new(12.0, 14.0));
            ui.painter().vline(full.right() - 0.5, full.y_range(), Stroke::new(1.0_f32, p.line));
            ui.spacing_mut().item_spacing.y = 4.0;
            for (page, name, i, _) in PAGES {
                let on = self.page == page;
                let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, name));
                if on || resp.hovered() {
                    ui.painter().rect_filled(r, Rounding::same(8.0), if on { p.accent_bg } else { p.card });
                }
                let c = if on { p.accent_text } else { p.text };
                icon(ui, i, Rect::from_center_size(Pos2::new(r.left() + 21.0, r.center().y), Vec2::splat(18.0)), c);
                ui.painter().text(Pos2::new(r.left() + 42.0, r.center().y), Align2::LEFT_CENTER, name, medium(14.0), c);
                if resp.clicked() && !on {
                    self.page = page;
                    self.editor = None;
                    self.removing = false;
                    self.confirm_delete = None;
                }
            }
            ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                let c = if live.conn.ready() { p.ok } else { p.accent_text };
                ui.add(egui::Label::new(RichText::new(live.conn.text()).font(regular(13.0)).color(c)).wrap());
                ui.label(RichText::new("AK820 Pro").font(bold(14.0)));
                if let Some(r) = &self.up.found {
                    let t = RichText::new(format!("Version {} available", r.version)).font(medium(13.0)).color(p.accent_text);
                    if ui.add(egui::Button::new(t).fill(p.accent_bg).stroke(Stroke::NONE)).clicked() {
                        self.page = Page::Settings;
                    }
                }
            });
        });
    }

    fn bottom_bar(&mut self, ctx: &egui::Context, live: &Live) {
        let p = self.p;
        let f = egui::Frame::none().fill(p.side).inner_margin(egui::Margin::symmetric(26.0, 0.0));
        egui::TopBottomPanel::bottom("status").exact_height(60.0).show_separator_line(false).frame(f).show(ctx, |ui| {
            let r = ui.max_rect();
            ui.painter().hline(r.left() - 26.0..=r.right() + 26.0, r.top() + 0.5, Stroke::new(1.0_f32, p.line));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let cable = live.conn == Conn::Cable;
                let send = match self.page {
                    Page::Lighting | Page::Profiles => false,
                    Page::Colours | Page::Screen => cable,
                    _ => true,
                };
                if send && !live.busy && primary(ui, &p, "Send to keyboard").clicked() {
                    match self.page {
                        Page::Colours => self.core.send_colours(),
                        Page::Keys | Page::Macros => self.core.send_keys(),
                        Page::Screen if self.core.cfg().picture.is_some() => self.core.send_picture(),
                        Page::Screen => self.core.say("Choose a picture or GIF first.", true),
                        _ => self.core.send_system(),
                    }
                }
                let undo = self.core.cfg().undo.last().map(|u| u.parts.iter().map(|x| x.label()).collect::<Vec<_>>().join(" and "));
                if let Some(what) = undo {
                    if !live.busy && button(ui, &p, "Undo last send").on_hover_text(format!("Put back the previous {what}")).clicked() {
                        self.core.undo();
                    }
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let t = if live.busy && live.sending.is_none() { "Sending…" } else { live.message.as_str() };
                    let c = if live.error && !live.busy { p.bad } else { p.muted };
                    ui.add(egui::Label::new(RichText::new(t).color(c)).wrap());
                });
            });
        });
    }

    fn banners(&mut self, ui: &mut Ui, live: &Live) {
        let p = self.p;
        if live.ajazz {
            banner(ui, &p, "The Ajazz software is open. Close it, or it may overwrite the changes you make here.", |_| {});
        }
        if let Some((name, v)) = &live.sending {
            card(ui, &p, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Sending {name}")).font(bold(14.0)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(format!("{}%", (v * 100.0).round())));
                });
                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
                ui.painter().rect_filled(r, Rounding::same(4.0), p.field);
                let mut f = r;
                f.set_width(r.width() * v.clamp(0.0, 1.0));
                ui.painter().rect_filled(f, Rounding::same(4.0), p.accent);
                muted(ui, &p, "Keep the cable plugged in until this finishes.");
            });
        }
        let pend = self.core.cfg().pending.clone();
        if let Some(q) = pend.filter(|_| live.sending.is_none()) {
            let cable = live.conn == Conn::Cable;
            let what = match (&q.picture, &q.colours) {
                (Some(_), Some(_)) => "the picture and key colours are",
                (Some(_), None) => "the picture is",
                _ => "the key colours are",
            };
            let text = if cable {
                format!("{}: {what} ready to send.", q.profile)
            } else {
                format!("{}: {what} waiting. Plug in the USB cable and move the switch to wired to send.", q.profile)
            };
            let core = self.core.clone();
            banner(ui, &p, &text, |ui| {
                if button(ui, &p, "Not now").clicked() {
                    core.edit(|c| c.pending = None);
                }
                if cable && !live.busy && primary(ui, &p, "Send now").clicked() {
                    core.send_pending();
                }
            });
        }
        if self.page == Page::Keys && live.sending.is_none() && crate::platform::windows_layout_is_uk() {
            let c = self.core.cfg();
            let want = |k: &crate::store::KeySet| k.keymap.normal.get("backslash").is_some_and(|t| t == crate::store::BACKSLASH);
            let waiting = want(&c.keys) && !c.on_keyboard.keys.as_ref().is_some_and(want);
            drop(c);
            if waiting {
                banner(ui, &p, "Press Send to keyboard once, so the \\ key types \\ and | on UK as well.", |_| {});
            }
        }
        let need = match self.page {
            Page::Colours => Some("Individual key colours need"),
            Page::Screen => Some("Pictures need"),
            _ => None,
        };
        if let Some(w) = need.filter(|_| live.conn != Conn::Cable) {
            banner(ui, &p, &format!("{w} the USB cable. Plug it in and move the switch on the keyboard to wired."), |_| {});
        }
    }

    fn take_shots(&mut self, ctx: &egui::Context) {
        let Some(s) = &mut self.shots else { return };
        let shot = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }));
        if let Some(img) = shot {
            let (name, ..) = s.todo.remove(0);
            let [w, h] = img.size;
            let data: Vec<u8> = img.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b()]).collect();
            if let Some(b) = image::RgbImage::from_raw(w as u32, h as u32, data) {
                let _ = b.save(s.dir.join(format!("{name}.png")));
            }
            s.frames = 0;
            s.asked = false;
        }
        let Some((_, page, edit)) = s.todo.first().copied() else {
            self.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        };
        self.page = page;
        s.frames += 1;
        // Give pictures time to load and layouts time to settle.
        if s.frames > if page == Page::Screen { 120 } else { 25 } && !s.asked {
            s.asked = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        }
        ctx.request_repaint_after(Duration::from_millis(30));
        if edit && self.editor.is_none() {
            let c = self.core.cfg();
            self.editor = c.profiles.iter().position(|p| p.colours.is_some()).map(|i| Editor::edit(&c, i));
        } else if !edit {
            self.editor = None;
        }
        self.macros.form.open = (page == Page::Macros).then_some(crate::pages::templates::Template::App);
        if page == Page::Keys && self.keys.selected.is_none() {
            self.keys.selected = Some("pgdn".into());
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        fit_window(ctx);
        self.events();
        self.incoming_pictures(ctx);
        self.take_shots(ctx);
        let live = self.core.live();
        #[cfg(windows)]
        if self.hide_after > 0 {
            // The window library always shows the window once it has drawn a frame, so starting
            // in the tray means hiding it straight after.
            self.hide_after -= 1;
            if self.hide_after == 0 {
                if self.tray.is_some() {
                    crate::platform::show_app_window(false);
                }
            } else {
                ctx.request_repaint();
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting && self.core.cfg().keep_in_tray && cfg!(windows) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close(ctx);
        }
        let choice = self.core.cfg().theme;
        let light = match choice {
            ThemeChoice::Light => true,
            ThemeChoice::Dark => false,
            ThemeChoice::Auto => ctx.input(|i| i.raw.system_theme) == Some(egui::Theme::Light),
        };
        self.p = if light { theme::LIGHT } else { theme::DARK };
        if self.applied != Some(self.p) {
            theme::apply(ctx, &self.p);
            self.applied = Some(self.p);
        }
        resize_edges(ctx);
        self.title_bar(ctx);
        self.bottom_bar(ctx, &live);
        self.menu_bar(ctx, &live);
        let p = self.p;
        egui::CentralPanel::default().frame(egui::Frame::none().fill(p.bg)).show(ctx, |ui| {
            use crate::pages::keyboard::{room_id, used_id};
            self.view = ui.max_rect();
            let room = *self.room.get(&(self.page as u8)).unwrap_or(&330.0);
            ui.data_mut(|d| {
                d.insert_temp(room_id(), room);
                d.remove::<f32>(used_id());
            });
            let out = egui::ScrollArea::vertical().id_salt(self.page as u8).auto_shrink(false).show(ui, |ui| {
                egui::Frame::none().inner_margin(egui::Margin { left: 26.0, right: 26.0, top: 16.0, bottom: 16.0 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let (_, name, _, blurb) = PAGES[PAGES.iter().position(|x| x.0 == self.page).unwrap_or(0)];
                    let title = ui.label(RichText::new(name).font(display(26.0))).rect;
                    if self.page == Page::Keys {
                        let r = Rect::from_min_max(Pos2::new(title.right() + 20.0, title.top()), Pos2::new(ui.max_rect().right(), title.top() + 38.0));
                        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(Layout::right_to_left(Align::Center)));
                        self.layout_switch(&mut c);
                    }
                    ui.label(RichText::new(blurb).color(p.muted));
                    ui.add_space(8.0);
                    ui.spacing_mut().item_spacing.y = 14.0;
                    self.banners(ui, &live);
                    self.page_ui(ui, &live);
                })
                .response
                .rect
                .height()
            });
            if self.shots.as_ref().is_some_and(|s| s.asked) {
                let over = out.inner - self.view.height();
                eprintln!("{:?}: {}", self.page, if over > 0.5 { format!("needs scrolling by {over:.0}") } else { "fits".into() });
            }
            // The keyboard drawing gets whatever height the rest of the page leaves.
            if let Some(used) = ui.data(|d| d.get_temp::<f32>(used_id())) {
                let new = (self.view.height() - (out.inner - used) - 1.0).floor();
                if (new - room).abs() > 1.0 {
                    self.room.insert(self.page as u8, new);
                    ctx.request_repaint();
                }
            }
        });
        self.send_due_lights(ctx);
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.core.flush();
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        self.p.bg.to_normalized_gamma_f32()
    }
}

/// Draw the next frame of a moving picture in `ms`, or no sooner than `behind` while another app is
/// in use, and not at all while minimised.
pub fn animate(ctx: &egui::Context, ms: u64, behind: u64) {
    let (focused, minimised) = ctx.input(|i| (i.focused, i.viewport().minimized == Some(true)));
    if !minimised {
        ctx.request_repaint_after(Duration::from_millis(if focused { ms } else { ms.max(behind) }));
    }
}

/// Real seconds since `last`, which is moved up to now. egui's own frame time is only a guess when
/// frames are spaced out, which made animations slow and uneven. After a gap it carries on from
/// where it was.
pub fn elapsed(ctx: &egui::Context, last: &mut f64) -> f64 {
    let now = ctx.input(|i| i.time);
    let dt = now - std::mem::replace(last, now);
    if (0.0..1.0).contains(&dt) { dt } else { 0.0 }
}

/// On small or scaled-up screens, keep the window on the screen and make everything a little
/// smaller, so each page still fits without scrolling.
fn fit_window(ctx: &egui::Context) {
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    let zoom = ctx.zoom_factor();
    let size = ctx.screen_rect().size() * zoom;
    let want = (size.y / 800.0).min(size.x / 1060.0).clamp(0.75, 1.0);
    let want = (want * 50.0).round() / 50.0;
    if (want - zoom).abs() > 0.005 {
        ctx.set_zoom_factor(want);
    }
    let first = egui::Id::new("fitted");
    if let (false, Some(m)) = (ctx.data(|d| d.get_temp(first)).unwrap_or(false), ctx.input(|i| i.viewport().monitor_size)) {
        ctx.data_mut(|d| d.insert_temp(first, true));
        // Leave space for the taskbar.
        let (m, now) = (m * zoom, size);
        let fit = Vec2::new(now.x.min(m.x - 40.0), now.y.min(m.y - 90.0));
        if m.y > 400.0 && (fit.x < now.x || fit.y < now.y) {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(fit / zoom));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(((m - fit) / 2.0 / zoom - Vec2::new(0.0, 25.0 / zoom)).to_pos2().max(Pos2::ZERO)));
        }
    }
}

/// Lets the borderless window be resized from its edges and corners.
fn resize_edges(ctx: &egui::Context) {
    use egui::viewport::ResizeDirection as R;
    use egui::CursorIcon as C;
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let s = ctx.screen_rect();
    let Some(q) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let m = 5.0;
    let (l, r, t, b) = (q.x <= s.left() + m, q.x >= s.right() - m, q.y <= s.top() + m, q.y >= s.bottom() - m);
    let (d, c) = match (l, r, t, b) {
        (true, _, true, _) => (R::NorthWest, C::ResizeNwSe),
        (_, true, true, _) => (R::NorthEast, C::ResizeNeSw),
        (true, _, _, true) => (R::SouthWest, C::ResizeNeSw),
        (_, true, _, true) => (R::SouthEast, C::ResizeNwSe),
        (true, ..) => (R::West, C::ResizeHorizontal),
        (_, true, ..) => (R::East, C::ResizeHorizontal),
        (_, _, true, _) => (R::North, C::ResizeVertical),
        (_, _, _, true) => (R::South, C::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(c);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(d));
    }
}

/// Two cards side by side, or stacked when the window is narrow.
pub fn two(ui: &mut Ui, app: &mut App, a: impl FnOnce(&mut App, &mut Ui), b: impl FnOnce(&mut App, &mut Ui)) {
    split(ui, app, 0.5, a, b);
}

/// Like [`two`]; `share` is how much of the width the first card gets.
pub fn split(ui: &mut Ui, app: &mut App, share: f32, a: impl FnOnce(&mut App, &mut Ui), b: impl FnOnce(&mut App, &mut Ui)) {
    let full = ui.available_rect_before_wrap();
    if full.width() < 640.0 {
        a(app, ui);
        b(app, ui);
        return;
    }
    let gap = 16.0;
    let w = ((full.width() - gap) * share).round();
    let mut side = |app: &mut App, x: f32, w: f32, add: &mut dyn FnMut(&mut App, &mut Ui)| {
        let r = Rect::from_min_size(Pos2::new(x, full.top()), Vec2::new(w, full.height()));
        let mut c = ui.new_child(egui::UiBuilder::new().id_salt(x as i32).max_rect(r).layout(Layout::top_down(Align::Min)));
        add(app, &mut c);
        c.min_rect().bottom()
    };
    let (mut a, mut b) = (Some(a), Some(b));
    let y1 = side(app, full.left(), w, &mut |x, ui| if let Some(f) = a.take() { f(x, ui) });
    let y2 = side(app, full.left() + w + gap, full.width() - w - gap, &mut |x, ui| if let Some(f) = b.take() { f(x, ui) });
    ui.allocate_rect(Rect::from_min_max(full.min, Pos2::new(full.right(), y1.max(y2))), Sense::hover());
}
