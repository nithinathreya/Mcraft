//! ISO 21001:2025 (EOMS) Tauri IPC Commands.
//! Every mutating command records an immutable audit event in `audit_logs`.

use crate::engines::iso21001_eoms::{
    aggregate_three_group_satisfaction, check_grader_conflict_of_interest,
    compute_educator_cpd_summary, compute_eoms_readiness_score, export_iso21001_audit_bundle,
    generate_management_review_packet, resolve_student_exam_accommodations,
    validate_auditor_independence, AuditBundleReceipt, CoiCheckResult, EducatorCpdStatus,
    EomsReadinessReport, ExamAccommodationPlan, IndependenceCheck, ManagementReviewPacket,
    ThreeGroupSatisfactionSummary,
};
use crate::error::AppError;
use crate::security::audit::{record_audit_event, AuditEntry};
use crate::state::AppState;
use crate::storage::db::DbPool;
use chrono::Utc;
use rusqlite::params;
use serde_json::{json, Value};
use std::path::Path;
use tauri::State;
use uuid::Uuid;

fn upsert_eoms_row(
    pool: &DbPool,
    table: &str,
    payload: &Value,
    event_type: &str,
) -> Result<Value, AppError> {
    let id = payload
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let actor_id = payload
        .get("actor_id")
        .or_else(|| payload.get("owner_id"))
        .or_else(|| payload.get("auditor_id"))
        .and_then(|v| v.as_str())
        .unwrap_or("local_user")
        .to_string();

    let now = Utc::now().to_rfc3339();
    let payload_str = serde_json::to_string(payload)?;
    {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let sql = format!(
            "INSERT INTO {table} (id, schema_version, payload, created_at, updated_at)
             VALUES (?1, 1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at"
        );
        conn.execute(&sql, params![id, payload_str, now, now])?;
    }

    let _ = record_audit_event(
        pool,
        event_type,
        &actor_id,
        &id,
        json!({ "table": table }),
    );

    Ok(json!({
        "id": id,
        "payload": payload,
        "updated_at": now,
    }))
}

fn list_eoms_rows(pool: &DbPool, table: &str) -> Result<Vec<Value>, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let sql = format!("SELECT id, payload, created_at, updated_at FROM {table} ORDER BY updated_at DESC");
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
        ))
    })?;
    let mut out = Vec::new();
    for item in rows.flatten() {
        let (id, raw, created_at, updated_at) = item;
        let payload = serde_json::from_str::<Value>(&raw).unwrap_or_else(|_| json!({}));
        out.push(json!({
            "id": id,
            "payload": payload,
            "created_at": created_at,
            "updated_at": updated_at,
        }));
    }
    Ok(out)
}

pub(crate) fn eoms_get_readiness_report_lan_core(state: &AppState, academic_year: String) -> Result<EomsReadinessReport, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        compute_eoms_readiness_score(&conn, &academic_year)
    })
}

#[tauri::command]
pub fn eoms_get_readiness_report(
    state: State<'_, AppState>,
    academic_year: String,
) -> Result<EomsReadinessReport, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_get_readiness_report_lan_core(&state, academic_year)
}

pub(crate) fn eoms_upsert_governance_record_lan_core(state: &AppState, payload: Value) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        upsert_eoms_row(pool, "eoms_governance_records", &payload, "eoms_governance_saved")
    })
}

#[tauri::command]
pub fn eoms_upsert_governance_record(
    state: State<'_, AppState>,
    payload: Value,
) -> Result<Value, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageEoms)?;
    crate::commands::eoms_cmd::eoms_upsert_governance_record_lan_core(&state, payload)
}

pub(crate) fn eoms_list_governance_records_lan_core(state: &AppState, record_kind: Option<String>, academic_year: Option<String>) -> Result<Vec<Value>, AppError> {
    state.with_pool(|pool| {
        let mut rows = list_eoms_rows(pool, "eoms_governance_records")?;
        if let Some(k) = record_kind.filter(|s| !s.is_empty()) {
            rows.retain(|r| r["payload"]["record_kind"].as_str() == Some(k.as_str()));
        }
        if let Some(y) = academic_year.filter(|s| !s.is_empty()) {
            rows.retain(|r| {
                r["payload"]["academic_year"]
                    .as_str()
                    .map(|ay| ay == y)
                    .unwrap_or(true)
            });
        }
        Ok(rows)
    })
}

#[tauri::command]
pub fn eoms_list_governance_records(
    state: State<'_, AppState>,
    record_kind: Option<String>,
    academic_year: Option<String>,
) -> Result<Vec<Value>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_list_governance_records_lan_core(&state, record_kind, academic_year)
}

pub(crate) fn eoms_upsert_planning_item_lan_core(state: &AppState, payload: Value) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        upsert_eoms_row(pool, "eoms_planning_items", &payload, "eoms_planning_saved")
    })
}

#[tauri::command]
pub fn eoms_upsert_planning_item(
    state: State<'_, AppState>,
    payload: Value,
) -> Result<Value, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageEoms)?;
    crate::commands::eoms_cmd::eoms_upsert_planning_item_lan_core(&state, payload)
}

pub(crate) fn eoms_list_planning_items_lan_core(state: &AppState, item_kind: Option<String>, status: Option<String>) -> Result<Vec<Value>, AppError> {
    state.with_pool(|pool| {
        let mut rows = list_eoms_rows(pool, "eoms_planning_items")?;
        if let Some(k) = item_kind.filter(|s| !s.is_empty()) {
            rows.retain(|r| r["payload"]["item_kind"].as_str() == Some(k.as_str()));
        }
        if let Some(st) = status.filter(|s| !s.is_empty()) {
            rows.retain(|r| r["payload"]["status"].as_str() == Some(st.as_str()));
        }
        Ok(rows)
    })
}

#[tauri::command]
pub fn eoms_list_planning_items(
    state: State<'_, AppState>,
    item_kind: Option<String>,
    status: Option<String>,
) -> Result<Vec<Value>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_list_planning_items_lan_core(&state, item_kind, status)
}

pub(crate) fn eoms_upsert_educator_competency_lan_core(state: &AppState, payload: Value) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        upsert_eoms_row(pool, "educator_competencies", &payload, "educator_cpd_recorded")
    })
}

#[tauri::command]
pub fn eoms_upsert_educator_competency(
    state: State<'_, AppState>,
    payload: Value,
) -> Result<Value, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageEoms)?;
    crate::commands::eoms_cmd::eoms_upsert_educator_competency_lan_core(&state, payload)
}

pub(crate) fn eoms_get_educator_cpd_summary_lan_core(state: &AppState, academic_year: String) -> Result<Vec<EducatorCpdStatus>, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        compute_educator_cpd_summary(&conn, &academic_year)
    })
}

#[tauri::command]
pub fn eoms_get_educator_cpd_summary(
    state: State<'_, AppState>,
    academic_year: String,
) -> Result<Vec<EducatorCpdStatus>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_get_educator_cpd_summary_lan_core(&state, academic_year)
}

pub(crate) fn eoms_upsert_documented_info_lan_core(state: &AppState, payload: Value) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        upsert_eoms_row(pool, "eoms_documented_info", &payload, "eoms_doc_registered")
    })
}

#[tauri::command]
pub fn eoms_upsert_documented_info(
    state: State<'_, AppState>,
    payload: Value,
) -> Result<Value, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageEoms)?;
    crate::commands::eoms_cmd::eoms_upsert_documented_info_lan_core(&state, payload)
}

pub(crate) fn eoms_list_documented_info_lan_core(state: &AppState, lifecycle_status: Option<String>) -> Result<Vec<Value>, AppError> {
    state.with_pool(|pool| {
        let mut rows = list_eoms_rows(pool, "eoms_documented_info")?;
        if let Some(st) = lifecycle_status.filter(|s| !s.is_empty()) {
            rows.retain(|r| r["payload"]["lifecycle_status"].as_str() == Some(st.as_str()));
        }
        Ok(rows)
    })
}

#[tauri::command]
pub fn eoms_list_documented_info(
    state: State<'_, AppState>,
    lifecycle_status: Option<String>,
) -> Result<Vec<Value>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_list_documented_info_lan_core(&state, lifecycle_status)
}

pub(crate) fn eoms_upsert_external_provider_lan_core(state: &AppState, payload: Value) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        upsert_eoms_row(pool, "external_providers", &payload, "external_provider_saved")
    })
}

#[tauri::command]
pub fn eoms_upsert_external_provider(
    state: State<'_, AppState>,
    payload: Value,
) -> Result<Value, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageEoms)?;
    crate::commands::eoms_cmd::eoms_upsert_external_provider_lan_core(&state, payload)
}

pub(crate) fn eoms_list_external_providers_lan_core(state: &AppState) -> Result<Vec<Value>, AppError> {
    state.with_pool(|pool| list_eoms_rows(pool, "external_providers"))
}

#[tauri::command]
pub fn eoms_list_external_providers(state: State<'_, AppState>) -> Result<Vec<Value>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_list_external_providers_lan_core(&state)
}

pub(crate) fn eoms_upsert_student_iep_lan_core(state: &AppState, payload: Value) -> Result<Value, AppError> {
    state.with_pool(|pool| upsert_eoms_row(pool, "student_ieps", &payload, "student_iep_updated"))
}

#[tauri::command]
pub fn eoms_upsert_student_iep(
    state: State<'_, AppState>,
    payload: Value,
) -> Result<Value, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageEoms)?;
    crate::commands::eoms_cmd::eoms_upsert_student_iep_lan_core(&state, payload)
}

pub(crate) fn eoms_list_student_ieps_lan_core(state: &AppState, class_id: Option<String>, academic_year: Option<String>) -> Result<Vec<Value>, AppError> {
    state.with_pool(|pool| {
        let mut rows = list_eoms_rows(pool, "student_ieps")?;
        if let Some(cid) = class_id.filter(|s| !s.is_empty()) {
            rows.retain(|r| r["payload"]["class_id"].as_str() == Some(cid.as_str()));
        }
        if let Some(ay) = academic_year.filter(|s| !s.is_empty()) {
            rows.retain(|r| {
                r["payload"]["academic_year"]
                    .as_str()
                    .map(|y| y == ay)
                    .unwrap_or(true)
            });
        }
        Ok(rows)
    })
}

#[tauri::command]
pub fn eoms_list_student_ieps(
    state: State<'_, AppState>,
    class_id: Option<String>,
    academic_year: Option<String>,
) -> Result<Vec<Value>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_list_student_ieps_lan_core(&state, class_id, academic_year)
}

pub(crate) fn eoms_resolve_exam_accommodations_lan_core(state: &AppState, student_id: String, base_duration_mins: u32) -> Result<ExamAccommodationPlan, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        resolve_student_exam_accommodations(&conn, &student_id, base_duration_mins)
    })
}

#[tauri::command]
pub fn eoms_resolve_exam_accommodations(
    state: State<'_, AppState>,
    student_id: String,
    base_duration_mins: u32,
) -> Result<ExamAccommodationPlan, AppError> {
    crate::commands::eoms_cmd::eoms_resolve_exam_accommodations_lan_core(&state, student_id, base_duration_mins)
}

pub(crate) fn eoms_upsert_assessment_governance_lan_core(state: &AppState, payload: Value) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        upsert_eoms_row(pool, "assessment_governance", &payload, "assessment_gov_updated")
    })
}

#[tauri::command]
pub fn eoms_upsert_assessment_governance(
    state: State<'_, AppState>,
    payload: Value,
) -> Result<Value, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageEoms)?;
    crate::commands::eoms_cmd::eoms_upsert_assessment_governance_lan_core(&state, payload)
}

pub(crate) fn eoms_list_assessment_governance_lan_core(state: &AppState, gov_kind: Option<String>, target_entity_id: Option<String>) -> Result<Vec<Value>, AppError> {
    state.with_pool(|pool| {
        let mut rows = list_eoms_rows(pool, "assessment_governance")?;
        if let Some(gk) = gov_kind.filter(|s| !s.is_empty()) {
            rows.retain(|r| r["payload"]["gov_kind"].as_str() == Some(gk.as_str()));
        }
        if let Some(tid) = target_entity_id.filter(|s| !s.is_empty()) {
            rows.retain(|r| r["payload"]["target_entity_id"].as_str() == Some(tid.as_str()));
        }
        Ok(rows)
    })
}

#[tauri::command]
pub fn eoms_list_assessment_governance(
    state: State<'_, AppState>,
    gov_kind: Option<String>,
    target_entity_id: Option<String>,
) -> Result<Vec<Value>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_list_assessment_governance_lan_core(&state, gov_kind, target_entity_id)
}

pub(crate) fn eoms_check_grader_coi_lan_core(state: &AppState, grader_id: String, student_id: String) -> Result<CoiCheckResult, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        check_grader_conflict_of_interest(&conn, &grader_id, &student_id)
    })
}

#[tauri::command]
pub fn eoms_check_grader_coi(
    state: State<'_, AppState>,
    grader_id: String,
    student_id: String,
) -> Result<CoiCheckResult, AppError> {
    crate::commands::eoms_cmd::eoms_check_grader_coi_lan_core(&state, grader_id, student_id)
}

pub(crate) fn eoms_submit_satisfaction_survey_lan_core(state: &AppState, payload: Value) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        upsert_eoms_row(pool, "eoms_satisfaction_surveys", &payload, "satisfaction_submitted")
    })
}

#[tauri::command]
pub fn eoms_submit_satisfaction_survey(
    state: State<'_, AppState>,
    payload: Value,
) -> Result<Value, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageEoms)?;
    crate::commands::eoms_cmd::eoms_submit_satisfaction_survey_lan_core(&state, payload)
}

pub(crate) fn eoms_get_satisfaction_summary_lan_core(state: &AppState, academic_year: String) -> Result<ThreeGroupSatisfactionSummary, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        aggregate_three_group_satisfaction(&conn, &academic_year)
    })
}

#[tauri::command]
pub fn eoms_get_satisfaction_summary(
    state: State<'_, AppState>,
    academic_year: String,
) -> Result<ThreeGroupSatisfactionSummary, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_get_satisfaction_summary_lan_core(&state, academic_year)
}

pub(crate) fn eoms_upsert_internal_audit_lan_core(state: &AppState, payload: Value) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        upsert_eoms_row(pool, "eoms_internal_audits", &payload, "internal_audit_recorded")
    })
}

#[tauri::command]
pub fn eoms_upsert_internal_audit(
    state: State<'_, AppState>,
    payload: Value,
) -> Result<Value, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageEoms)?;
    crate::commands::eoms_cmd::eoms_upsert_internal_audit_lan_core(&state, payload)
}

pub(crate) fn eoms_list_internal_audits_lan_core(state: &AppState, audit_cycle: Option<String>) -> Result<Vec<Value>, AppError> {
    state.with_pool(|pool| {
        let mut rows = list_eoms_rows(pool, "eoms_internal_audits")?;
        if let Some(cycle) = audit_cycle.filter(|s| !s.is_empty()) {
            rows.retain(|r| r["payload"]["audit_cycle"].as_str() == Some(cycle.as_str()));
        }
        Ok(rows)
    })
}

#[tauri::command]
pub fn eoms_list_internal_audits(
    state: State<'_, AppState>,
    audit_cycle: Option<String>,
) -> Result<Vec<Value>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_list_internal_audits_lan_core(&state, audit_cycle)
}

pub(crate) fn eoms_validate_auditor_independence_lan_core(state: &AppState, auditor_id: String, clause_ref: String, owner_id: Option<String>) -> Result<IndependenceCheck, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        validate_auditor_independence(&conn, &auditor_id, &clause_ref, owner_id.as_deref())
    })
}

#[tauri::command]
pub fn eoms_validate_auditor_independence(
    state: State<'_, AppState>,
    auditor_id: String,
    clause_ref: String,
    owner_id: Option<String>,
) -> Result<IndependenceCheck, AppError> {
    crate::commands::eoms_cmd::eoms_validate_auditor_independence_lan_core(&state, auditor_id, clause_ref, owner_id)
}

pub(crate) fn eoms_upsert_capa_lan_core(state: &AppState, payload: Value) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        upsert_eoms_row(pool, "eoms_nonconformities_capa", &payload, "capa_status_changed")
    })
}

#[tauri::command]
pub fn eoms_upsert_capa(state: State<'_, AppState>, payload: Value) -> Result<Value, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageEoms)?;
    crate::commands::eoms_cmd::eoms_upsert_capa_lan_core(&state, payload)
}

pub(crate) fn eoms_list_capas_lan_core(state: &AppState, status: Option<String>) -> Result<Vec<Value>, AppError> {
    state.with_pool(|pool| {
        let mut rows = list_eoms_rows(pool, "eoms_nonconformities_capa")?;
        if let Some(st) = status.filter(|s| !s.is_empty()) {
            rows.retain(|r| r["payload"]["status"].as_str() == Some(st.as_str()));
        }
        Ok(rows)
    })
}

#[tauri::command]
pub fn eoms_list_capas(
    state: State<'_, AppState>,
    status: Option<String>,
) -> Result<Vec<Value>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_list_capas_lan_core(&state, status)
}

pub(crate) fn eoms_generate_management_review_packet_lan_core(state: &AppState, academic_year: String) -> Result<ManagementReviewPacket, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        generate_management_review_packet(&conn, &academic_year)
    })
}

#[tauri::command]
pub fn eoms_generate_management_review_packet(
    state: State<'_, AppState>,
    academic_year: String,
) -> Result<ManagementReviewPacket, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_generate_management_review_packet_lan_core(&state, academic_year)
}

pub(crate) fn eoms_save_management_review_lan_core(state: &AppState, payload: Value) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        upsert_eoms_row(pool, "eoms_management_reviews", &payload, "management_review_saved")
    })
}

#[tauri::command]
pub fn eoms_save_management_review(
    state: State<'_, AppState>,
    payload: Value,
) -> Result<Value, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageEoms)?;
    crate::commands::eoms_cmd::eoms_save_management_review_lan_core(&state, payload)
}

pub(crate) fn eoms_list_management_reviews_lan_core(state: &AppState) -> Result<Vec<Value>, AppError> {
    state.with_pool(|pool| list_eoms_rows(pool, "eoms_management_reviews"))
}

#[tauri::command]
pub fn eoms_list_management_reviews(state: State<'_, AppState>) -> Result<Vec<Value>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_list_management_reviews_lan_core(&state)
}

pub(crate) fn eoms_query_audit_trail_lan_core(state: &AppState, event_type: Option<String>, actor_id: Option<String>, search: Option<String>, limit: Option<usize>) -> Result<Vec<AuditEntry>, AppError> {
    let lim = limit.unwrap_or(200).min(1000) as i64;
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, event_type, actor_id, target_id, payload, created_at
             FROM audit_logs ORDER BY created_at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![lim], |row| {
            let payload_str: String = row.get(4)?;
            let payload_val: Value =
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
        let ev_filter = event_type.map(|s| s.to_ascii_lowercase()).filter(|s| !s.is_empty());
        let act_filter = actor_id.map(|s| s.to_ascii_lowercase()).filter(|s| !s.is_empty());
        let kw_filter = search.map(|s| s.to_ascii_lowercase()).filter(|s| !s.is_empty());
        let mut out = Vec::new();
        for item in rows.flatten() {
            if let Some(ref ef) = ev_filter {
                if !item.event_type.to_ascii_lowercase().contains(ef) {
                    continue;
                }
            }
            if let Some(ref af) = act_filter {
                if !item.actor_id.to_ascii_lowercase().contains(af) {
                    continue;
                }
            }
            if let Some(ref kw) = kw_filter {
                let hay = format!(
                    "{} {} {} {}",
                    item.event_type, item.actor_id, item.target_id, item.details
                )
                .to_ascii_lowercase();
                if !hay.contains(kw) {
                    continue;
                }
            }
            out.push(item);
        }
        Ok(out)
    })
}

#[tauri::command]
pub fn eoms_query_audit_trail(
    state: State<'_, AppState>,
    event_type: Option<String>,
    actor_id: Option<String>,
    search: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<AuditEntry>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ViewEoms)?;
    crate::commands::eoms_cmd::eoms_query_audit_trail_lan_core(&state, event_type, actor_id, search, limit)
}

#[tauri::command]
pub fn eoms_export_audit_bundle(
    state: State<'_, AppState>,
    academic_year: String,
    output_path: String,
) -> Result<AuditBundleReceipt, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageEoms)?;
    let actor = state.current_actor_id();
    let receipt = state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        export_iso21001_audit_bundle(&conn, &academic_year, Path::new(&output_path))
    })?;
    let _ = state.with_pool(|pool| {
        record_audit_event(
            pool,
            "audit_bundle_exported",
            &actor,
            &academic_year,
            json!({ "output_path": receipt.output_path, "sha256": receipt.sha256_hex }),
        )
    });
    Ok(receipt)
}
