//! Tauri commands for 1-Click Cloudflare Worker + D1 + Durable Objects Deployment,
//! Staff Chat, Eigen-inspired Stickies Board, Live `.ics` Calendar Feed, and
//! Local Cloud-Folder Bridge (iCloud Drive / Google Drive / OneDrive).

use crate::commands::onboarding_rbac_cmd::load_org_profile_with_legacy;
use crate::engines::cloud_folder_bridge::{
    detect_cloud_folders, ensure_bridge_subfolders, get_bridge_status, infer_provider,
    save_bridge_config, spawn_bridge_watcher, CloudBridgeConfig, CloudBridgeStatus,
    DetectedCloudFolder,
};
use crate::engines::cloudflare_deploy::{
    delete_keychain_secret, delete_remote_worker, generate_hex_secret_32,
    generate_non_pii_ics_from_db, get_edge_status_sync, load_edge_config,
    persist_deployed_edge_config, ping_edge_health, read_keychain_secret, run_deploy_pipeline,
    save_keychain_secret, CfDeployRequest, CfHealthReport, CloudflareEdgeStatus, EdgeChannel,
    EdgeMessage, EdgeSticky, CF_API_BASE_DEFAULT, CF_KEYRING_SECRET_USER, CF_KEYRING_TOKEN_USER,
    SETTING_CF_EDGE_CONFIG,
};
use crate::error::AppError;
use crate::security::rbac::{require_permission, Permission};
use crate::state::{AppState, LanSyncEvent};
use crate::storage::repo::set_app_setting_json;
use chrono::Utc;
use reqwest::Client;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeWsConnectInfo {
    pub worker_url: String,
    pub ws_base_url: String,
    pub sync_secret: String,
    pub configured: bool,
}

fn cf_client() -> Result<Client, AppError> {
    Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))
}

fn require_edge_credentials(state: &AppState) -> Result<(String, String), AppError> {
    let cfg = load_edge_config(state)
        .ok_or_else(|| AppError::Validation("Cloudflare Edge is not configured yet.".into()))?;
    let secret = read_keychain_secret(CF_KEYRING_SECRET_USER)
        .ok_or_else(|| AppError::Security("School Sync Secret missing from OS Keychain.".into()))?;
    Ok((cfg.worker_url, secret))
}

#[tauri::command]
pub fn cf_get_edge_status(state: State<'_, AppState>) -> Result<CloudflareEdgeStatus, AppError> {
    Ok(get_edge_status_sync(&state))
}

#[tauri::command]
pub async fn cf_deploy_one_click(
    app: AppHandle,
    state: State<'_, AppState>,
    req: CfDeployRequest,
) -> Result<CloudflareEdgeStatus, AppError> {
    require_permission(&state, Permission::ManageOrganization)?;

    let token = if !req.api_token.trim().is_empty() {
        let t = req.api_token.trim().to_string();
        save_keychain_secret(CF_KEYRING_TOKEN_USER, &t)?;
        t
    } else {
        read_keychain_secret(CF_KEYRING_TOKEN_USER).ok_or_else(|| {
            AppError::Validation("Please enter a scoped Cloudflare API Token.".into())
        })?
    };

    let sync_secret = match read_keychain_secret(CF_KEYRING_SECRET_USER) {
        Some(existing) => existing,
        None => {
            let created = generate_hex_secret_32();
            save_keychain_secret(CF_KEYRING_SECRET_USER, &created)?;
            created
        }
    };

    let existing_cfg = load_edge_config(&state);
    let ics_feed_token = existing_cfg
        .as_ref()
        .map(|c| c.ics_feed_token.clone())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(generate_hex_secret_32);

    let app_clone = app.clone();
    let deployed = run_deploy_pipeline(
        CF_API_BASE_DEFAULT,
        &req.account_id,
        &token,
        &req.worker_prefix,
        &req.region_hint,
        &sync_secret,
        &ics_feed_token,
        true,
        move |progress| {
            let _ = app_clone.emit("cloudflare-deploy:progress", progress);
        },
    )
    .await?;

    let actor = state
        .active_session
        .read()
        .ok()
        .and_then(|s| s.as_ref().map(|u| u.profile_id.clone()))
        .unwrap_or_else(|| "host_admin".into());

    persist_deployed_edge_config(&state, &deployed, &actor)?;
    Ok(get_edge_status_sync(&state))
}

#[tauri::command]
pub async fn cf_test_edge_connection(state: State<'_, AppState>) -> Result<CfHealthReport, AppError> {
    let cfg = load_edge_config(&state)
        .ok_or_else(|| AppError::Validation("Cloudflare Edge is not configured yet.".into()))?;
    Ok(ping_edge_health(&cfg.worker_url).await)
}

#[tauri::command]
pub async fn cf_disconnect_edge(
    state: State<'_, AppState>,
    delete_remote_worker_flag: Option<bool>,
) -> Result<(), AppError> {
    require_permission(&state, Permission::ManageOrganization)?;
    if delete_remote_worker_flag.unwrap_or(false) {
        if let (Some(cfg), Some(token)) = (
            load_edge_config(&state),
            read_keychain_secret(CF_KEYRING_TOKEN_USER),
        ) {
            let _ = delete_remote_worker(
                CF_API_BASE_DEFAULT,
                &cfg.account_id,
                &token,
                &cfg.worker_name,
            )
            .await;
        }
    }
    delete_keychain_secret(CF_KEYRING_TOKEN_USER);
    delete_keychain_secret(CF_KEYRING_SECRET_USER);
    let _ = state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        conn.execute(
            "DELETE FROM app_settings WHERE key = ?1",
            params![SETTING_CF_EDGE_CONFIG],
        )?;
        Ok(())
    });
    Ok(())
}

#[tauri::command]
pub async fn cf_publish_calendar_ics(
    state: State<'_, AppState>,
    timetable_id: Option<String>,
) -> Result<String, AppError> {
    require_permission(&state, Permission::ManageCalendarEvents)?;
    let (worker_url, secret) = require_edge_credentials(&state)?;
    let mut cfg = load_edge_config(&state)
        .ok_or_else(|| AppError::Validation("Cloudflare Edge not configured.".into()))?;
    let school_name = state
        .with_pool(|pool| {
            Ok(load_org_profile_with_legacy(pool)
                .map(|o| o.school_name)
                .unwrap_or_else(|| "MCraft School".into()))
        })
        .unwrap_or_else(|_| "MCraft School".into());

    let ics = generate_non_pii_ics_from_db(&state, timetable_id.as_deref(), &school_name)?;
    let resp = cf_client()?
        .post(format!("{}/api/edge/calendar/publish", worker_url.trim_end_matches('/')))
        .bearer_auth(secret)
        .json(&json!({ "ics_content": ics }))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Calendar publish failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Network(format!(
            "Calendar publish returned HTTP {}",
            resp.status()
        )));
    }
    cfg.last_calendar_published_at = Some(Utc::now().to_rfc3339());
    let _ = state.with_pool(|pool| set_app_setting_json(pool, SETTING_CF_EDGE_CONFIG, &cfg));
    Ok(format!(
        "{}/api/edge/calendar.ics?token={}",
        cfg.worker_url.trim_end_matches('/'),
        cfg.ics_feed_token
    ))
}

#[tauri::command]
pub fn cf_get_ws_connect_info(state: State<'_, AppState>) -> Result<EdgeWsConnectInfo, AppError> {
    let cfg = load_edge_config(&state);
    let secret = read_keychain_secret(CF_KEYRING_SECRET_USER);
    match (cfg, secret) {
        (Some(c), Some(s)) => {
            let ws_base = c
                .worker_url
                .trim_end_matches('/')
                .replacen("https://", "wss://", 1)
                .replacen("http://", "ws://", 1);
            Ok(EdgeWsConnectInfo {
                worker_url: c.worker_url,
                ws_base_url: ws_base,
                sync_secret: s,
                configured: true,
            })
        }
        _ => Ok(EdgeWsConnectInfo {
            worker_url: String::new(),
            ws_base_url: String::new(),
            sync_secret: String::new(),
            configured: false,
        }),
    }
}

#[tauri::command]
pub async fn cf_list_channels(state: State<'_, AppState>) -> Result<Vec<EdgeChannel>, AppError> {
    if let Ok((worker_url, secret)) = require_edge_credentials(&state) {
        if let Ok(resp) = cf_client()?
            .get(format!("{}/api/edge/channels", worker_url.trim_end_matches('/')))
            .bearer_auth(secret)
            .send()
            .await
        {
            if let Ok(val) = resp.json::<Value>().await {
                if let Some(arr) = val.get("channels") {
                    if let Ok(channels) = serde_json::from_value::<Vec<EdgeChannel>>(arr.clone()) {
                        let _ = state.with_pool(|pool| {
                            let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
                            for ch in &channels {
                                let _ = conn.execute(
                                    "INSERT OR REPLACE INTO edge_channels_cache (id, name, kind, created_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                                    params![ch.id, ch.name, ch.kind, ch.created_by, ch.created_at],
                                );
                            }
                            Ok(())
                        });
                        return Ok(channels);
                    }
                }
            }
        }
    }
    // Offline SQLCipher cache fallback
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, name, kind, created_by, created_at FROM edge_channels_cache ORDER BY created_at ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(EdgeChannel {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    kind: r.get(2)?,
                    created_by: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect::<Vec<_>>();
        if rows.is_empty() {
            let now = Utc::now().to_rfc3339();
            return Ok(vec![
                EdgeChannel { id: "announcements".into(), name: "announcements".into(), kind: "announcement".into(), created_by: "system".into(), created_at: now.clone() },
                EdgeChannel { id: "staffroom".into(), name: "staffroom".into(), kind: "public".into(), created_by: "system".into(), created_at: now.clone() },
                EdgeChannel { id: "exams".into(), name: "exams-coord".into(), kind: "department".into(), created_by: "system".into(), created_at: now },
            ]);
        }
        Ok(rows)
    })
}

#[tauri::command]
pub async fn cf_create_channel(
    state: State<'_, AppState>,
    name: String,
    kind: String,
) -> Result<EdgeChannel, AppError> {
    let clean = name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>();
    let clean = clean.trim_matches('-').to_string();
    if clean.is_empty() {
        return Err(AppError::Validation("Channel name cannot be empty.".into()));
    }
    let actor = state
        .active_session
        .read()
        .ok()
        .and_then(|s| s.as_ref().map(|u| u.display_name.clone()))
        .unwrap_or_else(|| "Teacher".into());
    let now = Utc::now().to_rfc3339();
    let ch = EdgeChannel {
        id: clean.clone(),
        name: clean,
        kind: if kind.trim().is_empty() { "department".into() } else { kind },
        created_by: actor,
        created_at: now,
    };

    if let Ok((worker_url, secret)) = require_edge_credentials(&state) {
        let _ = cf_client()?
            .post(format!("{}/api/edge/channels", worker_url.trim_end_matches('/')))
            .bearer_auth(secret)
            .json(&ch)
            .send()
            .await;
    }

    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        conn.execute(
            "INSERT OR REPLACE INTO edge_channels_cache (id, name, kind, created_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![ch.id, ch.name, ch.kind, ch.created_by, ch.created_at],
        )?;
        Ok(())
    })?;
    state.broadcast_lan_event(LanSyncEvent::Invalidate {
        scope: "collab".into(),
        actor_id: ch.created_by.clone(),
    });
    Ok(ch)
}

#[tauri::command]
pub async fn cf_sync_messages(
    state: State<'_, AppState>,
    channel_id: String,
) -> Result<Vec<EdgeMessage>, AppError> {
    let since: String = state
        .with_pool(|pool| {
            let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
            let max_ts: Option<String> = conn
                .query_row(
                    "SELECT MAX(created_at) FROM edge_messages_cache WHERE channel_id = ?1",
                    params![channel_id],
                    |r| r.get(0),
                )
                .ok()
                .flatten();
            Ok(max_ts.unwrap_or_default())
        })
        .unwrap_or_default();

    if let Ok((worker_url, secret)) = require_edge_credentials(&state) {
        let url = format!(
            "{}/api/edge/messages?channel_id={}&since={}",
            worker_url.trim_end_matches('/'),
            urlencoding_simple(&channel_id),
            urlencoding_simple(&since)
        );
        if let Ok(resp) = cf_client()?.get(&url).bearer_auth(secret).send().await {
            if let Ok(val) = resp.json::<Value>().await {
                if let Some(arr) = val.get("messages") {
                    if let Ok(remote_msgs) = serde_json::from_value::<Vec<EdgeMessage>>(arr.clone()) {
                        let _ = state.with_pool(|pool| {
                            let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
                            for m in &remote_msgs {
                                let _ = conn.execute(
                                    "INSERT OR REPLACE INTO edge_messages_cache (id, channel_id, sender_id, sender_name, sender_role, body, attachment_ref, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                                    params![m.id, m.channel_id, m.sender_id, m.sender_name, m.sender_role, m.body, m.attachment_ref, m.created_at],
                                );
                            }
                            Ok(())
                        });
                    }
                }
            }
        }
    }

    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, channel_id, sender_id, sender_name, sender_role, body, attachment_ref, created_at FROM edge_messages_cache WHERE channel_id = ?1 ORDER BY created_at ASC LIMIT 200",
        )?;
        let rows = stmt
            .query_map(params![channel_id], |r| {
                Ok(EdgeMessage {
                    id: r.get(0)?,
                    channel_id: r.get(1)?,
                    sender_id: r.get(2)?,
                    sender_name: r.get(3)?,
                    sender_role: r.get(4)?,
                    body: r.get(5)?,
                    attachment_ref: r.get(6)?,
                    created_at: r.get(7)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(rows)
    })
}

#[tauri::command]
pub async fn cf_send_message(
    state: State<'_, AppState>,
    channel_id: String,
    body: String,
    attachment_ref: Option<String>,
) -> Result<EdgeMessage, AppError> {
    let clean = body.trim().to_string();
    if clean.is_empty() {
        return Err(AppError::Validation("Message cannot be empty.".into()));
    }
    let (sender_id, sender_name, sender_role) = state
        .active_session
        .read()
        .ok()
        .and_then(|s| {
            s.as_ref().map(|u| {
                (u.profile_id.clone(), u.display_name.clone(), u.role.clone())
            })
        })
        .unwrap_or_else(|| ("local_host".into(), "Teacher".into(), "principal".into()));
    let msg = EdgeMessage {
        id: Uuid::new_v4().to_string(),
        channel_id,
        sender_id,
        sender_name,
        sender_role,
        body: clean,
        attachment_ref,
        created_at: Utc::now().to_rfc3339(),
    };

    if let Ok((worker_url, secret)) = require_edge_credentials(&state) {
        let _ = cf_client()?
            .post(format!("{}/api/edge/messages", worker_url.trim_end_matches('/')))
            .bearer_auth(secret)
            .json(&msg)
            .send()
            .await;
    }

    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        conn.execute(
            "INSERT OR REPLACE INTO edge_messages_cache (id, channel_id, sender_id, sender_name, sender_role, body, attachment_ref, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![msg.id, msg.channel_id, msg.sender_id, msg.sender_name, msg.sender_role, msg.body, msg.attachment_ref, msg.created_at],
        )?;
        Ok(())
    })?;
    state.broadcast_lan_event(LanSyncEvent::Invalidate {
        scope: "collab".into(),
        actor_id: msg.sender_id.clone(),
    });
    Ok(msg)
}

#[tauri::command]
pub async fn cf_sync_stickies(state: State<'_, AppState>) -> Result<Vec<EdgeSticky>, AppError> {
    if let Ok((worker_url, secret)) = require_edge_credentials(&state) {
        if let Ok(resp) = cf_client()?
            .get(format!("{}/api/edge/stickies", worker_url.trim_end_matches('/')))
            .bearer_auth(secret)
            .send()
            .await
        {
            if let Ok(val) = resp.json::<Value>().await {
                if let Some(arr) = val.get("stickies") {
                    if let Ok(stickies) = serde_json::from_value::<Vec<EdgeSticky>>(arr.clone()) {
                        let _ = state.with_pool(|pool| {
                            let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
                            for s in &stickies {
                                let _ = conn.execute(
                                    "INSERT OR REPLACE INTO edge_stickies_cache (id, column_id, title, notes, assignee_name, color, updated_by, updated_at, deleted) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                                    params![s.id, s.column_id, s.title, s.notes, s.assignee_name, s.color, s.updated_by, s.updated_at, s.deleted],
                                );
                            }
                            Ok(())
                        });
                    }
                }
            }
        }
    }
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, column_id, title, notes, assignee_name, color, updated_by, updated_at, deleted FROM edge_stickies_cache WHERE deleted = 0 ORDER BY updated_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(EdgeSticky {
                    id: r.get(0)?,
                    column_id: r.get(1)?,
                    title: r.get(2)?,
                    notes: r.get(3)?,
                    assignee_name: r.get(4)?,
                    color: r.get(5)?,
                    updated_by: r.get(6)?,
                    updated_at: r.get(7)?,
                    deleted: r.get(8)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(rows)
    })
}

#[tauri::command]
pub async fn cf_upsert_sticky(
    state: State<'_, AppState>,
    sticky: EdgeSticky,
) -> Result<EdgeSticky, AppError> {
    let mut item = sticky;
    if item.id.trim().is_empty() {
        item.id = Uuid::new_v4().to_string();
    }
    item.updated_at = Utc::now().to_rfc3339();
    if item.updated_by.trim().is_empty() {
        item.updated_by = state
            .active_session
            .read()
            .ok()
            .and_then(|s| s.as_ref().map(|u| u.display_name.clone()))
            .unwrap_or_else(|| "Teacher".into());
    }

    if let Ok((worker_url, secret)) = require_edge_credentials(&state) {
        let _ = cf_client()?
            .post(format!("{}/api/edge/stickies", worker_url.trim_end_matches('/')))
            .bearer_auth(secret)
            .json(&item)
            .send()
            .await;
    }

    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        conn.execute(
            "INSERT OR REPLACE INTO edge_stickies_cache (id, column_id, title, notes, assignee_name, color, updated_by, updated_at, deleted) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![item.id, item.column_id, item.title, item.notes, item.assignee_name, item.color, item.updated_by, item.updated_at, item.deleted],
        )?;
        Ok(())
    })?;
    state.broadcast_lan_event(LanSyncEvent::Invalidate {
        scope: "collab".into(),
        actor_id: item.updated_by.clone(),
    });
    Ok(item)
}

#[tauri::command]
pub fn cloud_bridge_detect_folders() -> Vec<DetectedCloudFolder> {
    detect_cloud_folders()
}

#[tauri::command]
pub fn cloud_bridge_get_status(state: State<'_, AppState>) -> CloudBridgeStatus {
    get_bridge_status(&state)
}

#[tauri::command]
pub async fn cloud_bridge_set_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    auto_backup: bool,
) -> Result<CloudBridgeStatus, AppError> {
    require_permission(&state, Permission::ManageOrganization)?;
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Folder path cannot be empty.".into()));
    }
    let root = PathBuf::from(trimmed);
    ensure_bridge_subfolders(&root)?;

    let cfg = CloudBridgeConfig {
        folder_path: trimmed.to_string(),
        provider: infer_provider(trimmed),
        auto_backup,
        enabled: true,
        updated_at: Utc::now().to_rfc3339(),
        last_synced_at: Some(Utc::now().to_rfc3339()),
    };
    save_bridge_config(&state, &cfg)?;

    let app_clone = app.clone();
    spawn_bridge_watcher(root, move |evt| {
        let _ = app_clone.emit("cloud-bridge:file-changed", evt);
    });

    Ok(get_bridge_status(&state))
}

fn urlencoding_simple(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b':' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
