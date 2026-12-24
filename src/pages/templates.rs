//! Ready-made macros: pick one, fill in the blank, choose a key.

use std::sync::{Arc, Mutex};

use ak820::macros::{data_len, events_for, MacroDef, MacroMode, Step, TextLayout, BLOCK_MAX, DATA_START, DEFAULT_HOLD_MS};
use eframe::egui::{self, RichText, Ui, Vec2};

use super::keys::{describe, key_label};
use crate::app::App;
use crate::layout::LAYOUT;
use crate::platform;
use crate::store::KeySet;
use crate::theme::regular;
use crate::widgets::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Template {
    App,
    Website,
    Text,
    TextTab,
    RepeatKey,
    Screenshot,
    Lock,
    PastePlain,
    Snap,
}

use Template as T;

pub const TEMPLATES: [(Template, &str, &str); 9] = [
    (T::App, "Open an app", "Presses Win + R, types the app's name or location, then Enter."),
    (T::Website, "Open a website", "Presses Win + R, types the address, then Enter."),
    (T::Text, "Type some text", "Types it wherever the cursor is."),
    (T::TextTab, "Username and Tab", "Types it, then presses Tab to move to the next box. Don't use this for passwords."),
    (T::RepeatKey, "Repeat a key", "Some online games ban automatic key presses, so check before using this in one."),
    (T::Screenshot, "Screenshot an area", "Presses Win + Shift + S, then you drag over what you want."),
    (T::Lock, "Lock the PC", "Presses Win + L."),
    (T::PastePlain, "Paste as plain text", "Presses Ctrl + Shift + V. Works in most browsers and many other apps."),
    (T::Snap, "Snap a window", "Presses Win and an arrow key."),
];

const APPS: [(&str, &str); 8] = [
    ("notepad", "Notepad"),
    ("calc", "Calculator"),
    ("explorer", "File Explorer"),
    ("taskmgr", "Task Manager"),
    ("ms-settings:", "Windows Settings"),
    ("mspaint", "Paint"),
    ("cmd", "Command Prompt"),
    ("", "Choose an app…"),
];
const REPEAT: [(&str, &str); 12] = [
    ("click:left", "Left click"),
    ("click:right", "Right click"),
    ("tap:space", "Space"),
    ("tap:enter", "Enter"),
    ("tap:e", "E"),
    ("tap:f", "F"),
    ("tap:q", "Q"),
    ("tap:r", "R"),
    ("tap:1", "1"),
    ("tap:2", "2"),
    ("tap:down", "Down"),
    ("tap:backspace", "Backspace"),
];
const SPEEDS: [(u16, &str); 4] = [(35, "Very fast"), (85, "Fast"), (185, "Medium"), (485, "Slow")];
const SIDES: [(&str, &str); 4] = [("left", "Left half"), ("right", "Right half"), ("up", "Full screen"), ("down", "Smaller")];

/// What each Fn key does from the factory, for a warning before it is replaced.
const FN_KEYS: [(&str, &str); 36] = [
    ("backslash", "changes the light effect"),
    ("up", "makes the lights brighter"),
    ("down", "makes the lights dimmer"),
    ("equal", "speeds the lights up"),
    ("minus", "slows the lights down"),
    ("left", "changes the light direction"),
    ("right", "changes the light colour"),
    ("x", "turns the lights on or off"),
    ("1", "picks light group 1"),
    ("2", "picks light group 2"),
    ("3", "picks light group 3"),
    ("grave", "saves a light group"),
    ("win", "locks the Windows key"),
    ("pgup", "is Print Screen"),
    ("pgdn", "is Pause"),
    ("home", "changes what the screen shows"),
    ("delete", "changes what the screen shows"),
    ("a", "is Mac mode"),
    ("s", "is Windows mode"),
    ("space", "is the factory reset"),
    ("q", "is Bluetooth 1"),
    ("w", "is Bluetooth 2"),
    ("e", "is Bluetooth 3"),
    ("r", "pairs the 2.4G dongle"),
    ("f1", "opens the media player"),
    ("f2", "is volume down"),
    ("f3", "is volume up"),
    ("f4", "is mute"),
    ("f5", "is stop"),
    ("f6", "is previous track"),
    ("f7", "is play or pause"),
    ("f8", "is next track"),
    ("f9", "opens mail"),
    ("f10", "opens the browser"),
    ("f11", "opens This PC"),
    ("f12", "opens Calculator"),
];

type Slot = Arc<Mutex<Option<String>>>;

pub struct TemplateForm {
    pub open: Option<Template>,
    app: &'static str,
    /// Location of an app picked by the user.
    path: String,
    picked: Slot,
    text: String,
    key: &'static str,
    speed: u16,
    hold: bool,
    side: &'static str,
    with_fn: bool,
    on: Option<&'static str>,
    error: String,
    /// How tall the card was last time, so the rest of the page leaves room for it.
    pub height: f32,
}

impl Default for TemplateForm {
    fn default() -> Self {
        TemplateForm {
            open: None,
            app: "notepad",
            path: String::new(),
            picked: Slot::default(),
            text: String::new(),
            key: "click:left",
            speed: 85,
            hold: true,
            side: "left",
            with_fn: true,
            on: None,
            error: String::new(),
            height: 130.0,
        }
    }
}

fn text(t: &str) -> String {
    Step::Text { text: t.into(), hold_ms: DEFAULT_HOLD_MS }.to_string()
}

/// The steps that open something through Windows' Run box.
fn run(what: &str) -> Vec<String> {
    vec!["tap:win+r".into(), "delay:500".into(), text(what), "delay:100".into(), "tap:enter".into()]
}

impl TemplateForm {
    /// The finished macro and a name for it.
    fn build(&self) -> Result<(String, MacroDef), String> {
        let Some(t) = self.open else { return Err("Choose a template first.".into()) };
        let typed = self.text.trim();
        let mut mode = MacroMode::Once;
        let label = |list: &[(&str, &str)], v: &str| list.iter().find(|x| x.0 == v).map(|x| x.1.to_string()).unwrap_or_default();
        let (name, steps) = match t {
            T::App if self.app.is_empty() => {
                if self.path.is_empty() {
                    return Err("Choose an app first.".into());
                }
                let file = self.path.rsplit(['\\', '/']).next().unwrap_or(&self.path);
                let name = file.rsplit_once('.').map_or(file, |x| x.0);
                let what = if self.path.contains(' ') { format!("\"{}\"", self.path) } else { self.path.clone() };
                (format!("Open {name}"), run(&what))
            }
            T::App => (format!("Open {}", label(&APPS, self.app)), run(self.app)),
            T::Website => {
                let bare = typed.trim_start_matches("https://").trim_start_matches("http://");
                if bare.is_empty() {
                    return Err("Type the website's address first.".into());
                }
                if bare.contains(char::is_whitespace) || !bare.contains(['.', ':', '/']) {
                    return Err("That doesn't look like a website address. Try something like bbc.co.uk.".into());
                }
                let full = if typed.contains("://") { typed.to_string() } else { format!("https://{typed}") };
                let site = bare.split('/').next().unwrap_or(bare).trim_start_matches("www.");
                (format!("Open {site}"), run(&full))
            }
            T::Text | T::TextTab => {
                if typed.is_empty() {
                    return Err("Type your text first.".into());
                }
                let mut s = vec![text(&self.text)];
                if t == T::TextTab {
                    s.push("tap:tab".into());
                }
                (format!("Type {typed}"), s)
            }
            T::RepeatKey => {
                mode = if self.hold { MacroMode::Hold } else { MacroMode::Toggle };
                (format!("Repeat {}", label(&REPEAT, self.key)), vec![self.key.into(), format!("delay:{}", self.speed)])
            }
            T::Screenshot => ("Screenshot".into(), vec!["tap:win+shift+s".into()]),
            T::Lock => ("Lock the PC".into(), vec!["tap:win+l".into()]),
            T::PastePlain => ("Paste plain text".into(), vec!["tap:ctrl+shift+v".into()]),
            T::Snap => (format!("Snap: {}", label(&SIDES, self.side).to_lowercase()), vec![format!("tap:win+{}", self.side)]),
        };
        Ok((name.chars().take(26).collect::<String>().trim().to_string(), MacroDef { steps, mode, count: 2 }))
    }

    /// Put it in `keys`, on the chosen key. Returns its name. Changes nothing if it can't work.
    fn add(&self, keys: &mut KeySet, layout: TextLayout) -> Result<String, String> {
        let (base, def) = self.build()?;
        events_for(&def.steps, layout).map_err(|e| sentence(&e.to_string()))?;
        let name = if keys.macros.contains_key(&base) {
            (2..).map(|i| format!("{base} {i}")).find(|n| !keys.macros.contains_key(n)).unwrap()
        } else {
            base
        };
        let mut new = keys.clone();
        new.macros.insert(name.clone(), def);
        if let Some(k) = self.on {
            let map = if self.with_fn { &mut new.keymap.fn_layer } else { &mut new.keymap.normal };
            map.insert(k.into(), format!("macro:{name}"));
            if space_used(&new, layout) > 1.0 {
                return Err("There isn't enough macro space left on the keyboard. Delete a macro, or use shorter text.".into());
            }
            new.keymap.compile_for(&new.macros, layout).map_err(|e| sentence(&e.to_string()))?;
        }
        *keys = new;
        Ok(name)
    }
}

fn sentence(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// How much of the keyboard's macro space the macros on keys take, 0 to 1 (or more).
pub fn space_used(k: &KeySet, layout: TextLayout) -> f32 {
    let mut names: Vec<&str> = k.keymap.normal.values().chain(k.keymap.fn_layer.values()).filter_map(|t| t.strip_prefix("macro:")).collect();
    names.sort_unstable();
    names.dedup();
    let list: Vec<_> = names.iter().filter_map(|n| events_for(&k.macros.get(*n)?.steps, layout).ok()).collect();
    // The last 64 bytes are padding.
    (data_len(&list) - DATA_START) as f32 / (BLOCK_MAX - DATA_START - 64) as f32
}

impl App {
    pub fn template_card(&mut self, ui: &mut Ui) {
        let p = self.p;
        if let Some(path) = self.macros.form.picked.lock().unwrap_or_else(|e| e.into_inner()).take() {
            self.macros.form.path = path;
            self.macros.form.error.clear();
        }
        let top = ui.cursor().top();
        card(ui, &p, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            heading(ui, "Start from a template");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                for (t, name, _) in TEMPLATES {
                    let on = self.macros.form.open == Some(t);
                    if choice(ui, &p, name, on).clicked() {
                        self.macros.form.open = (!on).then_some(t);
                        self.macros.form.error.clear();
                    }
                }
            });
            if let Some(t) = self.macros.form.open {
                ui.separator();
                self.template_form(ui, t);
            }
        });
        self.macros.form.height = ui.cursor().top() - top;
    }

    fn template_form(&mut self, ui: &mut Ui, t: Template) {
        let p = self.p;
        let keys = self.core.cfg().keys.clone();
        let layout = self.core.cfg().text.layout();
        let mut add = false;
        let f = &mut self.macros.form;
        ui.horizontal(|ui| {
            ui.set_min_height(38.0);
            let before = (f.app, f.key, f.side, f.on, f.with_fn);
            match t {
                T::App => {
                    combo(ui, "t-app", 140.0, &mut f.app, &APPS);
                    if f.app.is_empty() && button(ui, &p, if f.path.is_empty() { "Browse" } else { "Change" }).on_hover_text(&f.path).clicked() {
                        let (slot, ctx) = (f.picked.clone(), ui.ctx().clone());
                        std::thread::spawn(move || {
                            if let Some(a) = platform::pick_app() {
                                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(a);
                                ctx.request_repaint();
                            }
                        });
                    }
                }
                T::Website | T::Text | T::TextTab => {
                    let hint = if t == T::Website { "bbc.co.uk" } else { "Your text" };
                    let r = ui.add(egui::TextEdit::singleline(&mut f.text).id_salt("t-text").hint_text(hint).char_limit(150).desired_width(210.0).margin(Vec2::new(10.0, 9.0)));
                    if r.changed() {
                        f.error.clear();
                    }
                }
                T::RepeatKey => {
                    combo(ui, "t-key", 100.0, &mut f.key, &REPEAT);
                    combo(ui, "t-speed", 90.0, &mut f.speed, &SPEEDS);
                    combo(ui, "t-hold", 130.0, &mut f.hold, &[(true, "While held"), (false, "Press on and off")]);
                }
                T::Snap => {
                    combo(ui, "t-side", 120.0, &mut f.side, &SIDES);
                }
                T::Screenshot | T::Lock | T::PastePlain => {}
            }
            ui.label("Put it on");
            if choice(ui, &p, "Fn +", f.with_fn).on_hover_text("On: hold Fn and press the key. Off: the key on its own.").clicked() {
                f.with_fn = !f.with_fn;
            }
            let shown = f.on.map(key_label).unwrap_or_else(|| "No key yet".into());
            egui::ComboBox::from_id_salt("t-on").width(110.0).height(300.0).selected_text(shown).show_ui(ui, |ui| {
                menu_item(ui, &mut f.on, None, "No key yet");
                for k in LAYOUT.iter().filter(|k| ak820::keys::check_remappable(k.0, f.with_fn).is_ok()) {
                    menu_item(ui, &mut f.on, Some(k.0), &key_label(k.0));
                }
            });
            if f.on.is_some_and(|k| ak820::keys::check_remappable(k, f.with_fn).is_err()) {
                f.on = None;
            }
            if before != (f.app, f.key, f.side, f.on, f.with_fn) {
                f.error.clear();
            }
            add = primary(ui, &p, "Add macro").clicked();
        });
        // One line underneath: a problem, a warning, or what it does.
        let (msg, colour) = if !f.error.is_empty() {
            (f.error.clone(), p.bad)
        } else if let Some(w) = f.on.and_then(|k| warning(&keys, k, f.with_fn)) {
            (w, p.accent_text)
        } else {
            (TEMPLATES.iter().find(|x| x.0 == t).map(|x| x.2.to_string()).unwrap_or_default(), p.muted)
        };
        ui.add(egui::Label::new(RichText::new(msg).font(regular(13.0)).color(colour)).wrap());
        if add {
            let f = &self.macros.form;
            match self.core.edit(|c| f.add(&mut c.keys, layout)) {
                Ok(name) => {
                    let f = &mut self.macros.form;
                    let place = f.on.map(|k| format!(" to {}{}", if f.with_fn { "Fn + " } else { "" }, key_label(k)));
                    self.core.say(
                        match place {
                            Some(k) => format!("{name} added{k}. Press Send to keyboard when you're ready."),
                            None => format!("{name} added. Give it a key on the Keys page."),
                        },
                        false,
                    );
                    f.on = None;
                    f.text.clear();
                    f.open = None;
                    self.macros.selected = Some(name);
                    self.macros.recording = false;
                }
                Err(e) => self.macros.form.error = e,
            }
        }
    }
}

/// What using this key would replace.
fn warning(keys: &KeySet, key: &str, with_fn: bool) -> Option<String> {
    let label = key_label(key);
    let map = if with_fn { &keys.keymap.fn_layer } else { &keys.keymap.normal };
    if let Some(t) = map.get(key).filter(|t| *t != crate::store::BACKSLASH) {
        return Some(format!("{}{label} is already set to {}. This replaces it.", if with_fn { "Fn + " } else { "" }, describe(t)));
    }
    if with_fn {
        return FN_KEYS.iter().find(|k| k.0 == key).map(|k| format!("Fn + {label} normally {}. This replaces it.", k.1));
    }
    Some(format!("{label} will stop doing its normal job. Turn on Fn + to keep it."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Config;

    fn form(t: Template) -> TemplateForm {
        TemplateForm { open: Some(t), text: "bbc.co.uk".into(), on: Some("z"), ..Default::default() }
    }

    #[test]
    fn every_template_works_on_the_keyboard() {
        for layout in [TextLayout::Uk, TextLayout::Us] {
            let mut keys = Config::default().keys;
            for (i, (t, name, _)) in TEMPLATES.iter().enumerate() {
                let mut f = form(*t);
                f.on = Some(LAYOUT[1 + i].0);
                let n = f.add(&mut keys, layout).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert!(!n.is_empty() && n.chars().count() <= 30, "{n}");
                assert_eq!(keys.keymap.fn_layer[LAYOUT[1 + i].0], format!("macro:{n}"));
            }
            assert_eq!(keys.macros.len(), TEMPLATES.len());
            assert!(keys.keymap.compile_for(&keys.macros, layout).is_ok());
            let used = space_used(&keys, layout);
            assert!((0.05..0.9).contains(&used), "{used}");
        }
        for (list, t) in [(&APPS[..7], T::App), (&REPEAT[..], T::RepeatKey), (&SIDES[..], T::Snap)] {
            for (v, n) in list {
                let mut f = form(t);
                (f.app, f.key, f.side) = (if t == T::App { v } else { "calc" }, if t == T::RepeatKey { v } else { "tap:e" }, if t == T::Snap { v } else { "up" });
                assert!(f.add(&mut KeySet::default(), TextLayout::Uk).is_ok(), "{n}");
            }
        }
    }

    #[test]
    fn what_gets_typed() {
        let steps = |f: &TemplateForm| f.build().unwrap().1.steps;
        assert_eq!(steps(&form(T::App)), ["tap:win+r", "delay:500", "text:notepad", "delay:100", "tap:enter"]);
        assert_eq!(steps(&form(T::Website))[2], "text:https://bbc.co.uk");
        let mut f = form(T::Website);
        f.text = " http://www.example.com/a?b=1 ".into();
        assert_eq!((f.build().unwrap().0.as_str(), steps(&f)[2].as_str()), ("Open example.com", "text:http://www.example.com/a?b=1"));
        let mut f = form(T::App);
        (f.app, f.path) = ("", r"C:\Program Files\VLC\vlc.exe".into());
        assert_eq!((f.build().unwrap().0.as_str(), steps(&f)[2].as_str()), ("Open vlc", "text:\"C:\\Program Files\\VLC\\vlc.exe\""));
        assert!(events_for(&steps(&f), TextLayout::Uk).is_ok());
    }

    #[test]
    fn problems_change_nothing() {
        let mut keys = KeySet::default();
        let before = keys.clone();
        for (t, text) in [(T::Text, "  "), (T::Website, ""), (T::Website, "not a site"), (T::Website, "hello"), (T::Text, "日本")] {
            let mut f = form(t);
            f.text = text.into();
            assert!(f.add(&mut keys, TextLayout::Uk).is_err(), "{text}");
        }
        let mut f = form(T::App);
        f.app = "";
        assert!(f.add(&mut keys, TextLayout::Uk).is_err(), "no app chosen");
        assert_eq!(keys, before);
        // Filling the keyboard up is refused before anything is changed.
        let mut f = form(T::Text);
        f.text = "x".repeat(150);
        let mut added = 0;
        for k in ["z", "c", "v", "b", "n"] {
            f.on = Some(k);
            let before = keys.clone();
            match f.add(&mut keys, TextLayout::Uk) {
                Ok(_) => added += 1,
                Err(e) => {
                    assert!(e.contains("space"), "{e}");
                    assert_eq!(keys, before);
                    break;
                }
            }
        }
        assert!((1..5).contains(&added), "{added}");
        assert!(keys.keymap.compile_for(&keys.macros, TextLayout::Uk).is_ok());
    }

    #[test]
    fn warnings() {
        let mut k = KeySet::default();
        assert!(warning(&k, "1", true).unwrap().contains("light group 1"));
        assert_eq!(warning(&k, "z", true), None);
        assert!(warning(&k, "z", false).unwrap().contains("normal job"));
        k.keymap.fn_layer.insert("z".into(), "play".into());
        assert!(warning(&k, "z", true).unwrap().contains("Play or pause"));
        for (key, _) in FN_KEYS {
            assert!(LAYOUT.iter().any(|l| l.0 == key), "{key}");
        }
    }
}
