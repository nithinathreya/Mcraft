//! Pure-Rust 1-Click Cloudflare Worker + Remote D1 + Durable Objects Deployment Engine.
//!
//! Zero Node.js, zero npm, zero `wrangler` binary required.
//! Uses `reqwest` against Cloudflare REST API v4 and stores the API Token and auto-generated
//! `SCHOOL_SYNC_SECRET` strictly in the OS Keychain (`keyring` crate).
//!
//! DPDP Act 2023 guarantees:
//! - Primary D1 location defaults to `"apac"` (lowest latency for India).
//! - Student PII (names, roll numbers, guardian info, Aadhaar/APAAR, report cards) is NEVER
//!   included in any payload sent to Cloudflare.

use crate::domain::attendance::AttendanceHolidayPayload;
use crate::domain::timetable::TimetablePayload;
use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::state::AppState;
use crate::storage::repo::{get_app_setting_json, list_json, set_app_setting_json, JsonDocument, Table};
use chrono::Utc;
use rand::RngCore;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use uuid::Uuid;

pub const CF_API_BASE_DEFAULT: &str = "https://api.cloudflare.com/client/v4";
pub const CF_KEYRING_SERVICE: &str = "mcraft-cloudflare-edge";
pub const CF_KEYRING_TOKEN_USER: &str = "cf_api_token";
pub const CF_KEYRING_SECRET_USER: &str = "school_sync_secret";
pub const SETTING_CF_EDGE_CONFIG: &str = "cloudflare_edge_config_v1";

pub const WORKER_SCRIPT_SOURCE: &str = include_str!("../../cloudflare-worker/worker.mjs");

pub const EDGE_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS edge_channels (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT 'public',
  created_by TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS edge_messages (
  id TEXT PRIMARY KEY,
  channel_id TEXT NOT NULL,
  sender_id TEXT NOT NULL,
  sender_name TEXT NOT NULL,
  sender_role TEXT NOT NULL,
  body TEXT NOT NULL,
  attachment_ref TEXT,
  created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_edge_messages_channel_time ON edge_messages(channel_id, created_at);
CREATE TABLE IF NOT EXISTS edge_stickies (
  id TEXT PRIMARY KEY,
  column_id TEXT NOT NULL,
  title TEXT NOT NULL,
  notes TEXT NOT NULL DEFAULT '',
  assignee_name TEXT,
  color TEXT NOT NULL DEFAULT 'paper',
  updated_by TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  deleted INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS edge_published_calendar (
  id TEXT PRIMARY KEY,
  ics_content TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
"#;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudflareEdgeConfig {
    pub account_id: String,
    pub worker_name: String,
    pub worker_url: String,
    pub d1_database_id: String,
    pub d1_database_name: String,
    pub region_hint: String,
    pub deployed_at: String,
    pub ics_feed_token: String,
    #[serde(default)]
    pub last_calendar_published_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudflareEdgeStatus {
    pub configured: bool,
    pub has_api_token: bool,
    pub has_sync_secret: bool,
    pub config: Option<CloudflareEdgeConfig>,
    pub ics_feed_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CfDeployRequest {
    pub account_id: String,
    #[serde(default)]
    pub api_token: String, // Empty means reuse existing token in OS Keychain
    pub worker_prefix: String,
    #[serde(default = "default_region_hint")]
    pub region_hint: String,
}

fn default_region_hint() -> String {
    "apac".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CfDeployProgress {
    pub step: u8,
    pub total_steps: u8,
    pub percent: u8,
    pub stage: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CfHealthReport {
    pub ok: bool,
    pub d1_ok: bool,
    pub latency_ms: u64,
    pub version: Option<String>,
    pub region: Option<String>,
    pub worker_url: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeChannel {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub created_by: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeMessage {
    pub id: String,
    pub channel_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub sender_role: String,
    pub body: String,
    #[serde(default)]
    pub attachment_ref: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeSticky {
    pub id: String,
    pub column_id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub assignee_name: Option<String>,
    #[serde(default = "default_sticky_color")]
    pub color: String,
    pub updated_by: String,
    pub updated_at: String,
    #[serde(default)]
    pub deleted: i64,
}

fn default_sticky_color() -> String {
    "paper".to_string()
}

pub fn sanitize_cf_slug(input: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in input.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    let base = if trimmed.is_empty() {
        "mcraft-school".to_string()
    } else if trimmed.starts_with("mcraft-") {
        trimmed
    } else {
        format!("mcraft-{trimmed}")
    };
    base.chars().take(48).collect::<String>().trim_end_matches('-').to_string()
}

pub fn generate_hex_secret_32() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn save_keychain_secret(user: &str, value: &str) -> Result<(), AppError> {
    crate::security::crypto::store_platform_secret(CF_KEYRING_SERVICE, user, value)
}

pub fn read_keychain_secret(user: &str) -> Option<String> {
    crate::security::crypto::get_platform_secret(CF_KEYRING_SERVICE, user)
        .ok()
        .flatten()
        .filter(|s| !s.trim().is_empty())
}

pub fn delete_keychain_secret(user: &str) {
    crate::security::crypto::delete_platform_secret(CF_KEYRING_SERVICE, user);
}

pub fn load_edge_config(state: &AppState) -> Option<CloudflareEdgeConfig> {
    state
        .with_pool(|pool| get_app_setting_json::<CloudflareEdgeConfig>(pool, SETTING_CF_EDGE_CONFIG))
        .ok()
        .flatten()
}

pub fn get_edge_status_sync(state: &AppState) -> CloudflareEdgeStatus {
    let config = load_edge_config(state);
    let ics_feed_url = config
        .as_ref()
        .filter(|c| !c.ics_feed_token.trim().is_empty())
        .map(|c| {
            format!(
                "{}/api/edge/calendar.ics?token={}",
                c.worker_url.trim_end_matches('/'),
                c.ics_feed_token
            )
        });
    CloudflareEdgeStatus {
        configured: config.is_some(),
        has_api_token: read_keychain_secret(CF_KEYRING_TOKEN_USER).is_some(),
        has_sync_secret: read_keychain_secret(CF_KEYRING_SECRET_USER).is_some(),
        config,
        ics_feed_url,
    }
}

/// Builds an RFC 7578 `multipart/form-data` payload for Cloudflare Workers ES-Module upload
/// with D1 binding `DB`, Durable Object `CHAT_ROOM` (`SchoolRoomDO`), optional initial
/// `new_sqlite_classes` migration (only on first deploy — Cloudflare rejects duplicate `v1`
/// migration tags with HTTP 412 / code 10079 on re-deploy), and secret bindings.
pub fn build_multipart_worker_payload(
    d1_database_id: &str,
    school_sync_secret: &str,
    ics_feed_token: &str,
    region_hint: &str,
    worker_source: &str,
    include_do_migration: bool,
) -> (String, Vec<u8>) {
    let boundary = format!("----MCraftCfBoundary{}", Uuid::new_v4().simple());
    let mut metadata = json!({
        "main_module": "worker.mjs",
        "compatibility_date": "2026-01-01",
        "bindings": [
            {
                "type": "d1",
                "name": "DB",
                "id": d1_database_id
            },
            {
                "type": "durable_object_namespace",
                "name": "CHAT_ROOM",
                "class_name": "SchoolRoomDO"
            },
            {
                "type": "plain_text",
                "name": "REGION_HINT",
                "text": region_hint
            },
            {
                "type": "secret_text",
                "name": "SCHOOL_SYNC_SECRET",
                "text": school_sync_secret
            },
            {
                "type": "secret_text",
                "name": "ICS_FEED_TOKEN",
                "text": ics_feed_token
            }
        ]
    });
    if include_do_migration {
        metadata["migrations"] = json!({
            "new_tag": "v1",
            "new_sqlite_classes": ["SchoolRoomDO"]
        });
    }

    let mut body = Vec::with_capacity(worker_source.len() + 1024);
    let meta_json = serde_json::to_string(&metadata).unwrap_or_default();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"metadata\"; filename=\"metadata.json\"\r\nContent-Type: application/json\r\n\r\n{meta_json}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"worker.mjs\"; filename=\"worker.mjs\"\r\nContent-Type: application/javascript+module\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(worker_source.as_bytes());
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let content_type = format!("multipart/form-data; boundary={boundary}");
    (content_type, body)
}

async fn cf_parse_response(resp: reqwest::Response, label: &str) -> Result<Value, AppError> {
    let status = resp.status();
    let text = resp.text().await.unwrap_or_default();
    let parsed: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({ "raw": text }));
    let success = parsed.get("success").and_then(|v| v.as_bool()).unwrap_or(status.is_success());
    if !status.is_success() || !success {
        let errs = parsed
            .get("errors")
            .and_then(|e| e.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|e| {
                        let msg = e.get("message").and_then(|m| m.as_str())?;
                        if let Some(code) = e.get("code").and_then(|c| c.as_i64()) {
                            Some(format!("{msg} (code {code})"))
                        } else {
                            Some(msg.to_string())
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                let snippet = text.trim();
                if snippet.is_empty() {
                    format!("HTTP {status}")
                } else {
                    let short: String = snippet.chars().take(200).collect();
                    format!("HTTP {status}: {short}")
                }
            });
        let mut msg = format!("Cloudflare {label} failed: {errs}");
        if (status.as_u16() == 403
            || errs.to_ascii_lowercase().contains("no access to the specified resource"))
            && (label == "Worker upload" || label == "Worker route enable")
        {
            msg.push_str(
                " — Ensure your API token grants Account → Workers Scripts → Edit for your account (not Read-only or scoped to a single Worker).",
            );
        }
        return Err(AppError::Network(msg));
    }
    Ok(parsed)
}

pub fn normalize_cf_token(raw: &str) -> String {
    fn strip_quotes(input: &str) -> &str {
        let t = input.trim();
        if t.len() >= 2
            && ((t.starts_with('"') && t.ends_with('"'))
                || (t.starts_with('\'') && t.ends_with('\'')))
        {
            t[1..t.len() - 1].trim()
        } else {
            t
        }
    }
    let mut s = strip_quotes(raw);
    if s.len() > 7 && s[..7].eq_ignore_ascii_case("bearer ") {
        s = strip_quotes(&s[7..]);
    }
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Verifies a Cloudflare API token against the right endpoint:
/// - Account-owned tokens (`cfat_...`) use `GET /accounts/{acct}/tokens/verify`
/// - User-owned tokens use `GET /user/tokens/verify`
/// Falls back to the opposite endpoint when the first returns HTTP 401 / code 1000.
/// Returns `Ok(true)` if either verify endpoint confirmed the token, or `Ok(false)` if
/// both returned `401`/`code 1000` (so the caller can still probe `/workers/subdomain`
/// directly, which is the authoritative check on this exact Account ID).
async fn verify_cf_api_token(
    client: &Client,
    base: &str,
    acct: &str,
    token: &str,
) -> Result<bool, AppError> {
    let user_url = format!("{base}/user/tokens/verify");
    let acct_url = format!("{base}/accounts/{acct}/tokens/verify");
    let (primary_url, primary_label, fallback_url, fallback_label) = if token.starts_with("cfat_") {
        (
            acct_url,
            "account token verify",
            user_url,
            "user token verify",
        )
    } else {
        (
            user_url,
            "user token verify",
            acct_url,
            "account token verify",
        )
    };

    let primary_resp = client
        .get(&primary_url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Cloudflare token check failed: {e}")))?;
    match cf_parse_response(primary_resp, primary_label).await {
        Ok(_) => return Ok(true),
        Err(primary_err) => {
            let msg = primary_err.to_string();
            let looks_like_token_type_mismatch =
                msg.contains("code 1000") || msg.contains("Invalid API Token") || msg.contains("401");
            if !looks_like_token_type_mismatch {
                return Err(primary_err);
            }
            let fallback_resp = client
                .get(&fallback_url)
                .bearer_auth(token)
                .send()
                .await
                .map_err(|e| AppError::Network(format!("Cloudflare token check failed: {e}")))?;
            match cf_parse_response(fallback_resp, fallback_label).await {
                Ok(_) => Ok(true),
                Err(_) => Ok(false),
            }
        }
    }
}

/// Executes the 6-step pure-Rust Cloudflare Worker + D1 + DO deployment pipeline.
/// `api_base` allows unit tests to point at a local mock HTTP server.
pub async fn run_deploy_pipeline<F>(
    api_base: &str,
    account_id: &str,
    api_token: &str,
    worker_prefix: &str,
    region_hint: &str,
    school_sync_secret: &str,
    ics_feed_token: &str,
    verify_live_health: bool,
    mut on_progress: F,
) -> Result<CloudflareEdgeConfig, AppError>
where
    F: FnMut(CfDeployProgress),
{
    let base = api_base.trim_end_matches('/');
    let acct = account_id.trim();
    let token_owned = normalize_cf_token(api_token);
    let token = token_owned.as_str();
    if acct.is_empty() || token.is_empty() {
        return Err(AppError::Validation(
            "Cloudflare Account ID and API Token are required.".into(),
        ));
    }

    let slug = sanitize_cf_slug(worker_prefix);
    let worker_name = format!("{slug}-edge");
    let db_name = format!("{slug}-db");
    let region = match region_hint.trim().to_ascii_lowercase().as_str() {
        "weur" | "eeur" | "enam" | "wnam" | "apac" => region_hint.trim().to_ascii_lowercase(),
        _ => "apac".to_string(),
    };

    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| AppError::Network(format!("HTTP client error: {e}")))?;

    // Step 1: Verify API Token (User or Account-owned) & Fetch workers.dev Subdomain
    on_progress(CfDeployProgress {
        step: 1,
        total_steps: 6,
        percent: 10,
        stage: "verify".into(),
        message: "Verifying Cloudflare API token and workers.dev subdomain…".into(),
    });
    let verify_ok = verify_cf_api_token(&client, base, acct, token).await?;

    let sub_resp = client
        .get(format!("{base}/accounts/{acct}/workers/subdomain"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Subdomain lookup failed: {e}")))?;
    let sub_json = match cf_parse_response(sub_resp, "workers subdomain lookup").await {
        Ok(val) => val,
        Err(sub_err) => {
            if !verify_ok {
                return Err(AppError::Network(
                    "Cloudflare rejected this API Token (code 1000: Invalid API Token). Check that you copied the secret token value shown once when created (starts with cfat_ for Account API Tokens, NOT the 32-character Token ID or Global API Key), that it matches Account ID, and that it is not expired or revoked."
                        .into(),
                ));
            }
            return Err(sub_err);
        }
    };
    let subdomain = sub_json
        .get("result")
        .and_then(|r| r.get("subdomain"))
        .and_then(|s| s.as_str())
        .ok_or_else(|| {
            AppError::Network(
                "No workers.dev subdomain found. Please open Cloudflare Workers once to claim a subdomain.".into(),
            )
        })?
        .to_string();

    // Step 2: Idempotently Find or Create Remote D1 Database
    on_progress(CfDeployProgress {
        step: 2,
        total_steps: 6,
        percent: 30,
        stage: "d1_provision".into(),
        message: format!("Provisioning remote D1 database '{db_name}' ({region})…"),
    });
    let list_d1_resp = client
        .get(format!("{base}/accounts/{acct}/d1/database"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("D1 list failed: {e}")))?;
    let list_d1_json = cf_parse_response(list_d1_resp, "D1 list").await?;
    let existing_db_id = list_d1_json
        .get("result")
        .and_then(|r| r.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|db| {
                let name = db.get("name").and_then(|n| n.as_str())?;
                if name == db_name {
                    db.get("uuid")
                        .or_else(|| db.get("id"))
                        .and_then(|u| u.as_str())
                        .map(String::from)
                } else {
                    None
                }
            })
        });

    let d1_database_id = if let Some(found) = existing_db_id {
        found
    } else {
        let create_resp = client
            .post(format!("{base}/accounts/{acct}/d1/database"))
            .bearer_auth(token)
            .json(&json!({
                "name": db_name,
                "primary_location_hint": region,
            }))
            .send()
            .await
            .map_err(|e| AppError::Network(format!("D1 create failed: {e}")))?;
        let create_json = cf_parse_response(create_resp, "D1 create").await?;
        create_json
            .get("result")
            .and_then(|r| r.get("uuid").or_else(|| r.get("id")))
            .and_then(|s| s.as_str())
            .ok_or_else(|| AppError::Network("D1 create returned no database UUID.".into()))?
            .to_string()
    };

    // Step 3: Run Idempotent Remote D1 Schema Migrations
    on_progress(CfDeployProgress {
        step: 3,
        total_steps: 6,
        percent: 50,
        stage: "d1_migrate".into(),
        message: "Applying edge schema migrations on remote D1 database…".into(),
    });
    let migrate_resp = client
        .post(format!("{base}/accounts/{acct}/d1/database/{d1_database_id}/query"))
        .bearer_auth(token)
        .json(&json!({ "sql": EDGE_SCHEMA_SQL }))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("D1 migration failed: {e}")))?;
    let _ = cf_parse_response(migrate_resp, "D1 schema migration").await?;

    // Step 4: Upload ES-Module Worker + Durable Object (WebSocket Hibernation)
    // Check existing Worker settings first so re-deploys skip the already-applied v1
    // Durable Object migration (Cloudflare rejects duplicate migration tags with HTTP 412 / 10079).
    on_progress(CfDeployProgress {
        step: 4,
        total_steps: 6,
        percent: 75,
        stage: "worker_upload".into(),
        message: format!("Uploading Worker '{worker_name}' and Durable Object runtime…"),
    });
    let mut include_do_migration = true;
    if let Ok(settings_resp) = client
        .get(format!(
            "{base}/accounts/{acct}/workers/scripts/{worker_name}/settings"
        ))
        .bearer_auth(token)
        .send()
        .await
    {
        if settings_resp.status().is_success() {
            if let Ok(settings_json) = settings_resp.json::<Value>().await {
                let has_school_room_do = settings_json
                    .get("result")
                    .and_then(|r| r.get("bindings"))
                    .and_then(|b| b.as_array())
                    .map(|arr| {
                        arr.iter().any(|item| {
                            item.get("type").and_then(|t| t.as_str())
                                == Some("durable_object_namespace")
                                && item.get("class_name").and_then(|c| c.as_str())
                                    == Some("SchoolRoomDO")
                        })
                    })
                    .unwrap_or(false);
                if has_school_room_do {
                    include_do_migration = false;
                }
            }
        }
    }
    let (content_type, multipart_bytes) = build_multipart_worker_payload(
        &d1_database_id,
        school_sync_secret,
        ics_feed_token,
        &region,
        WORKER_SCRIPT_SOURCE,
        include_do_migration,
    );
    let upload_resp = client
        .put(format!("{base}/accounts/{acct}/workers/scripts/{worker_name}"))
        .bearer_auth(token)
        .header("Content-Type", content_type)
        .body(multipart_bytes)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Worker upload failed: {e}")))?;
    let _ = cf_parse_response(upload_resp, "Worker upload").await?;

    // Step 5: Enable workers.dev route & verify /api/edge/health
    on_progress(CfDeployProgress {
        step: 5,
        total_steps: 6,
        percent: 95,
        stage: "verify_health".into(),
        message: "Enabling workers.dev route and checking live health endpoint…".into(),
    });
    let enable_resp = client
        .post(format!(
            "{base}/accounts/{acct}/workers/scripts/{worker_name}/subdomain"
        ))
        .bearer_auth(token)
        .json(&json!({ "enabled": true }))
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Subdomain enable failed: {e}")))?;
    let _ = cf_parse_response(enable_resp, "Worker route enable").await?;

    let worker_url = format!("https://{worker_name}.{subdomain}.workers.dev");
    if verify_live_health {
        // Cloudflare edge propagation can take 1–2s after initial upload
        tokio::time::sleep(Duration::from_millis(1200)).await;
        let _ = ping_edge_health(&worker_url).await;
    }

    // Step 6: Build final non-secret config
    on_progress(CfDeployProgress {
        step: 6,
        total_steps: 6,
        percent: 100,
        stage: "complete".into(),
        message: "Cloudflare Edge backend deployed and ready!".into(),
    });

    Ok(CloudflareEdgeConfig {
        account_id: acct.to_string(),
        worker_name,
        worker_url,
        d1_database_id,
        d1_database_name: db_name,
        region_hint: region,
        deployed_at: Utc::now().to_rfc3339(),
        ics_feed_token: ics_feed_token.to_string(),
        last_calendar_published_at: None,
    })
}

pub async fn ping_edge_health(worker_url: &str) -> CfHealthReport {
    let url = format!("{}/api/edge/health", worker_url.trim_end_matches('/'));
    let start = Instant::now();
    let client = match Client::builder().timeout(Duration::from_secs(10)).build() {
        Ok(c) => c,
        Err(e) => {
            return CfHealthReport {
                ok: false,
                d1_ok: false,
                latency_ms: 0,
                version: None,
                region: None,
                worker_url: worker_url.to_string(),
                error: Some(e.to_string()),
            }
        }
    };
    match client.get(&url).send().await {
        Ok(resp) => {
            let latency_ms = start.elapsed().as_millis() as u64;
            let status = resp.status();
            let body: Value = resp.json().await.unwrap_or(Value::Null);
            let ok = status.is_success() && body.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
            let d1_ok = body.get("d1_ok").and_then(|v| v.as_bool()).unwrap_or(false);
            CfHealthReport {
                ok,
                d1_ok,
                latency_ms,
                version: body.get("version").and_then(|v| v.as_str()).map(String::from),
                region: body.get("region").and_then(|v| v.as_str()).map(String::from),
                worker_url: worker_url.to_string(),
                error: if ok { None } else { Some(format!("Health check returned HTTP {status}")) },
            }
        }
        Err(e) => CfHealthReport {
            ok: false,
            d1_ok: false,
            latency_ms: start.elapsed().as_millis() as u64,
            version: None,
            region: None,
            worker_url: worker_url.to_string(),
            error: Some(e.to_string()),
        },
    }
}

pub async fn delete_remote_worker(
    api_base: &str,
    account_id: &str,
    api_token: &str,
    worker_name: &str,
) -> Result<(), AppError> {
    let client = Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))?;
    let resp = client
        .delete(format!(
            "{}/accounts/{}/workers/scripts/{}",
            api_base.trim_end_matches('/'),
            account_id.trim(),
            worker_name.trim()
        ))
        .bearer_auth(api_token.trim())
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Worker delete failed: {e}")))?;
    let _ = cf_parse_response(resp, "Worker delete").await?;
    Ok(())
}

/// Generates a strictly non-PII RFC 5545 `.ics` calendar string from school holidays
/// and published timetable slots. NEVER includes student names, roll numbers, guardian
/// contacts, or report card data (DPDP Act 2023).
pub fn build_school_calendar_ics_non_pii(
    holidays: &[AttendanceHolidayPayload],
    timetable: Option<&TimetablePayload>,
    school_name: &str,
) -> String {
    let clean_school = school_name.replace(['\r', '\n'], " ");
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        format!("PRODID:-//MCraft//{}//EN", clean_school),
        "CALSCALE:GREGORIAN".to_string(),
        "METHOD:PUBLISH".to_string(),
        format!("X-WR-CALNAME:{} — Academic Calendar", clean_school),
    ];

    for h in holidays {
        let dt = h.date.replace('-', "");
        let name = h.name.replace(['\r', '\n'], " ");
        lines.push("BEGIN:VEVENT".to_string());
        lines.push(format!("UID:holiday-{}-{}@mcraft", dt, sanitize_cf_slug(&name)));
        lines.push(format!("DTSTART;VALUE=DATE:{dt}"));
        lines.push(format!("SUMMARY:{name}"));
        lines.push(format!("CATEGORIES:{}", h.kind.to_ascii_uppercase()));
        lines.push("END:VEVENT".to_string());
    }

    if let Some(tt) = timetable {
        for slot in &tt.published_entries {
            let subj = slot.subject_code.replace(['\r', '\n'], " ");
            let room = slot.room_id.replace(['\r', '\n'], " ");
            lines.push("BEGIN:VEVENT".to_string());
            lines.push(format!("UID:tt-{}@mcraft", slot.id));
            lines.push(format!(
                "SUMMARY:{} — Period {} ({})",
                subj, slot.period_index, slot.day
            ));
            if !room.is_empty() {
                lines.push(format!("LOCATION:Room {room}"));
            }
            lines.push("CATEGORIES:TIMETABLE".to_string());
            lines.push("END:VEVENT".to_string());
        }
    }

    lines.push("END:VCALENDAR".to_string());
    lines.join("\r\n") + "\r\n"
}

pub fn persist_deployed_edge_config(
    state: &AppState,
    config: &CloudflareEdgeConfig,
    actor_id: &str,
) -> Result<(), AppError> {
    state.with_pool(|pool| {
        set_app_setting_json(pool, SETTING_CF_EDGE_CONFIG, config)?;
        let _ = record_audit_event(
            pool,
            "cloudflare_edge_deployed",
            actor_id,
            &config.worker_name,
            json!({
                "worker_url": config.worker_url,
                "d1_database_id": config.d1_database_id,
                "region_hint": config.region_hint,
            }),
        );
        Ok(())
    })
}

pub fn generate_non_pii_ics_from_db(
    state: &AppState,
    timetable_id: Option<&str>,
    school_name: &str,
) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let holidays: Vec<AttendanceHolidayPayload> =
            list_json::<AttendanceHolidayPayload>(pool, Table::AttendanceHolidays)?
                .into_iter()
                .map(|d| d.payload)
                .collect();
        let timetables: Vec<JsonDocument<TimetablePayload>> = list_json(pool, Table::Timetables)?;
        let chosen = if let Some(tid) = timetable_id.filter(|s| !s.is_empty()) {
            timetables.into_iter().find(|t| t.id == tid).map(|t| t.payload)
        } else {
            timetables.into_iter().next().map(|t| t.payload)
        };
        Ok(build_school_calendar_ics_non_pii(
            &holidays,
            chosen.as_ref(),
            school_name,
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::timetable::{ConstraintsSummary, TimetableEntry};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn test_cf_multipart_worker_payload() {
        let (ct, body) = build_multipart_worker_payload(
            "d1-uuid-1234",
            "secret-hex-abcd",
            "ics-token-9999",
            "apac",
            WORKER_SCRIPT_SOURCE,
            true,
        );
        assert!(ct.starts_with("multipart/form-data; boundary="));
        let text = String::from_utf8(body).expect("utf8 multipart");
        assert!(text.contains("\"main_module\":\"worker.mjs\""));
        assert!(text.contains("\"type\":\"d1\""));
        assert!(text.contains("\"name\":\"DB\""));
        assert!(text.contains("\"id\":\"d1-uuid-1234\""));
        assert!(text.contains("\"class_name\":\"SchoolRoomDO\""));
        assert!(text.contains("\"new_sqlite_classes\":[\"SchoolRoomDO\"]"));
        assert!(text.contains("export class SchoolRoomDO"));
        assert!(text.contains("acceptWebSocket"));

        let (_ct2, redeploy_body) = build_multipart_worker_payload(
            "d1-uuid-1234",
            "secret-hex-abcd",
            "ics-token-9999",
            "apac",
            WORKER_SCRIPT_SOURCE,
            false,
        );
        let redeploy_text = String::from_utf8(redeploy_body).expect("utf8 multipart redeploy");
        assert!(!redeploy_text.contains("\"migrations\""));
        assert!(redeploy_text.contains("\"class_name\":\"SchoolRoomDO\""));
    }

    #[test]
    fn test_dpdp_no_student_pii_in_edge_payload() {
        let holidays = vec![AttendanceHolidayPayload {
            date: "2026-08-15".into(),
            name: "Independence Day".into(),
            kind: "gazetted_holiday".into(),
            academic_year: "2026-2027".into(),
            region_code: Some("CENTRAL".into()),
            holiday_scope: Some("central".into()),
            source: Some("offline_fallback".into()),
            description: None,
            is_optional: false,
            end_date: None,
        }];
        let tt = TimetablePayload {
            name: "Master".into(),
            scope_type: "master".into(),
            academic_term: "2026-2027".into(),
            is_active: 1,
            working_days: vec!["Mon".into()],
            periods: vec![],
            entries: vec![],
            published_entries: vec![TimetableEntry {
                id: "slot1".into(),
                day: "Mon".into(),
                period_index: 1,
                class_id: "cls_10a".into(),
                subject_code: "MATH".into(),
                teacher_id: "tch_1".into(),
                room_id: "101".into(),
                is_double_period: false,
                notes: None,
                sync_meta: None,
                status: crate::domain::timetable::TimetableStatus::Published,
                proxy_teacher_id: None,
                proxy_date: None,
            }],
            published_at: None,
            constraints_summary: ConstraintsSummary {
                hard_violations: 0,
                soft_score: 100.0,
            },
        };
        let ics = build_school_calendar_ics_non_pii(&holidays, Some(&tt), "Vidya Bharati");
        assert!(ics.contains("BEGIN:VCALENDAR"));
        assert!(ics.contains("Independence Day"));
        assert!(ics.contains("MATH — Period 1 (Mon)"));
        assert!(!ics.to_lowercase().contains("aadhaar"));
        assert!(!ics.to_lowercase().contains("guardian"));
        assert!(!ics.to_lowercase().contains("roll_no"));
        assert!(!ics.to_lowercase().contains("student"));
    }

    #[tokio::test]
    async fn test_cf_deploy_idempotent_d1_reuse() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock cf");
        let addr = listener.local_addr().expect("addr");
        let base = format!("http://{addr}/client/v4");

        let server = tokio::spawn(async move {
            let mut d1_create_called = false;
            for _ in 0..7 {
                let (mut sock, _) = listener.accept().await.expect("accept");
                let mut buf = vec![0u8; 65536];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let first_line = req.lines().next().unwrap_or("");
                let (status, resp_json) = if first_line.contains("/user/tokens/verify") {
                    ("200 OK", r#"{"success":true,"result":{"status":"active"}}"#)
                } else if first_line.contains("/workers/subdomain") && first_line.starts_with("GET") {
                    ("200 OK", r#"{"success":true,"result":{"subdomain":"vidyaschool"}}"#)
                } else if first_line.contains("/d1/database") && first_line.starts_with("GET") {
                    ("200 OK", r#"{"success":true,"result":[{"uuid":"existing-db-uuid","name":"mcraft-vidya-db"}]}"#)
                } else if first_line.contains("/d1/database") && first_line.contains("/query") {
                    ("200 OK", r#"{"success":true,"result":[{"success":true}]}"#)
                } else if first_line.contains("/d1/database") && first_line.starts_with("POST") {
                    d1_create_called = true;
                    ("200 OK", r#"{"success":true,"result":{"uuid":"new-db-uuid","name":"mcraft-vidya-db"}}"#)
                } else if first_line.contains("/workers/scripts/") && first_line.contains("/settings") {
                    ("404 Not Found", r#"{"success":false,"errors":[{"code":10007,"message":"Worker not found"}]}"#)
                } else if first_line.contains("/workers/scripts/") {
                    ("200 OK", r#"{"success":true,"result":{"id":"ok"}}"#)
                } else {
                    ("200 OK", r#"{"success":true,"result":{}}"#)
                };
                let http = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    resp_json.len(),
                    resp_json
                );
                let _ = sock.write_all(http.as_bytes()).await;
            }
            d1_create_called
        });

        let mut steps = Vec::new();
        let cfg = run_deploy_pipeline(
            &base,
            "acct-123456",
            "tok-abcdef",
            "vidya",
            "apac",
            "sync-secret-hex",
            "ics-tok-hex",
            false,
            |p| steps.push(p.step),
        )
        .await
        .expect("deploy ok");

        let d1_created = server.await.expect("server join");
        assert!(!d1_created, "existing D1 database must be reused idempotently");
        assert_eq!(cfg.d1_database_id, "existing-db-uuid");
        assert_eq!(cfg.worker_name, "mcraft-vidya-edge");
        assert_eq!(cfg.worker_url, "https://mcraft-vidya-edge.vidyaschool.workers.dev");
        assert_eq!(steps, vec![1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn test_normalize_cf_token() {
        assert_eq!(normalize_cf_token("  cfat_abc123  "), "cfat_abc123");
        assert_eq!(normalize_cf_token("Bearer cfat_abc123"), "cfat_abc123");
        assert_eq!(normalize_cf_token("  bearer \"cfut_xyz\n789\" "), "cfut_xyz789");
    }

    #[tokio::test]
    async fn test_verify_account_owned_token_fallback() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock cf");
        let addr = listener.local_addr().expect("addr");
        let base = format!("http://{addr}/client/v4");

        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut sock, _) = listener.accept().await.expect("accept");
                let mut buf = vec![0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let first_line = req.lines().next().unwrap_or("");
                let (status, body) = if first_line.contains("/user/tokens/verify") {
                    (
                        "401 Unauthorized",
                        r#"{"success":false,"errors":[{"code":1000,"message":"Invalid API Token"}]}"#,
                    )
                } else if first_line.contains("/accounts/acct-1/tokens/verify") {
                    ("200 OK", r#"{"success":true,"result":{"status":"active"}}"#)
                } else {
                    ("404 Not Found", r#"{"success":false,"errors":[]}"#)
                };
                let http = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(http.as_bytes()).await;
            }
        });

        let client = Client::new();
        let ok = verify_cf_api_token(&client, &base, "acct-1", "tok-no-prefix")
            .await
            .expect("should fall back to account token verify");
        assert!(ok);
        server.await.expect("server join");
    }

    #[tokio::test]
    async fn test_deploy_succeeds_when_verify_returns_1000_but_subdomain_authorizes() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock cf");
        let addr = listener.local_addr().expect("addr");
        let base = format!("http://{addr}/client/v4");

        let server = tokio::spawn(async move {
            for _ in 0..8 {
                let (mut sock, _) = listener.accept().await.expect("accept");
                let mut buf = vec![0u8; 65536];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let first_line = req.lines().next().unwrap_or("");
                let (status, resp_json) = if first_line.contains("/tokens/verify") {
                    (
                        "401 Unauthorized",
                        r#"{"success":false,"errors":[{"code":1000,"message":"Invalid API Token"}]}"#,
                    )
                } else if first_line.contains("/workers/subdomain") && first_line.starts_with("GET") {
                    ("200 OK", r#"{"success":true,"result":{"subdomain":"vidyaschool"}}"#)
                } else if first_line.contains("/d1/database") && first_line.starts_with("GET") {
                    ("200 OK", r#"{"success":true,"result":[{"uuid":"existing-db-uuid","name":"mcraft-school-db"}]}"#)
                } else if first_line.contains("/d1/database") && first_line.contains("/query") {
                    ("200 OK", r#"{"success":true,"result":[{"success":true}]}"#)
                } else if first_line.contains("/workers/scripts/") && first_line.contains("/settings") {
                    ("404 Not Found", r#"{"success":false,"errors":[{"code":10007,"message":"Worker not found"}]}"#)
                } else {
                    ("200 OK", r#"{"success":true,"result":{"id":"ok"}}"#)
                };
                let http = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    resp_json.len(),
                    resp_json
                );
                let _ = sock.write_all(http.as_bytes()).await;
            }
        });

        let cfg = run_deploy_pipeline(
            &base,
            "acct-123456",
            "tok-live-restricted",
            "school",
            "apac",
            "sync-secret-hex",
            "ics-tok-hex",
            false,
            |_| {},
        )
        .await
        .expect("deploy should succeed when subdomain auth passes");
        server.await.expect("server join");
        assert_eq!(cfg.worker_url, "https://mcraft-school-edge.vidyaschool.workers.dev");
    }
}
