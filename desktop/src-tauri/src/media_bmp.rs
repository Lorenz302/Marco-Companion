use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HANDLE, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW,
    GdiFlush, SelectObject, SetBkMode, SetTextColor, ANTIALIASED_QUALITY, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    DIB_RGB_COLORS, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_TOP, DT_WORDBREAK,
    FF_SWISS, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HGDIOBJ, OUT_TT_PRECIS, TRANSPARENT,
};

pub const MEDIA_BMP_W: usize = 408;
pub const MEDIA_BMP_H: usize = 104;
const MEDIA_BMP_ROW_BYTES: usize = MEDIA_BMP_W / 4; // 102 bytes/row (2 bits/px)
const MEDIA_BMP_BYTES: usize = MEDIA_BMP_ROW_BYTES * MEDIA_BMP_H; // 10,608 bytes

/// Returns true when the song title or artist contains any non-ASCII Unicode characters
/// (Japanese Kanji/Kana, CJK, Korean, full-width symbols like `【】`/`♡`/`♪`, or emoji).
pub fn needs_unicode_bitmap(title: &str, artist: &str) -> bool {
    let has_non_ascii = |s: &str| s.chars().any(|c| !('\u{20}'..='\u{7E}').contains(&c));
    !title.trim().is_empty() && (has_non_ascii(title) || has_non_ascii(artist))
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rle_encode(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() / 3);
    let n = raw.len();
    let mut i = 0;

    while i < n {
        // Check if we have a repeat run of at least 2 identical bytes
        let mut run = 1usize;
        while i + run < n && raw[i + run] == raw[i] && run < 129 {
            run += 1;
        }
        if run >= 2 {
            out.push(128u8 + (run - 2) as u8);
            out.push(raw[i]);
            i += run;
        } else {
            // Collect literals until we hit a repeat of >= 3 identical bytes or reach 128 literals
            let start = i;
            let mut lit_len = 0usize;
            while i < n && lit_len < 128 {
                if i + 2 < n && raw[i] == raw[i + 1] && raw[i] == raw[i + 2] {
                    break;
                }
                i += 1;
                lit_len += 1;
            }
            if lit_len > 0 {
                out.push((lit_len - 1) as u8);
                out.extend_from_slice(&raw[start..start + lit_len]);
            }
        }
    }
    out
}

/// Renders a 408x104 2-bit grayscale bitmap of the Media Title (y=0..68) + Artist (y=72..104)
/// using Windows native GDI font linking (Yu Gothic UI -> Japanese/CJK/Symbols/Emoji),
/// then RLE-compresses it (~1.5-3 KB) for instant USB streaming to Marco.
pub fn render_media_rle(title: &str, artist: &str, font_level: u8) -> Option<Vec<u8>> {
    let (title_px, title_weight, art_px) = match font_level {
        0 => (20, FW_NORMAL.0 as i32, 15),
        2 => (27, FW_BOLD.0 as i32, 18),
        _ => (24, FW_SEMIBOLD.0 as i32, 17),
    };

    unsafe {
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            return None;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: MEDIA_BMP_W as i32,
                biHeight: -(MEDIA_BMP_H as i32), // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [Default::default()],
        };

        let mut bits_ptr: *mut c_void = std::ptr::null_mut();
        let Ok(hbmp) = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, HANDLE::default(), 0)
        else {
            let _ = DeleteDC(hdc);
            return None;
        };
        if bits_ptr.is_null() {
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            let _ = DeleteDC(hdc);
            return None;
        }

        let old_bmp = SelectObject(hdc, HGDIOBJ(hbmp.0));

        // Zero-fill DIB to pure black background
        let pixel_bytes = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, MEDIA_BMP_W * MEDIA_BMP_H * 4);
        pixel_bytes.fill(0);

        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, COLORREF(0x00FF_FFFF));

        let face = to_wide_null("Yu Gothic UI");

        // 1) Draw Title (rows 0..68, up to 2 wrapped lines)
        let title_font = CreateFontW(
            -title_px,
            0,
            0,
            0,
            title_weight,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_TT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            ANTIALIASED_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(face.as_ptr()),
        );
        let old_font = SelectObject(hdc, HGDIOBJ(title_font.0));

        let mut title_w: Vec<u16> = title.encode_utf16().collect();
        let mut title_rc = RECT {
            left: 0,
            top: 0,
            right: MEDIA_BMP_W as i32,
            bottom: 68,
        };
        if !title_w.is_empty() {
            let _ = DrawTextW(
                hdc,
                &mut title_w,
                &mut title_rc,
                DT_LEFT | DT_TOP | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        }

        // 2) Draw Artist (rows 72..104, single line)
        let art_font = CreateFontW(
            -art_px,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_TT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            ANTIALIASED_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(face.as_ptr()),
        );
        let _ = SelectObject(hdc, HGDIOBJ(art_font.0));

        let mut art_w: Vec<u16> = artist.encode_utf16().collect();
        let mut art_rc = RECT {
            left: 0,
            top: 72,
            right: MEDIA_BMP_W as i32,
            bottom: MEDIA_BMP_H as i32,
        };
        if !art_w.is_empty() {
            let _ = DrawTextW(
                hdc,
                &mut art_w,
                &mut art_rc,
                DT_LEFT | DT_TOP | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        }

        let _ = GdiFlush();

        // Pack 32-bit BGRA pixels into 2-bit/pixel (4 px/byte, MSB-first)
        let src = std::slice::from_raw_parts(bits_ptr as *const u8, MEDIA_BMP_W * MEDIA_BMP_H * 4);
        let mut packed = vec![0u8; MEDIA_BMP_BYTES];

        for y in 0..MEDIA_BMP_H {
            let row_px = y * MEDIA_BMP_W;
            let row_out = y * MEDIA_BMP_ROW_BYTES;
            for bx in 0..MEDIA_BMP_ROW_BYTES {
                let mut byte = 0u8;
                for sub in 0..4 {
                    let off = (row_px + bx * 4 + sub) * 4;
                    let b = src[off] as u16;
                    let g = src[off + 1] as u16;
                    let r = src[off + 2] as u16;
                    let luma = ((r * 77 + g * 150 + b * 29) >> 8) as u8;
                    let lv: u8 = if luma < 40 {
                        0
                    } else if luma < 110 {
                        1
                    } else if luma < 185 {
                        2
                    } else {
                        3
                    };
                    byte |= lv << (6 - sub * 2);
                }
                packed[row_out + bx] = byte;
            }
        }

        // Cleanup GDI objects cleanly
        let _ = SelectObject(hdc, old_font);
        let _ = SelectObject(hdc, old_bmp);
        let _ = DeleteObject(HGDIOBJ(title_font.0));
        let _ = DeleteObject(HGDIOBJ(art_font.0));
        let _ = DeleteObject(HGDIOBJ(hbmp.0));
        let _ = DeleteDC(hdc);

        Some(rle_encode(&packed))
    }
}
