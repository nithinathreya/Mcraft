use crate::error::AppError;
use crate::storage::db::DbPool;
use chrono::Utc;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub id: String,
    pub event_type: String,
    pub actor_id: String,
    pub target_id: String,
    pub details: serde_json::Value,
    pub created_at: String,
}

pub fn record_audit_event(
    pool: &DbPool,
    event_type: &str,
    actor_id: &str,
    target_id: &str,
    details: serde_json::Value,
) -> Result<(), AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let payload = json!({
        "event_type": event_type,
        "actor_id": actor_id,
        "target_id": target_id,
        "details": details,
        "timestamp": now,
    });
    conn.execute(
        "INSERT INTO audit_logs (id, payload, created_at) VALUES (?1, ?2, ?3)",
        params![id, payload.to_string(), now],
    )?;
    Ok(())
}

pub fn list_audit_events(pool: &DbPool, limit: usize) -> Result<Vec<AuditEntry>, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let mut stmt = conn.prepare(
        "SELECT id, event_type, actor_id, target_id, payload, created_at
         FROM audit_logs ORDER BY created_at DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map(params![limit as i64], |row| {
        let payload_str: String = row.get(4)?;
        let payload_val: serde_json::Value =
            serde_json::from_str(&payload_str).unwrap_or_else(|_| json!({}));
        Ok(AuditEntry {
            id: row.get(0)?,
            event_type: row.get(1)?,
            actor_id: row.get(2)?,
            target_id: row.get(3)?,
            details: payload_val.get("details").cloned().unwrap_or_else(|| json!({})),
            created_at: row.get(5)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}
