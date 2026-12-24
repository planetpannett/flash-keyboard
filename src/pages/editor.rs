//! Making or changing a profile.

use ak820::lighting::{Lighting, Mode};
use ak820::Rgb;
use eframe::egui::{self, RichText, Rounding, Sense, Stroke, Ui, Vec2};

use super::lights::{fix_direction, EFFECTS};
use super::{brightness, speed};
use crate::app::App;
use crate::store::{Colours, Config, KeySet, Picture, Profile};
use crate::theme::regular;
use crate::widgets::*;

pub struct Editor {
    at: Option<usize>,
    pub name: String,
    pub picture: Option<Picture>,
    choices: Vec<Picture>,
    lighting: Lighting,
    strength: u8,
    colours: Option<Colours>,
    old_colours: Option<Colours>,
    keys: Option<KeySet>,
    old_keys: Option<KeySet>,
    error: String,
}

impl Editor {
    pub fn new(c: &Config) -> Self {
        Editor {
            at: None,
            name: String::new(),
            picture: c.picture.clone(),
            choices: choices(c),
            lighting: c.lighting,
            strength: c.colour_strength,
            colours: None,
            old_colours: None,
            keys: None,
            old_keys: None,
            error: String::new(),
        }
    }

    pub fn edit(c: &Config, i: usize) -> Self {
        let p = &c.profiles[i];
        Editor {
            at: Some(i),
            name: p.name.clone(),
            picture: p.picture.clone(),
            choices: choices(c),
            lighting: p.lighting,
            strength: p.strength.unwrap_or(c.colour_strength),
            colours: p.colours.clone(),
            old_colours: p.colours.clone(),
            keys: p.keys.clone(),
            old_keys: p.keys.clone(),
            error: String::new(),
        }
    }

    /// Save into the settings. Returns the message to show.
    fn save(&self, c: &mut Config) -> Result<String, String> {
        if let Some(e) = c.name_problem(&self.name, self.at) {
            return Err(e.into());
        }
        let p = Profile {
            name: self.name.trim().to_string(),
            lighting: self.lighting,
            strength: Some(self.strength),
            picture: self.picture.clone(),
            colours: self.colours.clone(),
            keys: self.keys.clone(),
        };
        let msg = format!("{} saved. Press Use to switch to it.", p.name);
        match self.at.filter(|i| *i < c.profiles.len()) {
            Some(i) => {
                if c.active.as_ref() == Some(&c.profiles[i].name) {
                    c.active = None;
                }
                c.profiles[i] = p;
            }
            None => c.profiles.push(p),
        }
        Ok(msg)
    }
}

/// Pictures to offer: the one on the Screen page and the ones other profiles use.
fn choices(c: &Config) -> Vec<Picture> {
    let mut v: Vec<Picture> = Vec::new();
    for p in c.picture.iter().chain(c.profiles.iter().filter_map(|p| p.picture.as_ref())) {
        if !v.contains(p) {
            v.push(p.clone());
        }
    }
    v
}

impl App {
    pub fn editor_page(&mut self, ui: &mut Ui) {
        let p = self.p;
        let Some(mut e) = self.editor.take() else { return };
        let painted = self.core.cfg().colours.clone();
        let (mut close, mut choose) = (false, false);
        card(ui, &p, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            heading(ui, "Profile name");
            let r = ui.add(egui::TextEdit::singleline(&mut e.name).char_limit(30).hint_text("Movie night").desired_width(340.0).margin(Vec2::new(10.0, 9.0)));
            if r.changed() {
                e.error.clear();
            }
            if !e.error.is_empty() {
                ui.label(RichText::new(&e.error).font(regular(13.0)).color(p.bad));
            }
            ui.add_space(6.0);
            heading(ui, "Picture or GIF");
            if let Some(x) = &e.picture {
                if !e.choices.contains(x) {
                    e.choices.push(x.clone());
                }
            }
            egui::ScrollArea::horizontal().id_salt("pictures").show(ui, |ui| ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(10.0);
                for x in e.choices.clone() {
                    let on = e.picture.as_ref() == Some(&x);
                    if self.picture_choice(ui, Some(&x), &x.name, on) {
                        e.picture = Some(x);
                    }
                }
                if self.picture_choice(ui, None, "No picture", e.picture.is_none()) {
                    e.picture = None;
                }
                choose = button(ui, &p, "Choose file").clicked();
            }));
            if e.picture.is_none() {
                muted(ui, &p, "With no picture, this profile leaves the keyboard's picture as it is.");
            }
            ui.add_space(6.0);
            heading(ui, "Lighting");
            let mut pick = None;
            ui.horizontal_wrapped(|ui| {
                combo(ui, "effect", 170.0, &mut e.lighting.mode, &EFFECTS);
                let plain = !e.lighting.rainbow || e.lighting.mode == Mode::Static;
                pick = self.swatches(ui, e.lighting.color, plain);
                ui.add_space(6.0);
                check(ui, &p, &mut e.lighting.rainbow, "Rainbow");
            });
            ui.columns(2, |cols| {
                let plain_layout = egui::Layout::top_down(egui::Align::Min);
                cols[0].with_layout(plain_layout, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    brightness(ui, &mut e.lighting);
                    let picked = e.lighting.mode.caps().color && (!e.lighting.rainbow || e.lighting.mode == Mode::Static);
                    if picked || e.colours.is_some() {
                        let mut f = e.strength as f32;
                        if slider(ui, "Colour strength", &mut f, 0.0..=10.0, 1.0, &e.strength.to_string()).changed() {
                            e.strength = f.round() as u8;
                        }
                    } else if e.lighting.mode.caps().color {
                        muted(ui, &p, "Turn Rainbow off to change the colour strength.");
                    }
                    if e.lighting.mode.caps().speed {
                        speed(ui, &mut e.lighting);
                    }
                    let plain = !e.lighting.rainbow || e.lighting.mode == Mode::Static;
                    pick = self.saved_colours(ui, e.lighting.color, plain).or(pick);
                });
                cols[1].with_layout(plain_layout, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    let mut paint = e.colours.is_some();
                    if check(ui, &p, &mut paint, "Also use my individual key colours") {
                        e.colours = paint.then(|| if painted.is_empty() { e.old_colours.clone().unwrap_or_default() } else { painted.clone() });
                    }
                    let n = e.colours.as_ref().map(|c| c.values().filter(|c| **c != Rgb(0, 0, 0)).count());
                    muted(
                        ui,
                        &p,
                        match n {
                            Some(0) => "No keys painted yet. Paint some on the Key colours page, then edit this profile.".to_string(),
                            Some(n) => format!("{n} keys coloured. Needs the USB cable; on the dongle the light effect above is used."),
                            None => "Uses what you painted on the Key colours page.".to_string(),
                        },
                    );
                    let mut keys = e.keys.is_some();
                    if check(ui, &p, &mut keys, "Also save my key changes and macros") {
                        e.keys = keys.then(|| e.old_keys.clone().unwrap_or_else(|| self.core.cfg().keys.clone()));
                    }
                    if e.old_keys.is_some() && e.keys.is_some() && button(ui, &p, "Use my current key changes instead").clicked() {
                        e.keys = Some(self.core.cfg().keys.clone());
                        e.old_keys = None;
                    }
                });
            });
            if let Some(c) = pick {
                e.lighting.color = c;
                e.lighting.rainbow = false;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if primary(ui, &p, "Save profile").clicked() {
                    fix_direction(&mut e.lighting);
                    match self.core.edit(|c| e.save(c)) {
                        Ok(m) => {
                            self.core.say(m, false);
                            close = true;
                        }
                        Err(m) => {
                            self.core.say(m.clone(), true);
                            e.error = m;
                        }
                    }
                }
                if button(ui, &p, "Cancel").clicked() {
                    close = true;
                }
            });
        });
        self.editor = (!close).then_some(e);
        if choose {
            self.choose_picture(ui.ctx());
        }
    }

    fn picture_choice(&mut self, ui: &mut Ui, pic: Option<&Picture>, name: &str, on: bool) -> bool {
        let p = self.p;
        let (r, resp) = ui.allocate_exact_size(Vec2::new(100.0, 108.0), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, name));
        let edge = if on || resp.hovered() { p.accent_text } else { p.line };
        ui.painter().rect(r, Rounding::same(10.0), if on { p.accent_bg } else { p.card }, Stroke::new(1.0_f32, edge));
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(9.0)).layout(egui::Layout::top_down(egui::Align::Center)));
        inner.spacing_mut().item_spacing.y = 5.0;
        self.thumb(&mut inner, pic, 68.0);
        let c = if on { p.accent_text } else { p.text };
        inner.add(egui::Label::new(RichText::new(name).font(regular(12.5)).color(c)).truncate().selectable(false));
        resp.on_hover_text(name).clicked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_profiles() {
        let mut c = Config::default();
        let mut e = Editor::new(&c);
        assert!(e.save(&mut c).is_err(), "no name");
        e.name = " Movie night ".into();
        e.save(&mut c).unwrap();
        assert_eq!(c.profiles[0].name, "Movie night");
        let mut again = Editor::new(&c);
        again.name = "movie NIGHT".into();
        assert!(again.save(&mut c).is_err(), "same name");
        c.active = Some("Movie night".into());
        let mut e = Editor::edit(&c, 0);
        e.name = "Films".into();
        e.lighting.mode = Mode::Breath;
        e.strength = 8;
        e.save(&mut c).unwrap();
        assert_eq!((c.profiles.len(), c.profiles[0].name.as_str()), (1, "Films"));
        assert_eq!(c.profiles[0].strength, Some(8));
        assert_eq!(c.active, None, "a changed profile isn't on the keyboard yet");
    }
}
