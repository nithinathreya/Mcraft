use crate::error::AppError;
use crate::security::audit::{list_audit_events, record_audit_event, AuditEntry};
use crate::security::crypto::{
    delete_vault_dek, derive_sqlcipher_key_hex, generate_salt_hex, load_vault_dek, sha256_hex,
    store_vault_dek,
};
use crate::security::macos_touchid::{authenticate_for_vault_unlock, is_touchid_available};
use crate::security::rbac::{require_permission, Permission};
use crate::state::AppState;
use crate::storage::db::{checkpoint_and_close, hot_backup, init_pool, DbPool};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use tauri::State;

#[derive(Debug, Serialize, Deserialize)]
struct VaultMeta {
    #[serde(default)]
    passphrase_hash: String,
    salt_hex: String,
    use_keychain: bool,
    /// Fast SHA-256 fingerprint of the derived 256-bit DEK ("mcraft_dek_v1:" + dek_hex).
    /// Allows verifying a passphrase with ONE Argon2id derivation instead of TWO.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dek_fingerprint: Option<String>,
}

fn compute_dek_fingerprint(dek_hex: &str) -> String {
    sha256_hex(format!("mcraft_dek_v1:{dek_hex}").as_bytes())
}

fn spawn_audit_event_bg(pool: DbPool, event: &'static str) {
    tauri::async_runtime::spawn_blocking(move || {
        let _ = record_audit_event(&pool, event, "teacher", "vault", json!({}));
    });
}

#[derive(Debug, Serialize)]
pub struct VaultStatus {
    pub initialized: bool,
    pub unlocked: bool,
    pub vault_root: String,
    pub use_keychain: bool,
    pub touch_id_available: bool,
}

fn meta_path(vault_root: &Path) -> PathBuf {
    vault_root.join("vault_meta.json")
}

fn read_use_keychain_flag(vault_root: &Path) -> bool {
    let mpath = meta_path(vault_root);
    std::fs::read_to_string(mpath)
        .ok()
        .and_then(|s| serde_json::from_str::<VaultMeta>(&s).ok())
        .map(|m| m.use_keychain)
        .unwrap_or(false)
}

#[tauri::command]
pub fn get_vault_status(state: State<'_, AppState>) -> Result<VaultStatus, AppError> {
    let initialized = meta_path(&state.vault_root).exists();
    let unlocked = state
        .pool
        .lock()
        .map_err(|_| AppError::Database("Lock poisoned".into()))?
        .is_some();
    let use_keychain = if initialized {
        read_use_keychain_flag(&state.vault_root)
    } else {
        false
    };
    Ok(VaultStatus {
        initialized,
        unlocked,
        vault_root: state.vault_root.to_string_lossy().to_string(),
        use_keychain,
        touch_id_available: is_touchid_available(),
    })
}

#[tauri::command]
pub async fn init_vault(
    state: State<'_, AppState>,
    passphrase: String,
    use_keychain: bool,
) -> Result<VaultStatus, AppError> {
    if passphrase.len() < 8 {
        return Err(AppError::Validation(
            "Master passphrase must be at least 8 characters".into(),
        ));
    }
    let vault_root = state.vault_root.clone();
    let pool_arc = state.pool.clone();

    tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&vault_root)?;
        let salt_hex = generate_salt_hex();

        // Derive the SQLCipher DEK once via Argon2id and store its SHA-256 fingerprint.
        let dek_hex = derive_sqlcipher_key_hex(&passphrase, salt_hex.as_bytes())?;
        let dek_fingerprint = compute_dek_fingerprint(&dek_hex);
        let actual_keychain = if use_keychain {
            match store_vault_dek(&dek_hex) {
                Ok(()) => true,
                Err(e) => {
                    eprintln!("[security] Failed to store vault DEK in OS keyring: {e}");
                    false
                }
            }
        } else {
            false
        };

        let meta = VaultMeta {
            passphrase_hash: String::new(),
            salt_hex,
            use_keychain: actual_keychain,
            dek_fingerprint: Some(dek_fingerprint),
        };
        std::fs::write(
            meta_path(&vault_root),
            serde_json::to_string_pretty(&meta)?,
        )?;

        let db_path = vault_root.join("mcraft.db");
        let pool = init_pool(&db_path, dek_hex)?;
        spawn_audit_event_bg(pool.clone(), "vault_initialized");

        let mut guard = pool_arc
            .lock()
            .map_err(|_| AppError::Database("Lock poisoned".into()))?;
        *guard = Some(pool);

        Ok(VaultStatus {
            initialized: true,
            unlocked: true,
            vault_root: vault_root.to_string_lossy().to_string(),
            use_keychain: actual_keychain,
            touch_id_available: is_touchid_available(),
        })
    })
    .await
    .map_err(|e| AppError::Database(format!("Vault init task failed: {e}")))?
}

#[tauri::command]
pub async fn unlock_vault(
    state: State<'_, AppState>,
    passphrase: Option<String>,
) -> Result<VaultStatus, AppError> {
    let vault_root = state.vault_root.clone();
    let pool_arc = state.pool.clone();

    tokio::task::spawn_blocking(move || {
        let mpath = meta_path(&vault_root);
        let meta_str = std::fs::read_to_string(&mpath)
            .map_err(|_| AppError::NotFound("Vault is not initialized yet".into()))?;
        let mut meta: VaultMeta = serde_json::from_str(&meta_str)?;
        let db_path = vault_root.join("mcraft.db");

        let normalized_passphrase = passphrase.filter(|p| !p.trim().is_empty());
        let (pool, derived_for_keychain) = if let Some(pass) = normalized_passphrase {
            let derived = derive_sqlcipher_key_hex(&pass, meta.salt_hex.as_bytes())?;
            if let Some(ref expected_fp) = meta.dek_fingerprint {
                if compute_dek_fingerprint(&derived) != *expected_fp {
                    return Err(AppError::Security("Incorrect master passphrase".into()));
                }
                let pool = init_pool(&db_path, derived.clone())?;
                (pool, Some(derived))
            } else {
                // Legacy vault without dek_fingerprint: SQLCipher validates the 256-bit key directly.
                let pool = init_pool(&db_path, derived.clone())
                    .map_err(|_| AppError::Security("Incorrect master passphrase".into()))?;
                meta.dek_fingerprint = Some(compute_dek_fingerprint(&derived));
                if let Ok(updated) = serde_json::to_string_pretty(&meta) {
                    let _ = std::fs::write(&mpath, updated);
                }
                (pool, Some(derived))
            }
        } else if meta.use_keychain {
            let dek_hex = load_vault_dek()?.ok_or_else(|| {
                AppError::Security(
                    "Saved vault key needs to be refreshed once. Enter your master passphrase to unlock and enable Touch ID / Keyring unlock."
                        .into(),
                )
            })?;
            authenticate_for_vault_unlock("unlock your MCraft encrypted vault")?;
            let pool = init_pool(&db_path, dek_hex).map_err(|_| {
                AppError::Security(
                    "Saved vault key did not match this vault. Enter your master passphrase to refresh it."
                        .into(),
                )
            })?;
            (pool, None)
        } else {
            return Err(AppError::Security(
                "Master passphrase required (OS Keychain unlock is disabled for this vault).".into(),
            ));
        };

        if let Some(ref derived) = derived_for_keychain {
            if meta.use_keychain {
                if let Err(e) = store_vault_dek(derived) {
                    eprintln!("[security] Failed to refresh vault DEK in OS keyring: {e}");
                }
            }
        }

        spawn_audit_event_bg(pool.clone(), "vault_unlocked");

        let mut guard = pool_arc
            .lock()
            .map_err(|_| AppError::Database("Lock poisoned".into()))?;
        *guard = Some(pool);

        Ok(VaultStatus {
            initialized: true,
            unlocked: true,
            vault_root: vault_root.to_string_lossy().to_string(),
            use_keychain: meta.use_keychain,
            touch_id_available: is_touchid_available(),
        })
    })
    .await
    .map_err(|e| AppError::Database(format!("Vault unlock task failed: {e}")))?
}

/// Pure blocking auto-unlock helper, shared by speculative startup pre-unlock and `auto_unlock_vault`.
pub fn try_auto_unlock_blocking(
    vault_root: &Path,
    pool_slot: &Mutex<Option<DbPool>>,
) -> Result<VaultStatus, AppError> {
    let vault_root_str = vault_root.to_string_lossy().to_string();
    {
        let guard = pool_slot
            .lock()
            .map_err(|_| AppError::Database("Lock poisoned".into()))?;
        if guard.is_some() {
            return Ok(VaultStatus {
                initialized: true,
                unlocked: true,
                vault_root: vault_root_str,
                use_keychain: read_use_keychain_flag(vault_root),
                touch_id_available: is_touchid_available(),
            });
        }
    }

    let mpath = meta_path(vault_root);
    if !mpath.exists() {
        return Ok(VaultStatus {
            initialized: false,
            unlocked: false,
            vault_root: vault_root_str,
            use_keychain: false,
            touch_id_available: is_touchid_available(),
        });
    }

    let meta_str = match std::fs::read_to_string(&mpath) {
        Ok(s) => s,
        Err(_) => {
            return Ok(VaultStatus {
                initialized: false,
                unlocked: false,
                vault_root: vault_root_str,
                use_keychain: false,
                touch_id_available: is_touchid_available(),
            });
        }
    };
    let mut meta: VaultMeta = match serde_json::from_str(&meta_str) {
        Ok(m) => m,
        Err(_) => {
            return Ok(VaultStatus {
                initialized: true,
                unlocked: false,
                vault_root: vault_root_str,
                use_keychain: false,
                touch_id_available: is_touchid_available(),
            });
        }
    };

    let db_path = vault_root.join("mcraft.db");

    // 1. Fast path: OS Keychain DEK (no Argon2id needed)
    if meta.use_keychain {
        if let Ok(Some(dek_hex)) = load_vault_dek() {
            if let Ok(pool) = init_pool(&db_path, dek_hex) {
                spawn_audit_event_bg(pool.clone(), "vault_unlocked");
                let mut guard = pool_slot
                    .lock()
                    .map_err(|_| AppError::Database("Lock poisoned".into()))?;
                *guard = Some(pool);
                return Ok(VaultStatus {
                    initialized: true,
                    unlocked: true,
                    vault_root: vault_root_str,
                    use_keychain: true,
                    touch_id_available: is_touchid_available(),
                });
            }
        }
    }

    // 2. Fallback: Quick-Start default passphrase (single Argon2id derivation)
    if let Ok(derived) = derive_sqlcipher_key_hex("mcraft-local-vault", meta.salt_hex.as_bytes()) {
        let fp = compute_dek_fingerprint(&derived);
        let fp_matches = meta
            .dek_fingerprint
            .as_deref()
            .map(|expected| expected == fp)
            .unwrap_or(true);
        if fp_matches {
            if let Ok(pool) = init_pool(&db_path, derived.clone()) {
                if meta.dek_fingerprint.is_none() {
                    meta.dek_fingerprint = Some(fp);
                    if let Ok(updated) = serde_json::to_string_pretty(&meta) {
                        let _ = std::fs::write(&mpath, updated);
                    }
                }
                if meta.use_keychain {
                    if let Err(e) = store_vault_dek(&derived) {
                        eprintln!("[security] Failed to seed vault DEK in OS keyring: {e}");
                    }
                }
                spawn_audit_event_bg(pool.clone(), "vault_unlocked");
                let mut guard = pool_slot
                    .lock()
                    .map_err(|_| AppError::Database("Lock poisoned".into()))?;
                *guard = Some(pool);
                return Ok(VaultStatus {
                    initialized: true,
                    unlocked: true,
                    vault_root: vault_root_str,
                    use_keychain: meta.use_keychain,
                    touch_id_available: is_touchid_available(),
                });
            }
        }
    }

    Ok(VaultStatus {
        initialized: true,
        unlocked: false,
        vault_root: vault_root_str,
        use_keychain: meta.use_keychain,
        touch_id_available: is_touchid_available(),
    })
}

#[tauri::command]
pub async fn auto_unlock_vault(state: State<'_, AppState>) -> Result<VaultStatus, AppError> {
    // Wait for speculative startup unlock if it is still in flight.
    if !state.startup_unlock_done.load(Ordering::Acquire) {
        let notified = state.startup_unlock_notify.notified();
        if !state.startup_unlock_done.load(Ordering::Acquire) {
            notified.await;
        }
    }

    let vault_root_str = state.vault_root.to_string_lossy().to_string();
    {
        let guard = state
            .pool
            .lock()
            .map_err(|_| AppError::Database("Lock poisoned".into()))?;
        if guard.is_some() {
            return Ok(VaultStatus {
                initialized: true,
                unlocked: true,
                vault_root: vault_root_str,
                use_keychain: read_use_keychain_flag(&state.vault_root),
                touch_id_available: is_touchid_available(),
            });
        }
    }

    let vault_root = state.vault_root.clone();
    let pool_arc = state.pool.clone();
    tokio::task::spawn_blocking(move || try_auto_unlock_blocking(&vault_root, &pool_arc))
        .await
        .map_err(|e| AppError::Database(format!("Auto-unlock task failed: {e}")))?
}

#[tauri::command]
pub fn lock_vault(state: State<'_, AppState>) -> Result<VaultStatus, AppError> {
    let actor = state.current_actor_id();
    let mut guard = state
        .pool
        .lock()
        .map_err(|_| AppError::Database("Lock poisoned".into()))?;
    if let Some(pool) = guard.as_ref() {
        let _ = record_audit_event(pool, "vault_locked", &actor, "vault", json!({}));
        let _ = checkpoint_and_close(pool);
    }
    *guard = None;
    drop(guard);
    state.set_session(None);
    crate::engines::school_lan_host::stop_school_lan_host(&state);
    Ok(VaultStatus {
        initialized: meta_path(&state.vault_root).exists(),
        unlocked: false,
        vault_root: state.vault_root.to_string_lossy().to_string(),
        use_keychain: read_use_keychain_flag(&state.vault_root),
        touch_id_available: is_touchid_available(),
    })
}

#[tauri::command]
pub fn export_encrypted_backup(
    state: State<'_, AppState>,
    dest_path: String,
) -> Result<String, AppError> {
    let session = require_permission(&state, Permission::ManageVault)?;
    let actor = format!("{}:{}", session.role, session.profile_id);
    state.with_pool(|pool| {
        let p = PathBuf::from(&dest_path);
        hot_backup(pool, &p)?;
        record_audit_event(
            pool,
            "encrypted_backup_exported",
            &actor,
            &dest_path,
            json!({}),
        )?;
        Ok(dest_path)
    })
}

#[tauri::command]
pub fn reset_vault(state: State<'_, AppState>) -> Result<VaultStatus, AppError> {
    // Allow resetting from the locked-vault screen; when unlocked, require ManageVault.
    let is_unlocked = state
        .pool
        .lock()
        .map_err(|_| AppError::Database("Lock poisoned".into()))?
        .is_some();
    if is_unlocked && state.current_session().is_some() {
        require_permission(&state, Permission::ManageVault)?;
    }
    {
        let mut guard = state
            .pool
            .lock()
            .map_err(|_| AppError::Database("Lock poisoned".into()))?;
        if let Some(pool) = guard.as_ref() {
            let _ = checkpoint_and_close(pool);
        }
        *guard = None;
    }
    state.set_session(None);
    crate::engines::school_lan_host::stop_school_lan_host(&state);
    delete_vault_dek();

    for name in [
        "vault_meta.json",
        "mcraft.db",
        "mcraft.db-wal",
        "mcraft.db-shm",
    ] {
        let p = state.vault_root.join(name);
        if p.exists() {
            let _ = std::fs::remove_file(p);
        }
    }

    Ok(VaultStatus {
        initialized: false,
        unlocked: false,
        vault_root: state.vault_root.to_string_lossy().to_string(),
        use_keychain: false,
        touch_id_available: is_touchid_available(),
    })
}

#[tauri::command]
pub fn get_audit_logs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<AuditEntry>, AppError> {
    require_permission(&state, Permission::ViewAuditLogs)?;
    state.with_pool(|pool| list_audit_events(pool, limit.unwrap_or(50)))
}

#[tauri::command]
pub fn open_external_url(app: tauri::AppHandle, url: String) -> Result<(), AppError> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Err(AppError::Validation(
            "Only http:// and https:// URLs can be opened externally".into(),
        ));
    }
    use tauri_plugin_opener::OpenerExt;
    if app.opener().open_url(trimmed, None::<&str>).is_ok() {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to open URL: {e}")))?;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(trimmed)
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to open URL: {e}")))?;
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", trimmed])
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed to open URL: {e}")))?;
        Ok(())
    }
}
