use crate::error::AppError;
use r2d2::{CustomizeConnection, Pool};
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::Connection;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub type DbPool = Pool<SqliteConnectionManager>;

#[derive(Debug, Clone)]
struct SqlCipherCustomizer {
    key_hex: String,
    key_verified: Arc<AtomicBool>,
}

impl CustomizeConnection<Connection, rusqlite::Error> for SqlCipherCustomizer {
    fn on_acquire(&self, conn: &mut Connection) -> Result<(), rusqlite::Error> {
        if self.key_hex.len() != 64 || !self.key_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(rusqlite::Error::InvalidParameterName(
                "SQLCipher key_hex must be exactly 64 ASCII hex characters".to_string(),
            ));
        }
        conn.execute_batch(&format!(
            "PRAGMA key = \"x'{}'\";
             PRAGMA cipher_page_size = 4096;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             PRAGMA temp_store = DEFAULT;
             PRAGMA cache_size = -8000;
             PRAGMA mmap_size = 0;
             PRAGMA wal_autocheckpoint = 1000;",
            self.key_hex
        ))?;
        // Verify key against sqlite_master on initial connection; subsequent pooled connections skip this round-trip.
        if !self.key_verified.load(Ordering::Acquire) {
            conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
            self.key_verified.store(true, Ordering::Release);
        }
        Ok(())
    }
}

pub fn init_pool(db_path: &Path, key_hex: String) -> Result<DbPool, AppError> {
    if key_hex.len() != 64 || !key_hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Security(
            "SQLCipher key must be a 64-character hex string (256-bit)".into(),
        ));
    }
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let manager = SqliteConnectionManager::file(db_path);
    let pool = Pool::builder()
        .max_size(16)
        .min_idle(Some(2))
        .connection_customizer(Box::new(SqlCipherCustomizer {
            key_hex,
            key_verified: Arc::new(AtomicBool::new(false)),
        }))
        .build(manager)
        .map_err(|e| AppError::Database(e.to_string()))?;

    // WAL mode is persistent in the SQLite header; set it once on pool init rather than on every acquire.
    {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let _: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
    }

    crate::storage::migrations::run_migrations(&pool)?;
    // Release any temporary page memory allocated while running schema migrations.
    if let Ok(conn) = pool.get() {
        let _ = conn.execute_batch("PRAGMA shrink_memory;");
    }
    Ok(pool)
}

pub fn checkpoint_and_close(pool: &DbPool) -> Result<(), AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    conn.execute_batch("PRAGMA optimize; PRAGMA wal_checkpoint(TRUNCATE); PRAGMA shrink_memory;")?;
    Ok(())
}

/// Perform an online encrypted hot backup using `VACUUM INTO`.
pub fn hot_backup(pool: &DbPool, dest_path: &Path) -> Result<(), AppError> {
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if dest_path.exists() {
        std::fs::remove_file(dest_path)?;
    }
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let dest_str = dest_path
        .to_str()
        .ok_or_else(|| AppError::Validation("Invalid backup path".into()))?;
    conn.execute("VACUUM INTO ?1", rusqlite::params![dest_str])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn test_sqlcipher_key_hex_validation_rejects_injection_and_wrong_length() {
        let db = std::env::temp_dir().join(format!("mcraft_badkey_{}.db", Uuid::new_v4()));
        assert!(init_pool(&db, "'; DROP TABLE students;--".to_string()).is_err());
        assert!(init_pool(&db, "abcd".to_string()).is_err());
        assert!(init_pool(&db, "g".repeat(64)).is_err());
        assert!(!db.exists());
    }
}
