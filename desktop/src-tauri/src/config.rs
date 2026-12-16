use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use winreg::enums::*;
use winreg::RegKey;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroSlot {
    pub slot: u8,
    pub label: String,
    pub kind: String,  // "hotkey" | "app" | "url" | "media"
    pub value: String,
}

// FB-24: Per-element font size & boldness preferences for Marco's 3.5" screen (0=Small, 1=Normal, 2=Bold/Large)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarcoFonts {
    pub tab: u8,
    pub macro_tile: u8,
    pub telemetry: u8,
    pub media: u8,
    pub status: u8,
}

impl Default for MarcoFonts {
    fn default() -> Self {
        Self {
            tab: 1,
            macro_tile: 1,
            telemetry: 1,
            media: 1,
            status: 1,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_false() -> bool {
    false
}

fn default_knob_action() -> MacroSlot {
    MacroSlot {
        slot: 0,
        label: "Play/Pause".into(),
        kind: "media".into(),
        value: "play_pause".into(),
    }
}

// v1.3.0: Joystick orientation (swap first, then invert) — mirrored to Marco's NVS
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct JoystickCfg {
    #[serde(default)]
    pub swap_xy: bool,
    #[serde(default)]
    pub invert_x: bool,
    #[serde(default)]
    pub invert_y: bool,
}

fn default_conn_mode() -> String {
    "auto".to_string()
}

// v1.4.0: Wireless Wi-Fi & "Pair to This PC" settings
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WifiCfg {
    #[serde(default = "default_conn_mode")]
    pub connection_mode: String, // "auto" | "usb" | "wifi"
    #[serde(default)]
    pub paired: bool,
    #[serde(default)]
    pub pair_token: String,
    #[serde(default)]
    pub device_ip: String,
    #[serde(default)]
    pub device_id: String,
}

impl Default for WifiCfg {
    fn default() -> Self {
        Self {
            connection_mode: default_conn_mode(),
            paired: false,
            pair_token: String::new(),
            device_ip: String::new(),
            device_id: String::new(),
        }
    }
}

fn default_bambu_mode() -> String {
    "cloud".to_string()
}

fn default_bambu_region() -> String {
    "us".to_string()
}

// v1.4.0: Bambu Lab A1 Cloud / Local LAN MQTT print monitor
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BambuCfg {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_bambu_mode")]
    pub mode: String, // "cloud" | "lan"
    #[serde(default = "default_bambu_region")]
    pub region: String, // "us" | "cn"
    #[serde(default)]
    pub cloud_email: String,
    #[serde(default)]
    pub cloud_uid: String,
    #[serde(default)]
    pub cloud_token: String,
    #[serde(default)]
    pub cloud_token_exp: i64,
    #[serde(default)]
    pub device_name: String,
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub serial: String,
    #[serde(default)]
    pub access_code: String,
}

impl Default for BambuCfg {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: default_bambu_mode(),
            region: default_bambu_region(),
            cloud_email: String::new(),
            cloud_uid: String::new(),
            cloud_token: String::new(),
            cloud_token_exp: 0,
            device_name: String::new(),
            ip: String::new(),
            serial: String::new(),
            access_code: String::new(),
        }
    }
}

fn default_tab_order() -> Vec<u8> {
    vec![0, 1, 2, 3, 4]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarcoConfig {
    pub port: String,
    pub baud: u32,
    pub theme_mode: String,
    pub bg_color: String,
    pub accent_color: String,
    pub ui_scale: u32,
    pub minimize_to_tray: bool,
    #[serde(default = "default_true")]
    pub buzzer_enabled: bool,
    #[serde(default = "default_false")]
    pub youtube_focus_fallback: bool, // Optional toggle so browser NEVER flashbangs unless opted in!
    #[serde(default)]
    pub fonts: MarcoFonts,
    #[serde(default)]
    pub joystick: JoystickCfg,
    #[serde(default)]
    pub wifi: WifiCfg,
    #[serde(default)]
    pub bambu: BambuCfg,
    #[serde(default = "default_tab_order")]
    pub tab_order: Vec<u8>,
    #[serde(default = "default_knob_action")]
    pub knob_action: MacroSlot,
    pub macros: Vec<MacroSlot>,
}

impl Default for MarcoConfig {
    fn default() -> Self {
        Self {
            port: "COM10".to_string(),
            baud: 460800,
            theme_mode: "dark".to_string(),
            bg_color: "#0a0a0c".to_string(),
            accent_color: "#0ea5e9".to_string(),
            ui_scale: 100,
            minimize_to_tray: true,
            buzzer_enabled: true,
            youtube_focus_fallback: false,
            fonts: MarcoFonts::default(),
            joystick: JoystickCfg::default(),
            wifi: WifiCfg::default(),
            bambu: BambuCfg::default(),
            tab_order: default_tab_order(),
            knob_action: default_knob_action(),
            macros: vec![
                MacroSlot { slot: 1,  label: "1: Mute".into(),   kind: "hotkey".into(), value: "ctrl+shift+m".into() },
                MacroSlot { slot: 2,  label: "2: Deafen".into(), kind: "hotkey".into(), value: "ctrl+shift+d".into() },
                MacroSlot { slot: 3,  label: "3: Snip".into(),   kind: "hotkey".into(), value: "win+shift+s".into() },
                MacroSlot { slot: 4,  label: "4: Play/P".into(), kind: "media".into(),  value: "play_pause".into() },
                MacroSlot { slot: 5,  label: "5: Next".into(),   kind: "media".into(),  value: "next".into() },
                MacroSlot { slot: 6,  label: "6: Prev".into(),   kind: "media".into(),  value: "prev".into() },
                MacroSlot { slot: 7,  label: "7: Calc".into(),   kind: "app".into(),    value: "calc.exe".into() },
                MacroSlot { slot: 8,  label: "8: Desk".into(),   kind: "hotkey".into(), value: "win+d".into() },
                MacroSlot { slot: 9,  label: "9: Task".into(),   kind: "hotkey".into(), value: "ctrl+shift+esc".into() },
                MacroSlot { slot: 10, label: "0: Lock".into(),   kind: "hotkey".into(), value: "win+l".into() },
            ],
        }
    }
}

pub fn config_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("MarcoCompanion").join("config.json")
}

const DPAPI_PREFIX: &str = "dpapi:";

fn dpapi_protect(plain: &str) -> Option<String> {
    if plain.is_empty() {
        return Some(String::new());
    }
    if plain.starts_with(DPAPI_PREFIX) {
        return Some(plain.to_string());
    }
    use base64::Engine;
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut bytes = plain.as_bytes().to_vec();
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptProtectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_ok()
    };
    if !ok || out_blob.pbData.is_null() || out_blob.cbData == 0 {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let encoded = base64::engine::general_purpose::STANDARD.encode(slice);
    unsafe {
        let _ = LocalFree(HLOCAL(out_blob.pbData as *mut _));
    }
    Some(format!("{}{}", DPAPI_PREFIX, encoded))
}

fn dpapi_unprotect(stored: &str) -> Option<String> {
    if stored.is_empty() {
        return Some(String::new());
    }
    let Some(b64) = stored.strip_prefix(DPAPI_PREFIX) else {
        return Some(stored.to_string());
    };
    use base64::Engine;
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut encrypted = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    let in_blob = CRYPT_INTEGER_BLOB {
        cbData: encrypted.len() as u32,
        pbData: encrypted.as_mut_ptr(),
    };
    let mut out_blob = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_ok()
    };
    if !ok || out_blob.pbData.is_null() {
        return None;
    }
    let slice = unsafe { std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize) };
    let plain = String::from_utf8(slice.to_vec()).ok();
    unsafe {
        let _ = LocalFree(HLOCAL(out_blob.pbData as *mut _));
    }
    plain
}

pub fn load_config() -> MarcoConfig {
    let path = config_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<MarcoConfig>(&raw) {
            let mut changed = false;
            if !cfg.bambu.cloud_token.is_empty() {
                if cfg.bambu.cloud_token.starts_with(DPAPI_PREFIX) {
                    cfg.bambu.cloud_token =
                        dpapi_unprotect(&cfg.bambu.cloud_token).unwrap_or_default();
                } else {
                    // Auto-migrate legacy plaintext token to Windows DPAPI encryption
                    changed = true;
                }
            }
            if !cfg.bambu.access_code.is_empty() {
                if cfg.bambu.access_code.starts_with(DPAPI_PREFIX) {
                    cfg.bambu.access_code =
                        dpapi_unprotect(&cfg.bambu.access_code).unwrap_or_default();
                } else {
                    changed = true;
                }
            }
            if cfg.baud == 115200 {
                cfg.baud = 460800;
                changed = true;
            }
            if cfg.macros.len() < 10 {
                let defaults = MarcoConfig::default().macros;
                for i in cfg.macros.len()..10 {
                    cfg.macros.push(defaults[i].clone());
                }
                changed = true;
            }
            if changed {
                let _ = save_config(&cfg);
            }
            return cfg;
        }
    }
    let def = MarcoConfig::default();
    let _ = save_config(&def);
    def
}

pub fn save_config(cfg: &MarcoConfig) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut disk_cfg = cfg.clone();
    if !disk_cfg.bambu.cloud_token.is_empty() {
        if let Some(enc) = dpapi_protect(&disk_cfg.bambu.cloud_token) {
            disk_cfg.bambu.cloud_token = enc;
        }
    }
    if !disk_cfg.bambu.access_code.is_empty() {
        if let Some(enc) = dpapi_protect(&disk_cfg.bambu.access_code) {
            disk_cfg.bambu.access_code = enc;
        }
    }
    let text = serde_json::to_string_pretty(&disk_cfg).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| e.to_string())
}

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "MarcoCompanion";
const TASK_NAME: &str = "MarcoCompanion";
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn has_legacy_run_key() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey_with_flags(RUN_SUBKEY, KEY_READ) {
        let val: Result<String, _> = key.get_value(RUN_VALUE);
        return val.is_ok();
    }
    false
}

fn remove_legacy_run_key() {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok((key, _)) = hkcu.create_subkey(RUN_SUBKEY) {
        let _ = key.delete_value(RUN_VALUE);
    }
}

fn has_scheduled_task() -> bool {
    use std::os::windows::process::CommandExt;
    if let Ok(out) = std::process::Command::new("schtasks")
        .args(["/Query", "/TN", TASK_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        return out.status.success();
    }
    false
}

fn current_user_sid() -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("whoami")
        .args(["/user", "/fo", "csv", "/nh"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&out.stdout);
    let sid = line.trim().rsplit(',').next()?.trim().trim_matches('"');
    if sid.starts_with("S-1-") {
        Some(sid.to_string())
    } else {
        None
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn get_auto_start() -> bool {
    // Only report enabled when the elevated Task Scheduler entry actually exists.
    // Legacy HKCU\...\Run entries are silently blocked by Windows for requireAdministrator apps.
    has_scheduled_task()
}

pub fn set_auto_start(enabled: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // Always remove legacy non-admin Run key (Windows silently skips elevated apps in HKCU\Run)
    remove_legacy_run_key();

    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_dir = exe
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let exe_str = exe.to_string_lossy().to_string();
        let sid = current_user_sid().ok_or_else(|| {
            "Could not resolve current Windows user SID for Task Scheduler.".to_string()
        })?;

        let xml = format!(
            concat!(
                "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n",
                "<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n",
                "  <RegistrationInfo>\r\n",
                "    <Description>Auto-launch Marco Companion silently in the System Tray on Windows login (elevated, no UAC prompt).</Description>\r\n",
                "  </RegistrationInfo>\r\n",
                "  <Triggers>\r\n",
                "    <LogonTrigger>\r\n",
                "      <Enabled>true</Enabled>\r\n",
                "      <UserId>{sid}</UserId>\r\n",
                "      <Delay>PT5S</Delay>\r\n",
                "    </LogonTrigger>\r\n",
                "  </Triggers>\r\n",
                "  <Principals>\r\n",
                "    <Principal id=\"Author\">\r\n",
                "      <UserId>{sid}</UserId>\r\n",
                "      <LogonType>InteractiveToken</LogonType>\r\n",
                "      <RunLevel>HighestAvailable</RunLevel>\r\n",
                "    </Principal>\r\n",
                "  </Principals>\r\n",
                "  <Settings>\r\n",
                "    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\r\n",
                "    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\r\n",
                "    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\r\n",
                "    <AllowHardTerminate>true</AllowHardTerminate>\r\n",
                "    <StartWhenAvailable>true</StartWhenAvailable>\r\n",
                "    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>\r\n",
                "    <IdleSettings>\r\n",
                "      <StopOnIdleEnd>false</StopOnIdleEnd>\r\n",
                "      <RestartOnIdle>false</RestartOnIdle>\r\n",
                "    </IdleSettings>\r\n",
                "    <AllowStartOnDemand>true</AllowStartOnDemand>\r\n",
                "    <Enabled>true</Enabled>\r\n",
                "    <Hidden>false</Hidden>\r\n",
                "    <RunOnlyIfIdle>false</RunOnlyIfIdle>\r\n",
                "    <WakeToRun>false</WakeToRun>\r\n",
                "    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>\r\n",
                "    <Priority>7</Priority>\r\n",
                "  </Settings>\r\n",
                "  <Actions Context=\"Author\">\r\n",
                "    <Exec>\r\n",
                "      <Command>{cmd}</Command>\r\n",
                "      <Arguments>--minimized</Arguments>\r\n",
                "      <WorkingDirectory>{wd}</WorkingDirectory>\r\n",
                "    </Exec>\r\n",
                "  </Actions>\r\n",
                "</Task>\r\n",
            ),
            sid = xml_escape(&sid),
            cmd = xml_escape(&exe_str),
            wd = xml_escape(&exe_dir),
        );

        let mut utf16_bytes: Vec<u8> = Vec::with_capacity(2 + xml.len() * 2);
        utf16_bytes.extend_from_slice(&[0xFF, 0xFE]); // UTF-16LE BOM
        for unit in xml.encode_utf16() {
            utf16_bytes.extend_from_slice(&unit.to_le_bytes());
        }

        let xml_path = std::env::temp_dir().join("marco_companion_autostart.xml");
        fs::write(&xml_path, &utf16_bytes)
            .map_err(|e| format!("Failed to write startup task XML: {}", e))?;

        let xml_path_str = xml_path.to_string_lossy().to_string();
        let out = std::process::Command::new("schtasks")
            .args(["/Create", "/F", "/TN", TASK_NAME, "/XML", &xml_path_str])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to schedule startup task: {}", e))?;

        let _ = fs::remove_file(&xml_path);

        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            let stdout = String::from_utf8_lossy(&out.stdout);
            let msg = if !err.trim().is_empty() { err.trim() } else { stdout.trim() };
            return Err(format!("Task Scheduler error: {}", msg));
        }
    } else {
        let _ = std::process::Command::new("schtasks")
            .args(["/Delete", "/F", "/TN", TASK_NAME])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    Ok(())
}

/// Automatically migrates a legacy HKCU\...\Run entry (which Windows silently blocks for
/// elevated apps) into the proper XML Task Scheduler entry on startup.
pub fn migrate_auto_start_if_needed() -> Option<String> {
    if !has_legacy_run_key() {
        return None;
    }
    // Avoid pointing Task Scheduler at a cargo debug binary during development
    if let Ok(exe) = std::env::current_exe() {
        let p = exe.to_string_lossy().to_lowercase();
        if p.contains("\\target\\debug\\") {
            return None;
        }
    }
    if has_scheduled_task() {
        remove_legacy_run_key();
        return Some("Removed legacy HKCU Run startup entry (Task Scheduler already active).".into());
    }
    match set_auto_start(true) {
        Ok(()) => Some("Migrated Windows Auto-Launch to elevated Task Scheduler (fixes silent startup block).".into()),
        Err(e) => Some(format!("Auto-Launch migration failed: {}", e)),
    }
}
