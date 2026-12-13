use rumqttc::{Client, Event, Incoming, MqttOptions, QoS, TlsConfiguration, Transport};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, Error as TlsError, SignatureScheme};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

use crate::SharedApp;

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
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(payload) else {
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
            let ip = cfg.ip.trim().to_string();
            let serial = cfg.serial.trim().to_string();
            let access_code = cfg.access_code.trim().to_string();

            if !cfg.enabled || ip.is_empty() || serial.is_empty() || access_code.is_empty() {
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

            let client_id = format!("marco-a1-{}", std::process::id());
            let mut opts = MqttOptions::new(client_id, ip.clone(), 8883);
            opts.set_credentials("bblp", access_code.clone());
            opts.set_keep_alive(Duration::from_secs(30));
            opts.set_max_packet_size(256 * 1024, 32 * 1024);
            opts.set_transport(Transport::tls_with_config(TlsConfiguration::Rustls(
                build_lan_tls_config(),
            )));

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
                        shared.push_log(&app, format!("Connected to Bambu Lab A1 at {}!", ip));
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
                            // Push immediately on active/state change, otherwise throttle to 2s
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
