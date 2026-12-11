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

pub fn load_config() -> MarcoConfig {
    let path = config_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<MarcoConfig>(&raw) {
            let mut changed = false;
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
    let text = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| e.to_string())
}

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "MarcoCompanion";
const TASK_NAME: &str = "MarcoCompanion";
const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn get_auto_start() -> bool {
    use std::os::windows::process::CommandExt;
    if let Ok(out) = std::process::Command::new("schtasks")
        .args(["/Query", "/TN", TASK_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        if out.status.success() {
            return true;
        }
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey_with_flags(RUN_SUBKEY, KEY_READ) {
        let val: Result<String, _> = key.get_value(RUN_VALUE);
        return val.is_ok();
    }
    false
}

pub fn set_auto_start(enabled: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    // Remove legacy non-admin Run key so elevated startup has zero conflicts
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok((key, _)) = hkcu.create_subkey(RUN_SUBKEY) {
        let _ = key.delete_value(RUN_VALUE);
    }

    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let tr = format!("\"{}\" --minimized", exe.display());
        let out = std::process::Command::new("schtasks")
            .args([
                "/Create",
                "/F",
                "/RL",
                "HIGHEST",
                "/SC",
                "ONLOGON",
                "/TN",
                TASK_NAME,
                "/TR",
                &tr,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to schedule startup task: {}", e))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("Task Scheduler error: {}", err.trim()));
        }
    } else {
        let _ = std::process::Command::new("schtasks")
            .args(["/Delete", "/F", "/TN", TASK_NAME])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    Ok(())
}
