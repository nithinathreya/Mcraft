use crate::engines::slide_studio_rs::SlideUndoManager;
use crate::error::AppError;
use crate::storage::db::DbPool;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;
use tokio::sync::{broadcast, watch, Notify};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveUserSession {
    pub profile_id: String,
    pub display_name: String,
    pub role: String,
    #[serde(default)]
    pub is_primary_admin: bool,
    #[serde(default)]
    pub designation: Option<String>,
    #[serde(default)]
    pub linked_teacher_id: Option<String>,
    #[serde(default)]
    pub assigned_class_ids: Vec<String>,
    #[serde(default)]
    pub assigned_subjects: Vec<String>,
    #[serde(default)]
    pub must_change_pin: bool,
    #[serde(default)]
    pub permissions: Vec<String>,
}

/// Public view of a connected teacher LAN device (never includes opaque session token).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanConnectedDeviceView {
    pub session_id: String,
    pub profile_id: String,
    pub display_name: String,
    pub role: String,
    pub peer_ip: String,
    pub device_label: String,
    pub client_kind: String, // "desktop_app" | "web_browser"
    pub connected_at: String,
    pub last_seen_at: String,
}

#[derive(Debug, Clone)]
pub struct LanTeacherSession {
    pub token: String,
    pub session_id: String,
    pub user: ActiveUserSession,
    pub peer_ip: String,
    pub device_label: String,
    pub client_kind: String,
    pub connected_at: String,
    pub last_seen_at: String,
    pub last_seen_instant: Instant,
}

impl LanTeacherSession {
    pub fn to_device_view(&self) -> LanConnectedDeviceView {
        LanConnectedDeviceView {
            session_id: self.session_id.clone(),
            profile_id: self.user.profile_id.clone(),
            display_name: self.user.display_name.clone(),
            role: self.user.role.clone(),
            peer_ip: self.peer_ip.clone(),
            device_label: self.device_label.clone(),
            client_kind: self.client_kind.clone(),
            connected_at: self.connected_at.clone(),
            last_seen_at: self.last_seen_at.clone(),
        }
    }

    pub fn audit_actor(&self) -> String {
        format!(
            "lan:{}:{}@{}",
            self.user.role, self.user.profile_id, self.peer_ip
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LanSyncEvent {
    Invalidate { scope: String, actor_id: String },
    SessionRevoked { session_id: String },
}

#[derive(Debug, Clone)]
pub struct LanDownloadTicket {
    pub ticket: String,
    pub session_id: String,
    pub file_path: PathBuf,
    pub filename: String,
    pub content_type: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchoolLanHostStatus {
    pub running: bool,
    pub host_ip: String,
    pub port: u16,
    pub join_code: String,
    pub school_name: String,
    pub url: String,
    pub idle_timeout_mins: u64,
    pub allow_teachers_start_student_lan: bool,
    pub active_sessions: Vec<LanConnectedDeviceView>,
}

impl Default for SchoolLanHostStatus {
    fn default() -> Self {
        Self {
            running: false,
            host_ip: "127.0.0.1".to_string(),
            port: 8421,
            join_code: String::new(),
            school_name: String::new(),
            url: String::new(),
            idle_timeout_mins: 30,
            allow_teachers_start_student_lan: false,
            active_sessions: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanClientStatus {
    pub connected: bool,
    pub host_url: String,
    pub school_name: String,
    pub host_ip: String,
    pub port: u16,
    pub signed_in_user: Option<ActiveUserSession>,
}

impl Default for LanClientStatus {
    fn default() -> Self {
        Self {
            connected: false,
            host_url: String::new(),
            school_name: String::new(),
            host_ip: String::new(),
            port: 8421,
            signed_in_user: None,
        }
    }
}

pub struct LanClientConnection {
    pub status: LanClientStatus,
    pub token: String,
    pub sse_shutdown_tx: Option<watch::Sender<bool>>,
}

impl Default for LanClientConnection {
    fn default() -> Self {
        Self {
            status: LanClientStatus::default(),
            token: String::new(),
            sse_shutdown_tx: None,
        }
    }
}

/// Thread-safe registry of active LAN teacher sessions, brute-force limiter, and download tickets.
/// Completely isolated from `AppState.active_session`.
pub struct LanSessionRegistry {
    pub sessions: HashMap<String, LanTeacherSession>, // token -> session
    pub login_failures: HashMap<(String, String), Vec<Instant>>, // (peer_ip, profile_id) -> timestamps
    pub download_tickets: HashMap<String, LanDownloadTicket>,
    pub uploaded_files: HashMap<String, (PathBuf, String)>, // file_ref -> (abs_path, filename)
}

impl Default for LanSessionRegistry {
    fn default() -> Self {
        Self {
            sessions: HashMap::new(),
            login_failures: HashMap::new(),
            download_tickets: HashMap::new(),
            uploaded_files: HashMap::new(),
        }
    }
}

pub struct SchoolLanHostState {
    pub status: SchoolLanHostStatus,
    pub shutdown_tx: Option<watch::Sender<bool>>,
    pub events_tx: broadcast::Sender<LanSyncEvent>,
    pub registry: LanSessionRegistry,
}

impl Default for SchoolLanHostState {
    fn default() -> Self {
        let (events_tx, _) = broadcast::channel(128);
        Self {
            status: SchoolLanHostStatus::default(),
            shutdown_tx: None,
            events_tx,
            registry: LanSessionRegistry::default(),
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub pool: Arc<Mutex<Option<DbPool>>>,
    pub vault_root: PathBuf,
    /// True once the speculative startup auto-unlock attempt has finished.
    pub startup_unlock_done: Arc<AtomicBool>,
    pub startup_unlock_notify: Arc<Notify>,
    pub slide_undo: Arc<SlideUndoManager>,
    /// In-memory active signed-in staff profile session for the local desktop user ONLY.
    /// NEVER read or mutated by School LAN Host RPC requests.
    pub active_session: Arc<RwLock<Option<ActiveUserSession>>>,
    /// School LAN Host state (server lifecycle, isolated session registry, SSE event bus).
    pub lan_host: Arc<RwLock<SchoolLanHostState>>,
    /// Ephemeral Cloudflare Quick Tunnel state (`cloudflared tunnel --url http://127.0.0.1:port`).
    pub cf_tunnel: Arc<Mutex<crate::engines::cloudflare_tunnel::CloudflareTunnelState>>,
    /// Desktop LAN Client connection state (when connecting to another PC's School LAN Host).
    pub lan_client: Arc<RwLock<LanClientConnection>>,
    /// Resolved path to the built React `dist/` folder for zero-install browser LAN clients.
    pub frontend_dist_path: Arc<RwLock<Option<PathBuf>>>,
    /// Tauri AppHandle for serving embedded production frontend assets over School LAN.
    pub app_handle: Arc<RwLock<Option<tauri::AppHandle>>>,
}

impl AppState {
    pub fn new(vault_root: PathBuf) -> Self {
        Self {
            pool: Arc::new(Mutex::new(None)),
            vault_root,
            startup_unlock_done: Arc::new(AtomicBool::new(false)),
            startup_unlock_notify: Arc::new(Notify::new()),
            slide_undo: Arc::new(SlideUndoManager::new()),
            active_session: Arc::new(RwLock::new(None)),
            lan_host: Arc::new(RwLock::new(SchoolLanHostState::default())),
            cf_tunnel: Arc::new(Mutex::new(
                crate::engines::cloudflare_tunnel::CloudflareTunnelState::default(),
            )),
            lan_client: Arc::new(RwLock::new(LanClientConnection::default())),
            frontend_dist_path: Arc::new(RwLock::new(None)),
            app_handle: Arc::new(RwLock::new(None)),
        }
    }

    pub fn with_pool<F, R>(&self, f: F) -> Result<R, AppError>
    where
        F: FnOnce(&DbPool) -> Result<R, AppError>,
    {
        let guard = self
            .pool
            .lock()
            .map_err(|_| AppError::Database("State lock poisoned".into()))?;
        let pool = guard.as_ref().ok_or(AppError::VaultLocked)?;
        f(pool)
    }

    pub fn current_session(&self) -> Option<ActiveUserSession> {
        self.active_session.read().ok().and_then(|g| g.clone())
    }

    pub fn set_session(&self, session: Option<ActiveUserSession>) {
        if let Ok(mut guard) = self.active_session.write() {
            *guard = session;
        }
    }

    pub fn current_actor_id(&self) -> String {
        match self.current_session() {
            Some(s) => format!("{}:{}", s.role, s.profile_id),
            None => "system".to_string(),
        }
    }

    pub fn broadcast_lan_event(&self, event: LanSyncEvent) {
        if let Ok(guard) = self.lan_host.read() {
            if guard.status.running {
                let _ = guard.events_tx.send(event);
            }
        }
    }

    pub fn lan_uploads_dir(&self) -> PathBuf {
        self.vault_root.join("lan_uploads")
    }

    pub fn lan_exports_dir(&self) -> PathBuf {
        self.vault_root.join("lan_exports")
    }
}
