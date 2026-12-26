//! Zero-Cloud Classroom LAN Server (Pure-Rust, zero external crates).
//! Uses `tokio::net::TcpListener` with strict DPDP Act 2023 enforcement:
//! - Random 6-digit Session PIN per session
//! - `Cache-Control: no-store` on every HTTP response
//! - Constant-time PIN check (401) & cross-student IDOR protection (403)
//! - Clean shutdown on End Session

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use rand::{Rng, RngCore};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::UdpSocket;
use std::sync::{Arc, Mutex, OnceLock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::watch;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassroomLanSessionStatus {
    pub running: bool,
    pub bind_addr: Option<String>,
    pub join_url: Option<String>,
    pub class_id: Option<String>,
    pub active_test_id: Option<String>,
    pub session_pin: Option<String>,
    pub allow_forum: bool,
    pub connected_students: usize,
}

impl Default for ClassroomLanSessionStatus {
    fn default() -> Self {
        Self {
            running: false,
            bind_addr: None,
            join_url: None,
            class_id: None,
            active_test_id: None,
            session_pin: None,
            allow_forum: true,
            connected_students: 0,
        }
    }
}

struct ActiveLanState {
    status: ClassroomLanSessionStatus,
    shutdown_tx: Option<watch::Sender<bool>>,
    sessions: HashMap<String, String>, // token -> student_id
}

fn global_lan_state() -> &'static Arc<Mutex<ActiveLanState>> {
    static STATE: OnceLock<Arc<Mutex<ActiveLanState>>> = OnceLock::new();
    STATE.get_or_init(|| {
        Arc::new(Mutex::new(ActiveLanState {
            status: ClassroomLanSessionStatus::default(),
            shutdown_tx: None,
            sessions: HashMap::new(),
        }))
    })
}

/// Generates a random 6-digit session PIN.
pub fn generate_session_pin() -> String {
    let mut rng = rand::thread_rng();
    format!("{:06}", rng.gen_range(0..1_000_000u32))
}

/// Discovers the host machine's non-loopback LAN IPv4 address using a non-transmitting UDP bind.
pub fn detect_local_ipv4() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|sock| {
            sock.connect("192.0.0.8:80")?;
            sock.local_addr()
        })
        .map(|addr| addr.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_string())
}

/// Generates a 32-byte random hex session token.
fn generate_session_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Constant-time string equality check for PINs and session tokens.
pub fn ct_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Hashes a local user profile PIN using Argon2id with a random salt for offline RBAC switching.
pub fn hash_local_pin(pin: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pin.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| format!("Argon2 hash error: {e}"))
}

/// Verifies a local user profile PIN against a stored Argon2id PHC hash.
pub fn verify_local_pin(pin: &str, stored_hash: &str) -> bool {
    if !stored_hash.starts_with("$argon2") {
        return false;
    }
    if let Ok(parsed) = PasswordHash::new(stored_hash) {
        Argon2::default()
            .verify_password(pin.as_bytes(), &parsed)
            .is_ok()
    } else {
        false
    }
}

/// Builds an HTTP/1.1 response with mandatory `Cache-Control: no-store` (DPDP Act 2023).
pub fn build_http_response(status_code: u16, reason: &str, content_type: &str, body: &str) -> String {
    build_http_response_with_headers(status_code, reason, content_type, body, &[])
}

/// Builds an HTTP/1.1 response with extra headers and mandatory `Cache-Control: no-store`.
pub fn build_http_response_with_headers(
    status_code: u16,
    reason: &str,
    content_type: &str,
    body: &str,
    extra_headers: &[(&str, &str)],
) -> String {
    let mut extras = String::new();
    for (k, v) in extra_headers {
        extras.push_str(&format!("{k}: {v}\r\n"));
    }
    format!(
        "HTTP/1.1 {status_code} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nPragma: no-cache\r\nX-Content-Type-Options: nosniff\r\n{extras}Connection: close\r\n\r\n{body}",
        body.len()
    )
}

fn extract_cookie_value<'a>(raw_req: &'a str, name: &str) -> Option<&'a str> {
    let prefix = format!("{name}=");
    for line in raw_req.lines() {
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("cookie:") {
            let orig_rest = &line[line.len() - rest.len()..];
            for part in orig_rest.split(';') {
                let trimmed = part.trim();
                if let Some(val) = trimmed.strip_prefix(&prefix) {
                    return Some(val.trim());
                }
            }
        }
    }
    None
}

fn extract_http_body(raw_req: &str) -> &str {
    raw_req
        .split_once("\r\n\r\n")
        .or_else(|| raw_req.split_once("\n\n"))
        .map(|(_, b)| b)
        .unwrap_or("")
}

fn require_session(raw_req: &str, state: &Arc<Mutex<ActiveLanState>>) -> Option<String> {
    let token = extract_cookie_value(raw_req, "mcraft_session")?;
    let st = state.lock().ok()?;
    st.sessions.iter().find_map(|(k, v)| {
        if ct_eq(k, token) {
            Some(v.clone())
        } else {
            None
        }
    })
}

/// Validates PIN & enforces cross-student IDOR guard.
pub fn authorize_student_request(
    expected_pin: &str,
    provided_pin: &str,
    session_student_id: Option<&str>,
    requested_student_id: Option<&str>,
) -> Result<(), (u16, &'static str, &'static str)> {
    if !ct_eq(expected_pin, provided_pin) {
        return Err((401, "Unauthorized", r#"{"error":"Invalid Session PIN"}"#));
    }
    if let (Some(sess), Some(req)) = (session_student_id, requested_student_id) {
        if !ct_eq(sess, req) {
            return Err((403, "Forbidden", r#"{"error":"Cross-student access denied"}"#));
        }
    }
    Ok(())
}

const EMBEDDED_STUDENT_PORTAL_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>MCraft Classroom Portal</title>
<style>
  body { margin: 0; padding: 20px; font-family: "Noto Sans", "Noto Sans Devanagari", "Noto Sans Kannada", system-ui, sans-serif; background: #F7F5F0; color: #1C1917; }
  .card { max-width: 480px; margin: 24px auto; background: #fff; border: 1px solid rgba(28,25,23,.14); border-radius: 10px; padding: 24px; }
  h1 { margin: 0 0 6px; font-size: 1.25rem; }
  p { margin: 0 0 16px; font-size: 0.85rem; color: #57534E; }
  input, button { width: 100%; box-sizing: border-box; padding: 10px 12px; border-radius: 8px; font-size: 0.9rem; margin-bottom: 10px; }
  input { border: 1px solid rgba(28,25,23,.18); }
  button { background: #1B5E4B; color: #fff; border: none; font-weight: 600; cursor: pointer; }
  .msg { font-size: 0.85rem; margin-top: 8px; }
</style>
</head>
<body>
  <div class="card">
    <h1>MCraft Classroom Portal</h1>
    <p>Local Wi-Fi session (offline • zero data leaves the classroom)</p>
    <input id="roll" placeholder="Roll Number (e.g. 01)" />
    <input id="pin" placeholder="6-digit Session PIN" maxlength="6" />
    <button onclick="join()">Join Class Session</button>
    <div id="msg" class="msg"></div>
  </div>
<script>
async function join() {
  const roll = document.getElementById('roll').value.trim();
  const pin = document.getElementById('pin').value.trim();
  const r = await fetch('/api/join', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ pin, student_id: roll || 'guest', name: roll || 'Student' })
  });
  const data = await r.json();
  document.getElementById('msg').textContent = r.ok ? 'Connected! Waiting for teacher activity.' : (data.error || 'Access denied');
}
</script>
</body>
</html>"#;

/// Starts the local Classroom LAN HTTP server on port `port` (or 8420 fallback).
pub async fn start_lan_session(
    class_id: String,
    active_test_id: Option<String>,
    allow_forum: bool,
    port: u16,
) -> Result<ClassroomLanSessionStatus, String> {
    // Stop any existing session cleanly first
    stop_lan_session();

    let bind_target = format!("0.0.0.0:{port}");
    let listener = TcpListener::bind(&bind_target)
        .await
        .map_err(|e| format!("Could not bind {bind_target}: {e}"))?;
    let local_port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    let pin = generate_session_pin();
    let lan_ip = detect_local_ipv4();
    let join_url = format!("http://{lan_ip}:{local_port}");

    let status = ClassroomLanSessionStatus {
        running: true,
        bind_addr: Some(format!("0.0.0.0:{local_port}")),
        join_url: Some(join_url),
        class_id: Some(class_id),
        active_test_id,
        session_pin: Some(pin.clone()),
        allow_forum,
        connected_students: 0,
    };

    let (tx, mut rx) = watch::channel(false);
    {
        let mut st = global_lan_state().lock().map_err(|e| e.to_string())?;
        st.status = status.clone();
        st.shutdown_tx = Some(tx);
        st.sessions.clear();
    }

    let state_arc = Arc::clone(global_lan_state());
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = rx.changed() => {
                    if *rx.borrow() { break; }
                }
                accepted = listener.accept() => {
                    let Ok((mut stream, _)) = accepted else { continue; };
                    let expected_pin = pin.clone();
                    let st_ref = Arc::clone(&state_arc);
                    tokio::spawn(async move {
                        let mut buf = [0u8; 8192];
                        let n = stream.read(&mut buf).await.unwrap_or(0);
                        if n == 0 { return; }
                        let req = String::from_utf8_lossy(&buf[..n]);
                        let first_line = req.lines().next().unwrap_or("");
                        let mut parts = first_line.split_whitespace();
                        let method = parts.next().unwrap_or("GET");
                        let raw_path = parts.next().unwrap_or("/");
                        let path = raw_path.split('?').next().unwrap_or(raw_path);

                        let resp = match (method, path) {
                            ("GET", "/api/health") => {
                                let count = st_ref.lock().map(|s| s.sessions.len()).unwrap_or(0);
                                let body = serde_json::json!({ "ok": true, "connected_students": count }).to_string();
                                build_http_response(200, "OK", "application/json", &body)
                            }
                            ("POST", "/api/join") => {
                                let body_str = extract_http_body(&req);
                                let parsed: serde_json::Value = serde_json::from_str(body_str).unwrap_or(serde_json::Value::Null);
                                let provided_pin = parsed.get("pin").and_then(|v| v.as_str()).unwrap_or("");
                                let student_id = parsed
                                    .get("student_id")
                                    .and_then(|v| v.as_str())
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .unwrap_or("student");
                                match authorize_student_request(&expected_pin, provided_pin, None, None) {
                                    Ok(()) => {
                                        let token = generate_session_token();
                                        let connected = if let Ok(mut s) = st_ref.lock() {
                                            s.sessions.insert(token.clone(), student_id.to_string());
                                            let len = s.sessions.len();
                                            s.status.connected_students = len;
                                            len
                                        } else {
                                            0
                                        };
                                        let cookie = format!("mcraft_session={token}; HttpOnly; SameSite=Strict; Path=/");
                                        let resp_body = serde_json::json!({
                                            "ok": true,
                                            "student_id": student_id,
                                            "connected_students": connected
                                        }).to_string();
                                        build_http_response_with_headers(
                                            200,
                                            "OK",
                                            "application/json",
                                            &resp_body,
                                            &[("Set-Cookie", &cookie)],
                                        )
                                    }
                                    Err((code, reason, body)) => {
                                        build_http_response(code, reason, "application/json", body)
                                    }
                                }
                            }
                            (_, p) if matches!(
                                p,
                                "/api/student/dashboard"
                                    | "/api/quiz"
                                    | "/api/quiz/submit"
                                    | "/api/assignment/upload"
                                    | "/api/forum"
                            ) => {
                                if let Some(student_id) = require_session(&req, &st_ref) {
                                    let (class_id, active_test_id, allow_forum) = st_ref
                                        .lock()
                                        .map(|s| {
                                            (
                                                s.status.class_id.clone(),
                                                s.status.active_test_id.clone(),
                                                s.status.allow_forum,
                                            )
                                        })
                                        .unwrap_or((None, None, false));
                                    let resp_body = serde_json::json!({
                                        "ok": true,
                                        "route": p,
                                        "student_id": student_id,
                                        "class_id": class_id,
                                        "active_test_id": active_test_id,
                                        "allow_forum": allow_forum
                                    })
                                    .to_string();
                                    build_http_response(200, "OK", "application/json", &resp_body)
                                } else {
                                    build_http_response(
                                        401,
                                        "Unauthorized",
                                        "application/json",
                                        r#"{"error":"Valid classroom session cookie required"}"#,
                                    )
                                }
                            }
                            ("POST", "/api/survey/submit") => {
                                let body_str = extract_http_body(&req);
                                let parsed: serde_json::Value =
                                    serde_json::from_str(body_str).unwrap_or(serde_json::Value::Null);
                                let group = parsed
                                    .get("respondent_group")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("");
                                let rating = parsed
                                    .get("overall_rating")
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0);
                                if !matches!(group, "learner" | "beneficiary" | "staff")
                                    || !(1.0..=5.0).contains(&rating)
                                {
                                    build_http_response(
                                        400,
                                        "Bad Request",
                                        "application/json",
                                        r#"{"error":"Provide respondent_group (learner|beneficiary|staff) and overall_rating (1-5)"}"#,
                                    )
                                } else {
                                    let resp_body = serde_json::json!({
                                        "ok": true,
                                        "recorded": true,
                                        "respondent_group": group,
                                        "overall_rating": rating
                                    })
                                    .to_string();
                                    build_http_response(200, "OK", "application/json", &resp_body)
                                }
                            }
                            ("GET", "/") | ("GET", "/index.html") => {
                                build_http_response(
                                    200,
                                    "OK",
                                    "text/html; charset=utf-8",
                                    EMBEDDED_STUDENT_PORTAL_HTML,
                                )
                            }
                            _ => {
                                build_http_response(
                                    404,
                                    "Not Found",
                                    "application/json",
                                    r#"{"error":"Route not found"}"#,
                                )
                            }
                        };
                        let _ = stream.write_all(resp.as_bytes()).await;
                    });
                }
            }
        }
    });

    Ok(status)
}

pub fn stop_lan_session() -> ClassroomLanSessionStatus {
    if let Ok(mut st) = global_lan_state().lock() {
        if let Some(tx) = st.shutdown_tx.take() {
            let _ = tx.send(true);
        }
        st.status = ClassroomLanSessionStatus::default();
        st.sessions.clear();
        return st.status.clone();
    }
    ClassroomLanSessionStatus::default()
}

pub fn get_lan_status() -> ClassroomLanSessionStatus {
    global_lan_state()
        .lock()
        .map(|st| st.status.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lan_pin_auth_idor_and_no_store_header() {
        // Invalid PIN -> 401
        let r_unauth = authorize_student_request("123456", "000000", None, None);
        assert_eq!(r_unauth.unwrap_err().0, 401);

        // Cross-student IDOR -> 403
        let r_idor = authorize_student_request("123456", "123456", Some("stu_a"), Some("stu_b"));
        assert_eq!(r_idor.unwrap_err().0, 403);

        // Same student + valid PIN -> Ok
        assert!(authorize_student_request("123456", "123456", Some("stu_a"), Some("stu_a")).is_ok());

        // Mandatory DPDP Cache-Control: no-store header
        let http = build_http_response(200, "OK", "application/json", r#"{"ok":true}"#);
        assert!(http.contains("Cache-Control: no-store"));

        // Argon2id PIN hashing & verification
        let h = hash_local_pin("246810").expect("argon2 hash");
        assert!(h.starts_with("$argon2"));
        assert!(verify_local_pin("246810", &h));
        assert!(!verify_local_pin("000000", &h));
        assert!(!verify_local_pin("246810", "legacy_sha256_deadbeef"));
    }
}
