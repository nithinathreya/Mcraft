//! Local Cloud-Folder Bridge (iCloud Drive / Google Drive for Desktop / Microsoft OneDrive).
//!
//! Zero OAuth app verification, zero external cloud SDKs: binds a structured subfolder inside
//! the user's already-installed sync client directory (`lesson-notes/`, `ncert-packs/`,
//! `encrypted-backups/`) and watches it with a lightweight, cross-platform pure-Rust metadata
//! polling task emitting `cloud-bridge:file-changed` events.
//!
//! DPDP Act 2023: Backups placed in `encrypted-backups/` are strictly AES-256-GCM encrypted.

use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{get_app_setting_json, set_app_setting_json};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, UNIX_EPOCH};

pub const SETTING_CLOUD_BRIDGE_CONFIG: &str = "cloud_folder_bridge_config_v1";
pub const BRIDGE_SUBFOLDERS: &[&str] = &["lesson-notes", "ncert-packs", "encrypted-backups"];

static WATCHER_GEN: OnceLock<Mutex<u64>> = OnceLock::new();

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedCloudFolder {
    pub provider: String, // "icloud" | "google_drive" | "onedrive" | "custom"
    pub label: String,
    pub path: String,
    pub exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudBridgeConfig {
    pub folder_path: String,
    pub provider: String,
    pub auto_backup: bool,
    pub enabled: bool,
    pub updated_at: String,
    #[serde(default)]
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudBridgeStatus {
    pub configured: bool,
    pub config: Option<CloudBridgeConfig>,
    pub file_count: usize,
    pub subfolders_ready: bool,
    pub last_change_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudBridgeChangeEvent {
    pub folder_path: String,
    pub changed_files: Vec<String>,
    pub total_files: usize,
    pub detected_at: String,
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// Auto-detects installed Apple iCloud Drive, Google Drive for Desktop, and Microsoft OneDrive
/// local sync roots on macOS, Windows, and Linux.
pub fn detect_cloud_folders() -> Vec<DetectedCloudFolder> {
    let mut found = Vec::new();
    let Some(home) = home_dir() else {
        return found;
    };

    // Apple iCloud Drive (macOS)
    let icloud = home
        .join("Library")
        .join("Mobile Documents")
        .join("com~apple~CloudDocs");
    if icloud.exists() {
        found.push(DetectedCloudFolder {
            provider: "icloud".into(),
            label: "Apple iCloud Drive".into(),
            path: icloud.join("MCraft-School-Shared").to_string_lossy().to_string(),
            exists: true,
        });
    }

    // macOS CloudStorage (Google Drive & OneDrive modern mounts)
    let cloud_storage = home.join("Library").join("CloudStorage");
    if let Ok(entries) = std::fs::read_dir(&cloud_storage) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if name.starts_with("GoogleDrive-") {
                let my_drive = path.join("My Drive");
                let target = if my_drive.exists() { my_drive } else { path };
                found.push(DetectedCloudFolder {
                    provider: "google_drive".into(),
                    label: "Google Drive".into(),
                    path: target.join("MCraft-School-Shared").to_string_lossy().to_string(),
                    exists: true,
                });
            } else if name.starts_with("OneDrive-") {
                found.push(DetectedCloudFolder {
                    provider: "onedrive".into(),
                    label: "Microsoft OneDrive".into(),
                    path: path.join("MCraft-School-Shared").to_string_lossy().to_string(),
                    exists: true,
                });
            }
        }
    }

    // Fallback OneDrive direct folder (macOS / Windows / Linux)
    let onedrive_home = home.join("OneDrive");
    if onedrive_home.exists() && !found.iter().any(|f| f.provider == "onedrive") {
        found.push(DetectedCloudFolder {
            provider: "onedrive".into(),
            label: "Microsoft OneDrive".into(),
            path: onedrive_home
                .join("MCraft-School-Shared")
                .to_string_lossy()
                .to_string(),
            exists: true,
        });
    }

    // Windows Google Drive default mount
    #[cfg(target_os = "windows")]
    {
        let g_drive = PathBuf::from(r"G:\My Drive");
        if g_drive.exists() && !found.iter().any(|f| f.provider == "google_drive") {
            found.push(DetectedCloudFolder {
                provider: "google_drive".into(),
                label: "Google Drive".into(),
                path: g_drive.join("MCraft-School-Shared").to_string_lossy().to_string(),
                exists: true,
            });
        }
    }

    found
}

pub fn infer_provider(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    if lower.contains("clouddocs") || lower.contains("icloud") {
        "icloud".into()
    } else if lower.contains("googledrive") || lower.contains("my drive") {
        "google_drive".into()
    } else if lower.contains("onedrive") {
        "onedrive".into()
    } else {
        "custom".into()
    }
}

pub fn ensure_bridge_subfolders(root: &Path) -> Result<(), AppError> {
    std::fs::create_dir_all(root)?;
    for sub in BRIDGE_SUBFOLDERS {
        std::fs::create_dir_all(root.join(sub))?;
    }
    Ok(())
}

pub fn snapshot_bridge_dir(root: &Path) -> BTreeMap<String, (u64, u128)> {
    let mut map = BTreeMap::new();
    for sub in BRIDGE_SUBFOLDERS {
        let dir = root.join(sub);
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Ok(meta) = entry.metadata() {
                    if meta.is_file() {
                        let mtime = meta
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                            .map(|d| d.as_millis())
                            .unwrap_or(0);
                        let rel = path
                            .strip_prefix(root)
                            .unwrap_or(&path)
                            .to_string_lossy()
                            .to_string();
                        map.insert(rel, (meta.len(), mtime));
                    }
                }
            }
        }
    }
    map
}

pub fn load_bridge_config(state: &AppState) -> Option<CloudBridgeConfig> {
    state
        .with_pool(|pool| get_app_setting_json::<CloudBridgeConfig>(pool, SETTING_CLOUD_BRIDGE_CONFIG))
        .ok()
        .flatten()
}

pub fn save_bridge_config(state: &AppState, cfg: &CloudBridgeConfig) -> Result<(), AppError> {
    state.with_pool(|pool| set_app_setting_json(pool, SETTING_CLOUD_BRIDGE_CONFIG, cfg))
}

pub fn get_bridge_status(state: &AppState) -> CloudBridgeStatus {
    let cfg = load_bridge_config(state);
    if let Some(ref c) = cfg {
        let root = PathBuf::from(&c.folder_path);
        let ready = BRIDGE_SUBFOLDERS.iter().all(|s| root.join(s).is_dir());
        let file_count = if ready {
            snapshot_bridge_dir(&root).len()
        } else {
            0
        };
        CloudBridgeStatus {
            configured: c.enabled,
            config: Some(c.clone()),
            file_count,
            subfolders_ready: ready,
            last_change_at: c.last_synced_at.clone(),
        }
    } else {
        CloudBridgeStatus {
            configured: false,
            config: None,
            file_count: 0,
            subfolders_ready: false,
            last_change_at: None,
        }
    }
}

/// Starts (or replaces) the lightweight background folder watcher emitting
/// `cloud-bridge:file-changed` events whenever files change inside the cloud bridge folder.
pub fn spawn_bridge_watcher<F>(folder_path: PathBuf, on_change: F)
where
    F: Fn(CloudBridgeChangeEvent) + Send + 'static,
{
    let lock = WATCHER_GEN.get_or_init(|| Mutex::new(0));
    let my_gen = {
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        *g += 1;
        *g
    };

    tokio::spawn(async move {
        let mut prev = snapshot_bridge_dir(&folder_path);
        let mut ticker = tokio::time::interval(Duration::from_secs(5));
        ticker.tick().await;
        loop {
            ticker.tick().await;
            let active_gen = {
                WATCHER_GEN
                    .get()
                    .and_then(|m| m.lock().ok())
                    .map(|g| *g)
                    .unwrap_or(0)
            };
            if active_gen != my_gen {
                break;
            }
            let curr = snapshot_bridge_dir(&folder_path);
            let mut changed = Vec::new();
            for (k, v) in &curr {
                if prev.get(k) != Some(v) {
                    changed.push(k.clone());
                }
            }
            for k in prev.keys() {
                if !curr.contains_key(k) {
                    changed.push(k.clone());
                }
            }
            if !changed.is_empty() {
                on_change(CloudBridgeChangeEvent {
                    folder_path: folder_path.to_string_lossy().to_string(),
                    changed_files: changed,
                    total_files: curr.len(),
                    detected_at: Utc::now().to_rfc3339(),
                });
            }
            prev = curr;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bridge_subfolders_and_snapshot() {
        let tmp = std::env::temp_dir().join(format!("mcraft_bridge_test_{}", uuid::Uuid::new_v4()));
        ensure_bridge_subfolders(&tmp).expect("create bridge dirs");
        assert!(tmp.join("lesson-notes").is_dir());
        assert!(tmp.join("ncert-packs").is_dir());
        assert!(tmp.join("encrypted-backups").is_dir());
        std::fs::write(tmp.join("lesson-notes").join("ch1.md"), "# Chapter 1").expect("write");
        let snap = snapshot_bridge_dir(&tmp);
        assert_eq!(snap.len(), 1);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
