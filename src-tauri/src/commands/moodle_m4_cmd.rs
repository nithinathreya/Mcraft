//! Milestone 4 Moodle Parity Commands:
//! - SCORM 1.2 / H5P CMI sync & Open Badges v3 export
//! - DPDP Act 2023 Student Data Export / Erasure
//! - At-Risk Student Intervention Logs
//! - Local Air-Gapped Ollama AI Provider

use crate::domain::lms::GradebookEntryPayload;
use crate::engines::completion_engine::ActivityCompletionPayload;
use crate::engines::ollama_provider::{call_ollama_local, OllamaGenerateRequest, OllamaGenerateResponse};
use crate::engines::school_backup::{
    build_dpdp_student_export, create_encrypted_school_backup, dpdp_anonymize_student_pii,
    restore_encrypted_school_backup, BackupManifest,
};
use crate::engines::scorm_h5p_runtime::{
    build_open_badge_v3_assertion, normalize_scorm_cmi, ScormCmiSummary, ScormPackagePayload,
};
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{get_json, list_json, upsert_json, JsonDocument, Table};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use tauri::State;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterventionLogPayload {
    pub student_id: String,
    pub class_id: String,
    pub note: String,
    pub action_type: String, // "parent_call" | "remedial_plan" | "counseling"
    #[serde(default)]
    pub follow_up_date: Option<String>,
    #[serde(default)]
    pub logged_at: String,
}

#[tauri::command]
pub fn list_scorm_packages(
    state: State<'_, AppState>,
    class_id: Option<String>,
) -> Result<Vec<JsonDocument<ScormPackagePayload>>, AppError> {
    state.with_pool(|pool| {
        let mut all: Vec<JsonDocument<ScormPackagePayload>> = list_json(pool, Table::ScormPackages)?;
        if let Some(cid) = class_id.filter(|s| !s.is_empty()) {
            all.retain(|d| d.payload.class_id == cid);
        }
        Ok(all)
    })
}

pub(crate) fn scorm_commit_cmi_lan_core(state: &AppState, student_id: Option<String>, package_id: Option<String>, course_id: Option<String>, cmi_data: HashMap<String, String>) -> Result<ScormCmiSummary, AppError> {
    let summary = normalize_scorm_cmi(&cmi_data);
    if let (Some(sid), Some(pid)) = (
        student_id.filter(|s| !s.trim().is_empty()),
        package_id.filter(|s| !s.trim().is_empty()),
    ) {
        let cid = course_id.unwrap_or_default();
        let score_pct = match (summary.raw_score, summary.max_score) {
            (Some(raw), Some(max)) if max > 0.0 => Some(((raw / max) * 100.0).clamp(0.0, 100.0)),
            (Some(raw), _) => Some(raw),
            _ => None,
        };
        let is_done = matches!(summary.lesson_status.as_str(), "completed" | "passed");
        state.with_pool(|pool| {
            let comp_id = format!("scorm_{sid}_{pid}");
            let comp = ActivityCompletionPayload {
                class_id: cid.clone(),
                module_id: pid.clone(),
                student_id: sid.clone(),
                status: summary.lesson_status.clone(),
                score_pct,
                completed_at: if is_done {
                    Some(chrono::Utc::now().to_rfc3339())
                } else {
                    None
                },
            };
            upsert_json(pool, Table::ActivityCompletions, &comp_id, 1, &comp)?;

            if let Some(raw_score) = summary.raw_score {
                let gb_id = format!("gb_scorm_{sid}_{pid}");
                let max_score = summary.max_score.filter(|m| *m > 0.0).unwrap_or(100.0);
                let entry = GradebookEntryPayload {
                    class_id: cid,
                    student_id: sid,
                    subject_code: "SCORM".to_string(),
                    term_code: "TERM1".to_string(),
                    category: "scorm".to_string(),
                    source_id: pid,
                    score: raw_score,
                    max_score,
                };
                upsert_json(pool, Table::GradebookEntries, &gb_id, 1, &entry)?;
            }
            Ok(())
        })?;
    }
    Ok(summary)
}

#[tauri::command]
pub fn scorm_commit_cmi(
    state: State<'_, AppState>,
    student_id: Option<String>,
    package_id: Option<String>,
    course_id: Option<String>,
    cmi_data: HashMap<String, String>,
) -> Result<ScormCmiSummary, AppError> {
    crate::commands::moodle_m4_cmd::scorm_commit_cmi_lan_core(&state, student_id, package_id, course_id, cmi_data)
}

#[tauri::command]
pub fn create_school_backup(
    state: State<'_, AppState>,
    output_path: String,
    passphrase: String,
) -> Result<BackupManifest, AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::ManageVault,
    )?;
    if passphrase.trim().len() < 8 {
        return Err(AppError::Validation(
            "Backup passphrase must be at least 8 characters".into(),
        ));
    }
    let out = PathBuf::from(&output_path);
    state
        .with_pool(|pool| create_encrypted_school_backup(pool, &out, &passphrase))
}

#[tauri::command]
pub fn restore_school_backup(
    state: State<'_, AppState>,
    backup_path: String,
    target_db_path: String,
    passphrase: String,
) -> Result<BackupManifest, AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::ManageVault,
    )?;
    restore_encrypted_school_backup(
        Path::new(&backup_path),
        Path::new(&target_db_path),
        &passphrase,
    )
}

pub(crate) fn export_open_badge_v3_lan_core(badge_name: String, badge_description: String, recipient_display: String, issuer_school_name: String) -> Result<Value, AppError> {
    let id = Uuid::new_v4().to_string();
    Ok(build_open_badge_v3_assertion(
        &id,
        &badge_name,
        &badge_description,
        &recipient_display,
        &issuer_school_name,
    ))
}

#[tauri::command]
pub fn export_open_badge_v3(
    badge_name: String,
    badge_description: String,
    recipient_display: String,
    issuer_school_name: String,
) -> Result<Value, AppError> {
    crate::commands::moodle_m4_cmd::export_open_badge_v3_lan_core(badge_name, badge_description, recipient_display, issuer_school_name)
}

/// Validates a caller-supplied export path against traversal and protected OS directories.
fn validate_export_path(output_path: &str) -> Result<PathBuf, AppError> {
    let trimmed = output_path.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Export path cannot be empty".into()));
    }
    let path = PathBuf::from(trimmed);
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(AppError::Security(
            "Export path must not contain parent directory traversal ('..')".into(),
        ));
    }
    let normalized = trimmed.replace('\\', "/").to_ascii_lowercase();
    let blocked_prefixes = [
        "/system",
        "/etc",
        "/usr",
        "/bin",
        "/sbin",
        "/var",
        "/library",
        "c:/windows",
    ];
    for prefix in blocked_prefixes {
        if normalized == prefix || normalized.starts_with(&format!("{prefix}/")) {
            return Err(AppError::Security(format!(
                "Export path cannot target protected OS directory: {prefix}"
            )));
        }
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    if ext.as_deref() != Some("json") {
        return Err(AppError::Validation(
            "DPDP student export path must end with .json".into(),
        ));
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        if !parent.exists() {
            return Err(AppError::Validation(format!(
                "Export parent directory does not exist: {}",
                parent.display()
            )));
        }
        let canon = std::fs::canonicalize(parent).map_err(|e| {
            AppError::Validation(format!("Invalid export parent directory: {e}"))
        })?;
        let canon_str = canon.to_string_lossy().to_ascii_lowercase();
        for prefix in ["/system", "/etc", "/usr", "/bin", "/sbin", "/library"] {
            if canon_str == prefix || canon_str.starts_with(&format!("{prefix}/")) {
                return Err(AppError::Security(format!(
                    "Canonical export directory is protected: {prefix}"
                )));
            }
        }
        let file_name = path
            .file_name()
            .ok_or_else(|| AppError::Validation("Export path missing file name".into()))?;
        return Ok(Path::new(&canon).join(file_name));
    }
    Ok(path)
}

#[tauri::command]
pub fn dpdp_export_student_data(
    state: State<'_, AppState>,
    student_id: String,
    output_path: Option<String>,
) -> Result<Value, AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::DpdpManage,
    )?;
    let dossier = state.with_pool(|pool| build_dpdp_student_export(pool, &student_id))?;
    if let Some(path) = output_path.filter(|s| !s.trim().is_empty()) {
        let out = validate_export_path(&path)?;
        std::fs::write(&out, serde_json::to_string_pretty(&dossier)?)?;
    }
    Ok(dossier)
}

#[tauri::command]
pub fn dpdp_erase_student_data(
    state: State<'_, AppState>,
    student_id: String,
    reason: String,
) -> Result<(), AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::DpdpManage,
    )?;
    state.with_pool(|pool| dpdp_anonymize_student_pii(pool, &student_id, &reason))
}

pub(crate) fn upsert_intervention_log_lan_core(state: &AppState, id: Option<String>, mut payload: InterventionLogPayload) -> Result<JsonDocument<InterventionLogPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    if payload.logged_at.is_empty() {
        payload.logged_at = chrono::Utc::now().to_rfc3339();
    }
    state.with_pool(|pool| {
        upsert_json(pool, Table::InterventionLogs, &doc_id, 1, &payload)?;
        get_json(pool, Table::InterventionLogs, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Intervention log not found".into()))
    })
}

#[tauri::command]
pub fn upsert_intervention_log(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: InterventionLogPayload,
) -> Result<JsonDocument<InterventionLogPayload>, AppError> {
    crate::commands::moodle_m4_cmd::upsert_intervention_log_lan_core(&state, id, payload)
}

#[tauri::command]
pub fn list_intervention_logs(
    state: State<'_, AppState>,
    student_id: Option<String>,
) -> Result<Vec<JsonDocument<InterventionLogPayload>>, AppError> {
    state.with_pool(|pool| {
        let mut all: Vec<JsonDocument<InterventionLogPayload>> =
            list_json(pool, Table::InterventionLogs)?;
        if let Some(sid) = student_id.filter(|s| !s.is_empty()) {
            all.retain(|d| d.payload.student_id == sid);
        }
        Ok(all)
    })
}

pub(crate) async fn ollama_generate_local_lan_core(req: OllamaGenerateRequest) -> Result<OllamaGenerateResponse, AppError> {
    call_ollama_local(&req).await
}

#[tauri::command]
pub async fn ollama_generate_local(
    req: OllamaGenerateRequest,
) -> Result<OllamaGenerateResponse, AppError> {
    crate::commands::moodle_m4_cmd::ollama_generate_local_lan_core(req).await
}

#[tauri::command]
pub fn write_binary_export(dest_path: String, bytes: Vec<u8>) -> Result<String, AppError> {
    let p = Path::new(&dest_path);
    if p.components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(AppError::Security(
            "Export path cannot contain parent traversal (..)".into(),
        ));
    }
    let lower = dest_path.to_ascii_lowercase();
    for forbidden in ["/system", "/etc", "/usr", "/bin", "/sbin", "/library"] {
        if lower.starts_with(forbidden) {
            return Err(AppError::Security(
                "Refusing to write export inside a protected OS directory".into(),
            ));
        }
    }
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(p, &bytes)?;
    Ok(dest_path)
}
