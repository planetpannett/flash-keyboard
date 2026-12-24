//! Pictures and GIFs for the keyboard's 128×128 screen.

use std::path::Path;

use ak820::screen::{self, Fit, Frame, MAX_FRAMES};
use image::{imageops, AnimationDecoder, RgbImage, RgbaImage};

use crate::store::{LongGif, Picture};

/// Frames are shrunk to this (shorter side) while loading, so a big GIF doesn't fill the memory.
const WORK_SIDE: u32 = 320;
/// Longest GIF that is read.
const READ_FRAMES: usize = 1500;

pub struct Decoded {
    pub frames: Vec<RgbaImage>,
    pub ms: Vec<u32>,
}

fn shrink(img: RgbaImage) -> RgbaImage {
    let side = img.width().min(img.height());
    if side <= WORK_SIDE {
        return img;
    }
    let s = WORK_SIDE as f32 / side as f32;
    let (w, h) = ((img.width() as f32 * s) as u32, (img.height() as f32 * s) as u32);
    imageops::resize(&img, w.max(1), h.max(1), imageops::FilterType::Triangle)
}

pub fn decode(path: &Path, first_only: bool) -> Result<Decoded, String> {
    let bad = |e: image::ImageError| format!("That picture couldn't be opened: {e}");
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("gif")) {
        let file = std::io::BufReader::new(std::fs::File::open(path).map_err(|e| e.to_string())?);
        let gif = image::codecs::gif::GifDecoder::new(file).map_err(bad)?;
        let (mut frames, mut ms) = (Vec::new(), Vec::new());
        for f in gif.into_frames().take(if first_only { 1 } else { READ_FRAMES }) {
            let f = f.map_err(bad)?;
            let (n, d) = f.delay().numer_denom_ms();
            // GIFs that give no delay play at 100 ms in browsers too.
            ms.push(n.checked_div(d).filter(|v| *v > 10).unwrap_or(100));
            frames.push(shrink(f.into_buffer()));
        }
        if frames.is_empty() {
            return Err("That GIF has no pictures in it.".into());
        }
        return Ok(Decoded { frames, ms });
    }
    let img = image::ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| e.to_string())?
        .decode()
        .map_err(bad)?;
    Ok(Decoded { frames: vec![shrink(img.to_rgba8())], ms: vec![0] })
}

/// The frames that will be sent and how long each one shows, in ms.
pub fn chosen(ms: &[u32], pic: &Picture) -> Vec<(usize, u32)> {
    let n = ms.len();
    if n <= 1 {
        return vec![(0, 0)];
    }
    let picked: Vec<(usize, u32)> = if n <= MAX_FRAMES {
        ms.iter().copied().enumerate().collect()
    } else if pic.long == LongGif::Section {
        let start = pic.start.min(n - MAX_FRAMES);
        (start..start + MAX_FRAMES).map(|i| (i, ms[i])).collect()
    } else {
        // Spread over the whole GIF; each kept frame also shows for the ones it stands in for.
        (0..MAX_FRAMES)
            .map(|i| {
                let (a, b) = (i * n / MAX_FRAMES, (i + 1) * n / MAX_FRAMES);
                (a, ms[a..b].iter().sum())
            })
            .collect()
    };
    // The keyboard takes 30..510 ms per frame.
    let speed = pic.speed.clamp(0.25, 4.0);
    picked.into_iter().map(|(i, t)| (i, ((t as f32 / speed) as u32).clamp(30, 510))).collect()
}

/// One frame as the keyboard will show it.
pub fn render(img: &RgbaImage, pic: &Picture) -> RgbImage {
    screen::fit_image(img, Fit::Crop, pic.crop)
}

/// Everything ready to upload.
pub fn blocks(d: &Decoded, pic: &Picture) -> Vec<Vec<u8>> {
    let frames: Vec<Frame> = chosen(&d.ms, pic)
        .into_iter()
        .map(|(i, ms)| Frame { rgb565: screen::rgb565(&render(&d.frames[i], pic)), duration_ms: ms })
        .collect();
    screen::blocks(&frames)
}

/// "About 30 seconds" for sending `frames` frames.
pub fn how_long(frames: usize, secs_per_block: f32) -> String {
    let t = screen::block_count(frames) as f32 * secs_per_block;
    if t < 55.0 {
        format!("About {} seconds", ((t / 5.0).ceil() as u32 * 5).max(5))
    } else {
        let half = (t / 30.0).ceil() as u32;
        match (half / 2, half % 2) {
            (1, 0) => "About 1 minute".into(),
            (m, 0) => format!("About {m} minutes"),
            (m, _) => format!("About {m}½ minutes"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pic(long: LongGif, start: usize, speed: f32) -> Picture {
        Picture { file: "x.gif".into(), name: "x.gif".into(), crop: Default::default(), speed, long, start }
    }

    #[test]
    fn short_gifs_are_sent_whole() {
        let c = chosen(&[100; 24], &pic(LongGif::Section, 0, 1.0));
        assert_eq!(c.len(), 24);
        assert_eq!(c[5], (5, 100));
        assert_eq!(chosen(&[100; 24], &pic(LongGif::Section, 0, 2.0))[0].1, 50);
        assert_eq!(chosen(&[40; 24], &pic(LongGif::Section, 0, 2.0))[0].1, 30);
        assert_eq!(chosen(&[0], &pic(LongGif::Section, 0, 1.0)), [(0, 0)]);
    }

    #[test]
    fn long_gifs() {
        let ms = vec![50; 212];
        let a = chosen(&ms, &pic(LongGif::Section, 72, 1.0));
        assert_eq!((a.len(), a[0].0, a[139].0), (140, 72, 211));
        // A start too near the end is moved back.
        assert_eq!(chosen(&ms, &pic(LongGif::Section, 999, 1.0))[0].0, 72);
        let b = chosen(&ms, &pic(LongGif::Whole, 0, 1.0));
        assert_eq!((b.len(), b[0].0), (140, 0));
        assert!(b[139].0 >= 210);
        // It still lasts as long as the original.
        assert_eq!(b.iter().map(|x| x.1).sum::<u32>(), 212 * 50);
    }

    #[test]
    fn times() {
        assert_eq!(how_long(1, 0.145), "About 5 seconds");
        assert_eq!(how_long(140, 0.145), "About 3 minutes");
        assert_eq!(how_long(70, 0.145), "About 1½ minutes");
    }

    #[test]
    fn reads_gifs() {
        let p = std::env::temp_dir().join(format!("flash-keyboard-{}.gif", std::process::id()));
        {
            let mut e = image::codecs::gif::GifEncoder::new(std::fs::File::create(&p).unwrap());
            for i in 0..150u8 {
                let img = RgbaImage::from_pixel(40, 30, image::Rgba([i, 0, 0, 255]));
                e.encode_frame(image::Frame::from_parts(img, 0, 0, image::Delay::from_numer_denom_ms(80, 1))).unwrap();
            }
        }
        let d = decode(&p, false).unwrap();
        assert_eq!((d.frames.len(), d.ms[3]), (150, 80));
        assert_eq!(decode(&p, true).unwrap().frames.len(), 1);
        assert_eq!(blocks(&d, &pic(LongGif::Section, 0, 1.0)).len(), screen::block_count(140));
        let _ = std::fs::remove_file(&p);
    }
}
