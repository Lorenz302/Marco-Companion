mod bambu;
mod config;
mod gif_opt;
mod media_bmp;
mod sensors;
mod win_actions;
mod yt_bridge;

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use chrono::Timelike;
use config::{MacroSlot, MarcoConfig};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use win_actions::InstalledApp;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveState {
    pub connected: bool,
    pub port: String,
    pub cpu: i32,
    pub ctmp: i32,
    pub gpu: i32,
    pub gtmp: i32,
    pub ram: i32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub disk_used_gb: f32,
    pub disk_total_gb: f32,
    pub disk_pct: i32,
    pub uptime_secs: u64,
    pub cpu_cores: usize,
    pub up: f32,
    pub dn: f32,
    pub vol: i32,
    pub song: String,
    pub art: String,
    pub play: bool,
    pub pawnio_installed: bool,
    pub face_pose: u8,
    pub face_boop: u8,
    pub time_str: String,
    pub date_str: String,
    pub gif_list: Vec<String>,
    pub gif_active: String,
    pub fs_used: u32,
    pub fs_total: u32,
    pub yt_bridge_connected: bool,
    pub fw_ver: String,
    pub transport: String,
    pub wifi_ip: String,
    pub wifi_ssid: String,
    pub wifi_rssi: i32,
    pub wifi_ssids: Vec<String>,
    pub wifi_paired: bool,
    pub bambu: bambu::BambuState,
}

impl Default for LiveState {
    fn default() -> Self {
        Self {
            connected: false,
            port: "COM10".into(),
            cpu: 0, ctmp: 0, gpu: 0, gtmp: 0, ram: 0,
            ram_used_gb: 0.0, ram_total_gb: 0.0,
            disk_used_gb: 0.0, disk_total_gb: 0.0, disk_pct: 0,
            uptime_secs: 0, cpu_cores: 0,
            up: 0.0, dn: 0.0, vol: 0,
            song: "".into(), art: "".into(), play: false,
            pawnio_installed: sensors::is_pawnio_installed(),
            face_pose: 0,
            face_boop: 0,
            time_str: "".into(),
            date_str: "".into(),
            gif_list: Vec::new(),
            gif_active: "".into(),
            fs_used: 0,
            fs_total: 0,
            yt_bridge_connected: false,
            fw_ver: "".into(),
            transport: "none".into(),
            wifi_ip: "".into(),
            wifi_ssid: "".into(),
            wifi_rssi: 0,
            wifi_ssids: Vec::new(),
            wifi_paired: false,
            bambu: bambu::BambuState::default(),
        }
    }
}

pub struct GifUploadJob {
    pub name: String,
    pub bytes: Vec<u8>,
    pub started: bool,
    pub next_chunk: usize,
    pub waiting_ack: Option<usize>,
    pub last_tx: Instant,
}

#[derive(Debug, Clone, Serialize)]
pub struct GifProgressEvent {
    pub name: String,
    pub pct: u8,
    pub done: bool,
    pub error: Option<String>,
}

pub struct OtaUploadJob {
    pub name: String,
    pub bytes: Vec<u8>,
    pub crc32: u32,
    pub started: bool,
    pub next_chunk: usize,
    pub waiting_ack: Option<usize>,
    pub waiting_done: bool,
    pub last_tx: Instant,
}

#[derive(Debug, Clone, Serialize)]
pub struct OtaProgressEvent {
    pub name: String,
    pub pct: u8,
    pub status: String,
    pub done: bool,
    pub error: Option<String>,
}

fn crc32_bytes(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

pub struct SharedApp {
    pub config: Mutex<MarcoConfig>,
    pub state: Mutex<LiveState>,
    pub logs: Mutex<VecDeque<String>>,
    pub pending_tx: Mutex<VecDeque<String>>,
    pub gif_upload: Mutex<Option<GifUploadJob>>,
    pub ota_upload: Mutex<Option<OtaUploadJob>>,
    pub discovered_marco: Mutex<Option<(String, String, Instant)>>, // (device_id, ip, seen_at)
    pub yt_bridge: yt_bridge::YtBridge,
    pub sync_macros: AtomicBool,
    pub sync_theme: AtomicBool,
    pub sync_buzzer: AtomicBool,
    pub sync_joystick: AtomicBool,
    pub sync_fonts: AtomicBool,
    pub sync_tabs: AtomicBool,
    pub sync_bambu: AtomicBool,
    pub bambu_reconnect: AtomicBool,
    pub fast_media_sync: AtomicBool, // BUG-14 FIX: Immediate media re-poll after PLAY_PAUSE/NEXT/PREV!
    pub reconnect_requested: AtomicBool,
    pub shutdown_requested: AtomicBool,
}

impl SharedApp {
    fn push_log(&self, app: &AppHandle, msg: String) {
        let ts = chrono::Local::now().format("%H:%M:%S");
        let line = format!("[{}] {}", ts, msg);
        if let Ok(mut logs) = self.logs.lock() {
            logs.push_back(line.clone());
            while logs.len() > 120 {
                logs.pop_front();
            }
        }
        let _ = app.emit("marco-log", line);
    }

    fn queue_json(&self, line: String) {
        if let Ok(mut q) = self.pending_tx.lock() {
            q.push_back(line);
        }
    }
}

fn build_macros_packet(cfg: &MarcoConfig) -> String {
    let labels: Vec<String> = cfg.macros.iter().take(10).map(|m| m.label.clone()).collect();
    format!("{}\n", json!({ "macros": labels }))
}

fn build_theme_packet(cfg: &MarcoConfig) -> String {
    let is_rgb = cfg.accent_color.eq_ignore_ascii_case("rgb");
    format!(
        "{}\n",
        json!({
            "theme": {
                "mode": cfg.theme_mode,
                "bg": cfg.bg_color,
                "accent": cfg.accent_color,
                "rgb": is_rgb
            }
        })
    )
}

fn build_buzzer_packet(cfg: &MarcoConfig) -> String {
    format!("{}\n", json!({ "buzzer": cfg.buzzer_enabled }))
}

// v1.3.0: Joystick orientation -> Marco firmware v1.16+ (older firmware ignores it)
fn build_joystick_packet(cfg: &MarcoConfig) -> String {
    format!(
        "{}\n",
        json!({
            "joy": {
                "swap": cfg.joystick.swap_xy,
                "invx": cfg.joystick.invert_x,
                "invy": cfg.joystick.invert_y
            }
        })
    )
}

// v1.3.0: After a MUTE action, tell Marco the real mute state instead of a fake volume popup
fn build_mute_state_packet(action: &str) -> Option<String> {
    if !action.trim().eq_ignore_ascii_case("mute") {
        return None;
    }
    win_actions::get_mute().map(|m| format!("{}\n", json!({ "mute_state": m })))
}

fn build_fonts_packet(cfg: &MarcoConfig) -> String {
    format!(
        "{}\n",
        json!({
            "fonts": {
                "tab": cfg.fonts.tab,
                "macro": cfg.fonts.macro_tile,
                "telemetry": cfg.fonts.telemetry,
                "media": cfg.fonts.media,
                "status": cfg.fonts.status
            }
        })
    )
}

fn build_tabs_packet(cfg: &MarcoConfig) -> String {
    let ord = if cfg.tab_order.len() == 5 {
        cfg.tab_order.clone()
    } else {
        vec![0, 1, 2, 3, 4]
    };
    format!("{}\n", json!({ "tabs": ord }))
}

const MARCO_TCP_PORT: u16 = 38420;
const MARCO_UDP_PORT: u16 = 38421;

enum MarcoLink {
    Serial {
        writer: Box<dyn serialport::SerialPort>,
        reader: BufReader<Box<dyn serialport::SerialPort>>,
        port_name: String,
    },
    Tcp {
        writer: TcpStream,
        reader: BufReader<TcpStream>,
        ip: String,
    },
}

impl MarcoLink {
    fn write_all(&mut self, buf: &[u8]) -> std::io::Result<()> {
        match self {
            MarcoLink::Serial { writer, .. } => writer.write_all(buf),
            MarcoLink::Tcp { writer, .. } => writer.write_all(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            MarcoLink::Serial { writer, .. } => writer.flush(),
            MarcoLink::Tcp { writer, .. } => writer.flush(),
        }
    }

    fn read_line(&mut self, buf: &mut String) -> std::io::Result<usize> {
        match self {
            MarcoLink::Serial { reader, .. } => reader.read_line(buf),
            MarcoLink::Tcp { reader, .. } => reader.read_line(buf),
        }
    }

    fn is_wifi(&self) -> bool {
        matches!(self, MarcoLink::Tcp { .. })
    }

    fn label(&self) -> String {
        match self {
            MarcoLink::Serial { port_name, .. } => port_name.clone(),
            MarcoLink::Tcp { ip, .. } => format!("Wi-Fi ({})", ip),
        }
    }
}

fn generate_pair_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    let mut s1 = nanos ^ (pid << 48) ^ 0x9E37_79B9_7F4A_7C15_u128;
    s1 = s1.wrapping_mul(0xBF58_476D_1CE4_E5B9_u128) ^ (s1 >> 31);
    let mut s2 = (nanos.wrapping_add(0xD1B5_4A32_D192_ED03)) ^ (pid.wrapping_mul(0x94D0_49BB_1331_11EB));
    s2 = s2.wrapping_mul(0x94D0_49BB_1331_11EB_u128) ^ (s2 >> 27);
    format!("{:016x}{:016x}", (s1 as u64), (s2 as u64))
}

fn start_udp_discovery_listener(shared: Arc<SharedApp>) {
    thread::spawn(move || {
        let mut buf = [0u8; 512];
        while !shared.shutdown_requested.load(Ordering::Relaxed) {
            let Ok(sock) = UdpSocket::bind(("0.0.0.0", MARCO_UDP_PORT)) else {
                for _ in 0..30 {
                    if shared.shutdown_requested.load(Ordering::Relaxed) {
                        return;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
                continue;
            };
            let _ = sock.set_read_timeout(Some(Duration::from_millis(800)));
            while !shared.shutdown_requested.load(Ordering::Relaxed) {
                if let Ok((n, src)) = sock.recv_from(&mut buf) {
                    if let Ok(text) = std::str::from_utf8(&buf[..n]) {
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(text.trim()) {
                            if let Some(id) = val.get("marco_id").and_then(|v| v.as_str()) {
                                let ip = val
                                    .get("ip")
                                    .and_then(|v| v.as_str())
                                    .filter(|s| !s.is_empty())
                                    .map(|s| s.to_string())
                                    .unwrap_or_else(|| src.ip().to_string());
                                if let Ok(mut guard) = shared.discovered_marco.lock() {
                                    *guard = Some((id.to_string(), ip, Instant::now()));
                                }
                            }
                        }
                    }
                }
            }
        }
    });
}

fn connect_marco_wifi(ip: &str, token: &str) -> Result<MarcoLink, String> {
    let addr: SocketAddr = format!("{}:{}", ip, MARCO_TCP_PORT)
        .parse()
        .map_err(|e| format!("Invalid IP '{}': {}", ip, e))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(1800))
        .map_err(|e| format!("Wi-Fi connect to {} failed: {}", ip, e))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(2500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));

    let auth_pkt = format!("{}\n", json!({ "auth": token }));
    stream
        .write_all(auth_pkt.as_bytes())
        .map_err(|e| format!("Wi-Fi auth write failed: {}", e))?;
    let _ = stream.flush();

    let read_stream = stream
        .try_clone()
        .map_err(|e| format!("Wi-Fi stream clone failed: {}", e))?;
    let mut reader = BufReader::new(read_stream);
    let mut line = String::new();
    match reader.read_line(&mut line) {
        Ok(n) if n > 0 => {
            let val: serde_json::Value = serde_json::from_str(line.trim())
                .map_err(|_| "Invalid auth response from Marco".to_string())?;
            if val.get("auth_ok").and_then(|v| v.as_bool()) == Some(true) {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(45)));
                let _ = reader.get_mut().set_read_timeout(Some(Duration::from_millis(45)));
                Ok(MarcoLink::Tcp {
                    writer: stream,
                    reader,
                    ip: ip.to_string(),
                })
            } else {
                let err = val
                    .get("err")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Marco rejected pairing token");
                Err(err.to_string())
            }
        }
        Ok(_) => Err("Marco closed Wi-Fi connection during auth".into()),
        Err(e) => Err(format!("Wi-Fi auth failed: {}", e)),
    }
}

fn sync_media_bitmap_if_needed(
    port: &mut MarcoLink,
    title: &str,
    artist: &str,
    font_level: u8,
    last_key: &mut Option<(String, String, u8, bool)>,
) {
    let needs = media_bmp::needs_unicode_bitmap(title, artist);
    let key = (title.to_string(), artist.to_string(), font_level, needs);
    if last_key.as_ref() == Some(&key) {
        return;
    }
    let prev_was_bmp = last_key.as_ref().map(|k| k.3).unwrap_or(false);
    *last_key = Some(key);

    if !needs {
        if prev_was_bmp {
            let _ = port.write_all(b"{\"mb_clr\":1}\n");
            let _ = port.flush();
        }
        return;
    }

    if let Some(rle) = media_bmp::render_media_rle(title, artist, font_level) {
        let _ = port.write_all(b"{\"mb_s\":1}\n");
        let _ = port.flush();
        for chunk in rle.chunks(384) {
            let b64 = B64.encode(chunk);
            let pkt = format!("{}\n", json!({ "mb_c": b64 }));
            if port.write_all(pkt.as_bytes()).is_err() {
                return;
            }
            let _ = port.flush();
            thread::sleep(Duration::from_millis(12));
        }
        let _ = port.write_all(b"{\"mb_e\":1}\n");
        let _ = port.flush();
    }
}

fn dispatch_media(shared: &SharedApp, action: &str, allow_yt_focus: bool) -> (String, Option<i32>) {
    let low = action.trim().to_lowercase();
    if (low == "next" || low == "prev")
        && shared.yt_bridge.is_connected()
        && win_actions::is_browser_media_session()
        && shared.yt_bridge.send_action(&low)
    {
        return (
            format!("Media {} (YouTube Bridge — Silent)", low.to_uppercase()),
            None,
        );
    }
    win_actions::control_media(action, allow_yt_focus)
}

fn run_macro_slot(shared: &SharedApp, slot: &MacroSlot, allow_yt_focus: bool) -> (String, Option<i32>) {
    match slot.kind.to_lowercase().as_str() {
        "hotkey" => (win_actions::trigger_hotkey(&slot.value), None),
        "app" => (win_actions::launch_app(&slot.value), None),
        "url" => (win_actions::open_url(&slot.value), None),
        "media" => dispatch_media(shared, &slot.value, allow_yt_focus),
        other => (format!("Unknown macro type: {}", other), None),
    }
}

fn start_serial_worker(shared: Arc<SharedApp>, app: AppHandle) {
    thread::spawn(move || {
        let res_dir = app.path().resource_dir().ok();
        let mut telemetry = sensors::TelemetryReader::new(res_dir);
        let mut last_media_poll = Instant::now() - Duration::from_secs(10);
        let mut media_cache = win_actions::MediaInfo {
            title: "".into(),
            artist: "".into(),
            playing: false,
        };
        let mut last_err_log: Option<(String, Instant)> = None;

        while !shared.shutdown_requested.load(Ordering::Relaxed) {
            shared.reconnect_requested.store(false, Ordering::Relaxed);
            let cfg_snap = shared.config.lock().unwrap().clone();
            let port_name = cfg_snap.port.clone();
            let baud = cfg_snap.baud;
            let conn_mode = cfg_snap.wifi.connection_mode.to_lowercase();

            {
                let mut st = shared.state.lock().unwrap();
                st.port = port_name.clone();
                st.connected = false;
                st.transport = "none".into();
                st.wifi_paired = cfg_snap.wifi.paired;
                if !cfg_snap.wifi.device_ip.is_empty() && st.wifi_ip.is_empty() {
                    st.wifi_ip = cfg_snap.wifi.device_ip.clone();
                }
                let _ = app.emit("marco-state", st.clone());
            }

            let mut link_res: Result<MarcoLink, String> = Err("Not connected".into());

            // 1. Try USB Serial first if mode is "auto" or "usb"
            if conn_mode != "wifi" {
                match serialport::new(&port_name, baud)
                    .timeout(Duration::from_millis(40))
                    .open()
                {
                    Ok(mut sp) => {
                        let _ = sp.write_data_terminal_ready(false);
                        let _ = sp.write_request_to_send(false);
                        thread::sleep(Duration::from_millis(300));
                        if let Ok(read_sp) = sp.try_clone() {
                            link_res = Ok(MarcoLink::Serial {
                                writer: sp,
                                reader: BufReader::new(read_sp),
                                port_name: port_name.clone(),
                            });
                        }
                    }
                    Err(e) => {
                        if conn_mode == "usb" || !cfg_snap.wifi.paired {
                            link_res = Err(format!("Waiting for {} ({})...", port_name, e));
                        }
                    }
                }
            }

            // 2. Fallback to Wi-Fi TCP if USB unavailable (or mode == "wifi") and paired
            if link_res.is_err() && conn_mode != "usb" && cfg_snap.wifi.paired && !cfg_snap.wifi.pair_token.is_empty() {
                let mut candidate_ips: Vec<String> = Vec::new();
                if let Ok(guard) = shared.discovered_marco.lock() {
                    if let Some((disc_id, disc_ip, seen)) = guard.as_ref() {
                        let id_match = cfg_snap.wifi.device_id.is_empty() || disc_id == &cfg_snap.wifi.device_id;
                        if id_match && seen.elapsed() < Duration::from_secs(30) && !disc_ip.is_empty() {
                            candidate_ips.push(disc_ip.clone());
                        }
                    }
                }
                if !cfg_snap.wifi.device_ip.is_empty() && !candidate_ips.contains(&cfg_snap.wifi.device_ip) {
                    candidate_ips.push(cfg_snap.wifi.device_ip.clone());
                }

                if candidate_ips.is_empty() {
                    link_res = Err("Waiting for paired Marco on Wi-Fi (listening for LAN beacon)...".into());
                } else {
                    for ip in candidate_ips {
                        match connect_marco_wifi(&ip, &cfg_snap.wifi.pair_token) {
                            Ok(tcp_link) => {
                                if ip != cfg_snap.wifi.device_ip {
                                    let mut c = shared.config.lock().unwrap();
                                    c.wifi.device_ip = ip.clone();
                                    let _ = config::save_config(&c);
                                }
                                link_res = Ok(tcp_link);
                                break;
                            }
                            Err(e) => {
                                link_res = Err(e);
                            }
                        }
                    }
                }
            }

            match link_res {
                Ok(mut port) => {
                    last_err_log = None;
                    let is_wifi = port.is_wifi();
                    let link_label = port.label();

                    shared.push_log(&app, format!("Connected to Marco on {}!", link_label));
                    {
                        let mut st = shared.state.lock().unwrap();
                        st.connected = true;
                        st.transport = if is_wifi { "wifi".into() } else { "usb".into() };
                        if let MarcoLink::Tcp { ref ip, .. } = port {
                            st.wifi_ip = ip.clone();
                        }
                        let _ = app.emit("marco-state", st.clone());
                    }

                    // Initial sync: macros + theme + fonts + buzzer + joystick + gif list + fw + wifi info
                    let cfg_now = shared.config.lock().unwrap().clone();
                    let _ = port.write_all(build_macros_packet(&cfg_now).as_bytes());
                    let _ = port.write_all(build_theme_packet(&cfg_now).as_bytes());
                    let _ = port.write_all(build_fonts_packet(&cfg_now).as_bytes());
                    let _ = port.write_all(build_buzzer_packet(&cfg_now).as_bytes());
                    let _ = port.write_all(build_joystick_packet(&cfg_now).as_bytes());
                    let _ = port.write_all(build_tabs_packet(&cfg_now).as_bytes());
                    let _ = port.write_all(b"{\"gif_ls\":true}\n");
                    let _ = port.write_all(b"{\"fw_ver\":1}\n");
                    if !is_wifi {
                        let _ = port.write_all(b"{\"wifi_info\":true}\n");
                    }
                    {
                        let b_snap = shared.state.lock().unwrap().bambu.clone();
                        if b_snap.active {
                            let _ = port.write_all(bambu::build_bambu_packet(&b_snap).as_bytes());
                        }
                    }
                    let _ = port.flush();

                    let mut last_send = Instant::now() - Duration::from_secs(2);
                    let mut last_rx = Instant::now();
                    let mut last_ping = Instant::now();
                    let mut pong_seen = false;
                    let mut fast_sync_due: Option<Instant> = None;
                    let mut last_media_bmp_key: Option<(String, String, u8, bool)> = None;
                    let mut line_buf = String::new();

                    while !shared.shutdown_requested.load(Ordering::Relaxed)
                        && !shared.reconnect_requested.load(Ordering::Relaxed)
                    {
                        // Pre-Milestone 5: Hands-Free USB Serial OTA Pump (512-byte Base64 chunks + CRC32!)
                        const CHUNK_RAW: usize = 512;
                        let mut ota_uploading_now = false;
                        {
                            let mut ota_guard = shared.ota_upload.lock().unwrap();
                            if let Some(job) = ota_guard.as_mut() {
                                ota_uploading_now = true;
                                let total_chunks = (job.bytes.len() + CHUNK_RAW - 1) / CHUNK_RAW;
                                if !job.started {
                                    let pkt = format!(
                                        "{}\n",
                                        json!({ "ota_start": job.bytes.len(), "crc": job.crc32 })
                                    );
                                    if port.write_all(pkt.as_bytes()).is_ok() {
                                        let _ = port.flush();
                                        job.started = true;
                                        job.waiting_ack = Some(0);
                                        job.last_tx = Instant::now();
                                        let _ = app.emit("marco-ota-progress", OtaProgressEvent {
                                            name: job.name.clone(),
                                            pct: 1,
                                            status: format!("Starting OTA ({} KB)...", (job.bytes.len() + 1023) / 1024),
                                            done: false,
                                            error: None,
                                        });
                                    }
                                } else if job.waiting_done {
                                    if job.last_tx.elapsed() > Duration::from_millis(6000) {
                                        let bad_name = job.name.clone();
                                        *ota_guard = None;
                                        ota_uploading_now = false;
                                        let _ = app.emit("marco-ota-progress", OtaProgressEvent {
                                            name: bad_name,
                                            pct: 0,
                                            status: "Timed out waiting for verification".into(),
                                            done: true,
                                            error: Some("Timed out waiting for Marco OTA verification.".into()),
                                        });
                                    }
                                } else if job.waiting_ack.is_none() {
                                    if job.next_chunk < total_chunks {
                                        let start = job.next_chunk * CHUNK_RAW;
                                        let end = (start + CHUNK_RAW).min(job.bytes.len());
                                        let b64 = B64.encode(&job.bytes[start..end]);
                                        let pkt = format!("{}\n", json!({ "ota_chunk": job.next_chunk, "b64": b64 }));
                                        if port.write_all(pkt.as_bytes()).is_ok() {
                                            let _ = port.flush();
                                            job.waiting_ack = Some(job.next_chunk + 1);
                                            job.last_tx = Instant::now();
                                            let pct = (((job.next_chunk + 1) * 98) / total_chunks.max(1)).min(99) as u8;
                                            let _ = app.emit("marco-ota-progress", OtaProgressEvent {
                                                name: job.name.clone(),
                                                pct,
                                                status: format!("Flashing {} ({}/{})...", job.name, job.next_chunk + 1, total_chunks),
                                                done: false,
                                                error: None,
                                            });
                                        }
                                    } else {
                                        let _ = port.write_all(b"{\"ota_end\":true}\n");
                                        let _ = port.flush();
                                        job.waiting_done = true;
                                        job.last_tx = Instant::now();
                                        let _ = app.emit("marco-ota-progress", OtaProgressEvent {
                                            name: job.name.clone(),
                                            pct: 99,
                                            status: "Verifying CRC32 & switching boot slot...".into(),
                                            done: false,
                                            error: None,
                                        });
                                    }
                                } else if job.last_tx.elapsed() > Duration::from_millis(2400) {
                                    // Safe idempotent retry (ESP32 skips already-written chunk indices)
                                    job.waiting_ack = None;
                                }
                            }
                        }

                        // Milestone 4.7: Fast Handshaked Base64 GIF Upload Pump (512 bytes raw @ 460800 baud!)
                        let mut gif_uploading_now = ota_uploading_now;
                        if !ota_uploading_now {
                            let mut job_guard = shared.gif_upload.lock().unwrap();
                            if let Some(job) = job_guard.as_mut() {
                                gif_uploading_now = true;
                                let total_chunks = (job.bytes.len() + CHUNK_RAW - 1) / CHUNK_RAW;
                                if !job.started {
                                    let pkt = format!("{}\n", json!({ "gif_start": job.name, "size": job.bytes.len() }));
                                    if port.write_all(pkt.as_bytes()).is_ok() {
                                        let _ = port.flush();
                                        job.started = true;
                                        job.waiting_ack = Some(0);
                                        job.last_tx = Instant::now();
                                        let _ = app.emit("marco-gif-progress", GifProgressEvent {
                                            name: job.name.clone(),
                                            pct: 1,
                                            done: false,
                                            error: None,
                                        });
                                    }
                                } else if job.waiting_ack.is_none() {
                                    if job.next_chunk < total_chunks {
                                        let start = job.next_chunk * CHUNK_RAW;
                                        let end = (start + CHUNK_RAW).min(job.bytes.len());
                                        let b64 = B64.encode(&job.bytes[start..end]);
                                        let pkt = format!("{}\n", json!({ "gif_chunk": job.next_chunk, "b64": b64 }));
                                        if port.write_all(pkt.as_bytes()).is_ok() {
                                            let _ = port.flush();
                                            job.waiting_ack = Some(job.next_chunk + 1);
                                            job.last_tx = Instant::now();
                                            let pct = (((job.next_chunk + 1) * 98) / total_chunks.max(1)).min(99) as u8;
                                            let _ = app.emit("marco-gif-progress", GifProgressEvent {
                                                name: job.name.clone(),
                                                pct,
                                                done: false,
                                                error: None,
                                            });
                                        }
                                    } else {
                                        let _ = port.write_all(b"{\"gif_end\":true}\n");
                                        let _ = port.flush();
                                        let done_name = job.name.clone();
                                        *job_guard = None;
                                        gif_uploading_now = false;
                                        shared.push_log(&app, format!("Uploaded GIF '{}' to Marco!", done_name));
                                        let _ = app.emit("marco-gif-progress", GifProgressEvent {
                                            name: done_name,
                                            pct: 100,
                                            done: true,
                                            error: None,
                                        });
                                    }
                                } else if job.last_tx.elapsed() > Duration::from_millis(1800) {
                                    // Timeout retry current chunk
                                    job.waiting_ack = None;
                                }
                            }
                        }

                        if !gif_uploading_now {
                            let mut flushed = false;
                            while let Some(pkt) = shared.pending_tx.lock().unwrap().pop_front() {
                                if port.write_all(pkt.as_bytes()).is_err() {
                                    break;
                                }
                                flushed = true;
                            }
                            if flushed {
                                let _ = port.flush();
                            }
                        }

                        if shared.sync_macros.swap(false, Ordering::Relaxed) {
                            let cfg_now = shared.config.lock().unwrap().clone();
                            let _ = port.write_all(build_macros_packet(&cfg_now).as_bytes());
                            shared.push_log(&app, "Synced 10 macro labels to Marco!".into());
                        }
                        if shared.sync_theme.swap(false, Ordering::Relaxed) {
                            let cfg_now = shared.config.lock().unwrap().clone();
                            let _ = port.write_all(build_theme_packet(&cfg_now).as_bytes());
                            shared.push_log(&app, "Synced theme live to Marco!".into());
                        }
                        if shared.sync_fonts.swap(false, Ordering::Relaxed) {
                            let cfg_now = shared.config.lock().unwrap().clone();
                            let _ = port.write_all(build_fonts_packet(&cfg_now).as_bytes());
                            last_media_bmp_key = None;
                            shared.push_log(&app, "Synced Marco screen fonts live!".into());
                        }
                        if shared.sync_tabs.swap(false, Ordering::Relaxed) {
                            let cfg_now = shared.config.lock().unwrap().clone();
                            let _ = port.write_all(build_tabs_packet(&cfg_now).as_bytes());
                            let _ = port.flush();
                            shared.push_log(&app, "Synced Marco tab order live!".into());
                        }
                        if shared.sync_buzzer.swap(false, Ordering::Relaxed) {
                            let cfg_now = shared.config.lock().unwrap().clone();
                            let _ = port.write_all(build_buzzer_packet(&cfg_now).as_bytes());
                            shared.push_log(
                                &app,
                                format!("Buzzer {}", if cfg_now.buzzer_enabled { "ON" } else { "MUTED" }),
                            );
                        }
                        if shared.sync_joystick.swap(false, Ordering::Relaxed) {
                            let cfg_now = shared.config.lock().unwrap().clone();
                            let _ = port.write_all(build_joystick_packet(&cfg_now).as_bytes());
                            shared.push_log(
                                &app,
                                format!(
                                    "Joystick orientation synced (swap={}, invX={}, invY={})",
                                    cfg_now.joystick.swap_xy, cfg_now.joystick.invert_x, cfg_now.joystick.invert_y
                                ),
                            );
                        }
                        if shared.sync_bambu.swap(false, Ordering::Relaxed) {
                            let b_snap = shared.state.lock().unwrap().bambu.clone();
                            let _ = port.write_all(bambu::build_bambu_packet(&b_snap).as_bytes());
                            let _ = port.flush();
                        }

                        // BUG-14 FIX: Fast media sync 160ms after PLAY_PAUSE / NEXT / PREV!
                        if shared.fast_media_sync.swap(false, Ordering::Relaxed) {
                            fast_sync_due = Some(Instant::now() + Duration::from_millis(160));
                        }
                        if let Some(due) = fast_sync_due {
                            if Instant::now() >= due {
                                fast_sync_due = None;
                                media_cache = win_actions::get_now_playing();
                                last_media_poll = Instant::now();
                                let song_short: String = media_cache.title.chars().take(62).collect();
                                let art_short: String = media_cache.artist.chars().take(46).collect();
                                let pkt = json!({
                                    "song": song_short,
                                    "art": art_short,
                                    "play": media_cache.playing
                                });
                                let _ = port.write_all(format!("{}\n", pkt).as_bytes());
                                let media_font_lvl = shared.config.lock().unwrap().fonts.media;
                                sync_media_bitmap_if_needed(
                                    &mut port,
                                    &media_cache.title,
                                    &media_cache.artist,
                                    media_font_lvl,
                                    &mut last_media_bmp_key,
                                );
                                let mut st = shared.state.lock().unwrap();
                                st.song = media_cache.title.clone();
                                st.art = media_cache.artist.clone();
                                st.play = media_cache.playing;
                                let _ = app.emit("marco-state", st.clone());
                            }
                        }

                        if line_buf.len() > 8192 {
                            line_buf.clear();
                        }
                        match port.read_line(&mut line_buf) {
                            Ok(n) if n > 0 => {
                                last_rx = Instant::now();
                                let trimmed = line_buf.trim();
                                if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
                                    if val.get("pong").is_some() {
                                        pong_seen = true;
                                    } else if let Some(log_msg) = val.get("log").and_then(|l| l.as_str()) {
                                        shared.push_log(&app, log_msg.to_string());
                                    } else if let Some(wi) = val.get("wifi_info").and_then(|w| w.as_object()) {
                                        let paired = wi.get("paired").and_then(|v| v.as_bool()).unwrap_or(false);
                                        let ip = wi.get("ip").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                        let ssid = wi.get("ssid").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                        let rssi = wi.get("rssi").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                                        let dev_id = wi.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                        let ssids: Vec<String> = wi
                                            .get("ssids")
                                            .and_then(|v| v.as_array())
                                            .map(|arr| {
                                                arr.iter()
                                                    .filter_map(|s| s.as_str().map(|x| x.to_string()))
                                                    .collect()
                                            })
                                            .unwrap_or_default();

                                        // Persist discovered IP & device ID in config.json for instant wireless reconnect
                                        {
                                            let mut cfg = shared.config.lock().unwrap();
                                            let mut dirty = false;
                                            if !ip.is_empty() && cfg.wifi.device_ip != ip {
                                                cfg.wifi.device_ip = ip.clone();
                                                dirty = true;
                                            }
                                            if !dev_id.is_empty() && cfg.wifi.device_id != dev_id {
                                                cfg.wifi.device_id = dev_id.clone();
                                                dirty = true;
                                            }
                                            if dirty {
                                                let _ = config::save_config(&cfg);
                                            }
                                        }

                                        let mut st = shared.state.lock().unwrap();
                                        st.wifi_paired = paired;
                                        if !ip.is_empty() {
                                            st.wifi_ip = ip.clone();
                                        }
                                        st.wifi_ssid = ssid.clone();
                                        st.wifi_rssi = rssi;
                                        st.wifi_ssids = ssids;
                                        let _ = app.emit("marco-state", st.clone());
                                        if !ip.is_empty() && !ssid.is_empty() {
                                            shared.push_log(&app, format!("Marco Wi-Fi connected: {} ({}, {} dBm)", ssid, ip, rssi));
                                        }
                                    } else if let Some(fw) = val.get("fw").and_then(|f| f.as_str()) {
                                        let mut st = shared.state.lock().unwrap();
                                        st.fw_ver = fw.to_string();
                                        let _ = app.emit("marco-state", st.clone());
                                    } else if let Some(ack) = val.get("ota_ack").and_then(|a| a.as_u64()) {
                                        let mut ota_guard = shared.ota_upload.lock().unwrap();
                                        if let Some(job) = ota_guard.as_mut() {
                                            if val.get("ok").and_then(|o| o.as_bool()) == Some(false) {
                                                let err_msg = val
                                                    .get("err")
                                                    .and_then(|e| e.as_str())
                                                    .unwrap_or("Marco rejected OTA chunk.")
                                                    .to_string();
                                                let bad_name = job.name.clone();
                                                *ota_guard = None;
                                                shared.push_log(&app, format!("OTA failed: {}", err_msg));
                                                let _ = app.emit("marco-ota-progress", OtaProgressEvent {
                                                    name: bad_name,
                                                    pct: 0,
                                                    status: "OTA Failed".into(),
                                                    done: true,
                                                    error: Some(err_msg),
                                                });
                                            } else {
                                                job.next_chunk = ack as usize;
                                                job.waiting_ack = None;
                                            }
                                        }
                                    } else if val.get("ota_done").is_some() {
                                        let ok = val.get("ok").and_then(|o| o.as_bool()).unwrap_or(false);
                                        let err_msg = val
                                            .get("err")
                                            .and_then(|e| e.as_str())
                                            .unwrap_or("OTA verification failed.")
                                            .to_string();
                                        if let Some(done_job) = shared.ota_upload.lock().unwrap().take() {
                                            if ok {
                                                shared.push_log(&app, format!("USB OTA '{}' verified! Marco is rebooting...", done_job.name));
                                                let _ = app.emit("marco-ota-progress", OtaProgressEvent {
                                                    name: done_job.name,
                                                    pct: 100,
                                                    status: "Update verified! Marco rebooted cleanly!".into(),
                                                    done: true,
                                                    error: None,
                                                });
                                            } else {
                                                shared.push_log(&app, format!("USB OTA failed: {}", err_msg));
                                                let _ = app.emit("marco-ota-progress", OtaProgressEvent {
                                                    name: done_job.name,
                                                    pct: 0,
                                                    status: "Verification failed".into(),
                                                    done: true,
                                                    error: Some(err_msg),
                                                });
                                            }
                                        }
                                    } else if let Some(ack) = val.get("gif_ack").and_then(|a| a.as_u64()) {
                                        let mut job_guard = shared.gif_upload.lock().unwrap();
                                        if let Some(job) = job_guard.as_mut() {
                                            if val.get("ok").and_then(|o| o.as_bool()) == Some(false) {
                                                let bad_name = job.name.clone();
                                                *job_guard = None;
                                                let _ = app.emit("marco-gif-progress", GifProgressEvent {
                                                    name: bad_name,
                                                    pct: 0,
                                                    done: true,
                                                    error: Some("Marco LittleFS storage full or failed to open file.".into()),
                                                });
                                            } else {
                                                job.next_chunk = ack as usize;
                                                job.waiting_ack = None;
                                            }
                                        }
                                    } else if let Some(arr) = val.get("gif_list").and_then(|g| g.as_array()) {
                                        let list: Vec<String> = arr
                                            .iter()
                                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                                            .collect();
                                        let active = val
                                            .get("gif_active")
                                            .and_then(|a| a.as_str())
                                            .unwrap_or("")
                                            .to_string();
                                        let used = val.get("fs_used").and_then(|u| u.as_u64()).unwrap_or(0) as u32;
                                        let total = val.get("fs_total").and_then(|t| t.as_u64()).unwrap_or(0) as u32;
                                        let mut st = shared.state.lock().unwrap();
                                        st.gif_list = list;
                                        st.gif_active = active;
                                        st.fs_used = used;
                                        st.fs_total = total;
                                        let _ = app.emit("marco-state", st.clone());
                                    } else if let Some(fp) = val.get("face").and_then(|f| f.as_u64()) {
                                        let mut st = shared.state.lock().unwrap();
                                        st.face_pose = fp as u8;
                                        if let Some(bp) = val.get("boop").and_then(|b| b.as_u64()) {
                                            st.face_boop = bp as u8;
                                        }
                                        let _ = app.emit("marco-state", st.clone());
                                    } else if val.get("event").and_then(|e| e.as_str()) == Some("MARCO_READY") {
                                        if let Some(fw) = val.get("fw").and_then(|f| f.as_str()) {
                                            let mut st = shared.state.lock().unwrap();
                                            st.fw_ver = fw.to_string();
                                            let _ = app.emit("marco-state", st.clone());
                                        }
                                        let cfg_now = shared.config.lock().unwrap().clone();
                                        let _ = port.write_all(build_macros_packet(&cfg_now).as_bytes());
                                        let _ = port.write_all(build_theme_packet(&cfg_now).as_bytes());
                                        let _ = port.write_all(build_fonts_packet(&cfg_now).as_bytes());
                                        let _ = port.write_all(build_buzzer_packet(&cfg_now).as_bytes());
                                        let _ = port.write_all(build_joystick_packet(&cfg_now).as_bytes());
                                        let _ = port.write_all(b"{\"gif_ls\":true}\n");
                                        last_media_bmp_key = None;
                                        let fw_tag = val.get("fw").and_then(|f| f.as_str()).unwrap_or("Marco");
                                        shared.push_log(&app, format!("{} booted -> synced macros, theme, fonts, buzzer, joystick & GIFs.", fw_tag));
                                    } else if let Some(cmd) = val.get("cmd").and_then(|c| c.as_str()) {
                                        match cmd {
                                            "MACRO" => {
                                                let slot_num = val.get("slot").and_then(|s| s.as_u64()).unwrap_or(0) as u8;
                                                let (maybe_slot, allow_yt) = {
                                                    let cfg = shared.config.lock().unwrap();
                                                    (
                                                        cfg.macros.iter().find(|m| m.slot == slot_num).cloned(),
                                                        cfg.youtube_focus_fallback,
                                                    )
                                                };
                                                if let Some(m) = maybe_slot {
                                                    let is_media = m.kind.eq_ignore_ascii_case("media");
                                                    let (msg, vol_opt) = run_macro_slot(&shared, &m, allow_yt);
                                                    shared.push_log(&app, format!("Slot #{}: {}", slot_num, msg));
                                                    if is_media {
                                                        fast_sync_due = Some(Instant::now() + Duration::from_millis(240));
                                                    }
                                                    if let Some(v) = vol_opt {
                                                        let _ = port.write_all(format!("{}\n", json!({"vol_toast": v})).as_bytes());
                                                    }
                                                }
                                            }
                                            "MEDIA" => {
                                                let act = val.get("action").and_then(|a| a.as_str()).unwrap_or("");
                                                let allow_yt = shared.config.lock().unwrap().youtube_focus_fallback;
                                                let (msg, vol_opt) = dispatch_media(&shared, act, allow_yt);
                                                shared.push_log(&app, msg);
                                                fast_sync_due = Some(Instant::now() + Duration::from_millis(240));
                                                if let Some(pkt) = build_mute_state_packet(act) {
                                                    let _ = port.write_all(pkt.as_bytes());
                                                }
                                                if let Some(v) = vol_opt {
                                                    let _ = port.write_all(format!("{}\n", json!({"vol_toast": v})).as_bytes());
                                                    let mut st = shared.state.lock().unwrap();
                                                    st.vol = v;
                                                    let _ = app.emit("marco-state", st.clone());
                                                }
                                            }
                                            "KNOB_SW" => {
                                                let (knob_slot, allow_yt) = {
                                                    let cfg = shared.config.lock().unwrap();
                                                    (cfg.knob_action.clone(), cfg.youtube_focus_fallback)
                                                };
                                                let is_media = knob_slot.kind.eq_ignore_ascii_case("media");
                                                let act_low = knob_slot.value.trim().to_lowercase();
                                                let (msg, vol_opt) = run_macro_slot(&shared, &knob_slot, allow_yt);
                                                shared.push_log(&app, format!("Knob Press ({}): {}", knob_slot.label, msg));
                                                if is_media {
                                                    fast_sync_due = Some(Instant::now() + Duration::from_millis(240));
                                                }
                                                if is_media && act_low == "mute" {
                                                    if let Some(pkt) = build_mute_state_packet("mute") {
                                                        let _ = port.write_all(pkt.as_bytes());
                                                    }
                                                } else if let Some(v) = vol_opt {
                                                    let _ = port.write_all(format!("{}\n", json!({"vol_toast": v})).as_bytes());
                                                    let mut st = shared.state.lock().unwrap();
                                                    st.vol = v;
                                                    let _ = app.emit("marco-state", st.clone());
                                                } else if is_media && act_low == "play_pause" {
                                                    let toast = if !media_cache.title.is_empty() {
                                                        if media_cache.playing {
                                                            "Media: Paused"
                                                        } else {
                                                            "Media: Playing"
                                                        }
                                                    } else {
                                                        "Play / Pause"
                                                    };
                                                    let _ = port.write_all(format!("{}\n", json!({"toast": toast})).as_bytes());
                                                } else {
                                                    let lbl = if knob_slot.label.trim().is_empty() {
                                                        "Knob Macro".to_string()
                                                    } else {
                                                        format!("Knob: {}", knob_slot.label.trim())
                                                    };
                                                    let _ = port.write_all(format!("{}\n", json!({"toast": lbl})).as_bytes());
                                                }
                                            }
                                            "SET_VOL" => {
                                                let v = val.get("vol").and_then(|x| x.as_i64()).unwrap_or(50) as i32;
                                                let applied = win_actions::set_master_volume(v);
                                                shared.push_log(&app, format!("Knob Master Volume -> {}%", applied));
                                                let mut st = shared.state.lock().unwrap();
                                                st.vol = applied;
                                                let _ = app.emit("marco-state", st.clone());
                                            }
                                            _ => {}
                                        }
                                    }
                                } else if !trimmed.is_empty() && !trimmed.starts_with('{') {
                                    // Forward raw ESP32 boot/panic/error output straight into Activity Log!
                                    let safe: String = trimmed.chars().filter(|c| !c.is_control()).take(160).collect();
                                    if !safe.is_empty() {
                                        shared.push_log(&app, format!("[ESP32] {}", safe));
                                    }
                                }
                                line_buf.clear();
                            }
                            Ok(_) => {
                                if is_wifi {
                                    shared.push_log(&app, "Wi-Fi connection closed by Marco -> reconnecting...".into());
                                    break;
                                }
                            }
                            Err(ref e)
                                if e.kind() == std::io::ErrorKind::TimedOut
                                    || e.kind() == std::io::ErrorKind::WouldBlock => {}
                            Err(e) => {
                                shared.push_log(
                                    &app,
                                    format!("{} lost: {}", if is_wifi { "Wi-Fi" } else { "Serial" }, e),
                                );
                                break;
                            }
                        }

                        // Wi-Fi keepalive ping/pong: detect silent half-open TCP drops (e.g. Ethernet unplug) within ~12s
                        if is_wifi && !gif_uploading_now {
                            if last_ping.elapsed() >= Duration::from_secs(4) {
                                last_ping = Instant::now();
                                if port.write_all(b"{\"ping\":1}\n").is_err() {
                                    shared.push_log(&app, "Wi-Fi keepalive write failed -> reconnecting...".into());
                                    break;
                                }
                                let _ = port.flush();
                            }
                            if pong_seen && last_rx.elapsed() > Duration::from_secs(12) {
                                shared.push_log(&app, "Wi-Fi connection lost -> reconnecting...".into());
                                break;
                            }
                        }

                        if !gif_uploading_now && last_send.elapsed() >= Duration::from_secs(1) {
                            last_send = Instant::now();
                            let snap = telemetry.sample();
                            if last_media_poll.elapsed() >= Duration::from_secs(2) {
                                last_media_poll = Instant::now();
                                media_cache = win_actions::get_now_playing();
                            }
                            let vol_now = win_actions::get_master_volume();
                            let now_local = chrono::Local::now();
                            let hr = now_local.hour() as i32;
                            let epoch_sec = now_local.timestamp();
                            let tz_off_sec = now_local.offset().local_minus_utc();
                            let time_str = now_local.format("%I:%M %p").to_string().trim_start_matches('0').to_string();
                            let date_str = now_local
                                .format("%a, %b %e")
                                .to_string()
                                .replace("  ", " ");

                            let song_short: String = media_cache.title.chars().take(62).collect();
                            let art_short: String = media_cache.artist.chars().take(46).collect();

                            let payload = json!({
                                "cpu": snap.cpu,
                                "ctmp": snap.ctmp,
                                "gpu": snap.gpu,
                                "gtmp": snap.gtmp,
                                "ram": snap.ram,
                                "vol": vol_now,
                                "up": snap.up_mbps,
                                "dn": snap.dn_mbps,
                                "hr": hr,
                                "epoch": epoch_sec,
                                "tz_off": tz_off_sec,
                                "tm": time_str,
                                "dt": date_str,
                                "song": song_short,
                                "art": art_short,
                                "play": media_cache.playing
                            });

                            if port.write_all(format!("{}\n", payload).as_bytes()).is_err() {
                                shared.push_log(
                                    &app,
                                    format!(
                                        "{} write failed -> reconnecting...",
                                        if is_wifi { "Wi-Fi" } else { "Serial" }
                                    ),
                                );
                                break;
                            }
                            let media_font_lvl = shared.config.lock().unwrap().fonts.media;
                            sync_media_bitmap_if_needed(
                                &mut port,
                                &media_cache.title,
                                &media_cache.artist,
                                media_font_lvl,
                                &mut last_media_bmp_key,
                            );

                            let mut st = shared.state.lock().unwrap();
                            st.connected = true;
                            st.cpu = snap.cpu;
                            st.ctmp = snap.ctmp;
                            st.gpu = snap.gpu;
                            st.gtmp = snap.gtmp;
                            st.ram = snap.ram;
                            st.ram_used_gb = snap.ram_used_gb;
                            st.ram_total_gb = snap.ram_total_gb;
                            st.disk_used_gb = snap.disk_used_gb;
                            st.disk_total_gb = snap.disk_total_gb;
                            st.disk_pct = snap.disk_pct;
                            st.uptime_secs = snap.uptime_secs;
                            st.cpu_cores = snap.cpu_cores;
                            st.up = snap.up_mbps;
                            st.dn = snap.dn_mbps;
                            st.vol = vol_now;
                            st.song = media_cache.title.clone();
                            st.art = media_cache.artist.clone();
                            st.play = media_cache.playing;
                            st.pawnio_installed = snap.pawnio_installed;
                            st.yt_bridge_connected = shared.yt_bridge.is_connected();
                            st.time_str = time_str;
                            st.date_str = date_str;
                            let _ = app.emit("marco-state", st.clone());
                        }
                    }

                    if shared.shutdown_requested.load(Ordering::Relaxed) {
                        let _ = port.write_all(b"{\"event\":\"PC_BYE\"}\n");
                        let _ = port.flush();
                    }
                }
                Err(e) => {
                    let should_log = match &last_err_log {
                        Some((prev, when)) => prev != &e || when.elapsed() >= Duration::from_secs(30),
                        None => true,
                    };
                    if should_log {
                        shared.push_log(&app, e.clone());
                        last_err_log = Some((e, Instant::now()));
                    }
                }
            }

            // Auto-cancel any half-finished GIF or OTA upload on disconnect!
            if let Some(aborted) = shared.ota_upload.lock().unwrap().take() {
                let _ = app.emit("marco-ota-progress", OtaProgressEvent {
                    name: aborted.name,
                    pct: 0,
                    status: "Disconnected".into(),
                    done: true,
                    error: Some("OTA cancelled (Marco disconnected).".into()),
                });
            }
            if let Some(aborted) = shared.gif_upload.lock().unwrap().take() {
                let _ = app.emit("marco-gif-progress", GifProgressEvent {
                    name: aborted.name,
                    pct: 0,
                    done: true,
                    error: Some("Upload cancelled (Marco disconnected).".into()),
                });
            }
            {
                let mut st = shared.state.lock().unwrap();
                st.connected = false;
                st.transport = "none".into();
                st.face_pose = 0;
                st.face_boop = 0;
                let _ = app.emit("marco-state", st.clone());
            }

            for _ in 0..20 {
                if shared.shutdown_requested.load(Ordering::Relaxed)
                    || shared.reconnect_requested.load(Ordering::Relaxed)
                {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
    });
}

// ============================================================================
// Tauri Commands
// ============================================================================

#[tauri::command]
fn get_config(shared: State<Arc<SharedApp>>) -> MarcoConfig {
    shared.config.lock().unwrap().clone()
}

#[tauri::command]
fn bambu_cloud_login(
    email: String,
    password: String,
    region: String,
    shared: State<Arc<SharedApp>>,
) -> Result<bambu::BambuLoginResult, String> {
    bambu::cloud_login(&shared, email, password, region)
}

#[tauri::command]
fn bambu_cloud_verify(
    email: String,
    code: String,
    region: String,
    shared: State<Arc<SharedApp>>,
) -> Result<bambu::BambuLoginResult, String> {
    bambu::cloud_verify(&shared, email, code, region)
}

#[tauri::command]
fn bambu_cloud_logout(shared: State<Arc<SharedApp>>) -> Result<MarcoConfig, String> {
    bambu::cloud_logout(&shared)
}

#[tauri::command]
async fn bambu_cloud_web_login(
    region: String,
    app: AppHandle,
    shared: State<'_, Arc<SharedApp>>,
) -> Result<bambu::BambuLoginResult, String> {
    let shared_arc = Arc::clone(&shared);
    tauri::async_runtime::spawn_blocking(move || bambu::cloud_web_login(&app, &shared_arc, region))
        .await
        .map_err(|_| "Sign-in cancelled.".to_string())?
}

#[tauri::command]
fn bambu_cloud_token_login(
    token: String,
    region: String,
    shared: State<Arc<SharedApp>>,
) -> Result<bambu::BambuLoginResult, String> {
    bambu::cloud_token_login(&shared, token, region)
}

#[tauri::command]
fn save_config(cfg: MarcoConfig, shared: State<Arc<SharedApp>>) -> Result<(), String> {
    let old = shared.config.lock().unwrap().clone();
    config::save_config(&cfg)?;
    *shared.config.lock().unwrap() = cfg.clone();

    if cfg.bambu != old.bambu {
        shared.bambu_reconnect.store(true, Ordering::Relaxed);
    }

    if cfg.port != old.port || cfg.wifi.connection_mode != old.wifi.connection_mode {
        shared.reconnect_requested.store(true, Ordering::Relaxed);
    } else {
        if cfg.macros != old.macros {
            shared.sync_macros.store(true, Ordering::Relaxed);
        }
        if cfg.theme_mode != old.theme_mode
            || cfg.bg_color != old.bg_color
            || cfg.accent_color != old.accent_color
        {
            shared.sync_theme.store(true, Ordering::Relaxed);
        }
        if cfg.fonts != old.fonts {
            shared.sync_fonts.store(true, Ordering::Relaxed);
        }
        if cfg.buzzer_enabled != old.buzzer_enabled {
            shared.sync_buzzer.store(true, Ordering::Relaxed);
        }
        if cfg.joystick != old.joystick {
            shared.sync_joystick.store(true, Ordering::Relaxed);
        }
        if cfg.tab_order != old.tab_order {
            shared.sync_tabs.store(true, Ordering::Relaxed);
        }
    }
    Ok(())
}

#[tauri::command]
fn get_state(shared: State<Arc<SharedApp>>) -> LiveState {
    let mut st = shared.state.lock().unwrap().clone();
    st.yt_bridge_connected = shared.yt_bridge.is_connected();
    st
}

#[tauri::command]
fn get_logs(shared: State<Arc<SharedApp>>) -> Vec<String> {
    shared.logs.lock().unwrap().iter().cloned().collect()
}

#[tauri::command]
fn clear_logs(shared: State<Arc<SharedApp>>) {
    shared.logs.lock().unwrap().clear();
}

#[tauri::command]
fn list_serial_ports() -> Vec<String> {
    let mut ports: Vec<String> = serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.port_name)
        .collect();
    ports.sort();
    ports
}

#[tauri::command]
fn list_installed_apps() -> Vec<InstalledApp> {
    win_actions::list_installed_apps()
}

#[tauri::command]
async fn browse_app_file() -> Option<String> {
    tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Choose Application or Shortcut")
            .add_filter("Applications", &["exe", "lnk", "bat", "cmd"])
            .pick_file()
            .map(|p| p.to_string_lossy().to_string())
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
fn reconnect_serial(port: Option<String>, app: AppHandle, shared: State<Arc<SharedApp>>) -> Result<(), String> {
    if let Some(aborted) = shared.gif_upload.lock().unwrap().take() {
        let _ = app.emit("marco-gif-progress", GifProgressEvent {
            name: aborted.name,
            pct: 0,
            done: true,
            error: Some("Upload cancelled on reconnect.".into()),
        });
    }
    if let Some(p) = port {
        let mut cfg = shared.config.lock().unwrap();
        cfg.port = p;
        config::save_config(&cfg)?;
    }
    shared.reconnect_requested.store(true, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
fn test_macro(slot: MacroSlot, app: AppHandle, shared: State<Arc<SharedApp>>) -> String {
    let allow_yt = shared.config.lock().unwrap().youtube_focus_fallback;
    let is_media = slot.kind.eq_ignore_ascii_case("media");
    let (msg, vol_opt) = run_macro_slot(&shared, &slot, allow_yt);
    let prefix = if slot.slot == 0 {
        "Test Knob Press".to_string()
    } else {
        format!("Test Slot #{}", slot.slot)
    };
    shared.push_log(&app, format!("{}: {}", prefix, msg));
    if is_media {
        shared.fast_media_sync.store(true, Ordering::Relaxed);
        if let Some(pkt) = build_mute_state_packet(&slot.value) {
            shared.queue_json(pkt);
        }
    }
    if let Some(v) = vol_opt {
        shared.queue_json(format!("{}\n", json!({"vol_toast": v})));
    }
    msg
}

#[tauri::command]
fn set_volume_from_ui(vol: i32, app: AppHandle, shared: State<Arc<SharedApp>>) -> i32 {
    let applied = win_actions::set_master_volume(vol);
    shared.queue_json(format!("{}\n", json!({"vol_toast": applied})));
    let mut st = shared.state.lock().unwrap();
    st.vol = applied;
    let _ = app.emit("marco-state", st.clone());
    applied
}

#[tauri::command]
fn get_auto_start() -> bool {
    config::get_auto_start()
}

#[tauri::command]
fn set_auto_start(enabled: bool) -> Result<(), String> {
    config::set_auto_start(enabled)
}

#[tauri::command]
fn show_main_window(app: AppHandle) {
    let start_min = std::env::args().any(|a| a == "--minimized");
    if !start_min {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.show();
            let _ = win.set_focus();
        }
    }
}

#[tauri::command]
fn media_control(action: String, app: AppHandle, shared: State<Arc<SharedApp>>) -> String {
    let allow_yt = shared.config.lock().unwrap().youtube_focus_fallback;
    let (msg, vol_opt) = dispatch_media(&shared, &action, allow_yt);
    shared.push_log(&app, format!("UI Media: {}", msg));
    shared.fast_media_sync.store(true, Ordering::Relaxed);
    if let Some(pkt) = build_mute_state_packet(&action) {
        shared.queue_json(pkt);
    }
    if let Some(v) = vol_opt {
        shared.queue_json(format!("{}\n", json!({"vol_toast": v})));
    }
    msg
}

#[tauri::command]
fn boop_marco(shared: State<Arc<SharedApp>>) {
    shared.queue_json("{\"cmd\":\"BOOP\"}\n".into());
}

#[tauri::command]
async fn pick_and_upload_gif(
    fill_screen: Option<bool>,
    single_gif: Option<bool>,
    app: AppHandle,
    shared: State<'_, Arc<SharedApp>>,
) -> Result<String, String> {
    let fill = fill_screen.unwrap_or(true);
    let single = single_gif.unwrap_or(false);

    let (is_conn, fs_used, fs_total, existing_list) = {
        let st = shared.state.lock().unwrap();
        (st.connected, st.fs_used, st.fs_total, st.gif_list.clone())
    };
    if !is_conn {
        return Err("Connect Marco (USB or Wi-Fi) first before uploading a GIF.".into());
    }
    if shared.gif_upload.lock().unwrap().is_some() {
        return Err("Another GIF upload is already in progress. Cancel it first.".into());
    }

    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Choose an Animated GIF for Marco")
            .add_filter("Animated GIF", &["gif"])
            .pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(path) = picked else {
        return Ok("Cancelled".into());
    };

    let shared_bg = Arc::clone(&shared);
    let app_bg = app.clone();
    shared_bg.push_log(&app_bg, format!("Optimizing GIF: {}...", path.display()));

    let opts = gif_opt::GifOptOptions {
        fill_screen: fill,
        single_gif_mode: single,
    };
    let opt = tauri::async_runtime::spawn_blocking(move || gif_opt::optimize_gif(&path, opts))
        .await
        .map_err(|e| e.to_string())??;

    // Pre-upload LittleFS free-space check (Single GIF mode auto-clears old GIFs to use full flash!)
    if fs_total > 0 {
        if single {
            if opt.bytes.len() + 64_000 > fs_total as usize {
                return Err(format!(
                    "GIF ({} KB) exceeds Marco's total LittleFS storage ({} KB).",
                    (opt.bytes.len() + 1023) / 1024,
                    fs_total / 1024
                ));
            }
            if !existing_list.is_empty() {
                shared_bg.push_log(&app_bg, "Single GIF mode: clearing old GIFs to use full flash...".into());
                shared_bg.queue_json("{\"gif_clear\":true}\n".into());
                // Give ESP32 a moment to format LittleFS cleanly before starting upload
                tauri::async_runtime::spawn_blocking(|| thread::sleep(Duration::from_millis(900)))
                    .await
                    .ok();
            }
        } else {
            let replacing_existing = existing_list.iter().any(|n| n == &opt.name);
            let free_bytes = fs_total.saturating_sub(fs_used) as usize;
            if !replacing_existing && opt.bytes.len() + 48_000 > free_bytes {
                return Err(format!(
                    "Not enough space on Marco flash! Needs {} KB, only {} KB free — delete an old GIF first or switch to Single GIF mode.",
                    (opt.bytes.len() + 1023) / 1024,
                    free_bytes / 1024
                ));
            }
        }
    }

    let kb = (opt.bytes.len() + 1023) / 1024;
    let disp_w = if opt.upscaled_2x { opt.width * 2 } else { opt.width };
    let disp_h = if opt.upscaled_2x { opt.height * 2 } else { opt.height };
    let summary = format!(
        "Uploading {} ({}×{} full-screen, {} frames, {} KB)...",
        opt.name, disp_w, disp_h, opt.frames, kb
    );
    shared_bg.push_log(&app_bg, summary.clone());

    *shared_bg.gif_upload.lock().unwrap() = Some(GifUploadJob {
        name: opt.name,
        bytes: opt.bytes,
        started: false,
        next_chunk: 0,
        waiting_ack: None,
        last_tx: Instant::now(),
    });
    Ok(summary)
}

#[tauri::command]
fn cancel_gif_upload(app: AppHandle, shared: State<Arc<SharedApp>>) {
    if let Some(aborted) = shared.gif_upload.lock().unwrap().take() {
        shared.queue_json("{\"gif_abort\":true}\n".into());
        shared.push_log(&app, format!("Cancelled GIF upload: {}", aborted.name));
        let _ = app.emit("marco-gif-progress", GifProgressEvent {
            name: aborted.name,
            pct: 0,
            done: true,
            error: Some("Upload cancelled.".into()),
        });
    }
}

#[tauri::command]
fn select_gif(name: String, shared: State<Arc<SharedApp>>) {
    shared.queue_json(format!("{}\n", json!({ "gif_sel": name })));
}

#[tauri::command]
fn delete_gif(name: String, shared: State<Arc<SharedApp>>) {
    shared.queue_json(format!("{}\n", json!({ "gif_del": name })));
}

#[tauri::command]
fn reset_gif_storage(app: AppHandle, shared: State<Arc<SharedApp>>) {
    shared.gif_upload.lock().unwrap().take();
    shared.queue_json("{\"gif_clear\":true}\n".into());
    shared.push_log(&app, "Formatting Marco LittleFS GIF storage...".into());
}

#[tauri::command]
fn refresh_gifs(shared: State<Arc<SharedApp>>) {
    shared.queue_json("{\"gif_ls\":true}\n".into());
}

#[tauri::command]
async fn pick_and_start_ota(app: AppHandle, shared: State<'_, Arc<SharedApp>>) -> Result<String, String> {
    let (is_conn, transport) = {
        let st = shared.state.lock().unwrap();
        (st.connected, st.transport.clone())
    };
    if !is_conn {
        return Err("Connect Marco (USB or Wi-Fi) first before flashing firmware.".into());
    }
    if shared.ota_upload.lock().unwrap().is_some() {
        return Err("A firmware update is already in progress.".into());
    }
    if shared.gif_upload.lock().unwrap().is_some() {
        return Err("Wait for the active GIF upload to finish or cancel it first.".into());
    }

    let picked = tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Select Marco Firmware Binary (marco_v1.ino.bin)")
            .add_filter("ESP32 Firmware (.bin)", &["bin"])
            .pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(path) = picked else {
        return Ok("Cancelled".into());
    };

    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("firmware.bin")
        .to_string();
    let lower = name.to_lowercase();
    if lower.contains("merged") || lower.contains("bootloader") || lower.contains("partitions") {
        return Err(
            "Wrong binary selected! Pick `marco_v1.ino.bin` (the ~500 KB app binary), NOT `.merged.bin`, `bootloader.bin`, or `partitions.bin`."
                .into(),
        );
    }

    let bytes = std::fs::read(&path).map_err(|e| format!("Failed to read firmware file: {}", e))?;
    if bytes.len() < 100_000 || bytes.len() > 1_280_000 {
        return Err(format!(
            "Invalid firmware size ({} KB). Expected ~450–1250 KB app image (`marco_v1.ino.bin`).",
            bytes.len() / 1024
        ));
    }
    if bytes[0] != 0xE9 {
        return Err(
            "File does not start with ESP32 app magic byte (0xE9). Make sure you picked `marco_v1.ino.bin`!"
                .into(),
        );
    }

    let crc = crc32_bytes(&bytes);
    let kb = (bytes.len() + 1023) / 1024;
    shared.push_log(
        &app,
        format!("Starting hands-free USB OTA: {} ({} KB, CRC32={:08X})...", name, kb, crc),
    );

    *shared.ota_upload.lock().unwrap() = Some(OtaUploadJob {
        name: name.clone(),
        bytes,
        crc32: crc,
        started: false,
        next_chunk: 0,
        waiting_ack: None,
        waiting_done: false,
        last_tx: Instant::now(),
    });

    let via = if transport == "wifi" { "Wi-Fi" } else { "USB" };
    Ok(format!("Flashing {} ({} KB) over {} — zero BOOT+RST needed!", name, kb, via))
}

#[tauri::command]
fn pair_marco_wifi(
    ssid: String,
    password: String,
    app: AppHandle,
    shared: State<Arc<SharedApp>>,
) -> Result<String, String> {
    let ssid_trim = ssid.trim().to_string();
    if ssid_trim.is_empty() {
        return Err("Enter your 2.4 GHz Wi-Fi network name (SSID).".into());
    }
    if !shared.state.lock().unwrap().connected {
        return Err("Connect Marco (via USB first, or an already-paired Wi-Fi) to add a Wi-Fi network.".into());
    }

    let token = {
        let mut cfg = shared.config.lock().unwrap();
        if cfg.wifi.pair_token.is_empty() {
            cfg.wifi.pair_token = generate_pair_token();
        }
        cfg.wifi.paired = true;
        config::save_config(&cfg)?;
        cfg.wifi.pair_token.clone()
    };

    let pc_name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "MarcoPC".into());
    let pkt = format!(
        "{}\n",
        json!({
            "wifi_pair": {
                "ssid": ssid_trim,
                "pass": password,
                "token": token,
                "pc": pc_name
            }
        })
    );
    shared.queue_json(pkt);
    shared.push_log(&app, format!("Sent Wi-Fi pairing credentials for '{}' to Marco...", ssid_trim));
    Ok(format!("Pairing '{}' to this PC — Marco is connecting to Wi-Fi...", ssid_trim))
}

#[tauri::command]
fn remove_marco_wifi(ssid: String, app: AppHandle, shared: State<Arc<SharedApp>>) -> Result<(), String> {
    if !shared.state.lock().unwrap().connected {
        return Err("Connect Marco first to remove a saved Wi-Fi network.".into());
    }
    shared.queue_json(format!("{}\n", json!({ "wifi_del": ssid })));
    shared.push_log(&app, format!("Removed saved Wi-Fi '{}' from Marco.", ssid));
    Ok(())
}

#[tauri::command]
fn unpair_marco_wifi(app: AppHandle, shared: State<Arc<SharedApp>>) -> Result<(), String> {
    if shared.state.lock().unwrap().connected {
        shared.queue_json("{\"wifi_unpair\":true}\n".into());
    }
    {
        let mut cfg = shared.config.lock().unwrap();
        cfg.wifi.paired = false;
        cfg.wifi.pair_token.clear();
        cfg.wifi.device_ip.clear();
        cfg.wifi.device_id.clear();
        config::save_config(&cfg)?;
    }
    {
        let mut st = shared.state.lock().unwrap();
        st.wifi_paired = false;
        st.wifi_ip.clear();
        st.wifi_ssid.clear();
        st.wifi_rssi = 0;
        st.wifi_ssids.clear();
        let _ = app.emit("marco-state", st.clone());
    }
    shared.push_log(&app, "Unpaired Marco Wi-Fi & cleared saved networks.".into());
    Ok(())
}

#[tauri::command]
fn refresh_wifi_info(shared: State<Arc<SharedApp>>) {
    shared.queue_json("{\"wifi_info\":true}\n".into());
}

#[tauri::command]
fn cancel_ota_upload(app: AppHandle, shared: State<Arc<SharedApp>>) {
    if let Some(aborted) = shared.ota_upload.lock().unwrap().take() {
        shared.queue_json("{\"ota_abort\":true}\n".into());
        shared.push_log(&app, format!("Cancelled USB OTA: {}", aborted.name));
        let _ = app.emit("marco-ota-progress", OtaProgressEvent {
            name: aborted.name,
            pct: 0,
            status: "Cancelled".into(),
            done: true,
            error: Some("Firmware update cancelled.".into()),
        });
    }
}

#[tauri::command]
fn open_extension_folder(app: AppHandle) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    use std::path::PathBuf;
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(res) = app.path().resource_dir() {
        candidates.push(res.join("resources").join("youtube-bridge"));
        candidates.push(res.join("youtube-bridge"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("resources").join("youtube-bridge"));
            candidates.push(dir.join("youtube-bridge"));
        }
    }
    candidates.push(PathBuf::from("resources/youtube-bridge"));
    candidates.push(PathBuf::from("src-tauri/resources/youtube-bridge"));

    let folder = candidates
        .into_iter()
        .find(|p| p.join("manifest.json").exists())
        .ok_or_else(|| "Extension folder not found in installation directory.".to_string())?;

    let path_str = folder.to_string_lossy().to_string();
    // Use raw_arg so Windows explorer.exe properly handles spaces in "Marco Companion"
    // and highlights the `youtube-bridge` folder itself instead of falling back to Documents!
    let _ = std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path_str))
        .spawn();
    Ok(path_str)
}

#[tauri::command]
async fn install_pawnio_driver(app: AppHandle, shared: State<'_, Arc<SharedApp>>) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let shared_bg = Arc::clone(&shared);
    let app_bg = app.clone();
    shared_bg.push_log(&app_bg, "Downloading official Microsoft-signed PawnIO sensor driver...".into());

    tauri::async_runtime::spawn_blocking(move || {
        let script = r#"
$ErrorActionPreference = 'Stop'
$url = 'https://github.com/namazso/PawnIO.Setup/releases/latest/download/PawnIO_setup.exe'
$out = Join-Path $env:TEMP 'PawnIO_setup.exe'
Invoke-WebRequest -Uri $url -OutFile $out -UseBasicParsing
$p = Start-Process -FilePath $out -ArgumentList '-install -silent' -Wait -PassThru -WindowStyle Hidden
if ($p.ExitCode -ne 0) { throw "PawnIO setup exited with code $($p.ExitCode)" }
"#;
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to start installer: {}", e))?;

        if out.status.success() || sensors::is_pawnio_installed() {
            shared_bg.push_log(&app_bg, "PawnIO driver installed! Live CPU °C will appear in ~2s.".into());
            let mut st = shared_bg.state.lock().unwrap();
            st.pawnio_installed = true;
            let _ = app_bg.emit("marco-state", st.clone());
            Ok("PawnIO sensor driver installed! Live CPU °C is active.".into())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            shared_bg.push_log(&app_bg, format!("PawnIO install failed: {}", err));
            Err(if err.is_empty() { "PawnIO install failed.".into() } else { err })
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

fn ensure_single_instance() -> Option<windows::Win32::Foundation::HANDLE> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    let mutex_name: Vec<u16> = "Global\\MarcoCompanionSingleInstance_v1"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let Ok(handle) = CreateMutexW(None, false, PCWSTR(mutex_name.as_ptr())) else {
            return None;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let win_title: Vec<u16> = "Marco — Smart Deck Companion"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            if let Ok(hwnd) = FindWindowW(None, PCWSTR(win_title.as_ptr())) {
                if !hwnd.0.is_null() {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
            return None;
        }
        Some(handle)
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Feedback #1: Enforce Single Instance — never spawn multiple Marcos in Tray/Taskbar!
    let Some(_instance_mutex) = ensure_single_instance() else {
        return;
    };

    let initial_cfg = config::load_config();
    let shared = Arc::new(SharedApp {
        config: Mutex::new(initial_cfg),
        state: Mutex::new(LiveState::default()),
        logs: Mutex::new(VecDeque::with_capacity(128)),
        pending_tx: Mutex::new(VecDeque::new()),
        gif_upload: Mutex::new(None),
        ota_upload: Mutex::new(None),
        discovered_marco: Mutex::new(None),
        yt_bridge: yt_bridge::YtBridge::start(),
        sync_macros: AtomicBool::new(false),
        sync_theme: AtomicBool::new(false),
        sync_buzzer: AtomicBool::new(false),
        sync_joystick: AtomicBool::new(false),
        sync_fonts: AtomicBool::new(false),
        sync_tabs: AtomicBool::new(false),
        sync_bambu: AtomicBool::new(false),
        bambu_reconnect: AtomicBool::new(false),
        fast_media_sync: AtomicBool::new(false),
        reconnect_requested: AtomicBool::new(false),
        shutdown_requested: AtomicBool::new(false),
    });

    let shared_setup = Arc::clone(&shared);
    let shared_close = Arc::clone(&shared);

    tauri::Builder::default()
        .manage(shared)
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            get_state,
            get_logs,
            clear_logs,
            list_serial_ports,
            list_installed_apps,
            browse_app_file,
            reconnect_serial,
            test_macro,
            set_volume_from_ui,
            get_auto_start,
            set_auto_start,
            show_main_window,
            media_control,
            boop_marco,
            pick_and_upload_gif,
            cancel_gif_upload,
            select_gif,
            delete_gif,
            reset_gif_storage,
            refresh_gifs,
            pick_and_start_ota,
            cancel_ota_upload,
            pair_marco_wifi,
            remove_marco_wifi,
            unpair_marco_wifi,
            refresh_wifi_info,
            open_extension_folder,
            install_pawnio_driver,
            bambu_cloud_login,
            bambu_cloud_verify,
            bambu_cloud_logout,
            bambu_cloud_web_login,
            bambu_cloud_token_login
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            if let Some(msg) = config::migrate_auto_start_if_needed() {
                shared_setup.push_log(&handle, msg);
            }
            start_udp_discovery_listener(Arc::clone(&shared_setup));
            bambu::start_bambu_worker(Arc::clone(&shared_setup), handle.clone());
            start_serial_worker(Arc::clone(&shared_setup), handle.clone());

            // Part A Fix #5: Explicitly push 48x48 ICON_BIG + 16x16 ICON_SMALL via Win32 WM_SETICON
            // AND flush Explorer's icon cache via SHChangeNotify so Windows 11 Taskbar shows Marco's eyes!
            if let Some(win) = app.get_webview_window("main") {
                if let Some(ic) = app.default_window_icon() {
                    let _ = win.set_icon(ic.clone());
                }
                if let Ok(hwnd_raw) = win.hwnd() {
                    use std::path::PathBuf;
                    use windows::core::PCWSTR;
                    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
                    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
                    use windows::Win32::UI::WindowsAndMessaging::{
                        LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_LOADFROMFILE, WM_SETICON,
                    };

                    let mut ico_candidates: Vec<PathBuf> = Vec::new();
                    if let Ok(res) = app.path().resource_dir() {
                        ico_candidates.push(res.join("icons").join("icon.ico"));
                        ico_candidates.push(res.join("icon.ico"));
                    }
                    if let Ok(exe) = std::env::current_exe() {
                        if let Some(dir) = exe.parent() {
                            ico_candidates.push(dir.join("icons").join("icon.ico"));
                            ico_candidates.push(dir.join("icon.ico"));
                        }
                    }
                    ico_candidates.push(PathBuf::from("icons/icon.ico"));

                    if let Some(ico_path) = ico_candidates.into_iter().find(|p| p.exists()) {
                        let wide: Vec<u16> = ico_path
                            .to_string_lossy()
                            .encode_utf16()
                            .chain(std::iter::once(0))
                            .collect();
                        unsafe {
                            let hwnd = HWND(hwnd_raw.0);
                            if let Ok(hbig) = LoadImageW(None, PCWSTR(wide.as_ptr()), IMAGE_ICON, 48, 48, LR_LOADFROMFILE) {
                                let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(hbig.0 as isize));
                            }
                            if let Ok(hsmall) = LoadImageW(None, PCWSTR(wide.as_ptr()), IMAGE_ICON, 16, 16, LR_LOADFROMFILE) {
                                let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_SMALL as usize), LPARAM(hsmall.0 as isize));
                            }
                            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
                        }
                    }
                }
            }

            let start_min = std::env::args().any(|a| a == "--minimized");
            if start_min {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }

            let open_item = MenuItem::with_id(app, "open", "Open Marco Companion", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit & Disconnect Marco", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &quit_item])?;

            let shared_tray = Arc::clone(&shared_setup);
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Marco — Smart Deck Companion")
                .menu(&menu)
                .on_menu_event(move |app_h, event| match event.id.as_ref() {
                    "open" => {
                        if let Some(win) = app_h.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                    "quit" => {
                        shared_tray.shutdown_requested.store(true, Ordering::Relaxed);
                        {
                            use std::os::windows::process::CommandExt;
                            let _ = std::process::Command::new("taskkill")
                                .args(["/F", "/IM", "marco-sensor-helper.exe"])
                                .creation_flags(0x08000000)
                                .output();
                        }
                        thread::sleep(Duration::from_millis(220));
                        app_h.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(win) = tray.app_handle().get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    }
                })
                .build(app)?;

            Ok(())
        })
        .on_window_event(move |window, event| {
            if window.label() != "main" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let min_to_tray = shared_close
                    .config
                    .lock()
                    .map(|c| c.minimize_to_tray)
                    .unwrap_or(true);
                if min_to_tray {
                    api.prevent_close();
                    let win_clone = window.clone();
                    let _ = window.app_handle().run_on_main_thread(move || {
                        if win_clone.hide().is_err() || win_clone.is_visible().unwrap_or(false) {
                            if let Ok(hwnd_raw) = win_clone.hwnd() {
                                use windows::Win32::Foundation::HWND;
                                use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
                                unsafe {
                                    let _ = ShowWindow(HWND(hwnd_raw.0), SW_HIDE);
                                }
                            }
                        }
                    });
                } else {
                    api.prevent_close();
                    shared_close.shutdown_requested.store(true, Ordering::Relaxed);
                    let app_h = window.app_handle().clone();
                    thread::spawn(move || {
                        {
                            use std::os::windows::process::CommandExt;
                            let _ = std::process::Command::new("taskkill")
                                .args(["/F", "/IM", "marco-sensor-helper.exe"])
                                .creation_flags(0x08000000)
                                .output();
                        }
                        thread::sleep(Duration::from_millis(200));
                        app_h.exit(0);
                    });
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Marco Companion");
}
