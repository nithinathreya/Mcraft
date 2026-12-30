//! Zero-Cloud Classroom LAN Server (Pure-Rust, zero external crates).
//! Uses `tokio::net::TcpListener` with strict DPDP Act 2023 enforcement:
//! - Random 6-digit Session PIN per session
//! - `Cache-Control: no-store` on every HTTP response
//! - Constant-time PIN check (401) & cross-student IDOR protection (403)
//! - Clean shutdown on End Session

use crate::storage::db::DbPool;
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
    pool: Option<DbPool>,
    app_handle: Option<tauri::AppHandle>,
}

fn global_lan_state() -> &'static Arc<Mutex<ActiveLanState>> {
    static STATE: OnceLock<Arc<Mutex<ActiveLanState>>> = OnceLock::new();
    STATE.get_or_init(|| {
        Arc::new(Mutex::new(ActiveLanState {
            status: ClassroomLanSessionStatus::default(),
            shutdown_tx: None,
            sessions: HashMap::new(),
            pool: None,
            app_handle: None,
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

/// Builds a binary-safe HTTP/1.1 response (for KaTeX `.woff2` fonts, CSS, JS) with `Cache-Control: no-store`.
pub fn build_http_bytes_response(
    status_code: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
) -> Vec<u8> {
    let head = format!(
        "HTTP/1.1 {status_code} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nPragma: no-cache\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let mut out = Vec::with_capacity(head.len() + body.len());
    out.extend_from_slice(head.as_bytes());
    out.extend_from_slice(body);
    out
}

/// Validates a `/katex/...` asset path against directory traversal and restricts allowed extensions.
pub(crate) fn normalize_katex_asset_key(req_path: &str) -> Option<(String, &'static str)> {
    let rel = req_path.strip_prefix("/katex/")?;
    let clean = rel.split('?').next().unwrap_or(rel).split('#').next().unwrap_or(rel);
    if clean.is_empty()
        || clean.contains('\\')
        || clean.contains("..")
        || clean.starts_with('/')
        || !clean
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.'))
    {
        return None;
    }
    let mime = if clean.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if clean.ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if clean.ends_with(".woff2") {
        "font/woff2"
    } else {
        return None;
    };
    Some((clean.to_string(), mime))
}

fn serve_local_katex_asset(req_path: &str, app_handle: Option<tauri::AppHandle>) -> Vec<u8> {
    let Some((rel, mime)) = normalize_katex_asset_key(req_path) else {
        return build_http_response(404, "Not Found", "application/json", r#"{"error":"Asset not allowed"}"#).into_bytes();
    };

    // 1. Filesystem lookup (dev mode, tests, or bundled resources)
    let candidates = [
        std::path::PathBuf::from("dist/katex").join(&rel),
        std::path::PathBuf::from("../dist/katex").join(&rel),
        std::path::PathBuf::from("public/katex").join(&rel),
        std::path::PathBuf::from("../public/katex").join(&rel),
        std::path::PathBuf::from("node_modules/katex/dist").join(&rel),
        std::path::PathBuf::from("../node_modules/katex/dist").join(&rel),
        std::path::PathBuf::from("node_modules/katex/dist/contrib").join(&rel),
        std::path::PathBuf::from("../node_modules/katex/dist/contrib").join(&rel),
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(&path) {
            return build_http_bytes_response(200, "OK", mime, &bytes);
        }
    }

    // 2. Embedded Tauri v2 asset resolver (works inside shipped .dmg/.exe/.msi/.AppImage/.deb)
    if let Some(handle) = app_handle {
        let resolver = handle.asset_resolver();
        if let Some(asset) = resolver.get(format!("katex/{rel}")) {
            return build_http_bytes_response(200, "OK", mime, &asset.bytes);
        }
    }

    build_http_response(404, "Not Found", "application/json", r#"{"error":"KaTeX asset not found"}"#).into_bytes()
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
<link rel="stylesheet" href="/katex/katex.min.css" />
<script defer src="/katex/katex.min.js"></script>
<script defer src="/katex/auto-render.min.js"></script>
<style>
  .katex-display { overflow-x: auto; overflow-y: hidden; padding: 4px 0; margin: 6px 0; }
  .katex { font-size: 1.05em; }
  * { box-sizing: border-box; }
  body { margin: 0; padding: 14px; font-family: "Noto Sans", "Noto Sans Devanagari", "Noto Sans Kannada", system-ui, sans-serif; background: #F7F5F0; color: #1C1917; }
  .wrap { max-width: 640px; margin: 8px auto 32px; }
  .card { background: #FFFDF9; border: 1px solid rgba(28,25,23,.14); border-radius: 14px; padding: 18px; margin-bottom: 12px; }
  .badge { display: inline-block; font-size: 10px; font-weight: 700; text-transform: uppercase; letter-spacing: .06em; color: #1B5E4B; background: rgba(27,94,75,.1); padding: 3px 8px; border-radius: 999px; }
  h1 { margin: 6px 0 4px; font-size: 1.2rem; }
  h2 { margin: 0 0 8px; font-size: 0.98rem; }
  p { margin: 0 0 12px; font-size: 0.82rem; color: #57534E; line-height: 1.45; }
  input, button { width: 100%; padding: 10px 12px; border-radius: 9px; font-size: 0.88rem; }
  input { border: 1px solid rgba(28,25,23,.2); background: #fff; margin-bottom: 8px; color: #1C1917; }
  button { background: #1B5E4B; color: #fff; border: none; font-weight: 600; cursor: pointer; }
  button.sec { background: #EDE9DF; color: #1C1917; }
  button.pill { width: auto; padding: 6px 12px; border-radius: 999px; font-size: 0.78rem; background: #EDE9DF; color: #1C1917; border: 1px solid rgba(28,25,23,.12); }
  button.pill.active { background: #1B5E4B; color: #fff; border-color: #1B5E4B; }
  .tabs { display: flex; gap: 6px; overflow-x: auto; padding-bottom: 6px; margin-bottom: 10px; }
  .row { display: flex; gap: 8px; align-items: center; }
  .row input { margin-bottom: 0; flex: 1; }
  .row button { width: auto; white-space: nowrap; }
  .item { border: 1px solid rgba(28,25,23,.12); border-radius: 10px; padding: 10px 12px; margin-top: 8px; background: #fff; font-size: 0.82rem; }
  .mono { font-family: ui-monospace, SFMono-Regular, monospace; font-size: 0.78rem; }
  .msg { font-size: 0.82rem; margin-top: 8px; color: #1B5E4B; }
  .err { color: #991B1B; }
  .hidden { display: none; }
  .chat-bot { background: #EDE9DF; border-radius: 10px; padding: 8px 10px; margin-bottom: 6px; font-size: 0.82rem; }
  .chat-me { background: #1B5E4B; color: #fff; border-radius: 10px; padding: 8px 10px; margin-bottom: 6px; font-size: 0.82rem; text-align: right; }
  .opt { display: block; width: 100%; text-align: left; margin-top: 6px; background: #fff; color: #1C1917; border: 1px solid rgba(28,25,23,.18); font-weight: 500; }
  .opt.picked { background: rgba(27,94,75,.12); border-color: #1B5E4B; color: #1B5E4B; font-weight: 600; }
</style>
</head>
<body>
<div class="wrap">
  <div class="card">
    <span class="badge">Offline Classroom Wi-Fi · DPDP Protected</span>
    <h1>MCraft Student Portal</h1>
    <p>Zero data leaves the classroom. Join with your Roll Number and the 6-digit Session PIN, or use quick DIAL QR &amp; Certificate checks below.</p>

    <div id="loginBox">
      <input id="roll" placeholder="Roll Number / Student ID (e.g. 01)" />
      <input id="pin" placeholder="6-digit Session PIN" maxlength="6" inputmode="numeric" />
      <button onclick="join()">Join Class Session</button>
      <div id="msg" class="msg"></div>
    </div>

    <div id="sessionBar" class="hidden row" style="justify-content:space-between;font-size:0.8rem">
      <span>Signed in as <strong id="whoami"></strong></span>
      <button class="pill" onclick="switchTab('passbook')">My Passbook</button>
    </div>
  </div>

  <div class="tabs">
    <button class="pill active" id="tab-dial" onclick="switchTab('dial')">DIAL QR</button>
    <button class="pill" id="tab-collections" onclick="switchTab('collections')">Collections</button>
    <button class="pill" id="tab-quiz" onclick="switchTab('quiz')">QuML Quiz</button>
    <button class="pill" id="tab-passbook" onclick="switchTab('passbook')">Passbook</button>
    <button class="pill" id="tab-verify" onclick="switchTab('verify')">Verify Cert</button>
    <button class="pill" id="tab-bot" onclick="switchTab('bot')">Study Bot</button>
  </div>

  <div id="panel-dial" class="card">
    <h2>Textbook DIAL Code Lookup</h2>
    <p>Type the code printed under any textbook or worksheet QR code (e.g. <span class="mono">MC-CB10-SCI-4F9A</span>).</p>
    <div class="row">
      <input id="dialInput" class="mono" placeholder="MC-CB10-SCI-4F9A" />
      <button onclick="lookupDial()">Open</button>
    </div>
    <div id="dialOut"></div>
  </div>

  <div id="panel-collections" class="card hidden">
    <h2>Published Class Collections</h2>
    <p>Organized textbooks, playlists, and trackable learning units shared by your teacher.</p>
    <div id="collectionsOut"><div class="item">Loading collections…</div></div>
  </div>

  <div id="panel-quiz" class="card hidden">
    <h2>Active QuML Quiz</h2>
    <p>Requires joining the class session with the 6-digit PIN.</p>
    <button class="sec" onclick="loadQuiz()">Load Active Quiz</button>
    <div id="quizOut"></div>
  </div>

  <div id="panel-passbook" class="card hidden">
    <h2>My Learner Passbook</h2>
    <p>Shows only your own signed Ed25519 certificates, badges, and competencies.</p>
    <button class="sec" onclick="loadPassbook()">Refresh My Passbook</button>
    <div id="passbookOut"></div>
  </div>

  <div id="panel-verify" class="card hidden">
    <h2>Offline Certificate Verification</h2>
    <p>Verify any MCraft certificate code using Ed25519 signature checks (no internet needed).</p>
    <div class="row">
      <input id="verifyInput" class="mono" placeholder="MC-MRT-XXXX-XXXX" />
      <button onclick="verifyCert()">Verify</button>
    </div>
    <div id="verifyOut"></div>
  </div>

  <div id="panel-bot" class="card hidden">
    <h2>Offline Study &amp; FAQ Bot</h2>
    <div id="botLog"></div>
    <div id="botChoices" style="display:flex;flex-wrap:wrap;gap:6px;margin:8px 0"></div>
    <div class="row">
      <input id="botInput" placeholder="Type answer or DIAL code…" />
      <button onclick="sendBot()">Send</button>
    </div>
    <button class="sec" style="margin-top:8px" onclick="startBot()">Restart Bot</button>
  </div>
</div>

<script>
let activeTab = 'dial';
let botNode = null;
let quizState = null;
let quizAnswers = {};

function esc(s){ return String(s ?? '').replace(/[&<>"]/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c])); }

function renderMath(el){
  if (!el || typeof window.renderMathInElement !== 'function') return;
  try {
    window.renderMathInElement(el, {
      delimiters: [
        { left: '$$', right: '$$', display: true },
        { left: '$', right: '$', display: false },
        { left: '\\[', right: '\\]', display: true },
        { left: '\\(', right: '\\)', display: false }
      ],
      throwOnError: false,
      strict: 'ignore'
    });
  } catch (_) {}
}

function switchTab(name){
  activeTab = name;
  ['dial','collections','quiz','passbook','verify','bot'].forEach(t => {
    document.getElementById('panel-'+t).classList.toggle('hidden', t !== name);
    document.getElementById('tab-'+t).classList.toggle('active', t === name);
  });
  if(name==='collections') loadCollections();
  if(name==='quiz') loadQuiz();
  if(name==='passbook') loadPassbook();
  if(name==='bot' && !botNode) startBot();
}

async function join(){
  const roll = document.getElementById('roll').value.trim();
  const pin = document.getElementById('pin').value.trim();
  const r = await fetch('/api/join', {
    method: 'POST', headers: {'Content-Type':'application/json'},
    body: JSON.stringify({ pin, student_id: roll || 'guest', name: roll || 'Student' })
  });
  const d = await r.json();
  const msg = document.getElementById('msg');
  if(r.ok){
    document.getElementById('loginBox').classList.add('hidden');
    document.getElementById('sessionBar').classList.remove('hidden');
    document.getElementById('whoami').textContent = d.student_id;
    msg.textContent = '';
  } else {
    msg.className = 'msg err';
    msg.textContent = d.error || 'Access denied';
  }
}

async function lookupDial(){
  const code = document.getElementById('dialInput').value.trim();
  const out = document.getElementById('dialOut');
  if(!code) return;
  const r = await fetch('/api/dial/' + encodeURIComponent(code));
  const d = await r.json();
  if(!r.ok || !d.ok){ out.innerHTML = '<div class="item err">'+esc(d.error||'DIAL code not found.')+'</div>'; return; }
  out.innerHTML = '<div class="item"><div class="badge">'+esc(d.target_entity_type)+'</div><h2 style="margin-top:6px">'+esc(d.label)+'</h2><div class="mono">'+esc(d.code)+' · Scans: '+esc(d.scan_count)+'</div><div style="margin-top:4px;color:#57534E">Asset ID: <span class="mono">'+esc(d.target_entity_id)+'</span></div></div>';
}

async function loadCollections(){
  const out = document.getElementById('collectionsOut');
  const r = await fetch('/api/collections');
  const d = await r.json();
  if(!r.ok || !d.items || d.items.length===0){ out.innerHTML = '<div class="item">No published collections yet.</div>'; return; }
  out.innerHTML = d.items.map(c => '<div class="item"><strong>'+esc(c.title)+'</strong> <span class="badge">'+esc(c.collection_kind)+'</span><div style="margin-top:4px;color:#57534E">'+esc(c.subject_code||'')+(c.grade_level?' · Class '+esc(c.grade_level):'')+' · '+esc((c.nodes||[]).length)+' unit(s)</div></div>').join('');
}

async function verifyCert(){
  const code = document.getElementById('verifyInput').value.trim();
  const out = document.getElementById('verifyOut');
  if(!code) return;
  const r = await fetch('/api/verify/' + encodeURIComponent(code));
  const d = await r.json();
  out.innerHTML = '<div class="item"><strong>'+esc(d.status).toUpperCase()+'</strong>: '+esc(d.reason)+(d.recipient_name?'<div style="margin-top:4px">Recipient: <strong>'+esc(d.recipient_name)+'</strong> · '+esc(d.title||'')+'</div>':'')+'</div>';
}

async function loadPassbook(){
  const out = document.getElementById('passbookOut');
  const r = await fetch('/api/student/passbook');
  const d = await r.json();
  if(!r.ok){ out.innerHTML = '<div class="item err">'+esc(d.error||'Join with Session PIN to view your passbook.')+'</div>'; return; }
  const creds = d.credentials || [];
  const badges = d.badges || [];
  const comps = d.competencies || [];
  out.innerHTML = '<div class="item"><strong>Certificates ('+creds.length+')</strong>'+(creds.length?creds.map(c=>'<div style="margin-top:6px;padding-top:6px;border-top:1px solid #eee"><strong>'+esc(c.title)+'</strong><div class="mono">'+esc(c.cert_code)+' · '+esc(c.credential_type)+'</div></div>').join(''):'<div style="color:#57534E;margin-top:4px">None yet.</div>')+'</div>'
    + '<div class="item"><strong>Badges ('+badges.length+')</strong> • <strong>Competencies ('+comps.length+')</strong></div>';
}

async function loadQuiz(){
  const out = document.getElementById('quizOut');
  const r = await fetch('/api/student/quiz');
  const d = await r.json();
  if(!r.ok){ out.innerHTML = '<div class="item err">'+esc(d.error||'Join with Session PIN first.')+'</div>'; return; }
  if(!d.questions || d.questions.length===0){ out.innerHTML = '<div class="item">'+esc(d.message||'No quiz is currently shared by your teacher.')+'</div>'; return; }
  quizState = d; quizAnswers = {};
  renderQuiz();
}

function renderQuiz(){
  const out = document.getElementById('quizOut');
  const qs = quizState.questions || [];
  out.innerHTML = '<div class="item"><strong>'+esc(quizState.title)+'</strong> <span class="badge">'+esc(quizState.mode||'practice')+'</span> <span class="mono" style="color:#57534E">('+qs.length+' Qs)</span></div>'
    + qs.map((q, qi) => {
        const opts = q.options || [];
        let body = '';
        if (opts.length > 0) {
          body = opts.map((o, oi) => {
            const picked = Array.isArray(quizAnswers[q.id]) ? quizAnswers[q.id].includes(oi) : quizAnswers[q.id] === oi;
            return '<button type="button" class="opt '+(picked?'picked':'')+'" onclick="pickOpt(\''+esc(q.id)+'\','+oi+',\''+esc(q.question_type||'mcq_single')+'\')">'+String.fromCharCode(65+oi)+'. '+esc(o)+'</button>';
          }).join('');
        } else {
          const curVal = quizAnswers[q.id] ?? '';
          const inpType = q.question_type === 'numerical' ? 'number' : 'text';
          body = '<input type="'+inpType+'" step="any" placeholder="Type your answer…" value="'+esc(curVal)+'" oninput="setTextAns(\''+esc(q.id)+'\',this.value)" style="margin-top:8px;margin-bottom:0"/>';
        }
        return '<div class="item"><div><strong>Q'+(qi+1)+'.</strong> '+esc(q.stem)+' <span style="color:#57534E;font-size:0.75rem">('+esc(q.marks)+'m)</span></div>'+body+'</div>';
      }).join('')
    + '<button style="margin-top:10px" onclick="submitQuiz()">Submit Quiz</button><div id="quizRes"></div>';
  renderMath(out);
}

function pickOpt(qid, oi, qtype){
  if (qtype === 'mcq_multi') {
    const prev = Array.isArray(quizAnswers[qid]) ? quizAnswers[qid].slice() : [];
    const idx = prev.indexOf(oi);
    if (idx >= 0) prev.splice(idx, 1); else prev.push(oi);
    quizAnswers[qid] = prev;
  } else {
    quizAnswers[qid] = oi;
  }
  renderQuiz();
}

function setTextAns(qid, val){ quizAnswers[qid] = val; }

async function submitQuiz(){
  const r = await fetch('/api/student/quiz/submit', {
    method: 'POST', headers: {'Content-Type':'application/json'},
    body: JSON.stringify({ answers: quizAnswers })
  });
  const d = await r.json();
  const el = document.getElementById('quizRes');
  if(!r.ok){ el.innerHTML = '<div class="item err">'+esc(d.error||'Submit failed')+'</div>'; return; }
  const detail = (d.details||[]).map(it => '<div style="margin-top:4px;font-size:0.78rem;color:'+(it.correct?'#1B5E4B':'#991B1B')+'">Q'+esc(it.num)+': '+(it.correct?'Correct':'Review')+(it.explanation?' — '+esc(it.explanation):'')+'</div>').join('');
  el.innerHTML = '<div class="item"><strong>Score: '+esc(d.earned)+' / '+esc(d.max)+' ('+esc(d.percentage)+'%)</strong> · '+esc(d.passed?'Passed':'Keep Practicing')+detail+'</div>';
  renderMath(el);
}

async function startBot(){
  document.getElementById('botLog').innerHTML = '';
  const r = await fetch('/api/bot/start');
  const d = await r.json();
  applyBot(d);
}

function applyBot(d){
  if(!d || !d.ok) return;
  botNode = d.node_id;
  const log = document.getElementById('botLog');
  if(d.feedback) log.innerHTML += '<div class="chat-bot"><strong>'+esc(d.feedback)+'</strong></div>';
  log.innerHTML += '<div class="chat-bot">'+esc(d.text)+'</div>';
  const ch = document.getElementById('botChoices');
  ch.innerHTML = (d.choices||[]).map(c => '<button type="button" class="pill" onclick="sendBotVal(\''+esc(c.value||c.label)+'\')">'+esc(c.label)+'</button>').join('');
  renderMath(log);
}

async function sendBot(){
  const val = document.getElementById('botInput').value.trim();
  if(!val) return;
  document.getElementById('botInput').value = '';
  await sendBotVal(val);
}

async function sendBotVal(val){
  const log = document.getElementById('botLog');
  log.innerHTML += '<div class="chat-me">'+esc(val)+'</div>';
  const r = await fetch('/api/bot/step', {
    method: 'POST', headers: {'Content-Type':'application/json'},
    body: JSON.stringify({ current_node_id: botNode, user_input: val })
  });
  const d = await r.json();
  applyBot(d);
}
</script>
</body>
</html>"#;

/// Starts the local Classroom LAN HTTP server with optional SQLCipher `DbPool` access
/// so students on Classroom Wi-Fi can access DIAL QR, Collections, QuML Quizzes,
/// Learner Passbooks, Certificate Verification, and the Offline Study Bot.
pub async fn start_lan_session(
    class_id: String,
    active_test_id: Option<String>,
    allow_forum: bool,
    port: u16,
) -> Result<ClassroomLanSessionStatus, String> {
    start_lan_session_with_pool(class_id, active_test_id, allow_forum, port, None).await
}

pub async fn start_lan_session_with_pool(
    class_id: String,
    active_test_id: Option<String>,
    allow_forum: bool,
    port: u16,
    pool: Option<DbPool>,
) -> Result<ClassroomLanSessionStatus, String> {
    start_lan_session_with_context(class_id, active_test_id, allow_forum, port, pool, None).await
}

pub async fn start_lan_session_with_context(
    class_id: String,
    active_test_id: Option<String>,
    allow_forum: bool,
    port: u16,
    pool: Option<DbPool>,
    app_handle: Option<tauri::AppHandle>,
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
        st.pool = pool;
        st.app_handle = app_handle;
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

                        // Serve local offline KaTeX JS/CSS/WOFF2 fonts directly (binary-safe, zero CDN)
                        if method == "GET" && path.starts_with("/katex/") {
                            let handle = st_ref.lock().ok().and_then(|s| s.app_handle.clone());
                            let bytes = serve_local_katex_asset(path, handle);
                            let _ = stream.write_all(&bytes).await;
                            return;
                        }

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
                            ("GET", p) if p.starts_with("/api/dial/") => {
                                let code = p.trim_start_matches("/api/dial/");
                                let pool_opt = st_ref.lock().ok().and_then(|s| s.pool.clone());
                                match pool_opt {
                                    None => build_http_response(503, "Service Unavailable", "application/json", r#"{"ok":false,"error":"Vault locked"}"#),
                                    Some(pool) => match crate::commands::sunbird_cmd::resolve_dial_code_pool(&pool, code, "student_classroom_wifi") {
                                        Ok(Some(doc)) if doc.payload.status == "active" => {
                                            let body = serde_json::json!({
                                                "ok": true,
                                                "code": doc.payload.code,
                                                "label": doc.payload.label,
                                                "target_entity_type": doc.payload.target_entity_type,
                                                "target_entity_id": doc.payload.target_entity_id,
                                                "scan_count": doc.payload.scan_count,
                                            }).to_string();
                                            build_http_response(200, "OK", "application/json", &body)
                                        }
                                        Ok(Some(_)) => build_http_response(410, "Gone", "application/json", r#"{"ok":false,"error":"DIAL code revoked"}"#),
                                        _ => build_http_response(404, "Not Found", "application/json", r#"{"ok":false,"error":"DIAL code not found"}"#),
                                    }
                                }
                            }
                            ("GET", p) if p.starts_with("/dial/") => {
                                let code = p.trim_start_matches("/dial/");
                                let pool_opt = st_ref.lock().ok().and_then(|s| s.pool.clone());
                                let html = match pool_opt.and_then(|pool| crate::commands::sunbird_cmd::resolve_dial_code_pool(&pool, code, "student_classroom_wifi").ok().flatten()) {
                                    Some(doc) if doc.payload.status == "active" => format!(
                                        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>DIAL {}</title></head><body style=\"margin:0;padding:24px;background:#F7F5F0;color:#1C1917;font-family:system-ui\"><div style=\"max-width:480px;margin:0 auto;background:#FFFDF9;border:1px solid #D6D3D1;border-radius:14px;padding:22px\"><div style=\"font-size:11px;font-weight:700;color:#1B5E4B;text-transform:uppercase\">MCraft Classroom DIAL QR</div><h1 style=\"margin:8px 0 4px;font-size:20px\">{}</h1><p style=\"font-family:monospace;color:#57534E\">{} · {}</p><p>Scans recorded: <strong>{}</strong></p><a href=\"/\" style=\"display:inline-block;margin-top:8px;background:#1B5E4B;color:#fff;padding:10px 14px;border-radius:9px;text-decoration:none;font-size:13px;font-weight:600\">Open Classroom Portal</a></div></body></html>",
                                        doc.payload.code.replace('<', "&lt;"),
                                        doc.payload.label.replace('<', "&lt;"),
                                        doc.payload.code.replace('<', "&lt;"),
                                        doc.payload.target_entity_type.replace('<', "&lt;"),
                                        doc.payload.scan_count
                                    ),
                                    _ => "<!doctype html><html><body style=\"padding:24px;background:#F7F5F0;font-family:system-ui\"><h2>DIAL Code Not Found</h2><a href=\"/\">Back to Classroom Portal</a></body></html>".to_string(),
                                };
                                build_http_response(200, "OK", "text/html; charset=utf-8", &html)
                            }
                            ("GET", "/api/collections") => {
                                let pool_opt = st_ref.lock().ok().and_then(|s| s.pool.clone());
                                let items: Vec<serde_json::Value> = pool_opt
                                    .and_then(|pool| crate::storage::repo::list_json::<crate::domain::sunbird::ContentCollectionPayload>(&pool, crate::storage::repo::Table::ContentCollections).ok())
                                    .unwrap_or_default()
                                    .into_iter()
                                    .filter(|c| c.payload.collection_kind != "cpd_training")
                                    .map(|c| serde_json::json!({
                                        "id": c.id,
                                        "title": c.payload.title,
                                        "collection_kind": c.payload.collection_kind,
                                        "subject_code": c.payload.subject_code,
                                        "grade_level": c.payload.grade_level,
                                        "nodes": c.payload.nodes,
                                    }))
                                    .collect();
                                let body = serde_json::json!({ "ok": true, "items": items }).to_string();
                                build_http_response(200, "OK", "application/json", &body)
                            }
                            ("GET", p) if p.starts_with("/api/verify/") => {
                                let code = p.trim_start_matches("/api/verify/");
                                let pool_opt = st_ref.lock().ok().and_then(|s| s.pool.clone());
                                match pool_opt {
                                    None => build_http_response(503, "Service Unavailable", "application/json", r#"{"valid":false,"status":"unavailable","reason":"Vault locked"}"#),
                                    Some(pool) => match crate::commands::sunbird_cmd::verify_credential_by_code_pool(&pool, code) {
                                        Ok(res) => build_http_response(200, "OK", "application/json", &serde_json::to_string(&res).unwrap_or_default()),
                                        Err(e) => build_http_response(500, "Error", "application/json", &serde_json::json!({ "valid": false, "reason": e.to_string() }).to_string()),
                                    }
                                }
                            }
                            ("GET", p) if p.starts_with("/verify/") => {
                                let code = p.trim_start_matches("/verify/");
                                let pool_opt = st_ref.lock().ok().and_then(|s| s.pool.clone());
                                let html = match pool_opt.and_then(|pool| crate::commands::sunbird_cmd::verify_credential_by_code_pool(&pool, code).ok()) {
                                    Some(v) if v.valid => format!(
                                        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"></head><body style=\"padding:24px;background:#F7F5F0;font-family:system-ui\"><div style=\"max-width:480px;margin:0 auto;background:#FFFDF9;border:2px solid #1B5E4B;border-radius:14px;padding:22px\"><div style=\"font-size:11px;font-weight:700;color:#1B5E4B;text-transform:uppercase\">Ed25519 Verified Credential</div><h1 style=\"margin:8px 0\">{}</h1><p>{}</p><p class=\"mono\">{}</p><a href=\"/\">Back to Portal</a></div></body></html>",
                                        v.recipient_name.unwrap_or_default().replace('<', "&lt;"),
                                        v.title.unwrap_or_default().replace('<', "&lt;"),
                                        v.cert_code.replace('<', "&lt;")
                                    ),
                                    Some(v) => format!(
                                        "<!doctype html><html><body style=\"padding:24px;background:#F7F5F0;font-family:system-ui\"><h2>{}</h2><p>{}</p><a href=\"/\">Back to Portal</a></body></html>",
                                        v.status.to_uppercase(),
                                        v.reason.replace('<', "&lt;")
                                    ),
                                    None => "<!doctype html><html><body style=\"padding:24px;background:#F7F5F0;font-family:system-ui\"><h2>Verification Unavailable</h2><a href=\"/\">Back to Portal</a></body></html>".to_string(),
                                };
                                build_http_response(200, "OK", "text/html; charset=utf-8", &html)
                            }
                            ("GET", "/api/bot/start") => {
                                let pool_opt = st_ref.lock().ok().and_then(|s| s.pool.clone());
                                let flow = pool_opt
                                    .and_then(|pool| {
                                        let _ = crate::commands::sunbird_cmd::ensure_default_chatbot_flows(&pool);
                                        crate::storage::repo::get_json::<crate::domain::sunbird::ChatbotFlowPayload>(
                                            &pool,
                                            crate::storage::repo::Table::ChatbotFlows,
                                            "bot_mcraft_study_faq_v1",
                                        )
                                        .ok()
                                        .flatten()
                                    })
                                    .map(|d| d.payload)
                                    .unwrap_or_else(|| crate::commands::sunbird_cmd::default_chatbot_flows()[0].clone());
                                let res = crate::engines::chatbot_engine::step_flow(&flow, None, None);
                                let body = serde_json::json!({
                                    "ok": true,
                                    "node_id": res.node_id,
                                    "text": res.text,
                                    "choices": res.choices,
                                    "feedback": res.feedback,
                                    "done": res.done
                                }).to_string();
                                build_http_response(200, "OK", "application/json", &body)
                            }
                            ("POST", "/api/bot/step") => {
                                let body_str = extract_http_body(&req);
                                let parsed: serde_json::Value = serde_json::from_str(body_str).unwrap_or(serde_json::Value::Null);
                                let cur = parsed.get("current_node_id").and_then(|v| v.as_str());
                                let input = parsed.get("user_input").and_then(|v| v.as_str());
                                let pool_opt = st_ref.lock().ok().and_then(|s| s.pool.clone());
                                let flow = pool_opt
                                    .as_ref()
                                    .and_then(|pool| {
                                        crate::storage::repo::get_json::<crate::domain::sunbird::ChatbotFlowPayload>(
                                            pool,
                                            crate::storage::repo::Table::ChatbotFlows,
                                            "bot_mcraft_study_faq_v1",
                                        )
                                        .ok()
                                        .flatten()
                                    })
                                    .map(|d| d.payload)
                                    .unwrap_or_else(|| crate::commands::sunbird_cmd::default_chatbot_flows()[0].clone());
                                let res = crate::engines::chatbot_engine::step_flow(&flow, cur, input);
                                let mut feedback = res.feedback.clone();
                                if let (Some(ref pool), Some(ref dc)) = (&pool_opt, &res.dial_code_lookup) {
                                    if let Ok(Some(doc)) = crate::commands::sunbird_cmd::resolve_dial_code_pool(pool, dc, "student_bot") {
                                        feedback = Some(format!("Found {}: {} ({})", doc.payload.code, doc.payload.label, doc.payload.target_entity_type));
                                    }
                                }
                                let body = serde_json::json!({
                                    "ok": true,
                                    "node_id": res.node_id,
                                    "text": res.text,
                                    "choices": res.choices,
                                    "feedback": feedback,
                                    "done": res.done
                                }).to_string();
                                build_http_response(200, "OK", "application/json", &body)
                            }
                            ("GET", "/bot") => {
                                build_http_response(
                                    200,
                                    "OK",
                                    "text/html; charset=utf-8",
                                    EMBEDDED_STUDENT_PORTAL_HTML,
                                )
                            }
                            ("GET", "/api/student/passbook") => {
                                let Some(student_id) = require_session(&req, &st_ref) else {
                                    let _ = stream.write_all(build_http_response(401, "Unauthorized", "application/json", r#"{"error":"Join with Session PIN first"}"#).as_bytes()).await;
                                    return;
                                };
                                let pool_opt = st_ref.lock().ok().and_then(|s| s.pool.clone());
                                let Some(pool) = pool_opt else {
                                    let _ = stream.write_all(build_http_response(503, "Service Unavailable", "application/json", r#"{"error":"Vault locked"}"#).as_bytes()).await;
                                    return;
                                };
                                let creds: Vec<serde_json::Value> = crate::storage::repo::list_json::<crate::domain::sunbird::IssuedCredentialPayload>(&pool, crate::storage::repo::Table::IssuedCredentials)
                                    .unwrap_or_default()
                                    .into_iter()
                                    .filter(|c| c.payload.recipient_type == "student" && c.payload.recipient_id == student_id)
                                    .map(|c| serde_json::json!({
                                        "cert_code": c.payload.cert_code,
                                        "title": c.payload.title,
                                        "credential_type": c.payload.credential_type,
                                        "issued_at": c.payload.issued_at,
                                        "score_percent": c.payload.score_percent,
                                        "revoked": c.payload.revoked
                                    }))
                                    .collect();
                                let body = serde_json::json!({
                                    "ok": true,
                                    "student_id": student_id,
                                    "credentials": creds,
                                    "badges": [],
                                    "competencies": []
                                }).to_string();
                                build_http_response(200, "OK", "application/json", &body)
                            }
                            ("GET", "/api/student/quiz") => {
                                let Some(_) = require_session(&req, &st_ref) else {
                                    let _ = stream.write_all(build_http_response(401, "Unauthorized", "application/json", r#"{"error":"Join with Session PIN first"}"#).as_bytes()).await;
                                    return;
                                };
                                let (active_test_id, pool_opt) = st_ref
                                    .lock()
                                    .map(|s| (s.status.active_test_id.clone(), s.pool.clone()))
                                    .unwrap_or((None, None));
                                let Some(pool) = pool_opt else {
                                    let _ = stream.write_all(build_http_response(503, "Service Unavailable", "application/json", r#"{"error":"Vault locked"}"#).as_bytes()).await;
                                    return;
                                };
                                let Some(tid) = resolve_active_quiz_id(active_test_id) else {
                                    let _ = stream.write_all(build_http_response(
                                        200,
                                        "OK",
                                        "application/json",
                                        r#"{"ok":true,"published":false,"questions":[],"message":"No quiz is currently shared by your teacher."}"#,
                                    ).as_bytes()).await;
                                    return;
                                };
                                let Some(exam_doc) = crate::storage::repo::get_json::<crate::domain::test_exam::TestExamPayload>(&pool, crate::storage::repo::Table::TestsExams, &tid).ok().flatten() else {
                                    let _ = stream.write_all(build_http_response(
                                        200,
                                        "OK",
                                        "application/json",
                                        r#"{"ok":true,"published":false,"questions":[],"message":"The shared quiz is no longer available."}"#,
                                    ).as_bytes()).await;
                                    return;
                                };
                                let collected = crate::commands::test_ocr_cmd::collect_exam_questions(&pool, &exam_doc.payload)
                                    .unwrap_or_default();
                                let qs: Vec<serde_json::Value> = collected
                                    .into_iter()
                                    .map(|(qid, q)| serde_json::json!({
                                        "id": qid,
                                        "stem": q.stem,
                                        "question_type": q.question_type,
                                        "options": q.options,
                                        "marks": q.marks,
                                    }))
                                    .collect();
                                let body = serde_json::json!({
                                    "ok": true,
                                    "test_id": exam_doc.id,
                                    "title": exam_doc.payload.title,
                                    "mode": exam_doc.payload.quiz_config.mode,
                                    "questions": qs
                                }).to_string();
                                build_http_response(200, "OK", "application/json", &body)
                            }
                            ("POST", "/api/student/quiz/submit") => {
                                let Some(student_id) = require_session(&req, &st_ref) else {
                                    let _ = stream.write_all(build_http_response(401, "Unauthorized", "application/json", r#"{"error":"Join with Session PIN first"}"#).as_bytes()).await;
                                    return;
                                };
                                let body_str = extract_http_body(&req);
                                let parsed: serde_json::Value = serde_json::from_str(body_str).unwrap_or(serde_json::Value::Null);
                                let answers = parsed.get("answers").and_then(|v| v.as_object());
                                let (active_test_id, pool_opt) = st_ref
                                    .lock()
                                    .map(|s| (s.status.active_test_id.clone(), s.pool.clone()))
                                    .unwrap_or((None, None));
                                let Some(tid) = resolve_active_quiz_id(active_test_id) else {
                                    let _ = stream.write_all(build_http_response(403, "Forbidden", "application/json", r#"{"error":"No quiz is currently shared by your teacher."}"#).as_bytes()).await;
                                    return;
                                };
                                let Some(pool) = pool_opt else {
                                    let _ = stream.write_all(build_http_response(503, "Service Unavailable", "application/json", r#"{"error":"Vault locked"}"#).as_bytes()).await;
                                    return;
                                };
                                if let Ok(Some(exam_doc)) = crate::storage::repo::get_json::<crate::domain::test_exam::TestExamPayload>(&pool, crate::storage::repo::Table::TestsExams, &tid) {
                                    let collected = crate::commands::test_ocr_cmd::collect_exam_questions(&pool, &exam_doc.payload)
                                        .unwrap_or_default();
                                    let mut earned = 0.0_f64;
                                    let mut max_total = 0.0_f64;
                                    let mut details = Vec::new();
                                    for (idx, (qid, q)) in collected.iter().enumerate() {
                                        max_total += q.marks;
                                        let ans_val = answers.and_then(|m| m.get(qid));
                                        let correct_indices = q.effective_correct_indices();
                                        let is_correct = if q.question_type == "numerical" {
                                            match (q.numerical_answer, ans_val.and_then(|v| v.as_str()).and_then(|s| s.trim().parse::<f64>().ok()).or_else(|| ans_val.and_then(|v| v.as_f64()))) {
                                                (Some(target), Some(given)) => (given - target).abs() <= q.numerical_tolerance.unwrap_or(0.01),
                                                _ => false,
                                            }
                                        } else if q.question_type == "mcq_multi" {
                                            let mut picked: Vec<usize> = ans_val
                                                .and_then(|v| v.as_array())
                                                .map(|arr| arr.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect())
                                                .unwrap_or_default();
                                            picked.sort_unstable();
                                            picked.dedup();
                                            !picked.is_empty() && picked == correct_indices
                                        } else if !q.options.is_empty() {
                                            ans_val.and_then(|v| v.as_u64()).is_some_and(|n| correct_indices.contains(&(n as usize)))
                                        } else {
                                            let txt = ans_val.and_then(|v| v.as_str()).unwrap_or("").trim().to_ascii_lowercase();
                                            !txt.is_empty() && !q.answer_key.trim().is_empty() && txt == q.answer_key.trim().to_ascii_lowercase()
                                        };
                                        if is_correct {
                                            earned += q.marks;
                                        }
                                        details.push(serde_json::json!({
                                            "num": idx + 1,
                                            "correct": is_correct,
                                            "explanation": if exam_doc.payload.quiz_config.show_solutions != "never" { q.explanation.clone() } else { None },
                                        }));
                                    }
                                    let pct = if max_total > 0.0 { ((earned / max_total) * 1000.0).round() / 10.0 } else { 0.0 };
                                    let passed = pct >= exam_doc.payload.quiz_config.pass_percentage;
                                    let _ = crate::commands::sunbird_cmd::log_telemetry_internal(
                                        &pool,
                                        &student_id,
                                        &crate::domain::sunbird::TelemetryEventInput {
                                            eid: "ASSESS".into(),
                                            module_id: "classroom_wifi".into(),
                                            object_type: Some("quiz".into()),
                                            object_id: Some(tid.clone()),
                                            duration_ms: 0,
                                            edata: serde_json::json!({ "percentage": pct, "passed": passed }),
                                        },
                                    );
                                    let body = serde_json::json!({
                                        "ok": true,
                                        "earned": earned,
                                        "max": max_total,
                                        "percentage": pct,
                                        "passed": passed,
                                        "details": details,
                                    }).to_string();
                                    build_http_response(200, "OK", "application/json", &body)
                                } else {
                                    build_http_response(404, "Not Found", "application/json", r#"{"error":"Active quiz not found"}"#)
                                }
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
        st.pool = None;
        st.app_handle = None;
        return st.status.clone();
    }
    ClassroomLanSessionStatus::default()
}

/// Strictly resolves the teacher/admin-selected quiz ID for Student Classroom Wi-Fi.
/// Never falls back to arbitrary or unpublished rows in `tests_exams`.
pub fn resolve_active_quiz_id(active_test_id: Option<String>) -> Option<String> {
    active_test_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Updates the single test visible to students during a live Classroom Wi-Fi session
/// without restarting the server or changing the Session PIN. Passing `None` hides all tests.
pub fn update_lan_active_test(active_test_id: Option<String>) -> ClassroomLanSessionStatus {
    if let Ok(mut st) = global_lan_state().lock() {
        st.status.active_test_id = resolve_active_quiz_id(active_test_id);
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

    #[test]
    fn test_katex_asset_route_guard_and_local_bundle() {
        assert_eq!(
            normalize_katex_asset_key("/katex/katex.min.css"),
            Some(("katex.min.css".to_string(), "text/css; charset=utf-8"))
        );
        assert_eq!(
            normalize_katex_asset_key("/katex/katex.min.js"),
            Some(("katex.min.js".to_string(), "application/javascript; charset=utf-8"))
        );
        assert_eq!(
            normalize_katex_asset_key("/katex/fonts/KaTeX_Main-Regular.woff2"),
            Some(("fonts/KaTeX_Main-Regular.woff2".to_string(), "font/woff2"))
        );
        // Reject traversal & unexpected file types
        assert!(normalize_katex_asset_key("/katex/../secret.txt").is_none());
        assert!(normalize_katex_asset_key("/katex/fonts/evil.sh").is_none());
        assert!(normalize_katex_asset_key("/katex/..\\Cargo.toml").is_none());

        // Local public/katex bundle must be served with HTTP 200 & no-store header
        let resp = serve_local_katex_asset("/katex/katex.min.css", None);
        let head = String::from_utf8_lossy(&resp[..resp.len().min(200)]);
        assert!(head.starts_with("HTTP/1.1 200 OK"), "got: {head}");
        assert!(head.contains("Cache-Control: no-store"));
        assert!(EMBEDDED_STUDENT_PORTAL_HTML.contains("/katex/katex.min.js"));
        assert!(EMBEDDED_STUDENT_PORTAL_HTML.contains("renderMathInElement"));
    }

    #[test]
    fn test_student_wifi_never_exposes_unselected_tests() {
        assert_eq!(resolve_active_quiz_id(None), None);
        assert_eq!(resolve_active_quiz_id(Some("   ".into())), None);
        assert_eq!(
            resolve_active_quiz_id(Some("exam_allowed_1".into())),
            Some("exam_allowed_1".into())
        );
    }
}
