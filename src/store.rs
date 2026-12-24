//! Everything the app remembers: settings, saved colours, profiles, what was last sent to the
//! keyboard (it can't be asked) and the undo list. One TOML file plus a folder of pictures.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ak820::lighting::{Lighting, Mode};
use ak820::macros::{MacroDef, TextLayout};
use ak820::profile::{Keymap, System};
use ak820::screen::Crop;
use ak820::Rgb;
use serde::{Deserialize, Serialize};

pub const MAX_SAVED_COLOURS: usize = 10;
const MAX_UNDO: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    Auto,
    Light,
    Dark,
}

/// Which Windows keyboard layout macro text is typed for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextChoice {
    #[default]
    Windows,
    Uk,
    Us,
}

impl TextChoice {
    pub fn layout(self) -> TextLayout {
        match self {
            TextChoice::Uk => TextLayout::Uk,
            TextChoice::Us => TextLayout::Us,
            TextChoice::Windows if crate::platform::windows_layout_is_uk() => TextLayout::Uk,
            TextChoice::Windows => TextLayout::Us,
        }
    }
}

/// What to do with a GIF that has more frames than the keyboard holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LongGif {
    #[default]
    Section,
    Whole,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    /// File name inside the pictures folder.
    pub file: String,
    /// The original file's name, shown to the user.
    pub name: String,
    #[serde(default)]
    pub crop: Crop,
    #[serde(default = "one")]
    pub speed: f32,
    #[serde(default)]
    pub long: LongGif,
    /// First frame used with [`LongGif::Section`], from 0.
    #[serde(default)]
    pub start: usize,
}

fn one() -> f32 {
    1.0
}

pub type Colours = BTreeMap<String, Rgb>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeySet {
    pub keymap: Keymap,
    pub macros: BTreeMap<String, MacroDef>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub lighting: Lighting,
    /// Colour strength. `None` in profiles from before it was saved: keeps the current one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<Picture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colours: Option<Colours>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys: Option<KeySet>,
}

/// The lights: one effect, or a colour for each key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lights {
    Effect(Lighting),
    Keys { brightness: u8, colours: Colours },
}

/// Something that can be put back on the keyboard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Lights(Lights),
    Keys(KeySet),
    System(System),
    Picture(Picture),
}

impl Part {
    pub fn label(&self) -> &'static str {
        match self {
            Part::Lights(_) => "lighting",
            Part::Keys(_) => "keys and macros",
            Part::System(_) => "keyboard settings",
            Part::Picture(_) => "picture",
        }
    }
}

/// What the app last sent. `None` = never sent anything, so what's there is unknown.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnKeyboard {
    pub lights: Option<Lights>,
    /// The colour strength the lights were sent with.
    pub strength: Option<u8>,
    pub keys: Option<KeySet>,
    pub system: Option<System>,
    pub picture: Option<Picture>,
}

impl OnKeyboard {
    /// Record `new` and return what it replaced, if that is known and different.
    pub fn replace(&mut self, new: Part) -> Option<Part> {
        let old = match new.clone() {
            Part::Lights(v) => self.lights.replace(v).map(Part::Lights),
            Part::Keys(v) => self.keys.replace(v).map(Part::Keys),
            Part::System(v) => self.system.replace(v).map(Part::System),
            Part::Picture(v) => self.picture.replace(v).map(Part::Picture),
        };
        old.filter(|o| *o != new)
    }
}

/// The parts of a profile that still need the USB cable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pending {
    pub profile: String,
    pub picture: Option<Picture>,
    pub colours: Option<Colours>,
    pub brightness: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UndoStep {
    pub parts: Vec<Part>,
    /// Colour strength to go back to with the lights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: ThemeChoice,
    pub start_with_windows: bool,
    pub keep_in_tray: bool,
    pub clock_on_start: bool,
    pub check_updates: bool,
    pub text: TextChoice,
    /// How strongly picked colours are deepened for the LEDs, 0 to 10.
    pub colour_strength: u8,
    /// False in settings from before brightness went from 0-5 to 0-10.
    #[serde(default)]
    pub brightness_of_10: bool,
    /// The \\ key has been set to type \\ on UK as well (done once, so it can be reset).
    #[serde(default)]
    pub backslash_set: bool,
    /// Seconds one 4 KB block of picture takes to send; measured on every send.
    pub secs_per_block: f32,
    pub active: Option<String>,
    pub saved_colours: Vec<Rgb>,
    pub lighting: Lighting,
    pub colours: Colours,
    pub keys: KeySet,
    pub system: System,
    /// Sleep after this many minutes when the keyboard has no such setting of its own. It is then
    /// set to 30, and the app shortens that when nobody has been using the PC.
    pub app_sleep: Option<u8>,
    /// The app has shortened the keyboard's timer and still has to put it back.
    pub sleep_shortened: bool,
    pub picture: Option<Picture>,
    pub pending: Option<Pending>,
    pub on_keyboard: OnKeyboard,
    pub profiles: Vec<Profile>,
    pub undo: Vec<UndoStep>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            theme: ThemeChoice::Auto,
            start_with_windows: false,
            keep_in_tray: false,
            clock_on_start: false,
            check_updates: true,
            text: TextChoice::Windows,
            colour_strength: 4,
            brightness_of_10: true,
            backslash_set: true,
            secs_per_block: 0.145,
            active: None,
            saved_colours: Vec::new(),
            lighting: Lighting { brightness: 8, speed: 3, rainbow: true, color: Rgb(0xFF, 0xB2, 0x24), ..Lighting::new(Mode::Rolling) },
            colours: Colours::new(),
            keys: KeySet { keymap: Keymap { normal: [backslash()].into(), ..Default::default() }, ..Default::default() },
            system: System::default(),
            app_sleep: None,
            sleep_shortened: false,
            picture: None,
            pending: None,
            on_keyboard: OnKeyboard::default(),
            profiles: Vec::new(),
            undo: Vec::new(),
        }
    }
}

impl Config {
    /// Bring settings from earlier versions up to date.
    fn upgrade(&mut self) {
        if !std::mem::replace(&mut self.backslash_set, true) {
            for k in std::iter::once(&mut self.keys).chain(self.profiles.iter_mut().filter_map(|p| p.keys.as_mut())) {
                let (key, target) = backslash();
                k.keymap.normal.entry(key).or_insert(target);
            }
        }
        // The first test version had brightness 0 to 5.
        if std::mem::replace(&mut self.brightness_of_10, true) {
            return;
        }
        double(&mut self.lighting.brightness);
        self.profiles.iter_mut().for_each(|p| double(&mut p.lighting.brightness));
        self.pending.iter_mut().for_each(|p| double(&mut p.brightness));
        let undo = self.undo.iter_mut().flat_map(|u| &mut u.parts).filter_map(|p| if let Part::Lights(l) = p { Some(l) } else { None });
        for l in undo.chain(self.on_keyboard.lights.iter_mut()) {
            match l {
                Lights::Effect(l) => double(&mut l.brightness),
                Lights::Keys { brightness, .. } => double(brightness),
            }
        }
    }

    pub fn push_undo(&mut self, parts: Vec<Part>, strength: Option<u8>) {
        if parts.is_empty() {
            return;
        }
        self.undo.push(UndoStep { strength: strength.filter(|_| parts.iter().any(|p| matches!(p, Part::Lights(_)))), parts });
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
    }

    /// Save a colour. Says why when it can't.
    pub fn save_colour(&mut self, c: Rgb) -> Result<(), &'static str> {
        if self.saved_colours.contains(&c) {
            return Err("That colour is already saved.");
        }
        if self.saved_colours.len() >= MAX_SAVED_COLOURS {
            return Err("All 10 are full. Remove one first.");
        }
        self.saved_colours.push(c);
        Ok(())
    }

    /// Why `name` can't be used for a profile (`at` = the profile being edited).
    pub fn name_problem(&self, name: &str, at: Option<usize>) -> Option<&'static str> {
        let n = name.trim();
        if n.is_empty() {
            return Some("Give the profile a name first.");
        }
        let taken = self.profiles.iter().enumerate().any(|(i, p)| Some(i) != at && p.name.to_lowercase() == n.to_lowercase());
        taken.then_some("You already have a profile with that name.")
    }

    /// Add profiles, renaming any whose name is taken.
    pub fn add_profiles(&mut self, list: Vec<Profile>) {
        for mut p in list {
            p.name = self.free_name(p.name.trim());
            self.profiles.push(p);
        }
    }

    fn free_name(&self, name: &str) -> String {
        if self.name_problem(name, None).is_none() {
            return name.to_string();
        }
        (2..).map(|i| format!("{name} {i}")).find(|n| self.name_problem(n, None).is_none()).unwrap()
    }

    fn pictures_in_use(&self) -> Vec<&str> {
        let mut v: Vec<&Picture> = Vec::new();
        v.extend(self.picture.iter());
        v.extend(self.on_keyboard.picture.iter());
        v.extend(self.pending.iter().filter_map(|p| p.picture.as_ref()));
        v.extend(self.profiles.iter().filter_map(|p| p.picture.as_ref()));
        for u in &self.undo {
            for p in &u.parts {
                if let Part::Picture(p) = p {
                    v.push(p);
                }
            }
        }
        v.into_iter().map(|p| p.file.as_str()).collect()
    }
}

/// The code the \\ key should send: Windows types \\ and | for it on both UK and US, while the
/// key's own code types # and ~ on UK.
pub const BACKSLASH: &str = "nonus\\";

fn backslash() -> (String, String) {
    ("backslash".into(), BACKSLASH.into())
}

fn double(b: &mut u8) {
    *b = (*b).min(5) * 2;
}

/// Where the settings file and the pictures live.
#[derive(Clone, Debug)]
pub struct Store {
    pub dir: PathBuf,
}

/// One profile inside an exported file, with its picture.
#[derive(Serialize, Deserialize)]
struct Exported {
    profile: Profile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    picture_data: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct ExportFile {
    flash_keyboard: u32,
    profiles: Vec<Exported>,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Store { dir }
    }

    pub fn default_dir() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("FlashKeyboard")
    }

    fn file(&self) -> PathBuf {
        self.dir.join("settings.toml")
    }

    pub fn picture_path(&self, file: &str) -> PathBuf {
        // Only ever a plain file name, even if an imported file says otherwise.
        let name = Path::new(file).file_name().map(|n| n.to_owned()).unwrap_or_default();
        self.dir.join("pictures").join(name)
    }

    pub fn load(&self) -> Config {
        let path = self.file();
        let Ok(text) = std::fs::read_to_string(&path) else { return Config::default() };
        match toml::from_str::<Config>(&text) {
            Ok(mut c) => {
                c.saved_colours.truncate(MAX_SAVED_COLOURS);
                c.upgrade();
                c
            }
            Err(_) => {
                // Keep the unreadable file so nothing is lost, and start fresh.
                let _ = std::fs::rename(&path, self.dir.join("settings-unreadable.toml"));
                Config::default()
            }
        }
    }

    pub fn save(&self, c: &Config) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let text = toml::to_string(c).map_err(|e| e.to_string())?;
        let tmp = self.dir.join("settings.toml.new");
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, self.file()).map_err(|e| e.to_string())
    }

    /// Copy a picture into the app's folder, so it keeps working if the original moves.
    pub fn add_picture(&self, from: &Path) -> Result<Picture, String> {
        let data = std::fs::read(from).map_err(|e| format!("Couldn't read that file: {e}"))?;
        let ext = from.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !["png", "jpg", "jpeg", "gif", "bmp", "webp"].contains(&ext.as_str()) {
            return Err("Use a GIF, PNG, JPG, BMP or WebP file.".into());
        }
        let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let file = self.write_picture(&data, &ext)?;
        Ok(Picture { file, name, crop: Crop::default(), speed: 1.0, long: LongGif::Section, start: 0 })
    }

    fn write_picture(&self, data: &[u8], ext: &str) -> Result<String, String> {
        let hash = data.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
        let file = format!("{hash:016x}.{ext}");
        let to = self.picture_path(&file);
        if !to.exists() {
            std::fs::create_dir_all(self.dir.join("pictures")).map_err(|e| e.to_string())?;
            std::fs::write(&to, data).map_err(|e| format!("Couldn't copy the picture: {e}"))?;
        }
        Ok(file)
    }

    /// Delete copied pictures nothing refers to any more.
    pub fn tidy_pictures(&self, c: &Config) {
        let used = c.pictures_in_use();
        let Ok(dir) = std::fs::read_dir(self.dir.join("pictures")) else { return };
        for e in dir.flatten() {
            if !used.contains(&e.file_name().to_string_lossy().as_ref()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    pub fn export(&self, profiles: &[Profile], to: &Path) -> Result<(), String> {
        let list = profiles
            .iter()
            .map(|p| {
                let picture_data = match &p.picture {
                    Some(pic) => Some(base64(&std::fs::read(self.picture_path(&pic.file)).map_err(|e| format!("{}: {e}", pic.name))?)),
                    None => None,
                };
                Ok(Exported { profile: p.clone(), picture_data })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let text = toml::to_string(&ExportFile { flash_keyboard: 2, profiles: list }).map_err(|e| e.to_string())?;
        std::fs::write(to, text).map_err(|e| e.to_string())
    }

    /// Add the profiles in an exported file. Returns how many were added.
    pub fn import(&self, from: &Path, c: &mut Config) -> Result<usize, String> {
        let text = std::fs::read_to_string(from).map_err(|e| e.to_string())?;
        let f: ExportFile = toml::from_str(&text).map_err(|_| "That isn't a Flash Keyboard profiles file.".to_string())?;
        let mut ready = Vec::new();
        for e in f.profiles {
            let mut p = e.profile;
            if f.flash_keyboard < 2 {
                double(&mut p.lighting.brightness);
            }
            if let Some(pic) = p.picture.as_mut() {
                let data = e.picture_data.as_deref().and_then(unbase64).ok_or("A picture in that file is damaged.")?;
                let ext = Path::new(&pic.file).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                if !["png", "jpg", "jpeg", "gif", "bmp", "webp"].contains(&ext.as_str()) {
                    return Err("A picture in that file isn't a supported type.".into());
                }
                pic.file = self.write_picture(&data, &ext)?;
            }
            if let Some(k) = &p.keys {
                k.keymap.compile_for(&k.macros, TextLayout::Uk).map_err(|e| format!("{}: {e}", p.name))?;
            }
            ready.push(p);
        }
        let n = ready.len();
        c.add_profiles(ready);
        Ok(n)
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(data: &[u8]) -> String {
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { B64[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    s
}

fn unbase64(s: &str) -> Option<Vec<u8>> {
    let clean: Vec<u32> =
        s.bytes().filter(|b| *b != b'=').map(|b| B64.iter().position(|x| *x == b).map(|p| p as u32)).collect::<Option<_>>()?;
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for c in clean.chunks(4) {
        if c.len() == 1 {
            return None;
        }
        let n = c.iter().enumerate().fold(0, |n, (i, v)| n | v << (18 - 6 * i));
        out.extend_from_slice(&n.to_be_bytes()[1..c.len()]);
    }
    Some(out)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn temp_store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("flash-keyboard-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Store::new(dir)
    }

    pub fn full_config(store: &Store) -> Config {
        let src = store.dir.join("My cat.png");
        image::RgbImage::from_pixel(8, 8, image::Rgb([9, 8, 7])).save(&src).unwrap();
        let pic = store.add_picture(&src).unwrap();
        let mut c = Config { picture: Some(pic.clone()), ..Config::default() };
        let mut keys = KeySet::default();
        keys.keymap.normal.insert("pgdn".into(), "macro:Email".into());
        keys.macros.insert("Email".into(), MacroDef { steps: vec!["text:me@example.co.uk £5".into()], mode: Default::default(), count: 1 });
        c.profiles.push(Profile {
            name: "Gaming".into(),
            lighting: c.lighting,
            strength: Some(7),
            picture: Some(pic.clone()),
            colours: Some(Colours::from([("w".to_string(), Rgb(255, 0, 0))])),
            keys: Some(keys.clone()),
        });
        c.keys = keys;
        c.push_undo(vec![Part::Lights(Lights::Effect(c.lighting)), Part::Picture(pic.clone())], Some(2));
        c.pending = Some(Pending { profile: "Gaming".into(), picture: Some(pic), colours: None, brightness: 4 });
        c.on_keyboard.replace(Part::Lights(Lights::Keys { brightness: 3, colours: c.profiles[0].colours.clone().unwrap() }));
        c
    }

    #[test]
    fn settings_survive_saving() {
        let st = temp_store("save");
        let c = full_config(&st);
        st.save(&c).unwrap();
        assert_eq!(st.load(), c);
        // An unreadable file is kept, not overwritten.
        std::fs::write(st.file(), "not = [toml").unwrap();
        assert_eq!(st.load(), Config::default());
        assert!(st.dir.join("settings-unreadable.toml").exists());
    }

    #[test]
    fn old_brightness_is_doubled_once() {
        let st = temp_store("upgrade");
        let mut c = full_config(&st);
        c.lighting.brightness = 5;
        c.profiles[0].lighting.brightness = 3;
        c.profiles[0].picture = None;
        let file = st.dir.join("old.flashkeyboard");
        st.export(&c.profiles, &file).unwrap();
        let old = std::fs::read_to_string(&file).unwrap().replace("flash_keyboard = 2", "flash_keyboard = 1");
        std::fs::write(&file, old).unwrap();
        st.save(&c).unwrap();
        let old = std::fs::read_to_string(st.file()).unwrap().replace("brightness_of_10 = true\n", "").replace("colour_strength = 4\n", "").replace("backslash_set = true\n", "").replace("backslash = '", "old = '").replace("backslash = \"", "old = \"");
        std::fs::write(st.file(), old).unwrap();
        let mut d = st.load();
        assert_eq!(d.keys.keymap.normal["backslash"], BACKSLASH);
        assert_eq!(d.profiles[0].keys.as_ref().unwrap().keymap.normal["backslash"], BACKSLASH);
        assert_eq!((d.lighting.brightness, d.profiles[0].lighting.brightness, d.colour_strength), (10, 6, 4));
        assert_eq!(d.pending.as_ref().unwrap().brightness, 8);
        assert!(matches!(d.on_keyboard.lights, Some(Lights::Keys { brightness: 6, .. })));
        st.save(&d).unwrap();
        assert_eq!(st.load(), d, "only once");
        st.import(&file, &mut d).unwrap();
        assert_eq!(d.profiles[1].lighting.brightness, 6);
    }

    #[test]
    fn saved_colours() {
        let mut c = Config::default();
        for i in 0..10 {
            c.save_colour(Rgb(i, 0, 0)).unwrap();
        }
        assert!(c.save_colour(Rgb(3, 0, 0)).unwrap_err().contains("already"));
        assert!(c.save_colour(Rgb(99, 0, 0)).unwrap_err().contains("full"));
        assert_eq!(c.saved_colours.len(), 10);
    }

    #[test]
    fn profile_names() {
        let st = temp_store("names");
        let c = full_config(&st);
        assert!(c.name_problem("  ", None).is_some());
        assert!(c.name_problem("gaming ", None).is_some());
        assert!(c.name_problem("gaming", Some(0)).is_none());
        assert!(c.name_problem("Movie night", None).is_none());
        assert_eq!(c.free_name("Gaming"), "Gaming 2");
    }

    #[test]
    fn export_and_import() {
        let a = temp_store("export");
        let c = full_config(&a);
        let file = a.dir.join("out.flashkeyboard");
        a.export(&c.profiles, &file).unwrap();
        let b = temp_store("import");
        let mut d = Config::default();
        assert_eq!(b.import(&file, &mut d).unwrap(), 1);
        assert_eq!(d.profiles, c.profiles);
        assert!(b.picture_path(&d.profiles[0].picture.as_ref().unwrap().file).exists());
        // Importing again keeps both.
        b.import(&file, &mut d).unwrap();
        assert_eq!(d.profiles[1].name, "Gaming 2");
        std::fs::write(&file, "hello = 1").unwrap();
        assert!(b.import(&file, &mut d).is_err());
    }

    #[test]
    fn base64_both_ways() {
        for n in 0..10usize {
            let d: Vec<u8> = (0..n as u8).map(|i| i.wrapping_mul(77)).collect();
            assert_eq!(unbase64(&base64(&d)).unwrap(), d);
        }
        assert_eq!(base64(b"hello"), "aGVsbG8=");
        assert!(unbase64("*").is_none());
    }

    #[test]
    fn pictures_stay_in_their_folder() {
        let st = temp_store("path");
        assert_eq!(st.picture_path("../../x.png"), st.dir.join("pictures").join("x.png"));
        let c = full_config(&st);
        std::fs::write(st.picture_path("old.png"), "x").unwrap();
        st.tidy_pictures(&c);
        assert!(!st.picture_path("old.png").exists());
        assert!(st.picture_path(&c.picture.unwrap().file).exists());
    }
}
