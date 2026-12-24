//! Sample settings and pictures for `--demo`, so the app can be looked at without a keyboard.
//! Nothing here touches the real settings.

use std::path::Path;

use ak820::lighting::{Lighting, Mode};
use ak820::macros::{MacroDef, MacroMode};
use ak820::Rgb;
use image::{Delay, Frame, Rgba, RgbaImage};

use crate::store::*;

const SIZE: u32 = 192;

/// Little animated scenes drawn in code.
fn scene(kind: u8, t: f32, x: u32, y: u32) -> Rgba<u8> {
    let (u, v) = (x as f32 / SIZE as f32, y as f32 / SIZE as f32);
    let tau = std::f32::consts::TAU;
    let mix = |a: [f32; 3], b: [f32; 3], k: f32| {
        let k = k.clamp(0.0, 1.0);
        Rgba([0, 1, 2].map(|i| (a[i] + (b[i] - a[i]) * k) as u8).iter().copied().chain([255]).collect::<Vec<_>>().try_into().unwrap())
    };
    match kind {
        // Sunset over moving water.
        0 => {
            let d = (u - 0.5).hypot(v - 0.46);
            if v > 0.6 {
                let glow = (1.0 - (u - 0.5).abs() * 3.0) * (0.5 + 0.5 * ((v * 60.0) - t * tau * 2.0 + (u * 14.0).sin()).sin());
                return mix([26.0, 24.0, 70.0], [255.0, 170.0, 90.0], glow);
            }
            if d < 0.2 {
                return mix([255.0, 226.0, 140.0], [255.0, 130.0, 80.0], v * 1.6 - 0.3);
            }
            mix([52.0, 28.0, 96.0], [255.0, 122.0, 92.0], v * 1.7 - 0.1)
        }
        // A neon tunnel.
        1 => {
            let d = (u - 0.5).abs().max((v - 0.5).abs()) * 2.0;
            let ring = ((d.max(0.02).ln() * 2.2 - t) * tau).sin();
            mix([10.0, 10.0, 26.0], if (u - 0.5).abs() > (v - 0.5).abs() { [40.0, 210.0, 240.0] } else { [255.0, 70.0, 180.0] }, (ring - 0.4) * 2.0 * d.sqrt())
        }
        // Stars drifting past hills.
        _ => {
            let hill = 0.72 + 0.07 * (u * 9.0).sin() + 0.04 * (u * 23.0).cos();
            if v > hill {
                return mix([20.0, 70.0, 66.0], [8.0, 26.0, 34.0], (v - hill) * 4.0);
            }
            let (cx, cy) = (((u + t) * 14.0).floor(), (v * 14.0).floor());
            let r = ((cx.rem_euclid(14.0) * 12.9 + cy * 78.2).sin() * 43758.5).abs().fract();
            let star = r > 0.86 && (((u + t) * 14.0).fract() - 0.5).hypot((v * 14.0).fract() - 0.5) < 0.14;
            if star {
                return Rgba([250, 246, 220, 255]);
            }
            mix([10.0, 16.0, 48.0], [38.0, 84.0, 130.0], v * 1.3)
        }
    }
}

fn gif(path: &Path, kind: u8, frames: u32) {
    if path.exists() {
        return;
    }
    let _ = std::fs::create_dir_all(path.parent().unwrap());
    let Ok(f) = std::fs::File::create(path) else { return };
    let mut e = image::codecs::gif::GifEncoder::new_with_speed(f, 30);
    let _ = e.set_repeat(image::codecs::gif::Repeat::Infinite);
    for i in 0..frames {
        let t = i as f32 / frames as f32;
        let img = RgbaImage::from_fn(SIZE, SIZE, |x, y| scene(kind, t, x, y));
        let _ = e.encode_frame(Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(50, 1)));
    }
}

pub fn config(store: &Store) -> Config {
    let pic = |kind: u8, name: &str, frames: u32| {
        let file = format!("demo{kind}.gif");
        gif(&store.picture_path(&file), kind, frames);
        Picture { file, name: name.into(), crop: Default::default(), speed: 1.0, long: LongGif::Section, start: 0 }
    };
    let (sunset, neon, night) = (pic(0, "Sunset.gif", 200), pic(1, "Neon tunnel.gif", 40), pic(2, "Night sky.gif", 60));
    let light = |mode, color, rainbow| Lighting { brightness: 8, speed: 3, rainbow, color, ..Lighting::new(mode) };
    let amber = Rgb(0xFF, 0xB2, 0x24);
    let blue = Rgb(0x3F, 0x7B, 0xFF);
    let mut c = Config { picture: Some(sunset.clone()), ..Config::default() };
    c.colours = crate::layout::LAYOUT.iter().map(|k| (k.0.to_string(), blue)).collect();
    for k in ["w", "a", "s", "d", "up", "left", "down", "right"] {
        c.colours.insert(k.into(), amber);
    }
    c.saved_colours = vec![amber, blue, Rgb(0x8C, 0x6B, 0xFF), Rgb(0x1F, 0xD1, 0xB2)];
    for (n, steps, mode) in [
        ("Email sign-off", vec!["text:Kind regards,", "tap:enter", "text:Your name"], MacroMode::Once),
        ("Screenshot and paste", vec!["tap:shift+win+s", "delay:1500", "tap:ctrl+v"], MacroMode::Once),
        ("Rapid click", vec!["click:left", "delay:50"], MacroMode::Hold),
    ] {
        c.keys.macros.insert(n.into(), MacroDef { steps: steps.into_iter().map(String::from).collect(), mode, count: 2 });
    }
    for (k, t) in [("pgdn", "end"), ("capslock", "ctrl+shift+esc"), ("home", "play")] {
        c.keys.keymap.normal.insert(k.into(), t.into());
    }
    c.keys.keymap.fn_layer.insert("m".into(), "macro:Email sign-off".into());
    c.profiles = vec![
        Profile { name: "Movie night".into(), lighting: light(Mode::Breath, Rgb(0xFF, 0x4F, 0xA3), false), strength: Some(4), picture: Some(sunset), colours: None, keys: None },
        Profile { name: "Gaming".into(), lighting: light(Mode::Static, blue, false), strength: Some(4), picture: Some(neon), colours: Some(c.colours.clone()), keys: Some(c.keys.clone()) },
        Profile { name: "Everyday".into(), lighting: light(Mode::Rolling, amber, true), strength: Some(4), picture: Some(night), colours: None, keys: None },
    ];
    c.active = Some("Everyday".into());
    c
}
