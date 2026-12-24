//! Flash Keyboard: lighting, keys, macros, screen and profiles for the Ajazz AK820 Pro.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod app;
mod core;
mod demo;
mod layout;
mod pages;
mod picture;
mod platform;
mod screentest;
mod store;
mod theme;
#[cfg(windows)]
mod tray;
mod update;
mod widgets;

use app::{App, Page, Start};
use eframe::egui;

const HELP: &str = "Flash Keyboard
  FlashKeyboard.exe                   open the app
  FlashKeyboard.exe /minimized        start in the system tray
  FlashKeyboard.exe /autostart on|off turn start with Windows on or off
  FlashKeyboard.exe /layout uk|us     change the layout Windows types with
  FlashKeyboard.exe --demo cable      look around with sample data (or: --demo dongle)
  FlashKeyboard.exe --screen-test     test what the keyboard's screen can do";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a.trim_start_matches(['/', '-']).eq_ignore_ascii_case(f));
    let value = |f: &str| {
        let i = args.iter().position(|a| a.trim_start_matches(['/', '-']).eq_ignore_ascii_case(f))?;
        args.get(i + 1).cloned()
    };
    if has("help") || has("?") {
        println!("{HELP}");
        return;
    }
    let mut store = store::Store::new(store::Store::default_dir());
    // Used by the installer.
    if let Some(v) = value("autostart") {
        let on = v.eq_ignore_ascii_case("on");
        let ok = platform::set_autostart(on);
        let mut c = store.load();
        c.start_with_windows = on;
        let ok = store.save(&c).is_ok() && ok;
        std::process::exit(if ok { 0 } else { 1 });
    }
    if let Some(v) = value("layout") {
        let ok = platform::set_windows_layout(v.eq_ignore_ascii_case("uk"));
        if let Err(e) = &ok {
            println!("{e}");
        }
        std::process::exit(if ok.is_ok() { 0 } else { 1 });
    }
    // If the app ever stops unexpectedly, leave a note saying where.
    let note = store.dir.join("crash.txt");
    std::panic::set_hook(Box::new(move |e| {
        let _ = std::fs::write(&note, format!("Flash Keyboard {}\n{e}\n", env!("CARGO_PKG_VERSION")));
    }));
    let icon = egui::IconData { rgba: include_bytes!("../assets/icon_64.rgba").to_vec(), width: 64, height: 64 };
    if has("screen-test") {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_title("Flash Keyboard screen test").with_inner_size([620.0, 460.0]).with_icon(icon),
            ..Default::default()
        };
        let _ = eframe::run_native("Flash Keyboard screen test", options, Box::new(|cc| Ok(Box::new(screentest::ScreenTest::new(cc)))));
        return;
    }
    let demo = value("demo").map(|v| if v.eq_ignore_ascii_case("dongle") { core::Conn::Dongle } else { core::Conn::Cable });
    if demo.is_some() {
        store = store::Store::new(std::env::temp_dir().join("FlashKeyboardDemo"));
        let mut c = demo::config(&store);
        if has("light") {
            c.theme = store::ThemeChoice::Light;
        }
        if has("dark") {
            c.theme = store::ThemeChoice::Dark;
        }
        let _ = store.save(&c);
    }
    // One copy at a time: a second launch brings the first to the front.
    #[cfg(windows)]
    if demo.is_none() && tray::already_running() && tray::signal_existing_instance() {
        return;
    }
    let hidden = has("minimized") && cfg!(windows);
    let size = value("size").and_then(|s| s.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))).unwrap_or([1180.0, 900.0]);
    let page = value("page").and_then(|n| app::PAGES.iter().find(|p| p.1.replace(' ', "-").eq_ignore_ascii_case(&n))).map(|p| p.0).unwrap_or(Page::Lighting);
    let start = Start { store, demo, shots: value("shot").map(Into::into), page, hidden };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Flash Keyboard")
            .with_app_id("FlashKeyboard")
            .with_inner_size(size)
            .with_min_inner_size([860.0, 600.0])
            .with_decorations(false)
            .with_icon(icon),
        centered: true,
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("Flash Keyboard", options, Box::new(move |cc| Ok(Box::new(App::new(cc, start))))) {
        eprintln!("Flash Keyboard couldn't open: {e}");
        std::process::exit(1);
    }
}
