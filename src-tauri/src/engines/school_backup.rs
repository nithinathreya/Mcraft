//! Full School Backup Manifest (SHA-256 verified) & DPDP Act 2023 Student Data Export / Erasure.

use crate::domain::lms::StudentPayload;
use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::storage::db::{hot_backup, DbPool};
use crate::storage::repo::{get_json, upsert_json, JsonDocument, Table};
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::Argon2;
use chrono::Utc;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use uuid::Uuid;
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub scope: String, // "full_school" | "single_class:<id>"
    pub created_at: String,
    pub sha256_hex: String,
    pub table_counts: Vec<(String, usize)>,
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub kdf_salt_hex: Option<String>,
    #[serde(default)]
    pub nonce_hex: Option<String>,
}

fn derive_backup_key(passphrase: &str, salt: &[u8]) -> Result<[u8; 32], AppError> {
    let mut key = [0u8; 32];
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|e| AppError::Security(format!("Argon2id backup key derivation failed: {e}")))?;
    Ok(key)
}

/// Creates a password-encrypted `.mcraft-backup.zip` archive using SQLite `VACUUM INTO`,
/// Argon2id key derivation, AES-256-GCM authenticated encryption, and a SHA-256 manifest.
pub fn create_encrypted_school_backup(
    pool: &DbPool,
    output_path: &Path,
    passphrase: &str,
) -> Result<BackupManifest, AppError> {
    if let Some(parent) = output_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }

    let tmp_snapshot = std::env::temp_dir().join(format!("mcraft_snap_{}.db", Uuid::new_v4()));
    let snapshot_res = (|| -> Result<(Vec<u8>, BackupManifest), AppError> {
        hot_backup(pool, &tmp_snapshot)?;
        let raw_db = std::fs::read(&tmp_snapshot)?;
        let sha256_hex = compute_sha256_hex(&raw_db);

        let mut salt = [0u8; 16];
        let mut nonce_bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut salt);
        rand::thread_rng().fill_bytes(&mut nonce_bytes);

        let key = derive_backup_key(passphrase, &salt)?;
        let cipher = Aes256Gcm::new_from_slice(&key)
            .map_err(|e| AppError::Security(format!("AES-256-GCM init error: {e}")))?;
        let ciphertext = cipher
            .encrypt(Nonce::from_slice(&nonce_bytes), raw_db.as_ref())
            .map_err(|e| AppError::Security(format!("Backup encryption error: {e}")))?;

        let manifest = BackupManifest {
            scope: "full_school".into(),
            created_at: Utc::now().to_rfc3339(),
            sha256_hex,
            table_counts: Vec::new(),
            schema_version: crate::storage::migrations::LATEST_SCHEMA_VERSION as u32,
            kdf_salt_hex: Some(hex::encode(salt)),
            nonce_hex: Some(hex::encode(nonce_bytes)),
        };
        Ok((ciphertext, manifest))
    })();

    // Securely remove temporary unencrypted snapshot immediately.
    let _ = std::fs::remove_file(&tmp_snapshot);
    let (ciphertext, manifest) = snapshot_res?;

    let out_file = File::create(output_path)?;
    let mut zip = ZipWriter::new(out_file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file("manifest.json", opts)
        .map_err(|e| AppError::ExternalTool(format!("Backup zip manifest error: {e}")))?;
    zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
    zip.start_file("database.sqlite.enc", opts)
        .map_err(|e| AppError::ExternalTool(format!("Backup zip payload error: {e}")))?;
    zip.write_all(&ciphertext)?;
    zip.finish()
        .map_err(|e| AppError::ExternalTool(format!("Backup zip finalize error: {e}")))?;

    Ok(manifest)
}

/// Verifies integrity, decrypts, and atomically restores an encrypted `.mcraft-backup.zip` archive
/// with a `.bak` rollback copy of the existing target database.
pub fn restore_encrypted_school_backup(
    backup_path: &Path,
    target_db_path: &Path,
    passphrase: &str,
) -> Result<BackupManifest, AppError> {
    let file = File::open(backup_path)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| AppError::Validation(format!("Invalid backup archive: {e}")))?;

    let manifest: BackupManifest = {
        let mut entry = archive
            .by_name("manifest.json")
            .map_err(|_| AppError::Validation("Backup missing manifest.json".into()))?;
        let mut text = String::new();
        entry.read_to_string(&mut text)?;
        serde_json::from_str(&text)?
    };

    let mut ciphertext = Vec::new();
    {
        let mut entry = archive
            .by_name("database.sqlite.enc")
            .map_err(|_| AppError::Validation("Backup missing database.sqlite.enc".into()))?;
        entry.read_to_end(&mut ciphertext)?;
    }

    let salt_hex = manifest
        .kdf_salt_hex
        .as_deref()
        .ok_or_else(|| AppError::Validation("Backup manifest missing kdf_salt_hex".into()))?;
    let nonce_hex = manifest
        .nonce_hex
        .as_deref()
        .ok_or_else(|| AppError::Validation("Backup manifest missing nonce_hex".into()))?;
    let salt = hex::decode(salt_hex)
        .map_err(|e| AppError::Validation(format!("Invalid backup salt: {e}")))?;
    let nonce_bytes = hex::decode(nonce_hex)
        .map_err(|e| AppError::Validation(format!("Invalid backup nonce: {e}")))?;
    if nonce_bytes.len() != 12 {
        return Err(AppError::Validation("Invalid AES-GCM nonce length".into()));
    }

    let key = derive_backup_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| AppError::Security(format!("AES-256-GCM init error: {e}")))?;
    let plaintext = cipher
        .decrypt(Nonce::from_slice(&nonce_bytes), ciphertext.as_ref())
        .map_err(|_| AppError::Security("Wrong backup passphrase or tampered archive".into()))?;

    if !verify_backup_integrity(&plaintext, &manifest.sha256_hex) {
        return Err(AppError::Security(
            "Backup SHA-256 integrity verification failed".into(),
        ));
    }

    if let Some(parent) = target_db_path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let tmp_restore = target_db_path.with_extension("restore.tmp");
    std::fs::write(&tmp_restore, &plaintext)?;

    let bak_path = target_db_path.with_extension("bak");
    if target_db_path.exists() {
        let _ = std::fs::copy(target_db_path, &bak_path);
    }
    if let Err(e) = std::fs::rename(&tmp_restore, target_db_path) {
        let _ = std::fs::remove_file(&tmp_restore);
        return Err(AppError::from(e));
    }
    Ok(manifest)
}

/// Computes SHA-256 hex digest for backup manifest integrity verification.
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Verifies a backup payload's SHA-256 against its manifest digest.
pub fn verify_backup_integrity(bytes: &[u8], expected_hex: &str) -> bool {
    compute_sha256_hex(bytes).eq_ignore_ascii_case(expected_hex.trim())
}

/// Helper to query JSON payload rows belonging to a student from an optional table.
/// Gracefully returns an empty vector if the table does not exist in an older schema.
fn query_student_rows(pool: &DbPool, table_name: &str, student_id: &str) -> Vec<Value> {
    let Ok(conn) = pool.get() else {
        return Vec::new();
    };
    let table_exists: bool = conn
        .query_row(
            "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = ?1",
            rusqlite::params![table_name],
            |row| row.get(0),
        )
        .unwrap_or(false);
    if !table_exists {
        return Vec::new();
    }
    let sql = format!("SELECT id, payload_json FROM {table_name}");
    let Ok(mut stmt) = conn.prepare(&sql) else {
        return Vec::new();
    };
    let rows = stmt
        .query_map([], |row| {
            let id: String = row.get(0)?;
            let raw: String = row.get(1)?;
            Ok((id, raw))
        })
        .ok();
    let Some(iter) = rows else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in iter.flatten() {
        let (id, raw) = item;
        if let Ok(mut parsed) = serde_json::from_str::<Value>(&raw) {
            let matches_student = parsed
                .get("student_id")
                .and_then(|v| v.as_str())
                .map(|s| s == student_id)
                .unwrap_or(false);
            if matches_student {
                if let Some(obj) = parsed.as_object_mut() {
                    obj.entry("id".to_string()).or_insert_with(|| Value::String(id));
                }
                out.push(parsed);
            }
        }
    }
    out
}

/// DPDP Act 2023: Exports a student's complete personal dossier JSON across all linked tables.
pub fn build_dpdp_student_export(pool: &DbPool, student_id: &str) -> Result<Value, AppError> {
    let student: JsonDocument<StudentPayload> = get_json(pool, Table::Students, student_id)?
        .ok_or_else(|| AppError::NotFound("Student not found".into()))?;
    let attendance_records = query_student_rows(pool, "attendance_records", student_id);
    let gradebook_entries = query_student_rows(pool, "gradebook_entries", student_id);
    let test_submissions = query_student_rows(pool, "test_submissions", student_id);
    let holistic_progress_cards = query_student_rows(pool, "holistic_progress_cards", student_id);
    let intervention_logs = query_student_rows(pool, "intervention_logs", student_id);
    Ok(json!({
        "standard": "DPDP Act 2023 (India)",
        "exported_at": Utc::now().to_rfc3339(),
        "student_id": student.id,
        "class_id": student.payload.class_id,
        "roll_no": student.payload.roll_no,
        "full_name": student.payload.full_name,
        "admission_no": student.payload.admission_no,
        "guardian_name": student.payload.guardian_name,
        "guardian_contact": student.payload.guardian_contact,
        "indian_meta": student.payload.indian_meta,
        "attendance_records": attendance_records,
        "gradebook_entries": gradebook_entries,
        "test_submissions": test_submissions,
        "holistic_progress_cards": holistic_progress_cards,
        "intervention_logs": intervention_logs,
    }))
}

/// DPDP Act 2023: Anonymizes a student's PII while preserving aggregate class statistics
/// and recording the erasure in `audit_logs`.
pub fn dpdp_anonymize_student_pii(
    pool: &DbPool,
    student_id: &str,
    reason: &str,
) -> Result<(), AppError> {
    let mut student: JsonDocument<StudentPayload> = get_json(pool, Table::Students, student_id)?
        .ok_or_else(|| AppError::NotFound("Student not found".into()))?;

    let anon_tag = format!(
        "ERASED-{}",
        &compute_sha256_hex(student_id.as_bytes())[..8].to_uppercase()
    );
    student.payload.full_name = anon_tag;
    student.payload.admission_no = None;
    student.payload.guardian_name = None;
    student.payload.guardian_contact = None;
    student.payload.indian_meta = None;

    upsert_json(pool, Table::Students, &student.id, 1, &student.payload)?;
    let _ = record_audit_event(
        pool,
        "dpdp_student_erased",
        "admin",
        student_id,
        json!({ "reason": reason }),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::db::init_pool;
    use uuid::Uuid;

    #[test]
    fn test_backup_sha256_and_dpdp_export_erasure() {
        let data = b"mcraft backup payload";
        let digest = compute_sha256_hex(data);
        assert!(verify_backup_integrity(data, &digest));
        assert!(!verify_backup_integrity(b"tampered", &digest));

        let db = std::env::temp_dir().join(format!("mcraft_dpdp_{}.db", Uuid::new_v4()));
        let pool = init_pool(&db, "0123456789abcdef".repeat(4)).unwrap();

        upsert_json(
            &pool,
            Table::Students,
            "stu_dpdp_1",
            1,
            &StudentPayload {
                class_id: "cls_10".into(),
                roll_no: "07".into(),
                full_name: "Priya Sharma".into(),
                admission_no: Some("ADM-999".into()),
                guardian_name: Some("Mr. Sharma".into()),
                guardian_contact: Some("+91-9000000000".into()),
                indian_meta: None,
            },
        )
        .unwrap();

        let export = build_dpdp_student_export(&pool, "stu_dpdp_1").unwrap();
        assert_eq!(export["full_name"], "Priya Sharma");

        dpdp_anonymize_student_pii(&pool, "stu_dpdp_1", "Parent withdrawal request").unwrap();
        let after: JsonDocument<StudentPayload> =
            get_json(&pool, Table::Students, "stu_dpdp_1").unwrap().unwrap();
        assert!(after.payload.full_name.starts_with("ERASED-"));
        assert!(after.payload.guardian_contact.is_none());
        assert_eq!(after.payload.roll_no, "07"); // Aggregate structure preserved

        let _ = std::fs::remove_file(&db);
    }
}
