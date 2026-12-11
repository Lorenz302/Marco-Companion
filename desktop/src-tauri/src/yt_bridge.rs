use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

struct BridgeInner {
    queue: VecDeque<String>,
    last_seen: Option<Instant>,
}

/// Tiny localhost-only long-poll HTTP bridge (127.0.0.1:47291) talking directly to
/// Marco YouTube Bridge v1.2.0 in Vivaldi/Chrome for 100% silent background Next/Prev!
pub struct YtBridge {
    state: Arc<(Mutex<BridgeInner>, Condvar)>,
}

impl YtBridge {
    pub fn start() -> Self {
        let state = Arc::new((
            Mutex::new(BridgeInner {
                queue: VecDeque::new(),
                last_seen: None,
            }),
            Condvar::new(),
        ));

        let bg = Arc::clone(&state);
        thread::spawn(move || {
            let Ok(listener) = TcpListener::bind("127.0.0.1:47291") else {
                return;
            };
            for stream in listener.incoming().flatten() {
                let st = Arc::clone(&bg);
                thread::spawn(move || {
                    let mut stream = stream;
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                    let mut buf = [0u8; 512];
                    let _ = stream.read(&mut buf);

                    let action = {
                        let (lock, cvar) = &*st;
                        let mut guard = lock.lock().unwrap();
                        guard.last_seen = Some(Instant::now());

                        if let Some(a) = guard.queue.pop_front() {
                            a
                        } else {
                            let (mut g, _) = cvar
                                .wait_timeout(guard, Duration::from_secs(18))
                                .unwrap();
                            g.last_seen = Some(Instant::now());
                            g.queue.pop_front().unwrap_or_else(|| "none".into())
                        }
                    };

                    let body = format!("{{\"action\":\"{}\"}}", action);
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                });
            }
        });

        Self { state }
    }

    pub fn is_connected(&self) -> bool {
        let (lock, _) = &*self.state;
        let guard = lock.lock().unwrap();
        guard
            .last_seen
            .map(|t| t.elapsed() < Duration::from_secs(30))
            .unwrap_or(false)
    }

    pub fn send_action(&self, action: &str) -> bool {
        if !self.is_connected() {
            return false;
        }
        let (lock, cvar) = &*self.state;
        let mut guard = lock.lock().unwrap();
        guard.queue.push_back(action.to_string());
        cvar.notify_all();
        true
    }
}
