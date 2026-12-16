use base64::Engine;
use rumqttc::{Client, Event, Incoming, MqttOptions, QoS, TlsConfiguration, Transport};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, Error as TlsError, RootCertStore, SignatureScheme};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Url, WebviewUrl, WebviewWindowBuilder};

use crate::config::{self, MarcoConfig};
use crate::SharedApp;

const BAMBU_UA: &str = "bambu_network_agent/01.09.05.01";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BambuState {
    pub connected: bool,
    pub active: bool,
    pub state: String, // IDLE | PREPARE | RUNNING | PAUSE | FINISH | FAILED
    pub pct: i32,
    pub eta_min: i32,
    pub layer: i32,
    pub total_layers: i32,
    pub job: String,
    pub nozzle: i32,
    pub nozzle_tgt: i32,
    pub bed: i32,
    pub bed_tgt: i32,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BambuDevice {
    pub dev_id: String,
    pub name: String,
    pub model: String,
    pub online: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BambuLoginResult {
    pub status: String, // "ok" | "verify_code" | "tfa"
    pub message: String,
    pub devices: Vec<BambuDevice>,
    pub config: Option<MarcoConfig>,
}

/// Accepts Bambu Lab A1's local LAN self-signed TLS certificate on port 8883.
#[derive(Debug)]
struct LanNoCertVerifier;

impl ServerCertVerifier for LanNoCertVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![
            SignatureScheme::RSA_PKCS1_SHA256,
            SignatureScheme::RSA_PKCS1_SHA384,
            SignatureScheme::RSA_PKCS1_SHA512,
            SignatureScheme::ECDSA_NISTP256_SHA256,
            SignatureScheme::ECDSA_NISTP384_SHA384,
            SignatureScheme::ECDSA_NISTP521_SHA512,
            SignatureScheme::RSA_PSS_SHA256,
            SignatureScheme::RSA_PSS_SHA384,
            SignatureScheme::RSA_PSS_SHA512,
            SignatureScheme::ED25519,
        ]
    }
}

fn build_lan_tls_config() -> Arc<ClientConfig> {
    let cfg = ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(LanNoCertVerifier))
        .with_no_client_auth();
    Arc::new(cfg)
}

fn build_cloud_tls_config() -> Arc<ClientConfig> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let cfg = ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    Arc::new(cfg)
}

fn api_base(region: &str) -> &'static str {
    if region.eq_ignore_ascii_case("cn") {
        "https://api.bambulab.cn"
    } else {
        "https://api.bambulab.com"
    }
}

fn mqtt_host(region: &str) -> &'static str {
    if region.eq_ignore_ascii_case("cn") {
        "cn.mqtt.bambulab.com"
    } else {
        "us.mqtt.bambulab.com"
    }
}

fn http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .user_agent(BAMBU_UA)
        .build()
}

fn parse_ureq_response(res: Result<ureq::Response, ureq::Error>) -> Result<Value, String> {
    match res {
        Ok(resp) => resp
            .into_json::<Value>()
            .map_err(|e| format!("Invalid response JSON: {}", e)),
        Err(ureq::Error::Status(code, resp)) => {
            let body = resp.into_string().unwrap_or_default();
            if let Ok(val) = serde_json::from_str::<Value>(&body) {
                if let Some(msg) = val
                    .get("message")
                    .or_else(|| val.get("error"))
                    .and_then(|v| v.as_str())
                {
                    if !msg.is_empty() {
                        return Err(format!("Bambu Cloud ({}): {}", code, msg));
                    }
                }
            }
            Err(format!("Bambu Cloud HTTP {}", code))
        }
        Err(ureq::Error::Transport(t)) => Err(format!("Network error: {}", t)),
    }
}

fn extract_uid_from_jwt(token: &str) -> Option<String> {
    let payload_b64 = token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload_b64)
        .ok()?;
    let val: Value = serde_json::from_slice(&bytes).ok()?;
    if let Some(u) = val.get("uid").and_then(|v| v.as_str()) {
        return Some(u.trim_start_matches("u_").to_string());
    }
    if let Some(u) = val.get("uid").and_then(|v| v.as_i64()) {
        return Some(u.to_string());
    }
    if let Some(u) = val.get("username").and_then(|v| v.as_str()) {
        let stripped = u.trim_start_matches("u_");
        if !stripped.is_empty() {
            return Some(stripped.to_string());
        }
    }
    None
}

fn fetch_cloud_profile(
    agent: &ureq::Agent,
    region: &str,
    token: &str,
) -> Result<(String, String), String> {
    let url = format!("{}/v1/design-user-service/my/preference", api_base(region));
    if let Ok(val) = parse_ureq_response(
        agent
            .get(&url)
            .set("Authorization", &format!("Bearer {}", token))
            .set("Accept", "application/json")
            .call(),
    ) {
        let uid_opt = val
            .get("uid")
            .and_then(|v| v.as_i64())
            .map(|n| n.to_string())
            .or_else(|| {
                val.get("uid")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.trim_start_matches("u_").to_string())
            });
        let label = val
            .get("name")
            .or_else(|| val.get("handle"))
            .or_else(|| val.get("email"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if let Some(uid) = uid_opt {
            return Ok((uid, label));
        }
    }
    let uid = extract_uid_from_jwt(token)
        .ok_or_else(|| "Could not determine Bambu Cloud user ID.".to_string())?;
    Ok((uid, String::new()))
}

fn fetch_cloud_devices(
    agent: &ureq::Agent,
    region: &str,
    token: &str,
) -> Result<Vec<BambuDevice>, String> {
    let url = format!("{}/v1/iot-service/api/user/bind", api_base(region));
    let val = parse_ureq_response(
        agent
            .get(&url)
            .set("Authorization", &format!("Bearer {}", token))
            .set("Accept", "application/json")
            .call(),
    )?;
    let arr = val
        .get("devices")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let devices = arr
        .into_iter()
        .filter_map(|d| {
            let dev_id = d.get("dev_id")?.as_str()?.trim().to_string();
            if dev_id.is_empty() {
                return None;
            }
            let name = d
                .get("name")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Bambu Lab Printer")
                .to_string();
            let model = d
                .get("dev_model_name")
                .or_else(|| d.get("dev_product_name"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let online = d.get("online").and_then(|v| v.as_bool()).unwrap_or(false);
            Some(BambuDevice {
                dev_id,
                name,
                model,
                online,
            })
        })
        .collect();
    Ok(devices)
}

fn extract_exp_from_jwt(token: &str) -> Option<i64> {
    let payload_b64 = token.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload_b64)
        .ok()?;
    let val: Value = serde_json::from_slice(&bytes).ok()?;
    val.get("exp").and_then(|v| v.as_i64())
}

fn finish_cloud_login(
    shared: &Arc<SharedApp>,
    email: &str,
    region: &str,
    token: &str,
    cookie_exp: Option<i64>,
) -> Result<BambuLoginResult, String> {
    let agent = http_agent();
    let (uid, profile_label) = fetch_cloud_profile(&agent, region, token)?;
    let devices = fetch_cloud_devices(&agent, region, token)?;

    let now_secs = chrono::Utc::now().timestamp();
    let resolved_exp = cookie_exp
        .filter(|&e| e > now_secs)
        .or_else(|| extract_exp_from_jwt(token).filter(|&e| e > now_secs))
        .unwrap_or(now_secs + 90 * 24 * 60 * 60);

    let mut cfg = shared.config.lock().unwrap().clone();
    cfg.bambu.mode = "cloud".to_string();
    cfg.bambu.region = if region.eq_ignore_ascii_case("cn") {
        "cn".to_string()
    } else {
        "us".to_string()
    };
    let display_account = if !email.trim().is_empty() {
        email.trim().to_string()
    } else if !profile_label.is_empty() {
        profile_label
    } else {
        format!("u_{}", uid)
    };
    cfg.bambu.cloud_email = display_account;
    cfg.bambu.cloud_uid = uid;
    cfg.bambu.cloud_token = token.to_string();
    cfg.bambu.cloud_token_exp = resolved_exp;
    cfg.bambu.enabled = true;

    // Pick existing matching device if still bound, otherwise prefer online printer or first printer
    let chosen = devices
        .iter()
        .find(|d| d.dev_id == cfg.bambu.serial)
        .or_else(|| devices.iter().find(|d| d.online))
        .or_else(|| devices.first());

    if let Some(dev) = chosen {
        cfg.bambu.serial = dev.dev_id.clone();
        cfg.bambu.device_name = dev.name.clone();
    }

    config::save_config(&cfg)?;
    *shared.config.lock().unwrap() = cfg.clone();
    shared.bambu_reconnect.store(true, Ordering::Relaxed);

    let msg = if let Some(dev) = chosen {
        format!("Signed in! Found {} ({}).", dev.name, dev.dev_id)
    } else {
        "Signed in, but no printers were found on this Bambu account.".to_string()
    };

    Ok(BambuLoginResult {
        status: "ok".to_string(),
        message: msg,
        devices,
        config: Some(cfg),
    })
}

pub fn cloud_login(
    shared: &Arc<SharedApp>,
    email: String,
    password: String,
    region: String,
) -> Result<BambuLoginResult, String> {
    let email_t = email.trim().to_string();
    if email_t.is_empty() || password.is_empty() {
        return Err("Enter your Bambu Lab email and password.".to_string());
    }
    let agent = http_agent();
    let login_url = format!("{}/v1/user-service/user/login", api_base(&region));
    let val = parse_ureq_response(
        agent
            .post(&login_url)
            .set("Accept", "application/json")
            .send_json(json!({
                "account": email_t,
                "password": password,
                "apiError": ""
            })),
    )?;

    if let Some(tok) = val
        .get("accessToken")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        return finish_cloud_login(shared, &email_t, &region, tok, None);
    }

    let login_type = val.get("loginType").and_then(|v| v.as_str()).unwrap_or("");
    if login_type.eq_ignore_ascii_case("verifyCode") {
        let code_url = format!("{}/v1/user-service/user/sendemail/code", api_base(&region));
        let _ = parse_ureq_response(
            agent
                .post(&code_url)
                .set("Accept", "application/json")
                .send_json(json!({
                    "email": email_t,
                    "type": "codeLogin"
                })),
        )?;
        return Ok(BambuLoginResult {
            status: "verify_code".to_string(),
            message: format!("Verification code sent to {}. Enter the 6-digit code below.", email_t),
            devices: Vec::new(),
            config: None,
        });
    }

    if login_type.eq_ignore_ascii_case("tfa") {
        return Ok(BambuLoginResult {
            status: "tfa".to_string(),
            message: "This Bambu account uses authenticator-app 2FA. Enter your 6-digit authenticator code or verify via email.".to_string(),
            devices: Vec::new(),
            config: None,
        });
    }

    let err_msg = val
        .get("message")
        .or_else(|| val.get("error"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Login failed. Check your email and password.");
    Err(err_msg.to_string())
}

pub fn cloud_verify(
    shared: &Arc<SharedApp>,
    email: String,
    code: String,
    region: String,
) -> Result<BambuLoginResult, String> {
    let email_t = email.trim().to_string();
    let code_t = code.trim().to_string();
    if email_t.is_empty() || code_t.is_empty() {
        return Err("Enter the 6-digit verification code from your email.".to_string());
    }
    let agent = http_agent();
    let login_url = format!("{}/v1/user-service/user/login", api_base(&region));
    let val = parse_ureq_response(
        agent
            .post(&login_url)
            .set("Accept", "application/json")
            .send_json(json!({
                "account": email_t,
                "code": code_t
            })),
    )?;

    if let Some(tok) = val
        .get("accessToken")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        return finish_cloud_login(shared, &email_t, &region, tok, None);
    }

    let err_msg = val
        .get("message")
        .or_else(|| val.get("error"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Verification failed. Double-check the 6-digit code.");
    Err(err_msg.to_string())
}

pub fn cloud_token_login(
    shared: &Arc<SharedApp>,
    token: String,
    region: String,
) -> Result<BambuLoginResult, String> {
    let tok = token.trim().to_string();
    if tok.len() < 20 {
        return Err("Paste a valid Bambu Lab token cookie value.".to_string());
    }
    finish_cloud_login(shared, "", &region, &tok, None)
}

pub fn cloud_web_login(
    app: &AppHandle,
    shared: &Arc<SharedApp>,
    region: String,
) -> Result<BambuLoginResult, String> {
    let is_cn = region.eq_ignore_ascii_case("cn");
    let sign_in_str = if is_cn {
        "https://bambulab.cn/zh-cn/sign-in"
    } else {
        "https://bambulab.com/en/sign-in"
    };
    let sign_in_url = Url::parse(sign_in_str).map_err(|e| e.to_string())?;

    let cookie_urls: Vec<Url> = if is_cn {
        vec![
            Url::parse("https://bambulab.cn").unwrap(),
            Url::parse("https://api.bambulab.cn").unwrap(),
            Url::parse("https://makerworld.com.cn").unwrap(),
        ]
    } else {
        vec![
            Url::parse("https://bambulab.com").unwrap(),
            Url::parse("https://api.bambulab.com").unwrap(),
            Url::parse("https://makerworld.com").unwrap(),
        ]
    };

    if let Some(existing) = app.get_webview_window("bambu-login") {
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = existing.set_focus();
    } else {
        WebviewWindowBuilder::new(app, "bambu-login", WebviewUrl::External(sign_in_url))
            .title("Sign in to Bambu Lab")
            .inner_size(520.0, 740.0)
            .center()
            .build()
            .map_err(|e| format!("Failed to open sign-in window: {}", e))?;
    }

    let deadline = Instant::now() + Duration::from_secs(300);
    let mut rejected: HashSet<String> = HashSet::new();

    while Instant::now() < deadline {
        if shared.shutdown_requested.load(Ordering::Relaxed) {
            return Err("App is shutting down.".to_string());
        }

        let Some(win) = app.get_webview_window("bambu-login") else {
            return Err("Sign-in cancelled.".to_string());
        };

        let mut found_token: Option<(String, Option<i64>)> = None;
        for u in &cookie_urls {
            let poll = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                win.cookies_for_url(u.clone())
            }));
            let Ok(res) = poll else {
                return Err("Sign-in cancelled.".to_string());
            };
            if let Ok(cookies) = res {
                for c in cookies {
                    if c.name() == "token" {
                        let val = c.value().trim().to_string();
                        if val.len() > 20 && !rejected.contains(&val) {
                            let exp_ts = c.expires_datetime().map(|dt| dt.unix_timestamp());
                            found_token = Some((val, exp_ts));
                            break;
                        }
                    }
                }
            }
            if found_token.is_some() {
                break;
            }
        }

        if let Some((tok, exp_ts)) = found_token {
            match finish_cloud_login(shared, "", &region, &tok, exp_ts) {
                Ok(res) => {
                    let _ = win.close();
                    return Ok(res);
                }
                Err(_) => {
                    rejected.insert(tok);
                }
            }
        }

        thread::sleep(Duration::from_millis(500));
    }

    if let Some(win) = app.get_webview_window("bambu-login") {
        let _ = win.close();
    }
    Err("Sign-in timed out. Please try again.".to_string())
}

pub fn cloud_logout(shared: &Arc<SharedApp>) -> Result<MarcoConfig, String> {
    let mut cfg = shared.config.lock().unwrap().clone();
    cfg.bambu.cloud_token.clear();
    cfg.bambu.cloud_token_exp = 0;
    cfg.bambu.cloud_uid.clear();
    cfg.bambu.device_name.clear();
    if cfg.bambu.mode == "cloud" {
        cfg.bambu.enabled = false;
    }
    config::save_config(&cfg)?;
    *shared.config.lock().unwrap() = cfg.clone();
    shared.bambu_reconnect.store(true, Ordering::Relaxed);
    Ok(cfg)
}

fn clean_job_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let base = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    let stripped = base
        .strip_suffix(".gcode.3mf")
        .or_else(|| base.strip_suffix(".3mf"))
        .or_else(|| base.strip_suffix(".gcode"))
        .unwrap_or(base);
    stripped.chars().take(34).collect()
}

fn is_active_gcode_state(st: &str) -> bool {
    matches!(st, "PREPARE" | "RUNNING" | "PAUSE")
}

fn apply_bambu_report(state: &mut BambuState, payload: &[u8]) -> bool {
    let Ok(val) = serde_json::from_slice::<Value>(payload) else {
        return false;
    };
    let Some(print) = val.get("print").and_then(|p| p.as_object()) else {
        return false;
    };

    let before = state.clone();

    if let Some(gs) = print.get("gcode_state").and_then(|v| v.as_str()) {
        state.state = gs.to_uppercase();
        state.active = is_active_gcode_state(&state.state);
    }
    if let Some(pct) = print.get("mc_percent").and_then(|v| v.as_i64()) {
        state.pct = (pct as i32).clamp(0, 100);
    }
    if let Some(rem) = print.get("mc_remaining_time").and_then(|v| v.as_i64()) {
        state.eta_min = (rem as i32).max(0);
    }
    if let Some(l) = print.get("layer_num").and_then(|v| v.as_i64()) {
        state.layer = (l as i32).max(0);
    }
    if let Some(tl) = print.get("total_layer_num").and_then(|v| v.as_i64()) {
        state.total_layers = (tl as i32).max(0);
    }
    if let Some(sub) = print.get("subtask_name").and_then(|v| v.as_str()) {
        let cleaned = clean_job_name(sub);
        if !cleaned.is_empty() {
            state.job = cleaned;
        }
    } else if state.job.is_empty() {
        if let Some(gf) = print.get("gcode_file").and_then(|v| v.as_str()) {
            let cleaned = clean_job_name(gf);
            if !cleaned.is_empty() {
                state.job = cleaned;
            }
        }
    }
    if let Some(t) = print.get("nozzle_temper").and_then(|v| v.as_f64()) {
        state.nozzle = t.round() as i32;
    }
    if let Some(t) = print.get("nozzle_target_temper").and_then(|v| v.as_f64()) {
        state.nozzle_tgt = t.round() as i32;
    }
    if let Some(t) = print.get("bed_temper").and_then(|v| v.as_f64()) {
        state.bed = t.round() as i32;
    }
    if let Some(t) = print.get("bed_target_temper").and_then(|v| v.as_f64()) {
        state.bed_tgt = t.round() as i32;
    }

    state.connected = true;
    state.error.clear();
    *state != before
}

pub fn build_bambu_packet(b: &BambuState) -> String {
    format!(
        "{}\n",
        json!({
            "bambu": {
                "act": b.active,
                "st": b.state,
                "pct": b.pct,
                "eta": b.eta_min,
                "ly": b.layer,
                "tly": b.total_layers,
                "job": b.job,
                "noz": b.nozzle,
                "ntgt": b.nozzle_tgt,
                "bed": b.bed,
                "btgt": b.bed_tgt,
            }
        })
    )
}

fn publish_bambu_state(shared: &SharedApp, app: &AppHandle, next: BambuState) {
    let changed = {
        let mut st = shared.state.lock().unwrap();
        if st.bambu == next {
            false
        } else {
            st.bambu = next;
            let _ = app.emit("marco-state", st.clone());
            true
        }
    };
    if changed {
        shared.sync_bambu.store(true, Ordering::Relaxed);
    }
}

pub fn start_bambu_worker(shared: Arc<SharedApp>, app: AppHandle) {
    thread::spawn(move || {
        while !shared.shutdown_requested.load(Ordering::Relaxed) {
            shared.bambu_reconnect.store(false, Ordering::Relaxed);

            let cfg = shared.config.lock().unwrap().bambu.clone();
            let is_cloud = !cfg.mode.eq_ignore_ascii_case("lan");
            let serial = cfg.serial.trim().to_string();

            let ready = if !cfg.enabled || serial.is_empty() {
                false
            } else if is_cloud {
                !cfg.cloud_uid.trim().is_empty() && !cfg.cloud_token.trim().is_empty()
            } else {
                !cfg.ip.trim().is_empty() && !cfg.access_code.trim().is_empty()
            };

            if !ready {
                publish_bambu_state(&shared, &app, BambuState::default());
                for _ in 0..10 {
                    if shared.shutdown_requested.load(Ordering::Relaxed)
                        || shared.bambu_reconnect.load(Ordering::Relaxed)
                    {
                        break;
                    }
                    thread::sleep(Duration::from_millis(200));
                }
                continue;
            }

            let (host, username, password, tls_cfg, label) = if is_cloud {
                let h = mqtt_host(&cfg.region).to_string();
                let uid_clean = cfg.cloud_uid.trim().trim_start_matches("u_");
                let user = format!("u_{}", uid_clean);
                let pass = cfg.cloud_token.trim().to_string();
                let lbl = format!("Bambu Cloud ({})", h);
                (h, user, pass, build_cloud_tls_config(), lbl)
            } else {
                let h = cfg.ip.trim().to_string();
                let user = "bblp".to_string();
                let pass = cfg.access_code.trim().to_string();
                let lbl = format!("Bambu Lab A1 at {}", h);
                (h, user, pass, build_lan_tls_config(), lbl)
            };

            let client_id = format!(
                "marco-{}-{}",
                if is_cloud { "cloud" } else { "lan" },
                std::process::id()
            );
            let mut opts = MqttOptions::new(client_id, host, 8883);
            opts.set_credentials(username, password);
            opts.set_keep_alive(Duration::from_secs(30));
            opts.set_max_packet_size(256 * 1024, 32 * 1024);
            opts.set_transport(Transport::tls_with_config(TlsConfiguration::Rustls(tls_cfg)));

            let (client, mut connection) = Client::new(opts, 16);
            let report_topic = format!("device/{}/report", serial);
            let request_topic = format!("device/{}/request", serial);

            let mut local_state = BambuState {
                state: "IDLE".into(),
                ..Default::default()
            };
            let mut last_marco_push = Instant::now() - Duration::from_secs(5);
            let mut subscribed = false;

            for notification in connection.iter() {
                if shared.shutdown_requested.load(Ordering::Relaxed)
                    || shared.bambu_reconnect.load(Ordering::Relaxed)
                {
                    let _ = client.disconnect();
                    break;
                }

                match notification {
                    Ok(Event::Incoming(Incoming::ConnAck(_))) => {
                        local_state.connected = true;
                        local_state.error.clear();
                        shared.push_log(&app, format!("Connected to {}!", label));
                        if !subscribed {
                            let _ = client.subscribe(&report_topic, QoS::AtMostOnce);
                            let pushall = r#"{"pushing":{"sequence_id":"0","command":"pushall"}}"#;
                            let _ = client.publish(&request_topic, QoS::AtMostOnce, false, pushall);
                            subscribed = true;
                        }
                        publish_bambu_state(&shared, &app, local_state.clone());
                    }
                    Ok(Event::Incoming(Incoming::Publish(p))) => {
                        if apply_bambu_report(&mut local_state, &p.payload) {
                            let active_changed = {
                                let st = shared.state.lock().unwrap();
                                st.bambu.active != local_state.active
                                    || st.bambu.state != local_state.state
                            };
                            if active_changed || last_marco_push.elapsed() >= Duration::from_secs(2) {
                                last_marco_push = Instant::now();
                                publish_bambu_state(&shared, &app, local_state.clone());
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        local_state.connected = false;
                        local_state.active = false;
                        local_state.error = format!("MQTT: {}", e);
                        publish_bambu_state(&shared, &app, local_state.clone());
                        break;
                    }
                }
            }

            // Backoff 4s before reconnecting unless config changed
            for _ in 0..20 {
                if shared.shutdown_requested.load(Ordering::Relaxed)
                    || shared.bambu_reconnect.load(Ordering::Relaxed)
                {
                    break;
                }
                thread::sleep(Duration::from_millis(200));
            }
        }
    });
}
