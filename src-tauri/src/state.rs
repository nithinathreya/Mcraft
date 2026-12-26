use crate::engines::slide_studio_rs::SlideUndoManager;
use crate::error::AppError;
use crate::storage::db::DbPool;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

pub struct AppState {
    pub pool: Arc<Mutex<Option<DbPool>>>,
    pub vault_root: PathBuf,
    /// True once the speculative startup auto-unlock attempt has finished.
    pub startup_unlock_done: Arc<AtomicBool>,
    pub startup_unlock_notify: Arc<Notify>,
    pub slide_undo: Arc<SlideUndoManager>,
}

impl AppState {
    pub fn new(vault_root: PathBuf) -> Self {
        Self {
            pool: Arc::new(Mutex::new(None)),
            vault_root,
            startup_unlock_done: Arc::new(AtomicBool::new(false)),
            startup_unlock_notify: Arc::new(Notify::new()),
            slide_undo: Arc::new(SlideUndoManager::new()),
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
}
