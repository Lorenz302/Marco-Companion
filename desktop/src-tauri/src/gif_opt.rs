use gif::{DisposalMethod, Encoder as RawGifEncoder, Frame as RawGifFrame, Repeat as RawGifRepeat};
use image::codecs::gif::GifDecoder;
use image::imageops::{crop_imm, resize, FilterType};
use image::{AnimationDecoder, Frame, RgbaImage};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

pub const MAX_RAW_GIF_BYTES: u64 = 25 * 1024 * 1024; // 25 MB raw guard
pub const TARGET_MULTI_BYTES: usize = 420_000;        // ~420 KB (fits 3-4 GIFs)
pub const HARD_MAX_MULTI_BYTES: usize = 550_000;
pub const TARGET_SINGLE_BYTES: usize = 1_080_000;     // ~1.08 MB (uses full LittleFS for 1 smooth GIF)
pub const HARD_MAX_SINGLE_BYTES: usize = 1_260_000;

#[derive(Debug, Clone, Copy)]
pub struct GifOptOptions {
    pub fill_screen: bool,     // true = center-crop to exact 3:2 (480x320 edge-to-edge), false = preserve aspect
    pub single_gif_mode: bool, // true = ~1.1 MB budget (higher FPS & color quality for 1 GIF)
}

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

/// Center-crops an image to exact 3:2 aspect ratio (matches Marco's 480x320 screen).
fn center_crop_3_2(img: &RgbaImage) -> RgbaImage {
    let w = img.width();
    let h = img.height();
    if w == 0 || h == 0 {
        return img.clone();
    }
    let cur_ratio = (w as f64) / (h as f64);
    let target_ratio = 3.0 / 2.0;
    if (cur_ratio - target_ratio).abs() < 0.01 {
        return img.clone();
    }
    if cur_ratio > target_ratio {
        // Wider than 3:2 (e.g. 16:9 or 2:1) -> crop left & right evenly
        let crop_w = ((h as f64) * target_ratio).round().clamp(1.0, w as f64) as u32;
        let x0 = (w - crop_w) / 2;
        crop_imm(img, x0, 0, crop_w, h).to_image()
    } else {
        // Taller than 3:2 (e.g. 1:1 or 4:3) -> crop top & bottom evenly
        let crop_h = ((w as f64) / target_ratio).round().clamp(1.0, h as f64) as u32;
        let y0 = (h - crop_h) / 2;
        crop_imm(img, 0, y0, w, crop_h).to_image()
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
    fill_screen: bool,
) -> Result<(Vec<u8>, u32, u32, usize), String> {
    let (dst_w, dst_h) = if fill_screen {
        (max_w as u32, max_h as u32)
    } else {
        let scale = (max_w / (orig_w.max(1) as f64)).min(max_h / (orig_h.max(1) as f64));
        (
            ((orig_w as f64 * scale).round() as u32).clamp(16, max_w as u32),
            ((orig_h as f64 * scale).round() as u32).clamp(16, max_h as u32),
        )
    };

    let total = all_frames.len();
    let step = if total > max_frames {
        (total as f64 / max_frames as f64).ceil() as usize
    } else {
        1
    };

    let mut out_frames: Vec<(RgbaImage, u16)> = Vec::new();
    let mut prev_canvas: Option<RgbaImage> = None;
    // RGB565 TFT already quantizes R/B in steps of 8 -> threshold=10 is visually lossless & crushes unchanged static pixels!
    const DELTA_THRESH: i32 = 10;

    let mut i = 0;
    while i < total {
        let mut combined_ms: u32 = 0;
        let end = (i + step).min(total);
        for f in &all_frames[i..end] {
            let (num, den) = f.delay().numer_denom_ms();
            let ms = if den > 0 { num / den } else { 80 };
            combined_ms = combined_ms.saturating_add(ms.max(20));
        }
        let mut resized = if fill_screen {
            let cropped = center_crop_3_2(all_frames[i].buffer());
            resize(&cropped, dst_w, dst_h, FilterType::CatmullRom)
        } else {
            resize(all_frames[i].buffer(), dst_w, dst_h, FilterType::CatmullRom)
        };
        enhance_for_tft(&mut resized);

        // Frame 0 is always a full opaque keyframe; frames 1..N mark unchanged pixels transparent (delta compression!)
        let frame_img = if let Some(ref mut prev) = prev_canvas {
            let mut delta = RgbaImage::new(dst_w, dst_h);
            for (x, y, cur_px) in resized.enumerate_pixels() {
                let p0 = prev.get_pixel(x, y);
                let dr = (cur_px[0] as i32 - p0[0] as i32).abs();
                let dg = (cur_px[1] as i32 - p0[1] as i32).abs();
                let db = (cur_px[2] as i32 - p0[2] as i32).abs();
                if dr <= DELTA_THRESH && dg <= DELTA_THRESH && db <= DELTA_THRESH {
                    delta.put_pixel(x, y, image::Rgba([0, 0, 0, 0]));
                } else {
                    let opaque = image::Rgba([cur_px[0], cur_px[1], cur_px[2], 255]);
                    delta.put_pixel(x, y, opaque);
                    prev.put_pixel(x, y, opaque);
                }
            }
            delta
        } else {
            for px in resized.pixels_mut() {
                px[3] = 255;
            }
            prev_canvas = Some(resized.clone());
            resized
        };

        // GIF delay is in centiseconds (1/100s)
        let delay_cs = ((combined_ms.clamp(30, 500) + 5) / 10) as u16;
        out_frames.push((frame_img, delay_cs.max(3)));
        i = end;
    }

    let count = out_frames.len();
    let mut encoded: Vec<u8> = Vec::new();
    {
        let mut encoder = RawGifEncoder::new(&mut encoded, dst_w as u16, dst_h as u16, &[])
            .map_err(|e| format!("GIF init error: {}", e))?;
        encoder
            .set_repeat(RawGifRepeat::Infinite)
            .map_err(|e| format!("GIF repeat error: {}", e))?;
        for (img, delay_cs) in out_frames {
            let mut raw = img.into_raw();
            let mut gf = RawGifFrame::from_rgba_speed(dst_w as u16, dst_h as u16, &mut raw, speed);
            gf.delay = delay_cs;
            // CRITICAL: DisposalMethod::Keep preserves the previous frame underneath transparent delta pixels!
            gf.dispose = DisposalMethod::Keep;
            encoder
                .write_frame(&gf)
                .map_err(|e| format!("GIF encode error: {}", e))?;
        }
    }

    Ok((encoded, dst_w, dst_h, count))
}

/// Smart iterative GIF optimizer & ESP32 flash limiter:
/// - Keeps exact 240x160 (2x upscaled = exact 480x320 full-screen!) first, dropping frames before shrinking size
/// - Fill Screen mode center-crops to exact 3:2 so zero black borders appear
/// - Single GIF mode (~1.1 MB budget) preserves much higher FPS & NeuQuant color fidelity
pub fn optimize_gif(path: &Path, opts: GifOptOptions) -> Result<OptimizedGif, String> {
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
    let target_bytes = if opts.single_gif_mode { TARGET_SINGLE_BYTES } else { TARGET_MULTI_BYTES };
    let hard_max = if opts.single_gif_mode { HARD_MAX_SINGLE_BYTES } else { HARD_MAX_MULTI_BYTES };

    // Keep untouched ONLY when not cropping, already compact, and already exact fit
    let already_3_2 = ((orig_w as f64 / orig_h.max(1) as f64) - 1.5).abs() < 0.02;
    if (!opts.fill_screen || already_3_2)
        && raw_bytes.len() <= target_bytes
        && orig_w <= 480
        && orig_h <= 320
    {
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

    // Prioritize ALL original frames first (never drop FPS if full frames fit!), then step down cleanly!
    let passes: Vec<(f64, f64, usize, i32)> = if opts.single_gif_mode {
        vec![
            (240.0, 160.0, usize::MAX, 2),
            (240.0, 160.0, 180, 2),
            (240.0, 160.0, 120, 2),
            (240.0, 160.0, 80, 3),
            (240.0, 160.0, 60, 3),
            (240.0, 160.0, 44, 4),
            (240.0, 160.0, 32, 4),
            (240.0, 160.0, 22, 5),
        ]
    } else {
        vec![
            (240.0, 160.0, usize::MAX, 4),
            (240.0, 160.0, 80, 4),
            (240.0, 160.0, 48, 4),
            (240.0, 160.0, 30, 4),
            (240.0, 160.0, 20, 5),
            (204.0, 136.0, 18, 5),
            (168.0, 112.0, 14, 6),
        ]
    };

    let mut best: Option<(Vec<u8>, u32, u32, usize)> = None;
    for (mw, mh, mf, spd) in passes {
        let res = encode_pass(&all_frames, orig_w, orig_h, mw, mh, mf, spd, opts.fill_screen)?;
        let len = res.0.len();
        best = Some(res);
        if len <= target_bytes {
            break;
        }
    }

    let (bytes, width, height, frames) = best.ok_or_else(|| "GIF optimization failed.".to_string())?;
    if bytes.len() > hard_max {
        return Err(format!(
            "GIF is still too large for Marco's ESP32 flash after optimization ({} KB > {} KB limit). Try a shorter GIF!",
            bytes.len() / 1024,
            hard_max / 1024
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
