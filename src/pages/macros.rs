//! Recording and editing macros.

use ak820::macros::{MacroDef, MacroMode, Step, REPEAT_MAX};
use eframe::egui::{self, RichText, Ui, Vec2};

use super::keys::{describe, shortcut_edit};
use super::templates::{space_used, TemplateForm};
use crate::app::{split, App};
use crate::store::TextChoice;
use crate::theme::bold;
use crate::widgets::*;

#[derive(Default)]
pub struct MacrosPage {
    pub selected: Option<String>,
    /// The name while it is being typed, and which macro it belongs to.
    name: Option<(String, String)>,
    pub recording: bool,
    pub form: TemplateForm,
}

enum Edit {
    Set(usize, String),
    Remove(usize),
    Up(usize),
    Add(String),
    Mode(MacroMode, u16),
}

impl App {
    pub fn macros_page(&mut self, ui: &mut Ui) {
        let p = self.p;
        let macros = self.core.cfg().keys.macros.clone();
        if self.macros.selected.as_ref().is_none_or(|s| !macros.contains_key(s)) {
            self.macros.selected = macros.keys().next().cloned();
            self.macros.recording = false;
        }
        let sel = self.macros.selected.clone();
        let mut edits = Vec::new();
        if self.macros.recording {
            edits.extend(recorded(ui).into_iter().map(Edit::Add));
        }
        let mut delete = false;
        let under = self.macros.form.height + 14.0;
        let used = {
            let c = self.core.cfg();
            space_used(&c.keys, c.text.layout())
        };
        split(
            ui,
            self,
            0.26,
            |app, ui| {
                card(ui, &p, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    heading(ui, "Your macros");
                    if macros.is_empty() {
                        muted(ui, &p, "None yet. Press New macro, or use a template below.");
                    }
                    let h = app.list_height(ui, 120.0 + under);
                    egui::ScrollArea::vertical().id_salt("macros").max_height(h).show(ui, |ui| {
                        for n in macros.keys() {
                            let w = ui.available_width();
                            let b = choice_button(&p, n, sel.as_ref() == Some(n)).min_size(Vec2::new(w, 38.0)).truncate();
                            if ui.add(b).clicked() {
                                app.macros.selected = Some(n.clone());
                                app.macros.recording = false;
                            }
                        }
                    });
                    if button(ui, &p, "New macro").clicked() {
                        let n = (1..).map(|i| format!("Macro {i}")).find(|n| !macros.contains_key(n)).unwrap();
                        app.core.edit(|c| c.keys.macros.insert(n.clone(), MacroDef { steps: vec![], mode: MacroMode::Once, count: 2 }));
                        app.macros.selected = Some(n);
                    }
                    muted(ui, &p, format!("Space used on the keyboard: {:.0}%", used * 100.0)).on_hover_text("Macros share a small amount of space. Only ones that are on a key count.");
                    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, egui::Rounding::same(3.0), p.field);
                    let mut full = r;
                    full.set_width(r.width() * used.min(1.0));
                    ui.painter().rect_filled(full, egui::Rounding::same(3.0), if used > 0.9 { p.bad } else { p.accent });
                });
            },
            |app, ui| {
                let Some((name, m)) = sel.as_ref().and_then(|s| macros.get(s).map(|m| (s.clone(), m.clone()))) else { return };
                card(ui, &p, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    ui.horizontal(|ui| {
                        let mut text = match &app.macros.name {
                            Some((of, t)) if *of == name => t.clone(),
                            _ => name.clone(),
                        };
                        let r = ui.add(egui::TextEdit::singleline(&mut text).char_limit(30).desired_width(200.0).margin(Vec2::new(10.0, 8.0)).font(bold(15.0)));
                        if r.has_focus() || r.changed() {
                            app.macros.name = Some((name.clone(), text.clone()));
                        }
                        if r.lost_focus() {
                            app.macros.name = None;
                            app.rename_macro(&name, text.trim());
                        }
                        if button(ui, &p, "Delete").clicked() {
                            delete = true;
                        }
                    });
                    let h = app.list_height(ui, 120.0 + under);
                    egui::ScrollArea::vertical().id_salt("steps").max_height(h).stick_to_bottom(app.macros.recording).show(ui, |ui| {
                        for (i, s) in m.steps.iter().enumerate() {
                            step_row(ui, &p, i, s, &mut edits);
                        }
                    });
                    if m.steps.is_empty() {
                        muted(ui, &p, "Press Record keys, or add steps below.");
                    }
                    ui.horizontal_wrapped(|ui| {
                        if app.macros.recording {
                            if primary(ui, &p, "Stop recording").clicked() {
                                app.macros.recording = false;
                            }
                        } else if primary(ui, &p, "Record keys").clicked() {
                            app.macros.recording = true;
                            ui.memory_mut(|m| m.stop_text_input());
                        }
                        if !app.macros.recording {
                            for (n, s) in [("Add keys", "tap:ctrl+c"), ("Add text", "text:"), ("Add pause", "delay:50"), ("Add click", "click:left")] {
                                if button(ui, &p, n).clicked() {
                                    edits.push(Edit::Add(s.into()));
                                }
                            }
                        }
                    });
                    if app.macros.recording {
                        ui.label(RichText::new("Recording. Press the keys you want, then Stop recording. Windows-key shortcuts, and Ctrl + V at times, can't be recorded; use Add keys for those.").color(p.accent_text));
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.set_min_height(36.0);
                        ui.label("Plays");
                        let mut mode = m.mode;
                        let items = [
                            (MacroMode::Once, "Once"),
                            (MacroMode::Repeat, "A set number of times"),
                            (MacroMode::Toggle, "Until pressed again"),
                            (MacroMode::Hold, "While held"),
                            (MacroMode::Step, "One step per press"),
                        ];
                        if combo(ui, "plays", 160.0, &mut mode, &items) {
                            edits.push(Edit::Mode(mode, m.count.max(1)));
                        }
                        if m.mode == MacroMode::Repeat {
                            let mut n = m.count.max(1);
                            if ui.add(egui::DragValue::new(&mut n).range(1..=REPEAT_MAX).suffix(" times")).changed() {
                                edits.push(Edit::Mode(m.mode, n));
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut t = app.core.cfg().text;
                            let win = if crate::platform::windows_layout_is_uk() { "Match Windows (UK)" } else { "Match Windows (US)" };
                            if combo(ui, "layout", 160.0, &mut t, &[(TextChoice::Windows, win), (TextChoice::Uk, "English (UK)"), (TextChoice::Us, "English (US)")]) {
                                app.core.edit(|c| c.text = t);
                            }
                            ui.label("Types for");
                        });
                    });
                    let layout = app.core.cfg().text.layout();
                    if let Err(e) = ak820::macros::events_for(&m.steps, layout) {
                        ui.label(RichText::new(format!("Check the steps: {e}")).color(p.bad));
                    }
                });
            },
        );
        self.template_card(ui);
        if delete {
            if let Some(n) = &sel {
                self.core.edit(|c| {
                    c.keys.macros.remove(n);
                    let t = format!("macro:{n}");
                    c.keys.keymap.normal.retain(|_, v| *v != t);
                    c.keys.keymap.fn_layer.retain(|_, v| *v != t);
                });
                self.core.say(format!("{n} deleted. Press Send to keyboard to remove it from the keyboard too."), false);
            }
        } else if let (Some(n), false) = (sel, edits.is_empty()) {
            self.core.edit(|c| {
                let Some(m) = c.keys.macros.get_mut(&n) else { return };
                for e in edits {
                    match e {
                        Edit::Set(i, s) => m.steps[i] = s,
                        Edit::Remove(i) => {
                            m.steps.remove(i);
                        }
                        Edit::Up(i) => m.steps.swap(i, i - 1),
                        Edit::Add(s) => m.steps.push(s),
                        Edit::Mode(x, n) => (m.mode, m.count) = (x, n),
                    }
                }
            });
        }
    }

    fn rename_macro(&mut self, old: &str, new: &str) {
        if new.is_empty() || new == old {
            return;
        }
        let ok = self.core.edit(|c| {
            if c.keys.macros.contains_key(new) {
                return false;
            }
            let Some(m) = c.keys.macros.remove(old) else { return false };
            c.keys.macros.insert(new.into(), m);
            let (a, b) = (format!("macro:{old}"), format!("macro:{new}"));
            for map in [&mut c.keys.keymap.normal, &mut c.keys.keymap.fn_layer] {
                for v in map.values_mut().filter(|v| **v == a) {
                    v.clone_from(&b);
                }
            }
            true
        });
        if ok {
            self.macros.selected = Some(new.into());
        } else {
            self.core.say("You already have a macro with that name.", true);
        }
    }
}

fn step_row(ui: &mut Ui, p: &crate::theme::Palette, i: usize, s: &str, edits: &mut Vec<Edit>) {
    egui::Frame::none().fill(p.field).rounding(8.0).inner_margin(egui::Margin::symmetric(10.0, 4.0)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            ui.set_width(ui.available_width());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if choice(ui, p, "Remove", false).clicked() {
                    edits.push(Edit::Remove(i));
                }
                if i > 0 && choice(ui, p, "Up", false).on_hover_text("Move this step up").clicked() {
                    edits.push(Edit::Up(i));
                }
                let wrap = s.starts_with("tap:");
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(wrap), |ui| match s.parse::<Step>() {
                    Ok(Step::Tap { keys, hold_ms }) => {
                        ui.label("Press");
                        if let Some(k) = shortcut_edit(ui, p, &format!("step{i}"), &keys) {
                            edits.push(Edit::Set(i, Step::Tap { keys: k, hold_ms }.to_string()));
                        }
                    }
                    Ok(Step::Text { mut text, hold_ms }) => {
                        ui.label("Type");
                        let w = (ui.available_width() - 24.0).max(80.0);
                        let r = ui.add(egui::TextEdit::singleline(&mut text).id_salt(("text", i)).hint_text("Your text").desired_width(w).margin(Vec2::new(8.0, 7.0)));
                        if r.changed() {
                            edits.push(Edit::Set(i, Step::Text { text, hold_ms }.to_string()));
                        }
                    }
                    Ok(Step::Delay(mut ms)) => {
                        ui.label("Wait");
                        if ui.add(egui::DragValue::new(&mut ms).range(1..=60000).suffix(" ms")).changed() {
                            edits.push(Edit::Set(i, Step::Delay(ms).to_string()));
                        }
                    }
                    Ok(Step::Click { button, hold_ms }) => {
                        ui.label("Click the");
                        let mut b = match button.as_str() {
                            "right" => "right",
                            "middle" => "middle",
                            _ => "left",
                        };
                        if combo(ui, &format!("click{i}"), 90.0, &mut b, &[("left", "Left"), ("right", "Right"), ("middle", "Middle")]) {
                            edits.push(Edit::Set(i, Step::Click { button: b.into(), hold_ms }.to_string()));
                        }
                        ui.label("mouse button");
                    }
                    _ => {
                        ui.label(s);
                    }
                });
            });
        });
    });
}

/// Keys pressed this frame, as macro steps.
fn recorded(ui: &Ui) -> Vec<String> {
    ui.input_mut(|i| {
        let mut out = Vec::new();
        i.events.retain(|e| {
            match e {
                egui::Event::Key { key, physical_key, pressed: true, repeat: false, modifiers } => {
                    if let Some(k) = key_name(physical_key.unwrap_or(*key)) {
                        let mut v = Vec::new();
                        if modifiers.ctrl {
                            v.push("ctrl");
                        }
                        if modifiers.shift {
                            v.push("shift");
                        }
                        if modifiers.alt {
                            v.push("alt");
                        }
                        let k = v.into_iter().map(String::from).chain([k]).collect::<Vec<_>>().join("+");
                        out.push(format!("tap:{k}"));
                    }
                    return false;
                }
                // egui turns these shortcuts into their own events.
                egui::Event::Copy => out.push("tap:ctrl+c".into()),
                egui::Event::Cut => out.push("tap:ctrl+x".into()),
                egui::Event::Paste(_) => out.push("tap:ctrl+v".into()),
                egui::Event::Text(_) | egui::Event::Key { .. } => return false,
                _ => return true,
            }
            false
        });
        out
    })
}

fn key_name(k: egui::Key) -> Option<String> {
    use egui::Key as K;
    let n = match k {
        K::ArrowUp => "up",
        K::ArrowDown => "down",
        K::ArrowLeft => "left",
        K::ArrowRight => "right",
        K::Escape => "esc",
        K::PageUp => "pgup",
        K::PageDown => "pgdn",
        K::Minus => "-",
        K::Equals | K::Plus => "=",
        K::OpenBracket => "[",
        K::CloseBracket => "]",
        K::Backslash | K::Pipe => "\\",
        K::Semicolon | K::Colon => ";",
        K::Quote => "'",
        K::Backtick => "`",
        K::Comma => ",",
        K::Period => ".",
        K::Slash | K::Questionmark => "/",
        _ => "",
    };
    let n = if n.is_empty() { k.name().to_lowercase() } else { n.to_string() };
    ak820::keys::usage(&n).map(|_| n)
}

/// "Press Ctrl + C", for lists.
pub fn step_text(s: &str) -> String {
    match s.parse::<Step>() {
        Ok(Step::Tap { keys, .. }) => format!("Press {}", describe(&keys)),
        Ok(Step::Text { text, .. }) => format!("Type \"{text}\""),
        Ok(Step::Delay(ms)) => format!("Wait {ms} ms"),
        Ok(Step::Click { button, .. }) => format!("Click {button}"),
        _ => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorded_keys_have_names() {
        for (k, n) in [(egui::Key::A, "a"), (egui::Key::Num5, "5"), (egui::Key::F12, "f12"), (egui::Key::Enter, "enter"), (egui::Key::Space, "space"), (egui::Key::Delete, "delete"), (egui::Key::PageDown, "pgdn"), (egui::Key::Tab, "tab"), (egui::Key::Backspace, "backspace"), (egui::Key::Home, "home")] {
            assert_eq!(key_name(k).as_deref(), Some(n), "{k:?}");
        }
        assert_eq!(step_text("tap:ctrl+v"), "Press Ctrl + V");
    }
}
