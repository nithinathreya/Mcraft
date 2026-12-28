//! Tauri commands for 1-Click Cloudflare Worker + D1 + Durable Objects Deployment,
//! Staff Chat, Eigen-inspired Stickies Board, Live `.ics` Calendar Feed, and
//! Local Cloud-Folder Bridge (iCloud Drive / Google Drive / OneDrive).

use crate::commands::onboarding_rbac_cmd::{
    load_org_profile_with_legacy, SetupState, SETTING_SETUP_STATE,
};
use crate::engines::cloud_folder_bridge::{
    detect_cloud_folders, ensure_bridge_subfolders, get_bridge_status, infer_provider,
    save_bridge_config, spawn_bridge_watcher, CloudBridgeConfig, CloudBridgeStatus,
    DetectedCloudFolder,
};
use crate::engines::cloudflare_deploy::{
    delete_keychain_secret, delete_remote_worker, generate_hex_secret_32,
    generate_non_pii_ics_from_db, get_edge_status_sync, load_edge_config, normalize_cf_token,
    persist_deployed_edge_config, ping_edge_health, read_keychain_secret, run_deploy_pipeline,
    save_keychain_secret, CfDeployRequest, CfHealthReport, CloudflareEdgeConfig,
    CloudflareEdgeStatus, EdgeChannel, EdgeMessage, EdgeSticky, CF_API_BASE_DEFAULT,
    CF_KEYRING_SECRET_USER, CF_KEYRING_TOKEN_USER, SETTING_CF_EDGE_CONFIG,
};
use crate::error::AppError;
use crate::security::rbac::{require_permission, Permission};
use crate::state::{AppState, LanSyncEvent};
use crate::storage::repo::{get_app_setting_json, set_app_setting_json};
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

fn is_setup_completed(state: &AppState) -> bool {
    state
        .with_pool(|pool| get_app_setting_json::<SetupState>(pool, SETTING_SETUP_STATE))
        .ok()
        .flatten()
        .map(|s| s.completed)
        .unwrap_or(false)
}

/// Pure RBAC policy check for Cloudflare Edge setup actions:
/// permits unauthenticated local setup ONLY while initial onboarding is incomplete;
/// once setup is completed, `ManageOrganization` is strictly required.
pub(crate) fn check_org_or_initial_setup(
    session: Option<&crate::state::ActiveUserSession>,
    setup_completed: bool,
) -> Result<(), AppError> {
    if !setup_completed && session.is_none() {
        return Ok(());
    }
    crate::security::rbac::require_permission_for_session(
        session,
        Permission::ManageOrganization.as_key(),
    )?;
    Ok(())
}

fn require_org_or_initial_setup(state: &AppState) -> Result<(), AppError> {
    let setup_completed = is_setup_completed(state);
    let session = state.current_session();
    if check_org_or_initial_setup(session.as_ref(), setup_completed).is_ok() {
        return Ok(());
    }
    require_permission(state, Permission::ManageOrganization)?;
    Ok(())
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
    require_org_or_initial_setup(&state)?;

    let new_token = normalize_cf_token(&req.api_token);
    let token_was_provided = !new_token.is_empty();
    let token = if token_was_provided {
        new_token
    } else {
        read_keychain_secret(CF_KEYRING_TOKEN_USER).ok_or_else(|| {
            AppError::Validation("Please enter a scoped Cloudflare API Token.".into())
        })?
    };

    let sync_secret = match read_keychain_secret(CF_KEYRING_SECRET_USER) {
        Some(existing) => existing,
        None => generate_hex_secret_32(),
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
    .await
    .map_err(|err| {
        if !token_was_provided && err.to_string().contains("code 1000") {
            AppError::Network(format!(
                "{err} (Note: you left the API Token field blank, so MCraft reused the previously saved Keychain token. Paste your new token directly into the box to replace it.)"
            ))
        } else {
            err
        }
    })?;

    // Only persist secrets to OS Keychain AFTER Cloudflare verifies the token & deploys cleanly.
    if token_was_provided {
        save_keychain_secret(CF_KEYRING_TOKEN_USER, &token)?;
    }
    if read_keychain_secret(CF_KEYRING_SECRET_USER).is_none() {
        save_keychain_secret(CF_KEYRING_SECRET_USER, &sync_secret)?;
    }

    let actor = state
        .active_session
        .read()
        .ok()
        .and_then(|s| s.as_ref().map(|u| u.profile_id.clone()))
        .unwrap_or_else(|| "host_admin".into());

    persist_deployed_edge_config(&state, &deployed, &actor)?;
    Ok(get_edge_status_sync(&state))
}

/// Validates and normalizes an existing Cloudflare Edge Worker URL entered by a teacher.
pub(crate) fn normalize_edge_worker_url(raw: &str) -> Result<(String, String), AppError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "Enter your school's Cloudflare Worker URL (e.g., https://mcraft.school.edu).".into(),
        ));
    }
    let parsed = url::Url::parse(trimmed)
        .map_err(|_| AppError::Validation("Enter a valid https:// Worker URL.".into()))?;
    if !matches!(parsed.scheme(), "https" | "http") {
        return Err(AppError::Validation(
            "Worker URL must start with https:// or http://.".into(),
        ));
    }
    let host = parsed
        .host_str()
        .filter(|h| !h.is_empty())
        .ok_or_else(|| AppError::Validation("Worker URL must include a valid hostname.".into()))?;
    let worker_name = host.split('.').next().unwrap_or("mcraft-edge").to_string();
    let origin = format!(
        "{}://{}{}",
        parsed.scheme(),
        host,
        parsed.port().map(|p| format!(":{p}")).unwrap_or_default()
    );
    Ok((origin, worker_name))
}

#[tauri::command]
pub async fn cf_connect_existing_edge(
    state: State<'_, AppState>,
    worker_url: String,
    sync_secret: String,
) -> Result<CloudflareEdgeStatus, AppError> {
    require_org_or_initial_setup(&state)?;
    let (normalized_url, worker_name) = normalize_edge_worker_url(&worker_url)?;
    let secret = sync_secret.trim().to_string();
    if secret.is_empty() {
        return Err(AppError::Validation(
            "Enter the School Sync Secret shared by your school admin.".into(),
        ));
    }

    let client = cf_client()?;
    let health = ping_edge_health(&normalized_url).await;
    if !health.ok {
        return Err(AppError::Network(format!(
            "Could not reach Cloudflare Edge at {normalized_url}: {}",
            health.error.unwrap_or_else(|| "health check failed".into())
        )));
    }

    // Verify the School Sync Secret against /api/edge/channels before persisting anything.
    let auth_resp = client
        .get(format!("{normalized_url}/api/edge/channels"))
        .bearer_auth(&secret)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Edge secret verification failed: {e}")))?;
    if auth_resp.status().as_u16() == 401 || auth_resp.status().as_u16() == 403 {
        return Err(AppError::Security(
            "Invalid School Sync Secret for this Cloudflare Edge Worker.".into(),
        ));
    }
    if !auth_resp.status().is_success() {
        return Err(AppError::Network(format!(
            "Edge verification returned HTTP {}",
            auth_resp.status()
        )));
    }

    save_keychain_secret(CF_KEYRING_SECRET_USER, &secret)?;

    let cfg = CloudflareEdgeConfig {
        account_id: String::new(),
        worker_name,
        worker_url: normalized_url,
        d1_database_id: String::new(),
        d1_database_name: String::new(),
        region_hint: health.region.unwrap_or_else(|| "apac".into()),
        deployed_at: Utc::now().to_rfc3339(),
        ics_feed_token: String::new(),
        last_calendar_published_at: None,
    };

    let actor = state
        .active_session
        .read()
        .ok()
        .and_then(|s| s.as_ref().map(|u| u.profile_id.clone()))
        .unwrap_or_else(|| "setup_teacher".into());
    persist_deployed_edge_config(&state, &cfg, &actor)?;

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
    require_org_or_initial_setup(&state)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::ActiveUserSession;

    fn sample_session(role: &str) -> ActiveUserSession {
        ActiveUserSession {
            profile_id: format!("p_{role}"),
            display_name: format!("Test {role}"),
            role: role.to_string(),
            is_primary_admin: role == "principal",
            designation: None,
            linked_teacher_id: None,
            assigned_class_ids: vec![],
            assigned_subjects: vec![],
            must_change_pin: false,
            permissions: vec![],
        }
    }

    #[test]
    fn test_initial_setup_cloudflare_rbac_gate() {
        // During initial setup (before Admin profile exists), allow local deploy/test
        assert!(check_org_or_initial_setup(None, false).is_ok());

        // Once setup is completed, unauthenticated callers are strictly rejected
        assert!(check_org_or_initial_setup(None, true).is_err());

        // Non-admin teachers are rejected even after setup completes (or if signed in)
        let teacher = sample_session("subject_teacher");
        assert!(check_org_or_initial_setup(Some(&teacher), false).is_err());
        assert!(check_org_or_initial_setup(Some(&teacher), true).is_err());

        // Principal / admin is always allowed
        let principal = sample_session("principal");
        assert!(check_org_or_initial_setup(Some(&principal), false).is_ok());
        assert!(check_org_or_initial_setup(Some(&principal), true).is_ok());
    }

    #[test]
    fn test_normalize_edge_worker_url() {
        let (url, name) =
            normalize_edge_worker_url("  https://mcraft.zerni.xyz/api/edge/health  ").unwrap();
        assert_eq!(url, "https://mcraft.zerni.xyz");
        assert_eq!(name, "mcraft");

        let (url2, name2) = normalize_edge_worker_url(
            "https://mcraft-school-edge.example.workers.dev/",
        )
        .unwrap();
        assert_eq!(url2, "https://mcraft-school-edge.example.workers.dev");
        assert_eq!(name2, "mcraft-school-edge");

        assert!(normalize_edge_worker_url("").is_err());
        assert!(normalize_edge_worker_url("ftp://mcraft.zerni.xyz").is_err());
        assert!(normalize_edge_worker_url("not-a-url").is_err());
    }
}
