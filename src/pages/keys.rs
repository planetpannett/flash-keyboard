//! Changing what a key does.

use eframe::egui::{self, RichText, Ui};

use super::keyboard::{self, Look};
use std::sync::atomic::Ordering;

use crate::app::{two, App};
use crate::layout::LAYOUT;
use crate::platform;
use crate::store::BACKSLASH;
use crate::theme::bold;
use crate::widgets::*;

#[derive(Default)]
pub struct KeysPage {
    pub selected: Option<String>,
    pub fn_layer: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Default,
    Key,
    Shortcut,
    Multi,
    Fixed(&'static str),
    Macro,
}

pub const ACTS: [(Act, &str); 18] = [
    (Act::Default, "Factory default"),
    (Act::Key, "Another key"),
    (Act::Shortcut, "Shortcut, such as Ctrl + C"),
    (Act::Macro, "Play a macro"),
    (Act::Fixed("play"), "Play or pause"),
    (Act::Fixed("next"), "Next track"),
    (Act::Fixed("prev"), "Previous track"),
    (Act::Fixed("vol+"), "Volume up"),
    (Act::Fixed("vol-"), "Volume down"),
    (Act::Fixed("mute"), "Mute"),
    (Act::Fixed("calc"), "Open Calculator"),
    (Act::Fixed("browser"), "Open the web browser"),
    (Act::Fixed("mycomputer"), "Open This PC"),
    (Act::Fixed("mouse:left"), "Left mouse click"),
    (Act::Fixed("mouse:right"), "Right mouse click"),
    (Act::Fixed("mouse:middle"), "Middle mouse click"),
    (Act::Fixed("wheel:up"), "Scroll up"),
    (Act::Fixed("none"), "Nothing"),
];

pub const MODS: [(&str, &str); 4] = [("ctrl", "Ctrl"), ("shift", "Shift"), ("alt", "Alt"), ("win", "Win")];

/// Keys that can be sent: `(name in the keyboard code, label)`.
pub fn sendable() -> Vec<(&'static str, String)> {
    let mut v: Vec<(&'static str, String)> = LAYOUT.iter().filter(|k| k.0 != "fn").map(|k| (k.0, target_label(k.0))).collect();
    for (n, l) in [("insert", "Insert"), ("end", "End"), ("printscreen", "Print Screen"), ("scrolllock", "Scroll Lock"), ("pause", "Pause"), ("menu", "Menu"), ("numlock", "Num Lock"), (BACKSLASH, "\\ and |"), ("f13", "F13"), ("f14", "F14"), ("f15", "F15"), ("f16", "F16")] {
        v.push((n, l.into()));
    }
    v
}

/// What a key code types, which on UK isn't always what is printed on its key.
pub fn target_label(name: &str) -> String {
    match name {
        BACKSLASH => "\\ and |".into(),
        "backslash" if platform::windows_layout_is_uk() => "# and ~".into(),
        _ => key_label(name),
    }
}

/// "Page Down" for "pgdn", and so on.
pub fn key_label(name: &str) -> String {
    let special = match name {
        "space" => "Space",
        "lctrl" => "Ctrl",
        "rctrl" => "Right Ctrl",
        "lshift" => "Shift",
        "rshift" => "Right Shift",
        "lalt" => "Alt",
        "ralt" => "Right Alt",
        "delete" => "Delete",
        "capslock" => "Caps Lock",
        "up" => "Up",
        "down" => "Down",
        "left" => "Left",
        "right" => "Right",
        "printscreen" => "Print Screen",
        "scrolllock" => "Scroll Lock",
        "numlock" => "Num Lock",
        "end" => "End",
        "insert" => "Insert",
        "pause" => "Pause",
        "menu" => "Menu",
        _ => "",
    };
    if !special.is_empty() {
        return special.into();
    }
    if let Some(m) = MODS.iter().find(|m| m.0 == name) {
        return m.1.into();
    }
    LAYOUT.iter().find(|k| k.0 == name).map(|k| k.1.to_string()).unwrap_or_else(|| name.to_uppercase())
}

pub fn act_of(target: Option<&String>) -> Act {
    let Some(t) = target else { return Act::Default };
    if t.starts_with("macro:") {
        return Act::Macro;
    }
    if t.starts_with("multi:") {
        return Act::Multi;
    }
    if let Some((a, _)) = ACTS.iter().find(|(a, _)| *a == Act::Fixed(fixed(t))) {
        return *a;
    }
    if t.contains('+') {
        Act::Shortcut
    } else {
        Act::Key
    }
}

fn fixed(t: &str) -> &'static str {
    ACTS.iter().find_map(|(a, _)| if let Act::Fixed(f) = a { (*f == t).then_some(*f) } else { None }).unwrap_or("")
}

/// "Ctrl + C", "Play or pause", "Macro: Email".
pub fn describe(target: &str) -> String {
    if let Some(m) = target.strip_prefix("macro:") {
        return format!("Macro: {m}");
    }
    if let Some((_, n)) = ACTS.iter().find(|(a, _)| matches!(a, Act::Fixed(f) if *f == target)) {
        return n.to_string();
    }
    target.trim_start_matches("multi:").split('+').map(target_label).collect::<Vec<_>>().join(" + ")
}

/// The same, short enough to write on a key. Long shortcuts put the last key on its own line.
pub fn keycap(target: &str) -> String {
    if let Some(m) = target.strip_prefix("macro:") {
        return m.to_string();
    }
    let short = match target {
        "play" => "Play",
        "next" => "Next",
        "prev" => "Prev",
        "vol+" => "Vol +",
        "vol-" => "Vol -",
        "mute" => "Mute",
        "calc" => "Calc",
        "browser" => "Web",
        "mycomputer" => "This PC",
        "mouse:left" => "Left click",
        "mouse:right" => "Right click",
        "mouse:middle" => "Mid click",
        "backspace" => "Bksp",
        "printscreen" => "PrtSc",
        "wheel:up" => "Scroll up",
        "none" => "Off",
        BACKSLASH => "\\ |",
        "backslash" if platform::windows_layout_is_uk() => "# ~",
        _ => "",
    };
    if !short.is_empty() {
        return short.into();
    }
    let parts: Vec<String> = target.trim_start_matches("multi:").split('+').map(|k| if k == BACKSLASH || k == "backslash" { keycap(k) } else { key_label(k) }).collect();
    match parts.split_last() {
        Some((key, mods)) if mods.len() > 1 => format!("{}\n{key}", mods.join("+")),
        _ => parts.join("+"),
    }
}

impl App {
    /// UK or US, beside the page's title.
    pub fn layout_switch(&mut self, ui: &mut Ui) {
        let p = self.p;
        let now = platform::windows_layout_is_uk();
        for (uk, name) in [(false, "US"), (true, "UK")] {
            let r = choice(ui, &p, name, now == uk).on_hover_text("Changes the keyboard layout Windows uses, for every keyboard on this PC");
            if r.clicked() && now != uk && !self.switching.load(Ordering::Relaxed) {
                self.core.say(format!("Changing Windows to the {name} layout…"), false);
                let (core, busy, ctx) = (self.core.clone(), self.switching.clone(), ui.ctx().clone());
                busy.store(true, Ordering::Relaxed);
                std::thread::spawn(move || {
                    match platform::set_windows_layout(uk) {
                        Ok(()) => core.say(format!("Windows now types with the {name} layout."), false),
                        Err(e) => core.say(e, true),
                    }
                    busy.store(false, Ordering::Relaxed);
                    // Windows switches each window a moment later.
                    for _ in 0..10 {
                        ctx.request_repaint();
                        std::thread::sleep(std::time::Duration::from_millis(200));
                    }
                });
            }
        }
        if now {
            muted(ui, &p, "Amber symbols differ from what's printed");
        }
        ui.label("Layout");
    }

    pub fn keys_page(&mut self, ui: &mut Ui) {
        let p = self.p;
        let keys = self.core.cfg().keys.clone();
        let fn_layer = self.keys.fn_layer;
        let map = if fn_layer { &keys.keymap.fn_layer } else { &keys.keymap.normal };
        let sel = self.keys.selected.clone();
        let locked = |k: &str| ak820::keys::check_remappable(k, fn_layer).is_err();
        let same = keys.keymap.normal.get("backslash").is_some_and(|t| t == BACKSLASH);
        let hit = keyboard::draw(
            ui,
            &p,
            |k, _, _, _| Look { light: None, selected: sel.as_deref() == Some(k), changed: map.contains_key(k) && !(k == "backslash" && same), locked: locked(k), printed: k == "backslash" && same, does: map.get(k).filter(|_| !(k == "backslash" && same)).map(|t| (keycap(t), describe(t))) },
            false,
            true,
        );
        if let Some(k) = hit {
            if locked(k) {
                let l = key_label(k);
                self.core.say(if k == "fn" { "The Fn key can't be changed.".to_string() } else { format!("{l} can't be changed while holding Fn.") }, true);
            } else {
                self.keys.selected = Some(k.to_string());
            }
        }
        let key = self.keys.selected.clone();
        let now = key.as_ref().and_then(|k| map.get(k)).cloned();
        let mut new: Option<Option<String>> = None;
        let mut reset: Option<(bool, String)> = None;
        two(
            ui,
            self,
            |app, ui| {
                card(ui, &p, |ui| {
                    ui.set_min_height(170.0);
                    ui.columns(2, |c| {
                        for (i, (on, name)) in [(false, "Normal"), (true, "While holding Fn")].into_iter().enumerate() {
                            let w = c[i].available_width();
                            let b = choice_button(&p, name, fn_layer == on).min_size(eframe::egui::vec2(w, 36.0));
                            if c[i].add(b).clicked() && fn_layer != on {
                                app.keys.fn_layer = on;
                                app.keys.selected = None;
                            }
                        }
                    });
                    let Some(k) = &key else {
                        ui.label("Click a key above first.");
                        return;
                    };
                    ui.label(RichText::new(format!("{}{} does this", if fn_layer { "Fn + " } else { "" }, key_label(k))).font(bold(14.0)));
                    let act = act_of(now.as_ref());
                    let mut a = act;
                    let w = ui.available_width() - 4.0;
                    let mut items = ACTS.to_vec();
                    if act == Act::Multi {
                        items.push((Act::Multi, "Several keys at once"));
                    }
                    if combo(ui, "act", w, &mut a, &items) {
                        new = Some(match a {
                            Act::Default => None,
                            Act::Key => Some("end".into()),
                            Act::Shortcut => Some("ctrl+c".into()),
                            Act::Macro => match keys.macros.keys().next() {
                                Some(m) => Some(format!("macro:{m}")),
                                None => {
                                    app.core.say("Make a macro on the Macros page first.", true);
                                    now.clone()
                                }
                            },
                            Act::Fixed(f) => Some(f.into()),
                            Act::Multi => now.clone(),
                        });
                        return;
                    }
                    let Some(t) = &now else { return };
                    match act {
                        Act::Key => {
                            if let Some(v) = key_combo(ui, "key", t) {
                                new = Some(Some(v));
                            }
                        }
                        Act::Shortcut => {
                            ui.horizontal_wrapped(|ui| {
                                if let Some(v) = shortcut_edit(ui, &p, "shortcut", t) {
                                    new = Some(Some(v));
                                }
                            });
                        }
                        Act::Macro => {
                            let m = t.trim_start_matches("macro:").to_string();
                            eframe::egui::ComboBox::from_id_salt("macro").width(w).selected_text(&m).show_ui(ui, |ui| {
                                for n in keys.macros.keys() {
                                    let mut v = m.clone();
                                    menu_item(ui, &mut v, n.clone(), n);
                                    if v != m {
                                        new = Some(Some(format!("macro:{v}")));
                                    }
                                }
                            });
                        }
                        _ => {}
                    }
                });
            },
            |_, ui| {
                card(ui, &p, |ui| {
                    ui.set_min_height(170.0);
                    heading(ui, "Changed keys");
                    if keys.keymap.normal.is_empty() && keys.keymap.fn_layer.is_empty() {
                        muted(ui, &p, "None yet. Click a key above to change it.");
                    }
                    ui.spacing_mut().item_spacing.y = 6.0;
                    egui::ScrollArea::vertical().id_salt("changed").max_height(176.0).show(ui, |ui| {
                        for (layer, map) in [(false, &keys.keymap.normal), (true, &keys.keymap.fn_layer)] {
                            for (k, t) in map {
                                row(ui, &format!("{}{}:  {}", if layer { "Fn + " } else { "" }, key_label(k), if t == BACKSLASH && k == "backslash" { "\\ and | on UK and US".into() } else { describe(t) }), |ui| {
                                    if button(ui, &p, "Reset").clicked() {
                                        reset = Some((layer, k.clone()));
                                    }
                                });
                            }
                        }
                    });
                    muted(ui, &p, "Sending replaces every key change on the keyboard, including ones made in other software.");
                });
            },
        );
        if let (Some(v), Some(k)) = (new, key) {
            self.core.edit(|c| {
                let m = if fn_layer { &mut c.keys.keymap.fn_layer } else { &mut c.keys.keymap.normal };
                match v {
                    Some(t) => m.insert(k, t),
                    None => m.remove(&k),
                };
            });
            self.core.say("Not sent yet. Press Send to keyboard when you're ready.", false);
        }
        if let Some((layer, k)) = reset {
            self.core.edit(|c| if layer { c.keys.keymap.fn_layer.remove(&k) } else { c.keys.keymap.normal.remove(&k) });
            self.core.say("Not sent yet. Press Send to keyboard when you're ready.", false);
        }
    }
}

/// Pick one key from a list.
pub fn key_combo(ui: &mut Ui, id: &str, now: &str) -> Option<String> {
    let mut out = None;
    eframe::egui::ComboBox::from_id_salt(id).width(112.0).selected_text(target_label(now)).show_ui(ui, |ui| {
        for (n, l) in sendable() {
            let mut v = now.to_string();
            menu_item(ui, &mut v, n.to_string(), &l);
            if v != now {
                out = Some(v);
            }
        }
    });
    out
}

/// Ctrl / Shift / Alt / Win buttons and a key.
pub fn shortcut_edit(ui: &mut Ui, p: &crate::theme::Palette, id: &str, now: &str) -> Option<String> {
    let mut parts: Vec<String> = now.split('+').map(String::from).collect();
    let key = parts.pop().unwrap_or_else(|| "c".into());
    let mut mods: Vec<&str> = MODS.iter().map(|m| m.0).filter(|m| parts.iter().any(|x| x == m)).collect();
    let mut out = None;
    for (m, l) in MODS {
        if choice(ui, p, l, mods.contains(&m)).clicked() {
            if let Some(i) = mods.iter().position(|x| *x == m) {
                mods.remove(i);
            } else {
                mods.push(m);
            }
            out = Some(join(&mods, &key));
        }
    }
    if let Some(k) = key_combo(ui, id, &key) {
        out = Some(join(&mods, &k));
    }
    out
}

fn join(mods: &[&str], key: &str) -> String {
    let mut v: Vec<&str> = MODS.iter().map(|m| m.0).filter(|m| mods.contains(m)).collect();
    v.push(key);
    v.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_works_on_the_keyboard() {
        let ok = |t: &str| ak820::keys::encode_target(t, &Default::default(), &mut Vec::new());
        for (a, n) in ACTS {
            if let Act::Fixed(f) = a {
                assert!(ok(f).is_ok(), "{n}");
                assert_eq!(act_of(Some(&f.to_string())), a, "{n}");
            }
        }
        for (k, l) in sendable() {
            assert!(ok(k).is_ok(), "{l}");
            assert_eq!(act_of(Some(&k.to_string())), Act::Key, "{l}");
            assert!(!l.is_empty());
        }
        assert_eq!(ok("none").unwrap(), [5, 3, 0, 0]);
        assert_eq!(act_of(Some(&"ctrl+shift+a".to_string())), Act::Shortcut);
    }

    #[test]
    fn words_on_keys() {
        assert_eq!(keycap("ctrl+c"), "Ctrl+C");
        assert_eq!(keycap("ctrl+shift+esc"), "Ctrl+Shift\nEsc");
        assert_eq!(keycap("end"), "End");
        assert_eq!(keycap("macro:Email"), "Email");
        for (a, n) in ACTS {
            if let Act::Fixed(f) = a {
                assert!(!keycap(f).is_empty() && keycap(f).len() <= 12, "{n}");
            }
        }
    }

    #[test]
    fn descriptions() {
        assert_eq!(describe("ctrl+shift+a"), "Ctrl + Shift + A");
        assert_eq!(describe("play"), "Play or pause");
        assert_eq!(describe("macro:Email"), "Macro: Email");
        assert_eq!(describe("none"), "Nothing");
        assert_eq!(join(&["win", "ctrl"], "c"), "ctrl+win+c");
    }
}
