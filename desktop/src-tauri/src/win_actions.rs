use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow,
    ShowWindow, SW_RESTORE,
};

const CREATE_NO_WINDOW: u32 = 0x08000000;

fn ensure_com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn get_endpoint_volume() -> Option<IAudioEndpointVolume> {
    ensure_com();
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()
    }
}

pub fn get_master_volume() -> i32 {
    let Some(vol) = get_endpoint_volume() else {
        return 0;
    };
    unsafe {
        match vol.GetMasterVolumeLevelScalar() {
            Ok(s) => (s * 100.0).round().clamp(0.0, 100.0) as i32,
            Err(_) => 0,
        }
    }
}

pub fn set_master_volume(pct: i32) -> i32 {
    let clamped = pct.clamp(0, 100);
    if let Some(vol) = get_endpoint_volume() {
        unsafe {
            if clamped > 0 {
                if let Ok(muted) = vol.GetMute() {
                    if muted.as_bool() {
                        let _ = vol.SetMute(false, std::ptr::null());
                    }
                }
            }
            let _ = vol.SetMasterVolumeLevelScalar(clamped as f32 / 100.0, std::ptr::null());
        }
    }
    clamped
}

pub fn step_master_volume(delta: i32) -> i32 {
    let cur = get_master_volume();
    set_master_volume(cur + delta)
}

pub fn get_mute() -> Option<bool> {
    let vol = get_endpoint_volume()?;
    unsafe { vol.GetMute().ok().map(|m| m.as_bool()) }
}

pub fn toggle_mute() {
    if let Some(vol) = get_endpoint_volume() {
        unsafe {
            if let Ok(muted) = vol.GetMute() {
                let _ = vol.SetMute(!muted.as_bool(), std::ptr::null());
                return;
            }
        }
    }
    send_vk(0xAD, true);
}

#[derive(Debug, Clone)]
pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

pub fn get_now_playing() -> MediaInfo {
    ensure_com();
    let res = (|| -> windows::core::Result<MediaInfo> {
        let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
        let session = mgr.GetCurrentSession()?;
        let props = session.TryGetMediaPropertiesAsync()?.get()?;
        let info = session.GetPlaybackInfo()?;
        let title = props.Title()?.to_string();
        let artist = props.Artist()?.to_string();
        let playing = info.PlaybackStatus()?
            == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        Ok(MediaInfo {
            title: title.trim().to_string(),
            artist: artist.trim().to_string(),
            playing,
        })
    })();

    res.unwrap_or(MediaInfo {
        title: "".into(),
        artist: "".into(),
        playing: false,
    })
}

struct FindCtx {
    needle: String,
    found: HWND,
    fallback_browser: HWND,
}

unsafe extern "system" fn enum_win_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return BOOL(1);
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let read = GetWindowTextW(hwnd, &mut buf);
    if read <= 0 {
        return BOOL(1);
    }
    let title = String::from_utf16_lossy(&buf[..read as usize]).to_lowercase();
    let ctx = &mut *(lparam.0 as *mut FindCtx);

    if title.contains("youtube") || (!ctx.needle.is_empty() && title.contains(&ctx.needle)) {
        ctx.found = hwnd;
        return BOOL(0);
    }
    if ctx.fallback_browser.0.is_null()
        && (title.contains("vivaldi")
            || title.contains("chrome")
            || title.contains("edge")
            || title.contains("brave")
            || title.contains("firefox"))
    {
        ctx.fallback_browser = hwnd;
    }
    BOOL(1)
}

fn find_youtube_window(song_title: &str) -> Option<HWND> {
    let needle: String = song_title.trim().to_lowercase().chars().take(20).collect();
    let mut ctx = FindCtx {
        needle,
        found: HWND(std::ptr::null_mut()),
        fallback_browser: HWND(std::ptr::null_mut()),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_win_proc), LPARAM(&mut ctx as *mut FindCtx as isize));
    }
    if !ctx.found.0.is_null() {
        Some(ctx.found)
    } else if !ctx.fallback_browser.0.is_null() {
        Some(ctx.fallback_browser)
    } else {
        None
    }
}

fn force_focus(hwnd: HWND) {
    unsafe {
        let cur_tid = GetCurrentThreadId();
        let fg = GetForegroundWindow();
        let fg_tid = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let target_tid = GetWindowThreadProcessId(hwnd, None);

        if fg_tid != 0 && fg_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, fg_tid, true);
        }
        if target_tid != 0 && target_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, target_tid, true);
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        keybd_event(0x12, 0, KEYEVENTF_EXTENDEDKEY, 0);
        keybd_event(0x12, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
        let _ = SetForegroundWindow(hwnd);

        if target_tid != 0 && target_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, target_tid, false);
        }
        if fg_tid != 0 && fg_tid != cur_tid {
            let _ = AttachThreadInput(cur_tid, fg_tid, false);
        }
    }
}

fn skip_youtube_browser(next: bool, song_title: &str, allow_focus_flash: bool) -> bool {
    let Some(yt_hwnd) = find_youtube_window(song_title) else {
        return false;
    };
    unsafe {
        let prev_fg = GetForegroundWindow();
        let is_already_focused = prev_fg == yt_hwnd;

        // Guard: NEVER type Shift+N into a browser window whose active tab isn't YouTube!
        let mut title_buf = [0u16; 256];
        let tlen = GetWindowTextW(yt_hwnd, &mut title_buf) as usize;
        let win_title = String::from_utf16_lossy(&title_buf[..tlen]).to_lowercase();
        let tab_is_youtube = win_title.contains("youtube");
        if !tab_is_youtube {
            return false;
        }

        // If browser is not focused and user disabled flashbang fallback, don't steal focus!
        if !is_already_focused && !allow_focus_flash {
            return false;
        }

        let need_restore = !prev_fg.0.is_null() && !is_already_focused;
        if need_restore {
            force_focus(yt_hwnd);
            thread::sleep(Duration::from_millis(65));
        }

        if next {
            keybd_event(0x10, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(0x4E, 0, KEYBD_EVENT_FLAGS(0), 0);
            thread::sleep(Duration::from_millis(30));
            keybd_event(0x4E, 0, KEYEVENTF_KEYUP, 0);
            keybd_event(0x10, 0, KEYEVENTF_KEYUP, 0);
        } else {
            keybd_event(0x12, 0, KEYBD_EVENT_FLAGS(0), 0);
            keybd_event(0x25, 0, KEYEVENTF_EXTENDEDKEY, 0);
            thread::sleep(Duration::from_millis(30));
            keybd_event(0x25, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
            keybd_event(0x12, 0, KEYEVENTF_KEYUP, 0);
        }

        if need_restore {
            thread::sleep(Duration::from_millis(60));
            force_focus(prev_fg);
        }
    }
    true
}

pub fn is_browser_media_session() -> bool {
    ensure_com();
    (|| -> windows::core::Result<bool> {
        let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
        let session = mgr.GetCurrentSession()?;
        let app_id = session.SourceAppUserModelId()?.to_string().to_lowercase();
        Ok(app_id.contains("vivaldi")
            || app_id.contains("chrome")
            || app_id.contains("msedge")
            || app_id.contains("brave")
            || app_id.contains("opera")
            || app_id.contains("firefox"))
    })()
    .unwrap_or(false)
}

pub fn control_media(action: &str, allow_yt_focus: bool) -> (String, Option<i32>) {
    let act = action.trim().to_lowercase();
    match act.as_str() {
        "vol_up" => {
            let v = step_master_volume(4);
            (format!("Volume UP -> {}%", v), Some(v))
        }
        "vol_down" => {
            let v = step_master_volume(-4);
            (format!("Volume DOWN -> {}%", v), Some(v))
        }
        "mute" => {
            toggle_mute();
            // v1.3.0: No vol_toast here (volume didn't change) — caller sends {"mute_state"} instead
            let state = match get_mute() {
                Some(true) => "MUTED",
                Some(false) => "UNMUTED",
                None => "toggled",
            };
            (format!("Volume MUTE -> {}", state), None)
        }
        "play_pause" => {
            ensure_com();
            let ok = (|| -> windows::core::Result<bool> {
                let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
                let session = mgr.GetCurrentSession()?;
                session.TryTogglePlayPauseAsync()?.get()
            })()
            .unwrap_or(false);
            if !ok {
                send_vk(0xB3, true);
            }
            (format!("Media PLAY_PAUSE ({})", if ok { "GSMTC" } else { "VK" }), None)
        }
        "next" | "prev" => {
            let is_next = act == "next";
            ensure_com();
            let gsmtc_info = (|| -> windows::core::Result<(bool, bool, String, String)> {
                let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?.get()?;
                let session = mgr.GetCurrentSession()?;
                let info = session.GetPlaybackInfo()?;
                let ctrl = info.Controls()?;
                let supported = if is_next {
                    ctrl.IsNextEnabled()?
                } else {
                    ctrl.IsPreviousEnabled()?
                };
                let app_id = session.SourceAppUserModelId()?.to_string().to_lowercase();
                let title = session
                    .TryGetMediaPropertiesAsync()?
                    .get()
                    .and_then(|p| p.Title())
                    .map(|t| t.to_string())
                    .unwrap_or_default();

                let mut fired = false;
                if supported {
                    fired = if is_next {
                        session.TrySkipNextAsync()?.get().unwrap_or(false)
                    } else {
                        session.TrySkipPreviousAsync()?.get().unwrap_or(false)
                    };
                }
                Ok((supported, fired, app_id, title))
            })();

            if let Ok((supported, fired, app_id, title)) = gsmtc_info {
                if supported && fired {
                    return (format!("Media {} (GSMTC)", act.to_uppercase()), None);
                }
                let is_browser = app_id.contains("vivaldi")
                    || app_id.contains("chrome")
                    || app_id.contains("edge")
                    || app_id.contains("brave")
                    || app_id.contains("firefox")
                    || app_id.contains("opera");
                if is_browser && skip_youtube_browser(is_next, &title, allow_yt_focus) {
                    return (
                        format!(
                            "YouTube {} ({})",
                            act.to_uppercase(),
                            if is_next { "Shift+N" } else { "Silent Back" }
                        ),
                        None,
                    );
                }
            }

            send_vk(if is_next { 0xB0 } else { 0xB1 }, true);
            (format!("Media {} (VK)", act.to_uppercase()), None)
        }
        _ => (format!("Unknown media action: {}", action), None),
    }
}

fn send_vk(vk: u8, extended: bool) {
    let down_flags = if extended { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
    let up_flags = down_flags | KEYEVENTF_KEYUP;
    unsafe {
        keybd_event(vk, 0, down_flags, 0);
        thread::sleep(Duration::from_millis(15));
        keybd_event(vk, 0, up_flags, 0);
    }
}

fn name_to_vk(name: &str) -> Option<(u8, bool)> {
    match name.trim().to_lowercase().as_str() {
        "ctrl" | "control" => Some((0x11, false)),
        "shift" => Some((0x10, false)),
        "alt" => Some((0x12, false)),
        "win" | "cmd" | "super" | "meta" => Some((0x5B, true)),
        "enter" | "return" => Some((0x0D, false)),
        "esc" | "escape" => Some((0x1B, false)),
        "tab" => Some((0x09, false)),
        "space" => Some((0x20, false)),
        "backspace" => Some((0x08, false)),
        "delete" | "del" => Some((0x2E, true)),
        "up" | "arrowup" => Some((0x26, true)),
        "down" | "arrowdown" => Some((0x28, true)),
        "left" | "arrowleft" => Some((0x25, true)),
        "right" | "arrowright" => Some((0x27, true)),
        "f1" => Some((0x70, false)), "f2" => Some((0x71, false)), "f3" => Some((0x72, false)),
        "f4" => Some((0x73, false)), "f5" => Some((0x74, false)), "f6" => Some((0x75, false)),
        "f7" => Some((0x76, false)), "f8" => Some((0x77, false)), "f9" => Some((0x78, false)),
        "f10" => Some((0x79, false)), "f11" => Some((0x7A, false)), "f12" => Some((0x7B, false)),
        s if s.len() == 1 => {
            let b = s.as_bytes()[0].to_ascii_uppercase();
            if b.is_ascii_alphanumeric() {
                Some((b, false))
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn trigger_hotkey(spec: &str) -> String {
    let keys: Vec<(u8, bool)> = spec.split('+').filter_map(name_to_vk).collect();
    if keys.is_empty() {
        return format!("Invalid hotkey: {}", spec);
    }
    unsafe {
        for &(vk, ext) in &keys {
            let flags = if ext { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
            keybd_event(vk, 0, flags, 0);
        }
        thread::sleep(Duration::from_millis(30));
        for &(vk, ext) in keys.iter().rev() {
            let flags = if ext {
                KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP
            } else {
                KEYEVENTF_KEYUP
            };
            keybd_event(vk, 0, flags, 0);
        }
    }
    format!("Hotkey -> {}", spec)
}

// BUG-13 FIX: CREATE_NO_WINDOW prevents any scary black CMD console popup!
pub fn launch_app(cmd: &str) -> String {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return "Empty app command".into();
    }
    match Command::new("cmd")
        .args(["/C", "start", "", trimmed])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    {
        Ok(_) => format!("Launched -> {}", trimmed),
        Err(e) => format!("Launch error: {}", e),
    }
}

pub fn open_url(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return "Empty URL".into();
    }
    match Command::new("cmd")
        .args(["/C", "start", "", trimmed])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    {
        Ok(_) => format!("Opened URL -> {}", trimmed),
        Err(e) => format!("URL error: {}", e),
    }
}

// ============================================================================
// FB-22: Scan Installed Windows Apps (Start Menu .lnk shortcuts + Core Tools)
// ============================================================================
#[derive(Debug, Clone, Serialize)]
pub struct InstalledApp {
    pub name: String,
    pub path: String,
}

fn walk_lnk_dir(dir: &Path, out: &mut BTreeMap<String, String>, depth: u8) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            walk_lnk_dir(&p, out, depth + 1);
        } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            if ext.eq_ignore_ascii_case("lnk") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    let low = stem.to_lowercase();
                    if low.contains("uninstall") || low.contains("readme") || low.contains("help") || low.contains("website") {
                        continue;
                    }
                    out.entry(stem.to_string())
                        .or_insert_with(|| p.to_string_lossy().to_string());
                }
            }
        }
    }
}

pub fn list_installed_apps() -> Vec<InstalledApp> {
    let mut map: BTreeMap<String, String> = BTreeMap::new();

    // Helpful built-in Windows apps
    for (name, exe) in [
        ("Calculator", "calc.exe"),
        ("Notepad", "notepad.exe"),
        ("Paint", "mspaint.exe"),
        ("Task Manager", "taskmgr.exe"),
        ("File Explorer", "explorer.exe"),
        ("Windows Settings", "ms-settings:"),
    ] {
        map.insert(name.to_string(), exe.to_string());
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        walk_lnk_dir(&PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs"), &mut map, 0);
    }
    if let Ok(progdata) = std::env::var("ProgramData") {
        walk_lnk_dir(&PathBuf::from(progdata).join(r"Microsoft\Windows\Start Menu\Programs"), &mut map, 0);
    }

    map.into_iter()
        .map(|(name, path)| InstalledApp { name, path })
        .collect()
}
