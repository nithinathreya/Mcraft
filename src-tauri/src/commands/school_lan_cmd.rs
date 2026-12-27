//! Tauri Commands for School LAN Wi-Fi Multi-Teacher Access (Host Admin + Desktop Client).

use crate::engines::school_lan_host::{
    discover_lan_hosts, encode_base64, get_school_lan_host_status, is_private_lan_ip,
    regenerate_school_lan_join_code, revoke_school_lan_session, start_school_lan_host,
    stop_school_lan_host, DiscoveredLanHost, LanStaffProfilePublic,
};
use crate::error::AppError;
use crate::security::rbac::{require_permission, Permission};
use crate::state::{ActiveUserSession, AppState, LanClientStatus, SchoolLanHostStatus};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::IpAddr;
use std::path::Path;
use tauri::{Emitter, State};
use tokio::sync::watch;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanHostHealth {
    pub status: String,
    pub school_name: String,
    pub port: u16,
    pub version: String,
    pub requires_join_code: bool,
    pub server_time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanUploadResult {
    pub file_ref: String,
    pub filename: String,
    pub size_bytes: usize,
}

fn validate_lan_target(host_ip: &str, port: u16) -> Result<String, AppError> {
    let trimmed = host_ip.trim();
    if let Ok(ip) = trimmed.parse::<IpAddr>() {
        if !is_private_lan_ip(ip) {
            return Err(AppError::Forbidden(
                "Only private school Wi-Fi (LAN) IP addresses are allowed.".into(),
            ));
        }
        return Ok(match ip {
            IpAddr::V6(_) => format!("http://[{ip}]:{port}"),
            IpAddr::V4(_) => format!("http://{ip}:{port}"),
        });
    }
    Err(AppError::Validation(
        "Enter a valid local IPv4/IPv6 address (e.g. 192.168.1.10).".into(),
    ))
}

// ── Host Admin Commands (Local Host PC only) ──────────────────────────────────

#[tauri::command]
pub async fn school_lan_start(
    state: State<'_, AppState>,
    port: Option<u16>,
    idle_timeout_mins: Option<u64>,
) -> Result<SchoolLanHostStatus, AppError> {
    require_permission(&state, Permission::ManageOrganization)?;
    start_school_lan_host(&state, port, idle_timeout_mins, true).await
}

#[tauri::command]
pub fn school_lan_stop(state: State<'_, AppState>) -> Result<SchoolLanHostStatus, AppError> {
    require_permission(&state, Permission::ManageOrganization)?;
    Ok(stop_school_lan_host(&state))
}

#[tauri::command]
pub fn school_lan_get_status(state: State<'_, AppState>) -> Result<SchoolLanHostStatus, AppError> {
    Ok(get_school_lan_host_status(&state))
}

#[tauri::command]
pub fn school_lan_regenerate_join_code(
    state: State<'_, AppState>,
) -> Result<SchoolLanHostStatus, AppError> {
    require_permission(&state, Permission::ManageOrganization)?;
    regenerate_school_lan_join_code(&state)
}

#[tauri::command]
pub fn school_lan_revoke_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<SchoolLanHostStatus, AppError> {
    require_permission(&state, Permission::ManageOrganization)?;
    revoke_school_lan_session(&state, &session_id)
}

#[tauri::command]
pub async fn school_lan_tunnel_start(
    state: State<'_, AppState>,
    port: Option<u16>,
) -> Result<crate::engines::cloudflare_tunnel::CloudflareTunnelStatus, AppError> {
    require_permission(&state, Permission::ManageOrganization)?;
    crate::engines::cloudflare_tunnel::start_quick_tunnel(&state, port).await
}

#[tauri::command]
pub fn school_lan_tunnel_stop(
    state: State<'_, AppState>,
) -> Result<crate::engines::cloudflare_tunnel::CloudflareTunnelStatus, AppError> {
    require_permission(&state, Permission::ManageOrganization)?;
    Ok(crate::engines::cloudflare_tunnel::stop_quick_tunnel(&state))
}

#[tauri::command]
pub fn school_lan_tunnel_get_status(
    state: State<'_, AppState>,
) -> Result<crate::engines::cloudflare_tunnel::CloudflareTunnelStatus, AppError> {
    Ok(crate::engines::cloudflare_tunnel::get_quick_tunnel_status(&state))
}

#[tauri::command]
pub async fn school_lan_tunnel_install_cloudflared(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<crate::engines::cloudflare_tunnel::CloudflareTunnelStatus, AppError> {
    require_permission(&state, Permission::ManageOrganization)?;
    crate::engines::cloudflare_tunnel::install_cloudflared_binary(&state, |stage, message, percent| {
        let _ = app.emit(
            "cloudflared-install:progress",
            json!({
                "stage": stage,
                "message": message,
                "percent": percent,
            }),
        );
    })
    .await
}

// ── Desktop LAN Client Commands (Teacher Laptop App -> Host PC via reqwest) ───

#[tauri::command]
pub async fn lan_discover_hosts(timeout_ms: Option<u64>) -> Result<Vec<DiscoveredLanHost>, AppError> {
    Ok(discover_lan_hosts(timeout_ms.unwrap_or(1500)).await)
}

#[tauri::command]
pub async fn lan_client_probe_host(
    host_ip: String,
    port: u16,
) -> Result<LanHostHealth, AppError> {
    let base = validate_lan_target(&host_ip, port)?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))?;
    let resp = client
        .get(format!("{base}/api/lan/health"))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Could not reach School LAN Host at {base}: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Network(format!(
            "School LAN Host returned HTTP {}",
            resp.status().as_u16()
        )));
    }
    resp.json::<LanHostHealth>()
        .await
        .map_err(|e| AppError::Network(format!("Invalid host health response: {e}")))
}

#[tauri::command]
pub async fn lan_client_verify_join_code(
    host_ip: String,
    port: u16,
    join_code: String,
) -> Result<Vec<LanStaffProfilePublic>, AppError> {
    let base = validate_lan_target(&host_ip, port)?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))?;
    let resp = client
        .post(format!("{base}/api/lan/verify-code"))
        .json(&json!({ "join_code": join_code.trim().replace('-', "") }))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Failed to verify Join Code: {e}")))?;
    let body: Value = resp
        .json()
        .await
        .map_err(|e| AppError::Network(format!("Invalid response: {e}")))?;
    if !body.get("valid").and_then(|v| v.as_bool()).unwrap_or(false) {
        let msg = body
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Invalid School Join Code.");
        return Err(AppError::Forbidden(msg.to_string()));
    }
    serde_json::from_value(body.get("profiles").cloned().unwrap_or_else(|| json!([])))
        .map_err(|e| AppError::Serialization(e))
}

#[tauri::command]
pub async fn lan_client_login(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    host_ip: String,
    port: u16,
    join_code: String,
    profile_id: String,
    pin: String,
    device_label: String,
) -> Result<LanClientStatus, AppError> {
    let base = validate_lan_target(&host_ip, port)?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))?;
    let resp = client
        .post(format!("{base}/api/lan/login"))
        .json(&json!({
            "join_code": join_code.trim().replace('-', ""),
            "profile_id": profile_id,
            "pin": pin,
            "device_label": device_label,
            "client_kind": "desktop_app",
        }))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Login request failed: {e}")))?;
    let status_code = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| AppError::Network(format!("Invalid login response: {e}")))?;
    if !status_code.is_success() || !body.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
        let msg = body
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Sign-in failed.");
        return Err(AppError::Forbidden(msg.to_string()));
    }

    let token = body
        .get("token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::Network("Missing session token from host.".into()))?
        .to_string();
    let school_name = body
        .get("school_name")
        .and_then(|v| v.as_str())
        .unwrap_or("MCraft School")
        .to_string();
    let user: ActiveUserSession = serde_json::from_value(
        body.get("user").cloned().unwrap_or(Value::Null),
    )?;

    let client_status = LanClientStatus {
        connected: true,
        host_url: base.clone(),
        school_name,
        host_ip: host_ip.trim().to_string(),
        port,
        signed_in_user: Some(user),
    };

    // Stop any previous SSE listener and start a fresh one for real-time sync & revocation.
    let (sse_tx, mut sse_rx) = watch::channel(false);
    {
        let mut conn = state
            .lan_client
            .write()
            .map_err(|_| AppError::Database("LAN client lock poisoned".into()))?;
        if let Some(old_tx) = conn.sse_shutdown_tx.take() {
            let _ = old_tx.send(true);
        }
        conn.status = client_status.clone();
        conn.token = token.clone();
        conn.sse_shutdown_tx = Some(sse_tx);
    }

    let app_handle = app.clone();
    tokio::spawn(async move {
        let sse_url = format!("{base}/api/lan/events");
        let sse_client = reqwest::Client::new();
        let Ok(mut resp) = sse_client
            .get(&sse_url)
            .header("X-MCraft-Lan-Token", &token)
            .send()
            .await
        else {
            return;
        };
        let mut line_buf = String::new();
        loop {
            tokio::select! {
                _ = sse_rx.changed() => {
                    if *sse_rx.borrow() { break; }
                }
                chunk = resp.chunk() => {
                    match chunk {
                        Ok(Some(bytes)) => {
                            line_buf.push_str(&String::from_utf8_lossy(&bytes));
                            while let Some(pos) = line_buf.find("\n\n") {
                                let frame = line_buf[..pos].to_string();
                                line_buf.drain(..pos + 2);
                                for line in frame.lines() {
                                    if let Some(json_str) = line.strip_prefix("data:") {
                                        if let Ok(evt) = serde_json::from_str::<Value>(json_str.trim()) {
                                            let _ = app_handle.emit("lan-sync-event", evt);
                                        }
                                    }
                                }
                            }
                        }
                        _ => break,
                    }
                }
            }
        }
    });

    Ok(client_status)
}

#[tauri::command]
pub async fn lan_client_logout(state: State<'_, AppState>) -> Result<(), AppError> {
    let (host_url, token) = {
        let mut conn = state
            .lan_client
            .write()
            .map_err(|_| AppError::Database("LAN client lock poisoned".into()))?;
        if let Some(tx) = conn.sse_shutdown_tx.take() {
            let _ = tx.send(true);
        }
        let u = conn.status.host_url.clone();
        let t = conn.token.clone();
        conn.status = LanClientStatus::default();
        conn.token.clear();
        (u, t)
    };
    if !host_url.is_empty() && !token.is_empty() {
        let client = reqwest::Client::new();
        let _ = client
            .post(format!("{host_url}/api/lan/logout"))
            .header("X-MCraft-Lan-Token", token)
            .send()
            .await;
    }
    Ok(())
}

#[tauri::command]
pub fn lan_client_get_status(state: State<'_, AppState>) -> Result<LanClientStatus, AppError> {
    let conn = state
        .lan_client
        .read()
        .map_err(|_| AppError::Database("LAN client lock poisoned".into()))?;
    Ok(conn.status.clone())
}

#[tauri::command]
pub async fn lan_client_invoke(
    state: State<'_, AppState>,
    cmd: String,
    args: Value,
) -> Result<Value, AppError> {
    let (host_url, token) = {
        let conn = state
            .lan_client
            .read()
            .map_err(|_| AppError::Database("LAN client lock poisoned".into()))?;
        if !conn.status.connected || conn.token.is_empty() {
            return Err(AppError::Forbidden("Not connected to a School LAN Host.".into()));
        }
        (conn.status.host_url.clone(), conn.token.clone())
    };

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))?;
    let resp = client
        .post(format!("{host_url}/api/lan/rpc"))
        .header("X-MCraft-Lan-Token", token)
        .json(&json!({ "cmd": cmd, "args": args }))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("School LAN RPC error: {e}")))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| AppError::Network(format!("Invalid LAN RPC response: {e}")))?;

    if status.as_u16() == 401 {
        if let Ok(mut conn) = state.lan_client.write() {
            if let Some(tx) = conn.sse_shutdown_tx.take() {
                let _ = tx.send(true);
            }
            conn.status = LanClientStatus::default();
            conn.token.clear();
        }
        return Err(AppError::Forbidden("LAN_SESSION_EXPIRED".into()));
    }

    if !status.is_success() || !body.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
        let msg = body
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("School LAN request failed.");
        return Err(match status.as_u16() {
            403 => AppError::Forbidden(msg.to_string()),
            400 => AppError::Validation(msg.to_string()),
            404 => AppError::NotFound(msg.to_string()),
            _ => AppError::Network(msg.to_string()),
        });
    }

    Ok(body.get("data").cloned().unwrap_or(Value::Null))
}

#[tauri::command]
pub async fn lan_client_upload_file(
    state: State<'_, AppState>,
    local_path: String,
) -> Result<LanUploadResult, AppError> {
    let (host_url, token) = {
        let conn = state
            .lan_client
            .read()
            .map_err(|_| AppError::Database("LAN client lock poisoned".into()))?;
        if !conn.status.connected || conn.token.is_empty() {
            return Err(AppError::Forbidden("Not connected to a School LAN Host.".into()));
        }
        (conn.status.host_url.clone(), conn.token.clone())
    };
    let bytes = std::fs::read(&local_path)?;
    if bytes.len() > crate::engines::school_lan_host::MAX_UPLOAD_BYTES {
        return Err(AppError::Validation("File exceeds 25 MB upload limit.".into()));
    }
    let filename = Path::new(&local_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("upload.bin")
        .to_string();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))?;
    let resp = client
        .post(format!("{host_url}/api/lan/upload"))
        .header("X-MCraft-Lan-Token", token)
        .json(&json!({
            "filename": filename,
            "content_base64": encode_base64(&bytes),
        }))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Upload failed: {e}")))?;
    let body: Value = resp
        .json()
        .await
        .map_err(|e| AppError::Network(format!("Invalid upload response: {e}")))?;
    if !body.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
        return Err(AppError::Network(
            body.get("error").and_then(|v| v.as_str()).unwrap_or("Upload rejected").into(),
        ));
    }
    Ok(LanUploadResult {
        file_ref: body["file_ref"].as_str().unwrap_or("").to_string(),
        filename: body["filename"].as_str().unwrap_or(&filename).to_string(),
        size_bytes: body["size_bytes"].as_u64().unwrap_or(0) as usize,
    })
}

#[tauri::command]
pub async fn lan_client_download_file(
    state: State<'_, AppState>,
    ticket: String,
    save_path: String,
) -> Result<String, AppError> {
    let (host_url, token) = {
        let conn = state
            .lan_client
            .read()
            .map_err(|_| AppError::Database("LAN client lock poisoned".into()))?;
        if !conn.status.connected || conn.token.is_empty() {
            return Err(AppError::Forbidden("Not connected to a School LAN Host.".into()));
        }
        (conn.status.host_url.clone(), conn.token.clone())
    };
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))?;
    let resp = client
        .get(format!("{host_url}/api/lan/download/{ticket}"))
        .header("X-MCraft-Lan-Token", token)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Download failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Network(format!(
            "Download rejected with HTTP {}",
            resp.status().as_u16()
        )));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| AppError::Network(format!("Failed reading download stream: {e}")))?;
    std::fs::write(&save_path, &bytes)?;
    Ok(save_path)
}
