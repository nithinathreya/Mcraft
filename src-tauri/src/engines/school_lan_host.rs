//! Zero-Cloud School Staff LAN Host Server (`0.0.0.0:8421`) & UDP Discovery Beacon (`0.0.0.0:8425`).
//!
//! Strictly isolated from Student Classroom LAN (port `8420`).
//! Enforces:
//! - RFC1918 / loopback private LAN IP guard (rejects public IPs with `403 Forbidden`)
//! - Strict session isolation (`AppState.active_session` is NEVER touched)
//! - Rotatable 6-digit School Join Code (`ct_eq`) + Argon2id PIN verification
//! - Rate limiting: max 5 failed logins per `(peer_ip, profile_id)` within 5 minutes -> `429`
//! - Mandatory DPDP Act 2023 headers on every HTTP response (`no-store`, `nosniff`, `DENY`, `no-referrer`)
//! - Real-time SSE invalidation & session revocation (`/api/lan/events`)
//! - Zero-install static SPA serving from resolved `dist/` directory

use crate::commands::moodle_m3_cmd::UserProfilePayload;
use crate::commands::onboarding_rbac_cmd::{load_org_profile_with_legacy, session_from_doc};
use crate::engines::classroom_lan_server::{ct_eq, detect_local_ipv4, generate_session_pin, verify_local_pin};
use crate::engines::school_lan_rpc::dispatch_lan_rpc_async;
use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::state::{
    AppState, LanSyncEvent, LanTeacherSession, SchoolLanHostStatus,
};
use crate::storage::repo::{get_json, list_json, JsonDocument, Table};
use chrono::Utc;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{broadcast, watch};
use uuid::Uuid;

pub const DEFAULT_SCHOOL_LAN_PORT: u16 = 8421;
pub const DEFAULT_UDP_DISCOVERY_PORT: u16 = 8425;
pub const UDP_DISCOVER_MAGIC: &str = "MCRAFT_LAN_DISCOVER_V1";
pub const MAX_UPLOAD_BYTES: usize = 25 * 1024 * 1024; // 25 MB
const MAX_RPC_BYTES: usize = 16 * 1024 * 1024; // 16 MB (allows mobile slide photo uploads)
const RATE_LIMIT_WINDOW_SECS: u64 = 300; // 5 minutes
const RATE_LIMIT_MAX_ATTEMPTS: usize = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredLanHost {
    pub protocol: String,
    pub school_name: String,
    pub host_ip: String,
    pub port: u16,
    pub app_version: String,
    pub requires_join_code: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanStaffProfilePublic {
    pub id: String,
    pub display_name: String,
    pub role: String,
    pub designation: Option<String>,
    pub assigned_subjects: Vec<String>,
    pub has_pin: bool,
}

/// Strict private LAN / loopback check per Zero-Cloud School Wi-Fi spec.
pub fn is_private_lan_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let oct = v4.octets();
            v4.is_loopback()
                || oct[0] == 10
                || (oct[0] == 172 && (16..=31).contains(&oct[1]))
                || (oct[0] == 192 && oct[1] == 168)
                || (oct[0] == 169 && oct[1] == 254)
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_private_lan_ip(IpAddr::V4(v4));
            }
            let seg = v6.segments();
            v6.is_loopback()
                || (seg[0] & 0xfe00) == 0xfc00 // fc00::/7 ULA
                || (seg[0] & 0xffc0) == 0xfe80 // fe80::/10 link-local
        }
    }
}

fn generate_lan_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn dpdp_header_block(content_type: &str, content_length: usize, extras: &[(&str, &str)]) -> String {
    let mut extra_str = String::new();
    for (k, v) in extras {
        extra_str.push_str(&format!("{k}: {v}\r\n"));
    }
    format!(
        "Content-Type: {content_type}\r\n\
Content-Length: {content_length}\r\n\
Cache-Control: no-store, no-cache, must-revalidate\r\n\
Pragma: no-cache\r\n\
X-Content-Type-Options: nosniff\r\n\
X-Frame-Options: DENY\r\n\
Referrer-Policy: no-referrer\r\n\
{extra_str}Connection: close\r\n\r\n"
    )
}

fn build_bytes_response(
    status: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
    extras: &[(&str, &str)],
) -> Vec<u8> {
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\n{}",
        dpdp_header_block(content_type, body.len(), extras)
    );
    let mut out = Vec::with_capacity(head.len() + body.len());
    out.extend_from_slice(head.as_bytes());
    out.extend_from_slice(body);
    out
}

fn json_response(status: u16, reason: &str, val: &Value, extras: &[(&str, &str)]) -> Vec<u8> {
    let body = serde_json::to_vec(val).unwrap_or_else(|_| b"{}".to_vec());
    build_bytes_response(status, reason, "application/json; charset=utf-8", &body, extras)
}

struct ParsedHttpRequest {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl ParsedHttpRequest {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    fn query_param(&self, key: &str) -> Option<String> {
        url::form_urlencoded::parse(self.query.as_bytes())
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    }

    fn extract_lan_token(&self) -> Option<String> {
        if let Some(tok) = self.header("x-mcraft-lan-token") {
            let trimmed = tok.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        if let Some(cookie_hdr) = self.header("cookie") {
            for part in cookie_hdr.split(';') {
                if let Some(val) = part.trim().strip_prefix("mcraft_lan_token=") {
                    let trimmed = val.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
        None
    }
}

async fn read_http_request(stream: &mut TcpStream) -> Result<Option<ParsedHttpRequest>, ()> {
    let mut buf = Vec::with_capacity(8192);
    let mut chunk = [0u8; 8192];
    let header_end: usize;

    loop {
        let n = tokio::time::timeout(Duration::from_secs(15), stream.read(&mut chunk))
            .await
            .map_err(|_| ())?
            .map_err(|_| ())?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = pos;
            break;
        }
        if buf.len() > 64 * 1024 {
            return Err(());
        }
    }

    let head_str = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = head_str.lines();
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let raw_target = parts.next().unwrap_or("/");
    let (path_str, query_str) = match raw_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_target, ""),
    };
    let path = path_str.to_string();
    let query = query_str.to_string();
    if method.is_empty() {
        return Err(());
    }

    let mut headers = Vec::new();
    let mut content_length = 0usize;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_string();
            let val = v.trim().to_string();
            if key.eq_ignore_ascii_case("content-length") {
                content_length = val.parse::<usize>().unwrap_or(0);
            }
            headers.push((key, val));
        }
    }

    let max_body = if path == "/api/lan/upload" {
        MAX_UPLOAD_BYTES + (2 * 1024 * 1024) // allow JSON/base64 overhead
    } else {
        MAX_RPC_BYTES
    };
    if content_length > max_body {
        return Err(());
    }

    let body_start = header_end + 4;
    let mut body = buf[body_start..].to_vec();
    while body.len() < content_length {
        let n = tokio::time::timeout(Duration::from_secs(30), stream.read(&mut chunk))
            .await
            .map_err(|_| ())?
            .map_err(|_| ())?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
        if body.len() > max_body {
            return Err(());
        }
    }
    body.truncate(content_length);

    Ok(Some(ParsedHttpRequest {
        method,
        path,
        query,
        headers,
        body,
    }))
}

fn check_rate_limit(state: &AppState, peer_ip: &str, profile_id: &str) -> Result<(), u64> {
    let mut host = match state.lan_host.write() {
        Ok(h) => h,
        Err(_) => return Ok(()),
    };
    let now = Instant::now();
    let window = Duration::from_secs(RATE_LIMIT_WINDOW_SECS);
    let key = (peer_ip.to_string(), profile_id.to_string());
    let attempts = host.registry.login_failures.entry(key).or_default();
    attempts.retain(|t| now.duration_since(*t) < window);
    if attempts.len() >= RATE_LIMIT_MAX_ATTEMPTS {
        let oldest = attempts[0];
        let retry = RATE_LIMIT_WINDOW_SECS.saturating_sub(now.duration_since(oldest).as_secs());
        return Err(retry.max(1));
    }
    Ok(())
}

fn record_login_failure(state: &AppState, peer_ip: &str, profile_id: &str) {
    if let Ok(mut host) = state.lan_host.write() {
        let key = (peer_ip.to_string(), profile_id.to_string());
        host.registry.login_failures.entry(key).or_default().push(Instant::now());
    }
}

fn clear_login_failures(state: &AppState, peer_ip: &str, profile_id: &str) {
    if let Ok(mut host) = state.lan_host.write() {
        host.registry
            .login_failures
            .remove(&(peer_ip.to_string(), profile_id.to_string()));
    }
}

fn validate_and_touch_session(
    state: &AppState,
    token: &str,
) -> Option<LanTeacherSession> {
    let mut host = state.lan_host.write().ok()?;
    let idle_limit = Duration::from_secs(host.status.idle_timeout_mins.max(1) * 60);
    let now = Instant::now();

    // Evict expired sessions lazily on touch
    let expired_tokens: Vec<String> = host
        .registry
        .sessions
        .iter()
        .filter(|(_, s)| now.duration_since(s.last_seen_instant) > idle_limit)
        .map(|(k, _)| k.clone())
        .collect();
    for k in expired_tokens {
        host.registry.sessions.remove(&k);
    }

    let matched_key = host
        .registry
        .sessions
        .keys()
        .find(|k| ct_eq(k, token))
        .cloned()?;
    let sess = host.registry.sessions.get_mut(&matched_key)?;
    sess.last_seen_instant = now;
    sess.last_seen_at = Utc::now().to_rfc3339();
    Some(sess.clone())
}

fn snapshot_status(state: &AppState) -> SchoolLanHostStatus {
    let Ok(mut host) = state.lan_host.write() else {
        return SchoolLanHostStatus::default();
    };
    let idle_limit = Duration::from_secs(host.status.idle_timeout_mins.max(1) * 60);
    let now = Instant::now();
    host.registry
        .sessions
        .retain(|_, s| now.duration_since(s.last_seen_instant) <= idle_limit);
    let mut devices: Vec<_> = host
        .registry
        .sessions
        .values()
        .map(|s| s.to_device_view())
        .collect();
    devices.sort_by(|a, b| b.last_seen_at.cmp(&a.last_seen_at));
    host.status.active_sessions = devices;
    host.status.clone()
}

fn get_school_name(state: &AppState) -> String {
    state
        .with_pool(|pool| Ok(load_org_profile_with_legacy(pool).map(|o| o.school_name)))
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "MCraft School".to_string())
}

fn list_public_staff_profiles(state: &AppState) -> Result<Vec<LanStaffProfilePublic>, AppError> {
    state.with_pool(|pool| {
        let docs: Vec<JsonDocument<UserProfilePayload>> = list_json(pool, Table::UserProfiles)?;
        Ok(docs
            .into_iter()
            .filter(|d| d.payload.is_active != 0)
            .map(|d| LanStaffProfilePublic {
                id: d.id,
                display_name: d.payload.display_name,
                role: d.payload.role,
                designation: d.payload.designation,
                assigned_subjects: d.payload.assigned_subjects,
                has_pin: !d.payload.pin_hash.is_empty(),
            })
            .collect())
    })
}

fn resolve_dist_dir(state: &AppState) -> Option<PathBuf> {
    if let Ok(guard) = state.frontend_dist_path.read() {
        if let Some(ref p) = *guard {
            if p.join("index.html").exists() {
                return Some(p.clone());
            }
        }
    }
    let candidates = [
        PathBuf::from("dist"),
        PathBuf::from("../dist"),
        state.vault_root.join("dist"),
    ];
    candidates.into_iter().find(|p| p.join("index.html").exists())
}

fn mime_type_for_path(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

fn decode_base64(input: &str) -> Result<Vec<u8>, AppError> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    let mut table = [255u8; 256];
    for (i, &c) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().enumerate() {
        table[c as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in clean {
        if b == b'=' {
            break;
        }
        let val = table[b as usize];
        if val == 255 {
            return Err(AppError::Validation("Invalid base64 upload payload.".into()));
        }
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

async fn handle_sse_stream(
    mut stream: TcpStream,
    state: AppState,
    session_id: String,
    mut rx: broadcast::Receiver<LanSyncEvent>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    let headers = "HTTP/1.1 200 OK\r\n\
Content-Type: text/event-stream\r\n\
Cache-Control: no-store, no-cache, must-revalidate\r\n\
Pragma: no-cache\r\n\
X-Content-Type-Options: nosniff\r\n\
X-Frame-Options: DENY\r\n\
Referrer-Policy: no-referrer\r\n\
Connection: keep-alive\r\n\r\n: connected\n\n";
    if stream.write_all(headers.as_bytes()).await.is_err() {
        return;
    }
    let mut heartbeat = tokio::time::interval(Duration::from_secs(20));
    heartbeat.tick().await;

    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() { break; }
            }
            _ = heartbeat.tick() => {
                if stream.write_all(b": heartbeat\n\n").await.is_err() {
                    break;
                }
            }
            evt = rx.recv() => {
                match evt {
                    Ok(LanSyncEvent::SessionRevoked { session_id: revoked_id }) => {
                        if revoked_id == session_id {
                            let msg = format!(
                                "data: {}\n\n",
                                json!({ "type": "session_revoked", "session_id": revoked_id })
                            );
                            let _ = stream.write_all(msg.as_bytes()).await;
                            break;
                        }
                    }
                    Ok(event) => {
                        if let Ok(payload) = serde_json::to_string(&event) {
                            let msg = format!("data: {payload}\n\n");
                            if stream.write_all(msg.as_bytes()).await.is_err() {
                                break;
                            }
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        let _ = stream.write_all(b"data: {\"type\":\"invalidate\",\"scope\":\"all\",\"actor_id\":\"system\"}\n\n").await;
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }
    let _ = state;
}

async fn handle_connection(
    mut stream: TcpStream,
    peer: SocketAddr,
    state: AppState,
    shutdown_rx: watch::Receiver<bool>,
) {
    let raw_peer_ip = peer.ip().to_string();

    // 1. Strict RFC1918 private LAN guard
    if !is_private_lan_ip(peer.ip()) {
        let resp = json_response(
            403,
            "Forbidden",
            &json!({ "ok": false, "error": "School LAN access is restricted to private Wi-Fi networks only." }),
            &[],
        );
        let _ = stream.write_all(&resp).await;
        return;
    }

    let Ok(Some(req)) = read_http_request(&mut stream).await else {
        return;
    };

    // Only trust CF-Connecting-IP / X-Forwarded-Proto when traffic arrives from loopback
    // AND the Host PC admin actively enabled the Cloudflare Quick Tunnel.
    let via_active_tunnel =
        peer.ip().is_loopback() && crate::engines::cloudflare_tunnel::is_tunnel_active(&state);
    let peer_ip = if via_active_tunnel {
        req.header("cf-connecting-ip")
            .and_then(|v| v.trim().parse::<IpAddr>().ok())
            .map(|ip| ip.to_string())
            .unwrap_or(raw_peer_ip)
    } else {
        raw_peer_ip
    };
    let is_forwarded_https = via_active_tunnel
        && req
            .header("x-forwarded-proto")
            .is_some_and(|v| v.trim().eq_ignore_ascii_case("https"));

    // Route SSE stream separately (keeps socket open)
    if req.method == "GET" && req.path == "/api/lan/events" {
        let Some(token) = req.extract_lan_token() else {
            let resp = json_response(401, "Unauthorized", &json!({ "ok": false, "error": "Unauthorized" }), &[]);
            let _ = stream.write_all(&resp).await;
            return;
        };
        let Some(sess) = validate_and_touch_session(&state, &token) else {
            let resp = json_response(401, "Unauthorized", &json!({ "ok": false, "error": "Session expired or revoked" }), &[]);
            let _ = stream.write_all(&resp).await;
            return;
        };
        let rx = match state.lan_host.read() {
            Ok(h) => h.events_tx.subscribe(),
            Err(_) => return,
        };
        handle_sse_stream(stream, state, sess.session_id, rx, shutdown_rx).await;
        return;
    }

    let resp = match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/lan/health") => {
            let (school_name, port) = {
                let h = state.lan_host.read().ok();
                (
                    h.as_ref().map(|x| x.status.school_name.clone()).unwrap_or_else(|| get_school_name(&state)),
                    h.as_ref().map(|x| x.status.port).unwrap_or(DEFAULT_SCHOOL_LAN_PORT),
                )
            };
            json_response(
                200,
                "OK",
                &json!({
                    "status": "ok",
                    "school_name": school_name,
                    "port": port,
                    "version": env!("CARGO_PKG_VERSION"),
                    "requires_join_code": true,
                    "server_time": Utc::now().to_rfc3339(),
                }),
                &[],
            )
        }

        ("GET", "/api/lan/mode") => {
            let (school_name, host_ip, port) = state
                .lan_host
                .read()
                .map(|h| (h.status.school_name.clone(), h.status.host_ip.clone(), h.status.port))
                .unwrap_or_else(|_| (get_school_name(&state), detect_local_ipv4(), DEFAULT_SCHOOL_LAN_PORT));
            json_response(
                200,
                "OK",
                &json!({
                    "mode": "lan_browser",
                    "school_name": school_name,
                    "host_ip": host_ip,
                    "port": port,
                }),
                &[],
            )
        }

        ("POST", "/api/lan/verify-code") => {
            if let Err(retry) = check_rate_limit(&state, &peer_ip, "__join_code__") {
                json_response(
                    429,
                    "Too Many Requests",
                    &json!({ "ok": false, "error": "Too many invalid attempts. Please wait.", "retry_after_secs": retry }),
                    &[],
                )
            } else {
                let parsed: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
                let provided = parsed
                    .get("join_code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .replace('-', "");
                let expected = state
                    .lan_host
                    .read()
                    .map(|h| h.status.join_code.clone())
                    .unwrap_or_default();
                if expected.is_empty() || !ct_eq(&expected, &provided) {
                    record_login_failure(&state, &peer_ip, "__join_code__");
                    json_response(
                        401,
                        "Unauthorized",
                        &json!({ "valid": false, "error": "Invalid 6-digit School Join Code." }),
                        &[],
                    )
                } else {
                    clear_login_failures(&state, &peer_ip, "__join_code__");
                    match list_public_staff_profiles(&state) {
                        Ok(profiles) => json_response(
                            200,
                            "OK",
                            &json!({
                                "valid": true,
                                "school_name": get_school_name(&state),
                                "profiles": profiles,
                            }),
                            &[],
                        ),
                        Err(e) => json_response(
                            500,
                            "Internal Server Error",
                            &json!({ "valid": false, "error": e.to_string() }),
                            &[],
                        ),
                    }
                }
            }
        }

        ("POST", "/api/lan/login") => {
            let parsed: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let provided_code = parsed
                .get("join_code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .replace('-', "");
            let profile_id = parsed
                .get("profile_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let pin = parsed
                .get("pin")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let device_label = parsed
                .get("device_label")
                .and_then(|v| v.as_str())
                .unwrap_or("School Device")
                .trim()
                .chars()
                .take(80)
                .collect::<String>();
            let client_kind = match parsed.get("client_kind").and_then(|v| v.as_str()) {
                Some("desktop_app") => "desktop_app".to_string(),
                _ => "web_browser".to_string(),
            };

            if let Err(retry) = check_rate_limit(&state, &peer_ip, &profile_id) {
                json_response(
                    429,
                    "Too Many Requests",
                    &json!({ "ok": false, "error": "Too many failed PIN attempts. Try again later.", "retry_after_secs": retry }),
                    &[],
                )
            } else {
                let expected_code = state
                    .lan_host
                    .read()
                    .map(|h| h.status.join_code.clone())
                    .unwrap_or_default();
                if expected_code.is_empty() || !ct_eq(&expected_code, &provided_code) {
                    record_login_failure(&state, &peer_ip, &profile_id);
                    json_response(
                        401,
                        "Unauthorized",
                        &json!({ "ok": false, "error": "Invalid School Join Code." }),
                        &[],
                    )
                } else {
                    let auth_res = state.with_pool(|pool| {
                        let doc: JsonDocument<UserProfilePayload> =
                            get_json(pool, Table::UserProfiles, &profile_id)?
                                .ok_or_else(|| AppError::NotFound("Staff profile not found.".into()))?;
                        if doc.payload.is_active == 0 {
                            return Err(AppError::Forbidden("This staff profile is deactivated.".into()));
                        }
                        if !doc.payload.pin_hash.is_empty()
                            && !verify_local_pin(&pin, &doc.payload.pin_hash)
                        {
                            return Err(AppError::Validation("Incorrect PIN.".into()));
                        }
                        Ok(doc)
                    });

                    match auth_res {
                        Ok(doc) => {
                            clear_login_failures(&state, &peer_ip, &profile_id);
                            let user = session_from_doc(&doc);
                            let token = generate_lan_token();
                            let session_id = format!("lansess_{}", Uuid::new_v4().simple());
                            let now_str = Utc::now().to_rfc3339();
                            let lan_sess = LanTeacherSession {
                                token: token.clone(),
                                session_id: session_id.clone(),
                                user: user.clone(),
                                peer_ip: peer_ip.clone(),
                                device_label: if device_label.is_empty() {
                                    "School Device".into()
                                } else {
                                    device_label
                                },
                                client_kind,
                                connected_at: now_str.clone(),
                                last_seen_at: now_str,
                                last_seen_instant: Instant::now(),
                            };
                            let actor = lan_sess.audit_actor();
                            if let Ok(mut host) = state.lan_host.write() {
                                host.registry.sessions.insert(token.clone(), lan_sess);
                            }
                            let _ = state.with_pool(|pool| {
                                record_audit_event(
                                    pool,
                                    "lan_login",
                                    &actor,
                                    &session_id,
                                    json!({ "role": user.role, "peer_ip": peer_ip }),
                                )
                            });
                            let cookie = if is_forwarded_https {
                                format!(
                                    "mcraft_lan_token={token}; HttpOnly; SameSite=Strict; Secure; Path=/"
                                )
                            } else {
                                format!(
                                    "mcraft_lan_token={token}; HttpOnly; SameSite=Strict; Path=/"
                                )
                            };
                            json_response(
                                200,
                                "OK",
                                &json!({
                                    "ok": true,
                                    "token": token,
                                    "session_id": session_id,
                                    "user": user,
                                    "school_name": get_school_name(&state),
                                }),
                                &[("Set-Cookie", &cookie)],
                            )
                        }
                        Err(err) => {
                            record_login_failure(&state, &peer_ip, &profile_id);
                            let _ = state.with_pool(|pool| {
                                record_audit_event(
                                    pool,
                                    "lan_login_failed",
                                    &format!("lan:unknown:{profile_id}@{peer_ip}"),
                                    &profile_id,
                                    json!({ "reason": err.to_string() }),
                                )
                            });
                            json_response(
                                401,
                                "Unauthorized",
                                &json!({ "ok": false, "error": err.to_string() }),
                                &[],
                            )
                        }
                    }
                }
            }
        }

        ("POST", "/api/lan/logout") => {
            if let Some(token) = req.extract_lan_token() {
                let removed = state.lan_host.write().ok().and_then(|mut h| {
                    let key = h.registry.sessions.keys().find(|k| ct_eq(k, &token)).cloned()?;
                    h.registry.sessions.remove(&key)
                });
                if let Some(sess) = removed {
                    let actor = sess.audit_actor();
                    let _ = state.with_pool(|pool| {
                        record_audit_event(pool, "lan_logout", &actor, &sess.session_id, json!({}))
                    });
                }
            }
            json_response(
                200,
                "OK",
                &json!({ "ok": true }),
                &[("Set-Cookie", "mcraft_lan_token=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0")],
            )
        }

        ("GET", "/api/lan/session") => match req.extract_lan_token() {
            Some(token) => match validate_and_touch_session(&state, &token) {
                Some(sess) => json_response(
                    200,
                    "OK",
                    &json!({
                        "ok": true,
                        "user": sess.user,
                        "session_id": sess.session_id,
                        "school_name": get_school_name(&state),
                    }),
                    &[],
                ),
                None => json_response(
                    401,
                    "Unauthorized",
                    &json!({ "ok": false, "error": "Session expired or revoked." }),
                    &[],
                ),
            },
            None => json_response(
                401,
                "Unauthorized",
                &json!({ "ok": false, "error": "Missing LAN session token." }),
                &[],
            ),
        },

        ("POST", "/api/lan/rpc") => match req.extract_lan_token() {
            None => json_response(
                401,
                "Unauthorized",
                &json!({ "ok": false, "error": "Authentication required." }),
                &[],
            ),
            Some(token) => match validate_and_touch_session(&state, &token) {
                None => json_response(
                    401,
                    "Unauthorized",
                    &json!({ "ok": false, "error": "Your School LAN session ended. Please sign in again." }),
                    &[],
                ),
                Some(sess) => {
                    let parsed: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
                    let cmd = parsed.get("cmd").and_then(|v| v.as_str()).unwrap_or("");
                    let args = parsed.get("args").cloned().unwrap_or_else(|| json!({}));
                    match dispatch_lan_rpc_async(cmd, &args, &sess, &state).await {
                        Ok(data) => json_response(200, "OK", &json!({ "ok": true, "data": data }), &[]),
                        Err(AppError::Forbidden(msg)) => json_response(
                            403,
                            "Forbidden",
                            &json!({ "ok": false, "code": "FORBIDDEN", "error": msg }),
                            &[],
                        ),
                        Err(AppError::Validation(msg)) => json_response(
                            400,
                            "Bad Request",
                            &json!({ "ok": false, "code": "VALIDATION_ERROR", "error": msg }),
                            &[],
                        ),
                        Err(AppError::NotFound(msg)) => json_response(
                            404,
                            "Not Found",
                            &json!({ "ok": false, "code": "NOT_FOUND", "error": msg }),
                            &[],
                        ),
                        Err(err) => json_response(
                            500,
                            "Internal Server Error",
                            &json!({ "ok": false, "code": "INTERNAL_ERROR", "error": err.to_string() }),
                            &[],
                        ),
                    }
                }
            },
        },

        ("POST", "/api/lan/upload") => match req.extract_lan_token() {
            None => json_response(401, "Unauthorized", &json!({ "ok": false, "error": "Unauthorized" }), &[]),
            Some(token) => match validate_and_touch_session(&state, &token) {
                None => json_response(401, "Unauthorized", &json!({ "ok": false, "error": "Session expired" }), &[]),
                Some(sess) => {
                    let parsed: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
                    let raw_name = parsed
                        .get("filename")
                        .and_then(|v| v.as_str())
                        .unwrap_or("upload.bin");
                    let safe_ext = Path::new(raw_name)
                        .extension()
                        .and_then(|e| e.to_str())
                        .filter(|e| e.len() <= 8 && e.chars().all(|c| c.is_ascii_alphanumeric()))
                        .unwrap_or("bin");
                    let b64 = parsed.get("content_base64").and_then(|v| v.as_str()).unwrap_or("");
                    match decode_base64(b64) {
                        Ok(bytes) if bytes.len() <= MAX_UPLOAD_BYTES => {
                            let upload_dir = state.lan_uploads_dir();
                            if std::fs::create_dir_all(&upload_dir).is_ok() {
                                let uid = Uuid::new_v4().to_string();
                                let file_ref = format!("lan-upload:{uid}.{safe_ext}");
                                let dest = upload_dir.join(format!("{uid}.{safe_ext}"));
                                if std::fs::write(&dest, &bytes).is_ok() {
                                    let safe_name = Path::new(raw_name)
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("upload.bin")
                                        .to_string();
                                    if let Ok(mut host) = state.lan_host.write() {
                                        host.registry
                                            .uploaded_files
                                            .insert(file_ref.clone(), (dest, safe_name.clone()));
                                    }
                                    let _ = state.with_pool(|pool| {
                                        record_audit_event(
                                            pool,
                                            "lan_file_uploaded",
                                            &sess.audit_actor(),
                                            &file_ref,
                                            json!({ "size_bytes": bytes.len() }),
                                        )
                                    });
                                    json_response(
                                        200,
                                        "OK",
                                        &json!({
                                            "ok": true,
                                            "file_ref": file_ref,
                                            "filename": safe_name,
                                            "size_bytes": bytes.len(),
                                        }),
                                        &[],
                                    )
                                } else {
                                    json_response(500, "Internal Server Error", &json!({ "ok": false, "error": "Failed to save upload." }), &[])
                                }
                            } else {
                                json_response(500, "Internal Server Error", &json!({ "ok": false, "error": "Upload directory error." }), &[])
                            }
                        }
                        Ok(_) => json_response(413, "Payload Too Large", &json!({ "ok": false, "error": "File exceeds 25 MB limit." }), &[]),
                        Err(e) => json_response(400, "Bad Request", &json!({ "ok": false, "error": e.to_string() }), &[]),
                    }
                }
            },
        },

        ("GET", p) if p.starts_with("/api/lan/download/") => {
            let ticket_id = p.trim_start_matches("/api/lan/download/");
            match req.extract_lan_token() {
                None => json_response(401, "Unauthorized", &json!({ "ok": false, "error": "Unauthorized" }), &[]),
                Some(token) => match validate_and_touch_session(&state, &token) {
                    None => json_response(401, "Unauthorized", &json!({ "ok": false, "error": "Session expired" }), &[]),
                    Some(sess) => {
                        let ticket = state.lan_host.write().ok().and_then(|mut h| {
                            let t = h.registry.download_tickets.get(ticket_id)?.clone();
                            if t.session_id != sess.session_id || Utc::now() > t.expires_at {
                                return None;
                            }
                            h.registry.download_tickets.remove(ticket_id)
                        });
                        match ticket {
                            Some(t) => match std::fs::read(&t.file_path) {
                                Ok(bytes) => {
                                    let _ = std::fs::remove_file(&t.file_path);
                                    let disp = format!("attachment; filename=\"{}\"", t.filename);
                                    build_bytes_response(
                                        200,
                                        "OK",
                                        &t.content_type,
                                        &bytes,
                                        &[("Content-Disposition", &disp)],
                                    )
                                }
                                Err(_) => json_response(404, "Not Found", &json!({ "ok": false, "error": "Export file missing." }), &[]),
                            },
                            None => json_response(404, "Not Found", &json!({ "ok": false, "error": "Download ticket invalid or expired." }), &[]),
                        }
                    }
                },
            }
        }

        // Reject unknown /api/* routes cleanly
        (_, p) if p.starts_with("/api/") => {
            json_response(404, "Not Found", &json!({ "ok": false, "error": "API route not found" }), &[])
        }

        // Offline Phygital DIAL Code resolver (QR landing page)
        ("GET", p) if p.starts_with("/dial/") => {
            let raw_code = p.trim_start_matches("/dial/").trim_end_matches('/');
            let school = get_school_name(&state)
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            let resolved = state.with_pool(|pool| {
                crate::commands::sunbird_cmd::resolve_dial_code_pool(pool, raw_code, "lan_qr_scan")
            });
            match resolved {
                Ok(Some(doc)) if doc.payload.status == "active" => {
                    let safe_code = doc.payload.code.replace('<', "&lt;");
                    let safe_label = doc.payload.label.replace('&', "&amp;").replace('<', "&lt;");
                    let safe_type = doc.payload.target_entity_type.replace('<', "&lt;");
                    let safe_id = doc.payload.target_entity_id.replace('<', "&lt;");
                    let html = format!(
                        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>DIAL {safe_code} — {school}</title></head><body style=\"margin:0;background:#F7F5F0;color:#1C1917;font-family:system-ui,-apple-system,sans-serif;padding:24px\"><div style=\"max-width:520px;margin:0 auto;background:#FFFDF9;border:1px solid #D6D3D1;border-radius:16px;padding:24px\"><div style=\"font-size:11px;text-transform:uppercase;letter-spacing:.08em;color:#1E513B;font-weight:700\">Phygital DIAL Code · {school}</div><h1 style=\"margin:10px 0 4px;font-size:22px\">{safe_label}</h1><p style=\"margin:0 0 16px;font-family:monospace;font-size:14px;color:#57534E\">{safe_code} · {safe_type}</p><p style=\"font-size:14px;line-height:1.5;color:#44403C\">Linked asset ID: <code>{safe_id}</code>. Total offline scans: <strong>{}</strong>.</p><a href=\"/?dial={safe_code}&type={safe_type}&id={safe_id}\" style=\"display:inline-block;margin-top:12px;background:#1E513B;color:#FFF;padding:10px 16px;border-radius:10px;text-decoration:none;font-size:14px;font-weight:600\">Open in MCraft</a></div></body></html>",
                        doc.payload.scan_count
                    );
                    build_bytes_response(200, "OK", "text/html; charset=utf-8", html.as_bytes(), &[])
                }
                Ok(Some(_)) => {
                    let html = "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"></head><body style=\"background:#F7F5F0;color:#1C1917;font-family:system-ui;padding:24px\"><h2>DIAL Code Revoked</h2><p>This printed code is no longer active.</p></body></html>";
                    build_bytes_response(410, "Gone", "text/html; charset=utf-8", html.as_bytes(), &[])
                }
                _ => {
                    let html = "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"></head><body style=\"background:#F7F5F0;color:#1C1917;font-family:system-ui;padding:24px\"><h2>DIAL Code Not Found</h2><p>Ask your teacher to check the code printed on the worksheet.</p></body></html>";
                    build_bytes_response(404, "Not Found", "text/html; charset=utf-8", html.as_bytes(), &[])
                }
            }
        }

        // Offline Ed25519 Certificate Verification Card
        ("GET", p) if p.starts_with("/verify/") => {
            let cert_code = p.trim_start_matches("/verify/").trim_end_matches('/');
            let res = state.with_pool(|pool| {
                crate::commands::sunbird_cmd::verify_credential_by_code_pool(pool, cert_code)
            });
            let (status_http, color, heading, body_html) = match res {
                Ok(v) if v.valid => (
                    200,
                    "#1E513B",
                    "Verified Offline Credential",
                    format!(
                        "<p><strong>Recipient:</strong> {}</p><p><strong>Award:</strong> {}</p><p><strong>Issuer:</strong> {}</p><p><strong>Issued:</strong> {}</p>",
                        v.recipient_name.unwrap_or_default().replace('<', "&lt;"),
                        v.title.unwrap_or_default().replace('<', "&lt;"),
                        v.issuer_name.unwrap_or_default().replace('<', "&lt;"),
                        v.issued_at.unwrap_or_default().chars().take(10).collect::<String>()
                    ),
                ),
                Ok(v) if v.status == "revoked" => (
                    200,
                    "#B45309",
                    "Credential Revoked",
                    format!("<p>{}</p>", v.reason.replace('<', "&lt;")),
                ),
                Ok(v) => (
                    404,
                    "#991B1B",
                    "Verification Failed",
                    format!("<p>{}</p>", v.reason.replace('<', "&lt;")),
                ),
                Err(_) => (
                    503,
                    "#991B1B",
                    "Verification Unavailable",
                    "<p>The school vault is currently locked.</p>".to_string(),
                ),
            };
            let safe_code = cert_code.replace('<', "&lt;");
            let html = format!(
                "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Verify {safe_code}</title></head><body style=\"margin:0;background:#F7F5F0;color:#1C1917;font-family:system-ui;padding:24px\"><div style=\"max-width:520px;margin:0 auto;background:#FFFDF9;border:2px solid {color};border-radius:16px;padding:24px\"><div style=\"font-size:11px;letter-spacing:.08em;text-transform:uppercase;color:{color};font-weight:700\">Ed25519 Offline Verification</div><h1 style=\"margin:8px 0 4px;font-size:22px;color:{color}\">{heading}</h1><p style=\"font-family:monospace;color:#57534E;font-size:13px\">{safe_code}</p><div style=\"margin-top:16px;font-size:14px;line-height:1.6\">{body_html}</div></div></body></html>"
            );
            build_bytes_response(status_http, "OK", "text/html; charset=utf-8", html.as_bytes(), &[])
        }

        // Offline Interactive Guided Study Bot Step API (read-only deterministic flow)
        ("GET", "/api/bot/step") => {
            let flow_key = req.query_param("flow").unwrap_or_else(|| "mcraft_study_faq_v1".into());
            let node_id = req.query_param("node").filter(|s| !s.trim().is_empty());
            let input = req.query_param("input").filter(|s| !s.trim().is_empty());
            let res = state.with_pool(|pool| {
                let _ = crate::commands::sunbird_cmd::ensure_default_chatbot_flows(pool);
                let id = format!("bot_{flow_key}");
                let doc = crate::storage::repo::get_json::<crate::domain::sunbird::ChatbotFlowPayload>(
                    pool,
                    crate::storage::repo::Table::ChatbotFlows,
                    &id,
                )?
                .ok_or_else(|| crate::error::AppError::NotFound(format!("Flow '{flow_key}' not found.")))?;
                Ok(crate::engines::chatbot_engine::step_flow(
                    &doc.payload,
                    node_id.as_deref(),
                    input.as_deref(),
                ))
            });
            match res {
                Ok(step) => json_response(200, "OK", &json!({ "ok": true, "step": step }), &[]),
                Err(e) => json_response(404, "Not Found", &json!({ "ok": false, "error": e.to_string() }), &[]),
            }
        }

        // Offline Mobile Interactive Guided Study Bot
        ("GET", "/bot") => {
            let school = get_school_name(&state)
                .replace('&', "&amp;")
                .replace('<', "&lt;");
            let html = format!(
                r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Study Bot — {school}</title></head><body style="margin:0;background:#F7F5F0;color:#1C1917;font-family:system-ui,-apple-system,sans-serif;padding:16px"><div style="max-width:540px;margin:0 auto;background:#FFFDF9;border:1px solid #D6D3D1;border-radius:16px;padding:20px"><div style="display:flex;justify-content:space-between;align-items:center"><div style="font-size:11px;text-transform:uppercase;letter-spacing:.08em;color:#1E513B;font-weight:700">Offline Study &amp; FAQ Bot · {school}</div><button id="rst" style="font-size:11px;background:#EDE9DF;border:1px solid #D6D3D1;border-radius:8px;padding:4px 10px;cursor:pointer">Restart</button></div><h1 style="font-size:19px;margin:8px 0 12px">Namaste! Quick Offline Helper</h1><div id="log" style="display:flex;flex-direction:column;gap:8px;max-height:52vh;overflow-y:auto;padding-bottom:8px"></div><div id="choices" style="display:flex;flex-wrap:wrap;gap:6px;margin:8px 0"></div><form id="frm" style="display:flex;gap:8px;margin-top:8px"><input id="inp" placeholder="Type answer or DIAL code (MC-CB10-SCI-4F9A)" style="flex:1;padding:10px 12px;border:1px solid #D6D3D1;border-radius:10px;font-size:14px"/><button type="submit" style="background:#1E513B;color:#fff;border:none;border-radius:10px;padding:10px 16px;font-weight:600">Send</button></form></div><script>var node=null;var log=document.getElementById('log'),ch=document.getElementById('choices'),inp=document.getElementById('inp');function add(t,me){{var d=document.createElement('div');d.textContent=t;d.style.cssText='padding:10px 12px;border-radius:10px;font-size:13px;line-height:1.45;'+(me?'background:#1E513B;color:#fff;margin-left:28px':'background:#F7F5F0;border:1px solid #E7E5E4;margin-right:28px');log.appendChild(d);log.scrollTop=log.scrollHeight;}}function render(s){{node=s.node_id;if(s.feedback)add(s.feedback,false);if(s.dial_code_lookup){{var a=document.createElement('a');a.href='/dial/'+encodeURIComponent(s.dial_code_lookup);a.textContent='Open DIAL '+s.dial_code_lookup+' →';a.style.cssText='display:inline-block;color:#1E513B;font-weight:600;font-size:13px;margin:2px 0';log.appendChild(a);}}add(s.text,false);ch.innerHTML='';(s.choices||[]).forEach(function(c){{var b=document.createElement('button');b.type='button';b.textContent=c.label;b.style.cssText='border:1px solid #1E513B;background:#EDF5F0;color:#1E513B;border-radius:999px;padding:6px 12px;font-size:12px;font-weight:600;cursor:pointer';b.onclick=function(){{send(c.value||c.label);}};ch.appendChild(b);}});}}function send(val){{var url='/api/bot/step?flow=mcraft_study_faq_v1'+(node?'&node='+encodeURIComponent(node):'')+(val?'&input='+encodeURIComponent(val):'');if(val)add(val,true);fetch(url).then(function(r){{return r.json();}}).then(function(d){{if(d.ok&&d.step)render(d.step);else add(d.error||'Unable to reach bot.',false);}}).catch(function(){{add('Offline connection interrupted.',false);}});}}document.getElementById('frm').onsubmit=function(e){{e.preventDefault();var v=inp.value.trim();if(!v)return;inp.value='';send(v);}};document.getElementById('rst').onclick=function(){{log.innerHTML='';node=null;send('');}};send('');</script></body></html>"#
            );
            build_bytes_response(200, "OK", "text/html; charset=utf-8", html.as_bytes(), &[])
        }

        // Zero-install SPA static serving
        ("GET", path) => serve_static_spa(&state, path),

        _ => json_response(405, "Method Not Allowed", &json!({ "ok": false, "error": "Method not allowed" }), &[]),
    };

    let _ = stream.write_all(&resp).await;
}

/// Normalizes a browser HTTP path to a safe Tauri `asset_resolver()` lookup key.
/// Returns `None` if the path attempts directory traversal (`..` or `\`).
pub(crate) fn normalize_spa_asset_key(req_path: &str) -> Option<String> {
    let without_query = req_path
        .split('?')
        .next()
        .unwrap_or("")
        .split('#')
        .next()
        .unwrap_or("");
    let trimmed = without_query.trim_start_matches('/');
    if trimmed.is_empty() {
        return Some("index.html".to_string());
    }
    if trimmed.contains('\\') || trimmed.split('/').any(|seg| seg == "..") {
        return None;
    }
    Some(trimmed.to_string())
}

fn try_serve_embedded_asset(state: &AppState, req_path: &str) -> Option<Vec<u8>> {
    let handle = state.app_handle.read().ok()?.clone()?;
    let resolver = handle.asset_resolver();
    let candidate = normalize_spa_asset_key(req_path).unwrap_or_else(|| "index.html".to_string());
    let (resolved_key, asset) = resolver
        .get(candidate.clone())
        .map(|a| (candidate, a))
        .or_else(|| resolver.get("index.html".to_string()).map(|a| ("index.html".to_string(), a)))?;
    let mime = {
        let by_ext = mime_type_for_path(Path::new(&resolved_key));
        if by_ext != "application/octet-stream" {
            by_ext.to_string()
        } else if !asset.mime_type.is_empty() {
            asset.mime_type
        } else {
            by_ext.to_string()
        }
    };
    Some(build_bytes_response(200, "OK", &mime, &asset.bytes, &[]))
}

fn serve_static_spa(state: &AppState, req_path: &str) -> Vec<u8> {
    // 1. Prefer filesystem dist/ when available (dev mode / explicit override / unit tests).
    if let Some(dist_dir) = resolve_dist_dir(state) {
        if let Ok(canon_root) = std::fs::canonicalize(&dist_dir) {
            let rel = normalize_spa_asset_key(req_path).unwrap_or_else(|| "index.html".to_string());
            let candidate = canon_root.join(&rel);
            let target = match std::fs::canonicalize(&candidate) {
                Ok(p) if p.starts_with(&canon_root) && p.is_file() => p,
                _ => canon_root.join("index.html"), // SPA history fallback
            };
            if let Ok(bytes) = std::fs::read(&target) {
                return build_bytes_response(200, "OK", mime_type_for_path(&target), &bytes, &[]);
            }
        }
    }

    // 2. Serve compiled-in Tauri v2 frontend assets (works in .dmg, .exe, .msi, .AppImage, .deb).
    if let Some(embedded) = try_serve_embedded_asset(state, req_path) {
        return embedded;
    }

    let safe_school = get_school_name(state)
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let html = format!(
        "<!doctype html><html><body style=\"font-family:system-ui;background:#F7F5F0;color:#1C1917;padding:32px\"><h2>MCraft School LAN Server</h2><p>Host is active for <strong>{safe_school}</strong>. Frontend assets could not be found in this build.</p></body></html>"
    );
    build_bytes_response(200, "OK", "text/html; charset=utf-8", html.as_bytes(), &[])
}

async fn spawn_udp_discovery_beacon(state: AppState, mut shutdown_rx: watch::Receiver<bool>) {
    let Ok(sock) = UdpSocket::bind(("0.0.0.0", DEFAULT_UDP_DISCOVERY_PORT)).await else {
        return;
    };
    let mut buf = [0u8; 512];
    loop {
        tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() { break; }
            }
            res = sock.recv_from(&mut buf) => {
                let Ok((n, src)) = res else { continue; };
                if !is_private_lan_ip(src.ip()) {
                    continue;
                }
                let msg = std::str::from_utf8(&buf[..n]).unwrap_or("").trim();
                if msg == UDP_DISCOVER_MAGIC {
                    let (school_name, host_ip, port) = state
                        .lan_host
                        .read()
                        .map(|h| (h.status.school_name.clone(), h.status.host_ip.clone(), h.status.port))
                        .unwrap_or_else(|_| (get_school_name(&state), detect_local_ipv4(), DEFAULT_SCHOOL_LAN_PORT));
                    let reply = DiscoveredLanHost {
                        protocol: "mcraft-lan-v1".to_string(),
                        school_name,
                        host_ip,
                        port,
                        app_version: env!("CARGO_PKG_VERSION").to_string(),
                        requires_join_code: true,
                    };
                    if let Ok(bytes) = serde_json::to_vec(&reply) {
                        let _ = sock.send_to(&bytes, src).await;
                    }
                }
            }
        }
    }
}

pub async fn start_school_lan_host(
    state: &AppState,
    port: Option<u16>,
    idle_timeout_mins: Option<u64>,
    enable_udp_beacon: bool,
) -> Result<SchoolLanHostStatus, AppError> {
    stop_school_lan_host(state);

    let bind_port = port.unwrap_or(DEFAULT_SCHOOL_LAN_PORT);
    let listener = TcpListener::bind(("0.0.0.0", bind_port))
        .await
        .map_err(|e| AppError::Network(format!("Could not bind School LAN port {bind_port}: {e}")))?;
    let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(bind_port);
    let host_ip = detect_local_ipv4();
    let school_name = get_school_name(state);
    let join_code = generate_session_pin();
    let idle = idle_timeout_mins.unwrap_or(30).clamp(5, 240);
    let url = format!("http://{host_ip}:{actual_port}");

    let status = SchoolLanHostStatus {
        running: true,
        host_ip,
        port: actual_port,
        join_code,
        school_name,
        url,
        idle_timeout_mins: idle,
        allow_teachers_start_student_lan: false,
        active_sessions: Vec::new(),
    };

    let (tx, mut rx) = watch::channel(false);
    {
        let mut host = state
            .lan_host
            .write()
            .map_err(|_| AppError::Database("LAN state lock poisoned".into()))?;
        host.status = status.clone();
        host.shutdown_tx = Some(tx);
        host.registry = Default::default();
    }

    if enable_udp_beacon {
        let beacon_state = state.clone();
        let beacon_rx = rx.clone();
        tokio::spawn(async move {
            spawn_udp_discovery_beacon(beacon_state, beacon_rx).await;
        });
    }

    let server_state = state.clone();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = rx.changed() => {
                    if *rx.borrow() { break; }
                }
                accepted = listener.accept() => {
                    let Ok((stream, peer)) = accepted else { continue; };
                    let conn_state = server_state.clone();
                    let conn_rx = rx.clone();
                    tokio::spawn(async move {
                        handle_connection(stream, peer, conn_state, conn_rx).await;
                    });
                }
            }
        }
    });

    Ok(snapshot_status(state))
}

pub fn stop_school_lan_host(state: &AppState) -> SchoolLanHostStatus {
    // Always tear down any active temporary internet tunnel when LAN server stops
    let _ = crate::engines::cloudflare_tunnel::stop_quick_tunnel(state);
    if let Ok(mut host) = state.lan_host.write() {
        if let Some(tx) = host.shutdown_tx.take() {
            let _ = tx.send(true);
        }
        let session_ids: Vec<String> = host
            .registry
            .sessions
            .values()
            .map(|s| s.session_id.clone())
            .collect();
        for sid in session_ids {
            let _ = host.events_tx.send(LanSyncEvent::SessionRevoked { session_id: sid });
        }
        host.registry = Default::default();
        host.status = SchoolLanHostStatus::default();
        return host.status.clone();
    }
    SchoolLanHostStatus::default()
}

pub fn get_school_lan_host_status(state: &AppState) -> SchoolLanHostStatus {
    snapshot_status(state)
}

pub fn regenerate_school_lan_join_code(state: &AppState) -> Result<SchoolLanHostStatus, AppError> {
    {
        let mut host = state
            .lan_host
            .write()
            .map_err(|_| AppError::Database("LAN state lock poisoned".into()))?;
        if !host.status.running {
            return Err(AppError::Validation("School LAN server is not running.".into()));
        }
        host.status.join_code = generate_session_pin();
    }
    Ok(snapshot_status(state))
}

pub fn revoke_school_lan_session(
    state: &AppState,
    session_id: &str,
) -> Result<SchoolLanHostStatus, AppError> {
    {
        let mut host = state
            .lan_host
            .write()
            .map_err(|_| AppError::Database("LAN state lock poisoned".into()))?;
        let token_key = host
            .registry
            .sessions
            .iter()
            .find(|(_, s)| s.session_id == session_id)
            .map(|(k, _)| k.clone());
        if let Some(k) = token_key {
            host.registry.sessions.remove(&k);
            let _ = host.events_tx.send(LanSyncEvent::SessionRevoked {
                session_id: session_id.to_string(),
            });
        }
    }
    Ok(snapshot_status(state))
}

pub async fn discover_lan_hosts(timeout_ms: u64) -> Vec<DiscoveredLanHost> {
    let mut found = Vec::<DiscoveredLanHost>::new();
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0").await else {
        return found;
    };
    let _ = sock.set_broadcast(true);
    let _ = sock
        .send_to(
            UDP_DISCOVER_MAGIC.as_bytes(),
            format!("255.255.255.255:{DEFAULT_UDP_DISCOVERY_PORT}"),
        )
        .await;

    let deadline = Instant::now() + Duration::from_millis(timeout_ms.clamp(300, 4000));
    let mut buf = [0u8; 2048];
    while Instant::now() < deadline {
        let remain = deadline.saturating_duration_since(Instant::now());
        match tokio::time::timeout(remain, sock.recv_from(&mut buf)).await {
            Ok(Ok((n, src))) if is_private_lan_ip(src.ip()) => {
                if let Ok(mut host) = serde_json::from_slice::<DiscoveredLanHost>(&buf[..n]) {
                    if host.protocol == "mcraft-lan-v1" {
                        if host.host_ip.is_empty() || host.host_ip == "0.0.0.0" {
                            host.host_ip = src.ip().to_string();
                        }
                        if !found
                            .iter()
                            .any(|h| h.host_ip == host.host_ip && h.port == host.port)
                        {
                            found.push(host);
                        }
                    }
                }
            }
            _ => break,
        }
    }
    found
}

/// Simple base64 encoder for Desktop Client file uploads (zero extra crates).
pub fn encode_base64(input: &[u8]) -> String {
    const ALPHA: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHA[((n >> 18) & 63) as usize] as char);
        out.push(ALPHA[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            ALPHA[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHA[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::onboarding_rbac_cmd::{
        complete_initial_setup_inner, CompleteInitialSetupInput, InitialTeacherInput,
        OrganizationProfile,
    };
    use crate::storage::db::init_pool;

    fn make_test_state() -> (AppState, PathBuf, String, String, String) {
        let dir = std::env::temp_dir().join(format!("mcraft_lan_test_{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let pool = init_pool(&dir.join("test.db"), "0".repeat(64)).unwrap();
        let state = AppState::new(dir.clone());
        *state.pool.lock().unwrap() = Some(pool);

        let setup = complete_initial_setup_inner(
            &state,
            CompleteInitialSetupInput {
                organization: OrganizationProfile {
                    school_name: "Kaveri Public School".into(),
                    institution_type: "school_k12".into(),
                    board_code: "CBSE".into(),
                    region_code: "KA".into(),
                    academic_calendar: "april_march".into(),
                    academic_year: "2026-2027".into(),
                    attendance_threshold: 75,
                    udise_code: None,
                    affiliation_no: None,
                    city: Some("Bengaluru".into()),
                    address: None,
                    contact_email: None,
                    contact_phone: None,
                },
                admin_name: "Principal Rao".into(),
                admin_designation: Some("Principal".into()),
                admin_email: None,
                admin_pin: "4321".into(),
                initial_teachers: vec![
                    InitialTeacherInput {
                        display_name: "Anita Sharma".into(),
                        role: "class_teacher".into(),
                        raw_pin: "1111".into(),
                        designation: None,
                        email: None,
                        subjects: vec!["Science".into()],
                    },
                    InitialTeacherInput {
                        display_name: "Vikram Patel".into(),
                        role: "subject_teacher".into(),
                        raw_pin: "2222".into(),
                        designation: None,
                        email: None,
                        subjects: vec!["Math".into()],
                    },
                ],
                load_demo_dataset: false,
                require_profile_login_on_launch: true,
            },
        )
        .unwrap();
        let admin_id = setup.available_profiles.iter().find(|p| p.is_primary_admin).unwrap().id.clone();
        let t1 = setup.available_profiles.iter().find(|p| p.role == "class_teacher").unwrap().id.clone();
        let t2 = setup.available_profiles.iter().find(|p| p.role == "subject_teacher").unwrap().id.clone();
        (state, dir, admin_id, t1, t2)
    }

    #[test]
    fn test_rfc1918_peer_ip_guard() {
        for ok in ["192.168.1.50", "10.0.0.5", "172.16.0.9", "127.0.0.1", "::1"] {
            assert!(is_private_lan_ip(ok.parse().unwrap()), "should accept {ok}");
        }
        for bad in ["8.8.8.8", "172.32.0.1", "198.51.100.1", "1.1.1.1"] {
            assert!(!is_private_lan_ip(bad.parse().unwrap()), "should reject {bad}");
        }
    }

    #[tokio::test]
    async fn test_lan_login_join_code_and_argon2_pin() {
        let (state, dir, _, t1, _) = make_test_state();
        let status = start_school_lan_host(&state, Some(0), Some(30), false).await.unwrap();
        let client = reqwest::Client::new();
        let base = format!("http://127.0.0.1:{}", status.port);

        // Wrong join code -> 401
        let r = client
            .post(format!("{base}/api/lan/login"))
            .json(&json!({ "join_code": "000000", "profile_id": t1, "pin": "1111" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status().as_u16(), 401);
        assert!(r
            .headers()
            .get("cache-control")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("no-store"));

        // Valid join code + PIN -> 200
        let ok = client
            .post(format!("{base}/api/lan/login"))
            .json(&json!({
                "join_code": status.join_code,
                "profile_id": t1,
                "pin": "1111",
                "device_label": "Test Laptop",
                "client_kind": "desktop_app"
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(ok.status().as_u16(), 200);

        // Wrong PIN 5 consecutive times -> 429 lockout
        for _ in 0..5 {
            let bad = client
                .post(format!("{base}/api/lan/login"))
                .json(&json!({ "join_code": status.join_code, "profile_id": t1, "pin": "9999" }))
                .send()
                .await
                .unwrap();
            assert_eq!(bad.status().as_u16(), 401);
        }
        let locked = client
            .post(format!("{base}/api/lan/login"))
            .json(&json!({ "join_code": status.join_code, "profile_id": t1, "pin": "1111" }))
            .send()
            .await
            .unwrap();
        assert_eq!(locked.status().as_u16(), 429);

        stop_school_lan_host(&state);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn test_lan_session_isolation_denylist_revocation_and_traversal() {
        let (state, dir, admin_id, t1, t2) = make_test_state();
        let local_before = state.current_session().unwrap();
        assert_eq!(local_before.profile_id, admin_id);

        let status = start_school_lan_host(&state, Some(0), Some(30), false).await.unwrap();
        let client = reqwest::Client::new();
        let base = format!("http://127.0.0.1:{}", status.port);

        let l1: Value = client
            .post(format!("{base}/api/lan/login"))
            .json(&json!({ "join_code": status.join_code, "profile_id": t1, "pin": "1111" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let l2: Value = client
            .post(format!("{base}/api/lan/login"))
            .json(&json!({ "join_code": status.join_code, "profile_id": t2, "pin": "2222" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();

        // Host PC local session MUST remain completely untouched!
        assert_eq!(state.current_session().unwrap().profile_id, admin_id);
        let tok1 = l1["token"].as_str().unwrap().to_string();
        let sid1 = l1["session_id"].as_str().unwrap().to_string();
        let tok2 = l2["token"].as_str().unwrap().to_string();

        // Each teacher sees their own scoped session
        let s1: Value = client
            .post(format!("{base}/api/lan/rpc"))
            .header("X-MCraft-Lan-Token", &tok1)
            .json(&json!({ "cmd": "get_active_session", "args": {} }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let s2: Value = client
            .post(format!("{base}/api/lan/rpc"))
            .header("X-MCraft-Lan-Token", &tok2)
            .json(&json!({ "cmd": "get_active_session", "args": {} }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(s1["data"]["role"], "class_teacher");
        assert_eq!(s2["data"]["role"], "subject_teacher");

        // Denylisted commands MUST return 403
        for cmd in [
            "reset_vault",
            "lock_vault",
            "dpdp_erase_student_data",
            "admin_delete_staff_profile",
            "run_academic_year_rollover",
        ] {
            let r = client
                .post(format!("{base}/api/lan/rpc"))
                .header("X-MCraft-Lan-Token", &tok1)
                .json(&json!({ "cmd": cmd, "args": {} }))
                .send()
                .await
                .unwrap();
            assert_eq!(r.status().as_u16(), 403, "{cmd} must be blocked over LAN");
        }

        // Upload path traversal MUST return 403
        let trav = client
            .post(format!("{base}/api/lan/rpc"))
            .header("X-MCraft-Lan-Token", &tok1)
            .json(&json!({ "cmd": "upload_submission_pdf", "args": { "file_ref": "../../etc/passwd" } }))
            .send()
            .await
            .unwrap();
        assert_eq!(trav.status().as_u16(), 403);

        // Revoking session 1 immediately invalidates its token (401)
        revoke_school_lan_session(&state, &sid1).unwrap();
        let revoked = client
            .post(format!("{base}/api/lan/rpc"))
            .header("X-MCraft-Lan-Token", &tok1)
            .json(&json!({ "cmd": "get_active_session", "args": {} }))
            .send()
            .await
            .unwrap();
        assert_eq!(revoked.status().as_u16(), 401);

        stop_school_lan_host(&state);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn test_lan_rpc_concurrent_attendance_writes() {
        let (state, dir, _, t1, _) = make_test_state();
        let status = start_school_lan_host(&state, Some(0), Some(30), false).await.unwrap();
        let client = reqwest::Client::new();
        let base = format!("http://127.0.0.1:{}", status.port);

        let login: Value = client
            .post(format!("{base}/api/lan/login"))
            .json(&json!({ "join_code": status.join_code, "profile_id": t1, "pin": "1111" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let tok = login["token"].as_str().unwrap().to_string();

        let mut handles = Vec::new();
        for i in 0..5 {
            let c = client.clone();
            let url = format!("{base}/api/lan/rpc");
            let t = tok.clone();
            handles.push(tokio::spawn(async move {
                c.post(&url)
                    .header("X-MCraft-Lan-Token", &t)
                    .json(&json!({
                        "cmd": "save_attendance_batch",
                        "args": {
                            "class_id": format!("cls_conc_{i}"),
                            "date": "2026-12-27",
                            "session_slot": "morning",
                            "entries": [
                                {
                                    "student_id": format!("stu_{i}"),
                                    "roll_no": "01",
                                    "student_name": format!("Student {i}"),
                                    "status": "present",
                                    "confidence": 1.0
                                }
                            ]
                        }
                    }))
                    .send()
                    .await
                    .unwrap()
            }));
        }

        for h in handles {
            let resp = h.await.unwrap();
            assert_eq!(resp.status().as_u16(), 200);
        }

        // Verify audit_logs captured lan:<role>:<id>@<ip> actor format
        let audit_count: i64 = state
            .with_pool(|pool| {
                let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
                Ok(conn
                    .query_row(
                        "SELECT COUNT(*) FROM audit_logs WHERE event_type = 'lan_attendance_saved' AND actor_id LIKE 'lan:class_teacher:%@127.0.0.1'",
                        [],
                        |r| r.get(0),
                    )
                    .unwrap_or(0))
            })
            .unwrap();
        assert_eq!(audit_count, 5);

        stop_school_lan_host(&state);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn test_lan_staff_chat_and_stickies_sync() {
        let (state, dir, _admin_id, t1_id, _t2_id) = make_test_state();
        let status = start_school_lan_host(&state, Some(0), Some(30), false).await.unwrap();
        let base = format!("http://127.0.0.1:{}", status.port);
        let client = reqwest::Client::new();

        let login: Value = client
            .post(format!("{base}/api/lan/login"))
            .json(&json!({ "join_code": status.join_code, "profile_id": t1_id, "pin": "1111" }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let tok = login["token"].as_str().unwrap().to_string();

        // 1. Default channels seeded & returned
        let ch_resp: Value = client
            .post(format!("{base}/api/lan/rpc"))
            .header("X-MCraft-Lan-Token", &tok)
            .json(&json!({ "cmd": "cf_list_channels", "args": {} }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(ch_resp["ok"], true);
        let channels = ch_resp["data"].as_array().unwrap();
        assert!(channels.iter().any(|c| c["id"] == "staffroom"));

        // 2. Create department channel attributed to LAN teacher
        let created_ch: Value = client
            .post(format!("{base}/api/lan/rpc"))
            .header("X-MCraft-Lan-Token", &tok)
            .json(&json!({ "cmd": "cf_create_channel", "args": { "name": "Physics Dept", "kind": "department" } }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(created_ch["ok"], true);
        assert_eq!(created_ch["data"]["id"], "physics-dept");
        assert_eq!(created_ch["data"]["created_by"], "Anita Sharma");

        // 3. Send message — strictly attributed to authenticated LAN teacher
        let sent: Value = client
            .post(format!("{base}/api/lan/rpc"))
            .header("X-MCraft-Lan-Token", &tok)
            .json(&json!({
                "cmd": "cf_send_message",
                "args": { "channelId": "physics-dept", "body": "Lab practical starts at 10:30 AM" }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(sent["ok"], true);
        assert_eq!(sent["data"]["sender_id"], t1_id);
        assert_eq!(sent["data"]["sender_name"], "Anita Sharma");
        assert_eq!(sent["data"]["sender_role"], "class_teacher");

        // 4. Sync messages reads it back
        let synced: Value = client
            .post(format!("{base}/api/lan/rpc"))
            .header("X-MCraft-Lan-Token", &tok)
            .json(&json!({ "cmd": "cf_sync_messages", "args": { "channelId": "physics-dept" } }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(synced["data"].as_array().unwrap().len(), 1);
        assert_eq!(synced["data"][0]["body"], "Lab practical starts at 10:30 AM");

        // 5. Stickies upsert & sync
        let stk: Value = client
            .post(format!("{base}/api/lan/rpc"))
            .header("X-MCraft-Lan-Token", &tok)
            .json(&json!({
                "cmd": "cf_upsert_sticky",
                "args": {
                    "sticky": {
                        "id": "stk_lan_1",
                        "column_id": "todo",
                        "title": "Print Grade 10 seating chart",
                        "notes": "Room 204",
                        "assignee_name": "Anita Sharma",
                        "color": "sage",
                        "updated_by": "spoofed_admin",
                        "updated_at": "",
                        "deleted": 0
                    }
                }
            }))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(stk["ok"], true);
        assert_eq!(stk["data"]["updated_by"], "Anita Sharma", "spoofed author must be overwritten");

        // 6. Secrets & deploy commands remain strictly blocked (403)
        let ws_blocked = client
            .post(format!("{base}/api/lan/rpc"))
            .header("X-MCraft-Lan-Token", &tok)
            .json(&json!({ "cmd": "cf_get_ws_connect_info", "args": {} }))
            .send()
            .await
            .unwrap();
        assert_eq!(ws_blocked.status().as_u16(), 403);

        let deploy_blocked = client
            .post(format!("{base}/api/lan/rpc"))
            .header("X-MCraft-Lan-Token", &tok)
            .json(&json!({ "cmd": "cf_deploy_one_click", "args": {} }))
            .send()
            .await
            .unwrap();
        assert_eq!(deploy_blocked.status().as_u16(), 403);

        stop_school_lan_host(&state);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn test_normalize_spa_asset_key() {
        assert_eq!(normalize_spa_asset_key("/"), Some("index.html".into()));
        assert_eq!(normalize_spa_asset_key(""), Some("index.html".into()));
        assert_eq!(
            normalize_spa_asset_key("/assets/index-abc123.js?v=1"),
            Some("assets/index-abc123.js".into())
        );
        assert_eq!(
            normalize_spa_asset_key("/students/123#notes"),
            Some("students/123".into())
        );
        assert_eq!(normalize_spa_asset_key("/../etc/passwd"), None);
        assert_eq!(normalize_spa_asset_key("/assets/../../secret"), None);
        assert_eq!(normalize_spa_asset_key("/assets\\win.js"), None);
    }
}
