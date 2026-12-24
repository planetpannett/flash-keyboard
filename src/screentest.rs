//! `--screen-test`: a small window for finding out what the keyboard's screen can be told to do.

use ak820::{actions, screen, Keyboard};
use eframe::egui::{self, RichText};

use crate::theme::{self, bold};
use crate::widgets::*;

const SENT: &str = "sent. What does the keyboard's screen show?";

pub struct ScreenTest {
    text: String,
    rx: Option<std::sync::mpsc::Receiver<String>>,
}

impl ScreenTest {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, &theme::DARK);
        ScreenTest { text: "Nothing sent yet.".into(), rx: None }
    }

    fn run(&mut self, ctx: &egui::Context, what: String, f: impl FnOnce(&Keyboard) -> Result<String, ak820::Error> + Send + 'static) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        self.text = format!("{what}…");
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = Keyboard::open().and_then(|k| f(&k));
            let _ = tx.send(match r {
                Ok(m) => format!("{what}: {m}"),
                Err(e) => format!("{what}: {}", crate::core::say_error(e)),
            });
            ctx.request_repaint();
        });
    }
}

/// A plain picture with 1, 2 or 3 white bars on it.
fn numbered(n: u8) -> image::RgbImage {
    let back = [[190, 40, 40], [30, 140, 60], [40, 80, 200]][n as usize - 1];
    image::RgbImage::from_fn(128, 128, |x, y| {
        let bar = (0..n as u32).any(|i| {
            let c = 64 + i * 32 - (n as u32 - 1) * 16;
            x.abs_diff(c) < 7
        });
        image::Rgb(if bar && (24..104).contains(&y) { [255; 3] } else { back })
    })
}

impl eframe::App for ScreenTest {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(m) = self.rx.as_ref().and_then(|r| r.try_recv().ok()) {
            self.text = m;
            self.rx = None;
        }
        let p = theme::DARK;
        egui::CentralPanel::default().frame(egui::Frame::none().fill(p.bg).inner_margin(20.0)).show(ctx, |ui| {
            ui.add_enabled_ui(self.rx.is_none(), |ui| {
                ui.label(RichText::new("1. On 2.4G: which button brings your GIF back?").font(bold(15.0)));
                ui.horizontal(|ui| {
                    for n in 0..6u8 {
                        if button(ui, &p, &format!("Page {n}")).clicked() {
                            self.run(ctx, format!("Page {n}"), move |k| k.set_clock_page(&actions::now(), n).map(|_| SENT.into()));
                        }
                    }
                });
                muted(ui, &p, "Write down what the screen shows after each one.");
                ui.add_space(16.0);
                ui.label(RichText::new("2. On the USB cable: can it hold three pictures?").font(bold(15.0)));
                ui.label("This replaces the GIF on the keyboard. You can send it again from the Screen page. Send all three, then try the Page buttons above.");
                ui.horizontal(|ui| {
                    for n in 1..=3u8 {
                        let name = ["Red, 1 bar", "Green, 2 bars", "Blue, 3 bars"][n as usize - 1];
                        if button(ui, &p, name).clicked() {
                            self.run(ctx, name.into(), move |k| {
                                let blocks = screen::blocks(&[screen::Frame { rgb565: screen::rgb565(&numbered(n)), duration_ms: 100 }]);
                                k.upload_screen_slot(n, &blocks, |_, _| {}).map(|_| SENT.into())
                            });
                        }
                    }
                });
                ui.add_space(16.0);
                ui.label(RichText::new("3. On 2.4G, with the battery around half").font(bold(15.0)));
                ui.horizontal(|ui| {
                    if button(ui, &p, "Read battery").clicked() {
                        self.run(ctx, "Battery".into(), |k| {
                            Ok(match k.battery()? {
                                Some(v) => format!("{v}%. Does that look right?"),
                                None => "the keyboard didn't give a number.".into(),
                            })
                        });
                    }
                    if button(ui, &p, "Read version").clicked() {
                        self.run(ctx, "Version".into(), |k| {
                            let what = if k.connection() == ak820::Connection::Wired { "keyboard" } else { "dongle" };
                            Ok(format!("{what} {}", k.version().unwrap_or_else(|| "unknown".into())))
                        });
                    }
                });
                muted(ui, &p, "For the keyboard's own version, plug in the cable first. On 2.4G you get the dongle's.");
            });
            ui.add_space(16.0);
            ui.label(RichText::new(&self.text).color(p.accent_text));
        });
    }
}
