use image::codecs::gif::{GifDecoder, GifEncoder, Repeat};
use image::imageops::{resize, FilterType};
use image::{AnimationDecoder, Delay, Frame, RgbaImage};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

pub const MAX_RAW_GIF_BYTES: u64 = 25 * 1024 * 1024; // 25 MB raw guard
pub const TARGET_GIF_BYTES: usize = 420_000;          // 420 KB sweet spot (~7s @ 460800 baud)
pub const HARD_MAX_GIF_BYTES: usize = 550_000;        // 550 KB strict per-GIF ESP32 limiter

pub struct OptimizedGif {
    pub name: String,
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub frames: usize,
    pub upscaled_2x: bool,
}

fn sanitize_gif_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("marco_gif");
    let cleaned: String = stem
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(18)
        .collect();
    let base = if cleaned.is_empty() {
        "marco_gif".to_string()
    } else {
        cleaned.to_lowercase()
    };
    format!("{}.gif", base)
}

/// Subtle TFT vividness boost (+16% saturation + gentle contrast/black depth)
/// so GIFs look punchy & vibrant instead of washed out on the 3.5" ILI9486 panel.
fn enhance_for_tft(img: &mut RgbaImage) {
    for p in img.pixels_mut() {
        if p[3] == 0 {
            continue;
        }
        let mut r = ((p[0] as f32 / 255.0 - 0.48) * 1.08 + 0.48).clamp(0.0, 1.0);
        let mut g = ((p[1] as f32 / 255.0 - 0.48) * 1.08 + 0.48).clamp(0.0, 1.0);
        let mut b = ((p[2] as f32 / 255.0 - 0.48) * 1.08 + 0.48).clamp(0.0, 1.0);

        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        r = (luma + (r - luma) * 1.16).clamp(0.0, 1.0);
        g = (luma + (g - luma) * 1.16).clamp(0.0, 1.0);
        b = (luma + (b - luma) * 1.16).clamp(0.0, 1.0);

        p[0] = (r * 255.0).round() as u8;
        p[1] = (g * 255.0).round() as u8;
        p[2] = (b * 255.0).round() as u8;
    }
}

fn encode_pass(
    all_frames: &[Frame],
    orig_w: u32,
    orig_h: u32,
    max_w: f64,
    max_h: f64,
    max_frames: usize,
    speed: i32,
) -> Result<(Vec<u8>, u32, u32, usize), String> {
    let scale = (max_w / (orig_w.max(1) as f64)).min(max_h / (orig_h.max(1) as f64));
    let dst_w = ((orig_w as f64 * scale).round() as u32).clamp(16, max_w as u32);
    let dst_h = ((orig_h as f64 * scale).round() as u32).clamp(16, max_h as u32);

    let total = all_frames.len();
    let step = if total > max_frames {
        (total as f64 / max_frames as f64).ceil() as usize
    } else {
        1
    };

    let mut out_frames: Vec<Frame> = Vec::new();
    let mut i = 0;
    while i < total {
        let mut combined_ms: u32 = 0;
        let end = (i + step).min(total);
        for f in &all_frames[i..end] {
            let (num, den) = f.delay().numer_denom_ms();
            let ms = if den > 0 { num / den } else { 80 };
            combined_ms = combined_ms.saturating_add(ms.max(20));
        }
        let mut resized = resize(all_frames[i].buffer(), dst_w, dst_h, FilterType::CatmullRom);
        enhance_for_tft(&mut resized);
        let delay = Delay::from_numer_denom_ms(combined_ms.clamp(35, 500), 1);
        out_frames.push(Frame::from_parts(resized, 0, 0, delay));
        i = end;
    }

    let count = out_frames.len();
    let mut encoded: Vec<u8> = Vec::new();
    {
        let mut encoder = GifEncoder::new_with_speed(&mut encoded, speed);
        encoder
            .set_repeat(Repeat::Infinite)
            .map_err(|e| format!("GIF repeat error: {}", e))?;
        encoder
            .encode_frames(out_frames.into_iter())
            .map_err(|e| format!("GIF encode error: {}", e))?;
    }

    Ok((encoded, dst_w, dst_h, count))
}

/// Smart iterative GIF optimizer & strict ESP32 limiter:
/// - Declines raw files > 25 MB immediately
/// - Targets <= 240x160 so Marco auto-upscales 2x crisp full-screen (up to 480x320!)
/// - Iteratively shrinks until <= 420 KB, and strictly declines if > 550 KB!
pub fn optimize_gif(path: &Path) -> Result<OptimizedGif, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Cannot read GIF: {}", e))?;
    if meta.len() > MAX_RAW_GIF_BYTES {
        return Err(format!(
            "GIF is too large ({:.1} MB). Max supported source size is 25 MB.",
            meta.len() as f64 / (1024.0 * 1024.0)
        ));
    }

    let raw_bytes = std::fs::read(path).map_err(|e| format!("Failed to read GIF: {}", e))?;
    let name = sanitize_gif_name(path);

    let file = File::open(path).map_err(|e| format!("Failed to open GIF: {}", e))?;
    let decoder = GifDecoder::new(BufReader::new(file))
        .map_err(|e| format!("Invalid GIF file: {}", e))?;

    let all_frames = decoder
        .into_frames()
        .collect_frames()
        .map_err(|e| format!("Failed to decode GIF frames: {}", e))?;

    if all_frames.is_empty() {
        return Err("GIF contains no frames.".into());
    }

    let orig_w = all_frames[0].buffer().width();
    let orig_h = all_frames[0].buffer().height();

    // If original GIF is already compact (<= 420 KB) AND fits <= 240x160 (2x full-screen) or <= 480x320, keep untouched!
    if raw_bytes.len() <= TARGET_GIF_BYTES && orig_w <= 480 && orig_h <= 320 {
        let upscaled_2x = orig_w <= 240 && orig_h <= 160;
        return Ok(OptimizedGif {
            name,
            bytes: raw_bytes,
            width: orig_w,
            height: orig_h,
            frames: all_frames.len(),
            upscaled_2x,
        });
    }

    // Progressive compact passes (high-quality NeuQuant speed=4..6 + <= 240x160 for crisp 2x full-screen)
    let passes: [(f64, f64, usize, i32); 5] = [
        (240.0, 160.0, 30, 4),
        (220.0, 146.0, 24, 4),
        (192.0, 128.0, 20, 4),
        (168.0, 112.0, 16, 5),
        (144.0, 96.0, 14, 6),
    ];

    let mut best: Option<(Vec<u8>, u32, u32, usize)> = None;
    for (mw, mh, mf, spd) in passes {
        let res = encode_pass(&all_frames, orig_w, orig_h, mw, mh, mf, spd)?;
        let len = res.0.len();
        best = Some(res);
        if len <= TARGET_GIF_BYTES {
            break;
        }
    }

    let (bytes, width, height, frames) = best.ok_or_else(|| "GIF optimization failed.".to_string())?;
    if bytes.len() > HARD_MAX_GIF_BYTES {
        return Err(format!(
            "GIF is still too large for Marco's ESP32 flash after optimization ({} KB > 550 KB limit). Try a shorter GIF!",
            bytes.len() / 1024
        ));
    }

    Ok(OptimizedGif {
        name,
        bytes,
        width,
        height,
        frames,
        upscaled_2x: width <= 240 && height <= 160,
    })
}
