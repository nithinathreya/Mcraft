//! Sunbird ED-aligned Indian Education Standards IPC Commands (Phases 1–10).
//!
//! Enforces:
//! - DPDP Act 2023 local-only storage & salted SHA-256 `actor_hash` pseudonymization
//! - RBAC checks matching `src-tauri/src/security/rbac.rs`
//! - Non-blocking telemetry pruning & ring buffer capping

use crate::commands::onboarding_rbac_cmd::load_org_profile_with_legacy;
use crate::domain::sunbird::{
    ChatbotFlowPayload, ChatbotNode, ContentCollectionPayload, CourseBatchPayload, DialCodePayload,
    FormConfigPayload, FormFieldConfig, FormFieldOption, FormVisibleWhen, IssuedCredentialPayload,
    MlObservationSurveyPayload, MlProgramPayload, MlProjectPayload, MlProjectTask,
    SourcingReviewNote, SourcingReviewPayload, TaxonomyMappingPayload, TelemetryEventInput,
    TelemetrySettings,
};
use crate::domain::test_exam::QuestionPayload;
use crate::engines::chatbot_engine::{step_flow, ChatbotStepResult};
use crate::engines::completion_engine::evaluate_batch_learner_rule;
use crate::engines::credentials_signer::{
    ensure_school_keypair, generate_cert_code, render_certificate_svg, sign_credential_with_pool,
    verify_credential_payload, CredentialVerificationResult, IssuerKeySummary,
};
use crate::engines::dial_qr::{mint_unique_dial_code, normalize_dial_code};
use crate::engines::quml_codec::{
    export_questions_to_quml, import_questions_from_quml, QumlImportResult, QumlQuestionSet,
};
use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::security::rbac::{require_permission, Permission};
use crate::state::AppState;
use crate::storage::db::DbPool;
use crate::storage::repo::{
    delete_by_id, get_app_setting_json, get_json, index_fts, list_json, set_app_setting_json,
    upsert_json, JsonDocument, Table,
};
use chrono::Utc;
use rand::RngCore;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tauri::State;
use uuid::Uuid;

pub const SETTING_TELEMETRY_SETTINGS: &str = "telemetry_settings";
const SETTING_TELEMETRY_SALT: &str = "telemetry_actor_salt";
const TELEMETRY_ROW_CAP: i64 = 200_000;

fn actor_label(state: &AppState) -> (String, String, String) {
    if let Some(s) = state.current_session() {
        (s.profile_id, s.display_name, s.role)
    } else {
        ("local_user".into(), "Local Teacher".into(), "principal".into())
    }
}

fn school_display_name(pool: &DbPool) -> String {
    load_org_profile_with_legacy(pool)
        .map(|o| o.school_name)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "MCraft School".to_string())
}

fn get_or_create_telemetry_salt(pool: &DbPool) -> Result<String, AppError> {
    if let Some(salt) = get_app_setting_json::<String>(pool, SETTING_TELEMETRY_SALT)? {
        if salt.len() >= 32 {
            return Ok(salt);
        }
    }
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let salt = hex::encode(bytes);
    set_app_setting_json(pool, SETTING_TELEMETRY_SALT, &salt)?;
    Ok(salt)
}

pub fn pseudonymize_actor(salt: &str, raw_actor: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b":");
    hasher.update(raw_actor.as_bytes());
    hex::encode(&hasher.finalize()[..16])
}

pub fn prune_telemetry_events_pool(pool: &DbPool, retention_days: u32) -> Result<usize, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let cutoff_ms = Utc::now().timestamp_millis() - (retention_days as i64 * 86_400_000);
    let mut deleted = conn.execute("DELETE FROM telemetry_events WHERE ets < ?1", params![cutoff_ms])?;
    let total: i64 = conn
        .query_row("SELECT COUNT(*) FROM telemetry_events", [], |r| r.get(0))
        .unwrap_or(0);
    if total > TELEMETRY_ROW_CAP {
        let excess = total - TELEMETRY_ROW_CAP;
        deleted += conn.execute(
            "DELETE FROM telemetry_events WHERE id IN (
                SELECT id FROM telemetry_events ORDER BY ets ASC LIMIT ?1
            )",
            params![excess],
        )?;
    }
    Ok(deleted)
}

pub fn log_telemetry_internal(pool: &DbPool, raw_actor: &str, evt: &TelemetryEventInput) -> Result<(), AppError> {
    let settings = get_app_setting_json::<TelemetrySettings>(pool, SETTING_TELEMETRY_SETTINGS)?
        .unwrap_or_default();
    if !settings.enabled {
        return Ok(());
    }
    let eid = match evt.eid.as_str() {
        "START" | "INTERACT" | "IMPRESSION" | "ASSESS" | "END" | "SHARE" | "ERROR" => evt.eid.as_str(),
        _ => "INTERACT",
    };
    let salt = get_or_create_telemetry_salt(pool)?;
    let actor_hash = pseudonymize_actor(&salt, raw_actor);
    let id = Uuid::new_v4().to_string();
    let edata_str = serde_json::to_string(&evt.edata).unwrap_or_else(|_| "{}".into());
    let ets = Utc::now().timestamp_millis();
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    conn.execute(
        "INSERT INTO telemetry_events (id, eid, actor_hash, module_id, object_type, object_id, duration_ms, edata_json, ets)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            eid,
            actor_hash,
            evt.module_id,
            evt.object_type,
            evt.object_id,
            evt.duration_ms.max(0),
            edata_str,
            ets
        ],
    )?;
    Ok(())
}

// ===========================================================================
// Phase 1: Dual Taxonomy Frameworks & Cross-Board Discovery
// ===========================================================================

#[tauri::command]
pub fn upsert_taxonomy_mapping(
    state: State<'_, AppState>,
    payload: TaxonomyMappingPayload,
) -> Result<JsonDocument<TaxonomyMappingPayload>, AppError> {
    let (actor_id, _, _) = actor_label(&state);
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let existing_id: Option<String> = conn
            .query_row(
                "SELECT id FROM taxonomy_mappings WHERE entity_type = ?1 AND entity_id = ?2",
                params![payload.entity_type, payload.entity_id],
                |r| r.get(0),
            )
            .ok();
        drop(conn);

        let id = existing_id.unwrap_or_else(|| format!("tax_{}", Uuid::new_v4()));
        upsert_json(pool, Table::TaxonomyMappings, &id, 1, &payload)?;

        let mut tags = vec![
            payload.organisational_framework.board.clone(),
            payload.organisational_framework.grade.clone(),
            payload.organisational_framework.subject.clone(),
            payload.primary_category.clone(),
            payload.audience_type.clone(),
        ];
        for tf in &payload.target_frameworks {
            tags.push(tf.board.clone());
            if !tf.subject.is_empty() {
                tags.push(tf.subject.clone());
            }
        }
        tags.extend(payload.program_tags.clone());
        let tag_str = tags.join(" ");
        let _ = index_fts(
            pool,
            &format!("taxonomy:{}", payload.entity_type),
            &payload.entity_id,
            &format!("{} ({})", payload.entity_id, payload.primary_category),
            &tag_str,
            &tag_str,
        );
        let _ = record_audit_event(
            pool,
            "taxonomy_mapping_saved",
            &actor_id,
            &id,
            json!({ "entity_type": payload.entity_type, "entity_id": payload.entity_id }),
        );
        get_json(pool, Table::TaxonomyMappings, &id)?
            .ok_or_else(|| AppError::Database("Failed to read back taxonomy mapping.".into()))
    })
}

#[tauri::command]
pub fn get_taxonomy_mapping(
    state: State<'_, AppState>,
    entity_type: String,
    entity_id: String,
) -> Result<Option<JsonDocument<TaxonomyMappingPayload>>, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let id: Option<String> = conn
            .query_row(
                "SELECT id FROM taxonomy_mappings WHERE entity_type = ?1 AND entity_id = ?2",
                params![entity_type, entity_id],
                |r| r.get(0),
            )
            .ok();
        drop(conn);
        if let Some(id) = id {
            get_json(pool, Table::TaxonomyMappings, &id)
        } else {
            Ok(None)
        }
    })
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TaxonomySearchFilter {
    #[serde(default)]
    pub entity_type: Option<String>,
    #[serde(default)]
    pub board: Option<String>,
    #[serde(default)]
    pub medium: Option<String>,
    #[serde(default)]
    pub grade: Option<String>,
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub primary_category: Option<String>,
    #[serde(default)]
    pub program_tag: Option<String>,
    #[serde(default)]
    pub audience_type: Option<String>,
}

pub fn search_taxonomy_pool(
    pool: &DbPool,
    filter: &TaxonomySearchFilter,
) -> Result<Vec<JsonDocument<TaxonomyMappingPayload>>, AppError> {
    let all = list_json::<TaxonomyMappingPayload>(pool, Table::TaxonomyMappings)?;
    let matches_opt = |opt: &Option<String>, val: &str| -> bool {
        match opt.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            None => true,
            Some(target) => val.eq_ignore_ascii_case(target),
        }
    };
    let filtered = all
        .into_iter()
        .filter(|doc| {
            let p = &doc.payload;
            if !matches_opt(&filter.entity_type, &p.entity_type) {
                return false;
            }
            if !matches_opt(&filter.primary_category, &p.primary_category) {
                return false;
            }
            if !matches_opt(&filter.audience_type, &p.audience_type) {
                return false;
            }
            if let Some(tag) = filter.program_tag.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                if !p.program_tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                    return false;
                }
            }
            let org_match = matches_opt(&filter.board, &p.organisational_framework.board)
                && matches_opt(&filter.medium, &p.organisational_framework.medium)
                && matches_opt(&filter.grade, &p.organisational_framework.grade)
                && matches_opt(&filter.subject, &p.organisational_framework.subject);
            if org_match {
                return true;
            }
            p.target_frameworks.iter().any(|tf| {
                matches_opt(&filter.board, &tf.board)
                    && matches_opt(&filter.medium, &tf.medium)
                    && matches_opt(&filter.grade, &tf.grade)
                    && matches_opt(&filter.subject, &tf.subject)
            })
        })
        .collect();
    Ok(filtered)
}

#[tauri::command]
pub fn search_by_taxonomy(
    state: State<'_, AppState>,
    filter: TaxonomySearchFilter,
) -> Result<Vec<JsonDocument<TaxonomyMappingPayload>>, AppError> {
    state.with_pool(|pool| search_taxonomy_pool(pool, &filter))
}

// ===========================================================================
// Phase 2: Offline Phygital DIAL Codes
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateDialCodeInput {
    pub target_entity_type: String,
    pub target_entity_id: String,
    pub label: String,
    #[serde(default)]
    pub board_code: Option<String>,
    #[serde(default)]
    pub grade: Option<String>,
    #[serde(default)]
    pub subject_code: Option<String>,
}

#[tauri::command]
pub fn generate_dial_code(
    state: State<'_, AppState>,
    input: GenerateDialCodeInput,
) -> Result<JsonDocument<DialCodePayload>, AppError> {
    let (actor_id, _, _) = actor_label(&state);
    state.with_pool(|pool| {
        // Reuse existing active DIAL code if one already exists for this target
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let existing_id: Option<String> = conn
            .query_row(
                "SELECT id FROM dial_codes WHERE target_entity_type = ?1 AND target_entity_id = ?2 AND status = 'active' LIMIT 1",
                params![input.target_entity_type, input.target_entity_id],
                |r| r.get(0),
            )
            .ok();
        drop(conn);
        if let Some(id) = existing_id {
            if let Some(doc) = get_json::<DialCodePayload>(pool, Table::DialCodes, &id)? {
                return Ok(doc);
            }
        }

        let code = mint_unique_dial_code(
            pool,
            input.board_code.as_deref(),
            input.grade.as_deref(),
            input.subject_code.as_deref(),
        )?;
        let id = format!("dial_{}", Uuid::new_v4());
        let payload = DialCodePayload {
            code: code.clone(),
            target_entity_type: input.target_entity_type,
            target_entity_id: input.target_entity_id,
            label: input.label,
            board_code: input.board_code,
            grade: input.grade,
            subject_code: input.subject_code,
            status: "active".into(),
            scan_count: 0,
            last_scanned_at: None,
        };
        upsert_json(pool, Table::DialCodes, &id, 1, &payload)?;
        let _ = record_audit_event(pool, "dial_code_generated", &actor_id, &id, json!({ "code": code }));
        get_json(pool, Table::DialCodes, &id)?
            .ok_or_else(|| AppError::Database("Failed to read back DIAL code.".into()))
    })
}

pub fn resolve_dial_code_pool(pool: &DbPool, raw_code: &str, actor_id: &str) -> Result<Option<JsonDocument<DialCodePayload>>, AppError> {
    let code = normalize_dial_code(raw_code);
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let id: Option<String> = conn
        .query_row("SELECT id FROM dial_codes WHERE code = ?1", params![code], |r| r.get(0))
        .ok();
    drop(conn);
    let Some(id) = id else {
        return Ok(None);
    };
    let Some(mut doc) = get_json::<DialCodePayload>(pool, Table::DialCodes, &id)? else {
        return Ok(None);
    };
    if doc.payload.status != "active" {
        return Ok(Some(doc));
    }
    doc.payload.scan_count += 1;
    doc.payload.last_scanned_at = Some(Utc::now().to_rfc3339());
    upsert_json(pool, Table::DialCodes, &id, 1, &doc.payload)?;
    let _ = log_telemetry_internal(
        pool,
        actor_id,
        &TelemetryEventInput {
            eid: "INTERACT".into(),
            module_id: "dial_qr".into(),
            object_type: Some(doc.payload.target_entity_type.clone()),
            object_id: Some(doc.payload.target_entity_id.clone()),
            duration_ms: 0,
            edata: json!({ "dial_code": doc.payload.code }),
        },
    );
    Ok(Some(doc))
}

#[tauri::command]
pub fn resolve_dial_code(
    state: State<'_, AppState>,
    code: String,
) -> Result<Option<JsonDocument<DialCodePayload>>, AppError> {
    let (actor_id, _, _) = actor_label(&state);
    state.with_pool(|pool| resolve_dial_code_pool(pool, &code, &actor_id))
}

#[tauri::command]
pub fn list_dial_codes(
    state: State<'_, AppState>,
    target_entity_type: Option<String>,
) -> Result<Vec<JsonDocument<DialCodePayload>>, AppError> {
    state.with_pool(|pool| {
        let mut docs = list_json::<DialCodePayload>(pool, Table::DialCodes)?;
        if let Some(t) = target_entity_type.filter(|s| !s.trim().is_empty()) {
            docs.retain(|d| d.payload.target_entity_type == t);
        }
        Ok(docs)
    })
}

#[tauri::command]
pub fn revoke_dial_code(state: State<'_, AppState>, id: String) -> Result<bool, AppError> {
    let (actor_id, _, _) = actor_label(&state);
    state.with_pool(|pool| {
        let Some(mut doc) = get_json::<DialCodePayload>(pool, Table::DialCodes, &id)? else {
            return Ok(false);
        };
        doc.payload.status = "revoked".into();
        upsert_json(pool, Table::DialCodes, &id, 1, &doc.payload)?;
        let _ = record_audit_event(pool, "dial_code_revoked", &actor_id, &id, json!({ "code": doc.payload.code }));
        Ok(true)
    })
}

// ===========================================================================
// Phase 3: Organised Collections & Trackable Course Batches (Cohorts)
// ===========================================================================

#[tauri::command]
pub fn upsert_content_collection(
    state: State<'_, AppState>,
    id: Option<String>,
    mut payload: ContentCollectionPayload,
) -> Result<JsonDocument<ContentCollectionPayload>, AppError> {
    let (actor_id, _, _) = actor_label(&state);
    if payload.owner_id.trim().is_empty() {
        payload.owner_id = actor_id.clone();
    }
    let rec_id = id.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("col_{}", Uuid::new_v4()));
    state.with_pool(|pool| {
        upsert_json(pool, Table::ContentCollections, &rec_id, 1, &payload)?;
        let _ = record_audit_event(pool, "collection_saved", &actor_id, &rec_id, json!({ "kind": payload.collection_kind, "trackable": payload.is_trackable }));
        get_json(pool, Table::ContentCollections, &rec_id)?
            .ok_or_else(|| AppError::Database("Failed to reload collection.".into()))
    })
}

#[tauri::command]
pub fn list_content_collections(
    state: State<'_, AppState>,
    collection_kind: Option<String>,
) -> Result<Vec<JsonDocument<ContentCollectionPayload>>, AppError> {
    state.with_pool(|pool| {
        let mut docs = list_json::<ContentCollectionPayload>(pool, Table::ContentCollections)?;
        if let Some(k) = collection_kind.filter(|s| !s.trim().is_empty()) {
            docs.retain(|d| d.payload.collection_kind == k);
        }
        Ok(docs)
    })
}

#[tauri::command]
pub fn delete_content_collection(state: State<'_, AppState>, id: String) -> Result<bool, AppError> {
    state.with_pool(|pool| delete_by_id(pool, Table::ContentCollections, &id))
}

#[tauri::command]
pub fn upsert_course_batch(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: CourseBatchPayload,
) -> Result<JsonDocument<CourseBatchPayload>, AppError> {
    let (actor_id, _, _) = actor_label(&state);
    let rec_id = id.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("bat_{}", Uuid::new_v4()));
    state.with_pool(|pool| {
        upsert_json(pool, Table::CourseBatches, &rec_id, 1, &payload)?;
        let _ = record_audit_event(pool, "course_batch_saved", &actor_id, &rec_id, json!({ "collection_id": payload.collection_id }));
        get_json(pool, Table::CourseBatches, &rec_id)?
            .ok_or_else(|| AppError::Database("Failed to reload batch.".into()))
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrollBatchLearnerInput {
    pub learner_id: String,
    pub learner_type: String,
    pub learner_name: String,
}

#[tauri::command]
pub fn enroll_batch_learners(
    state: State<'_, AppState>,
    batch_id: String,
    learners: Vec<EnrollBatchLearnerInput>,
) -> Result<JsonDocument<CourseBatchPayload>, AppError> {
    state.with_pool(|pool| {
        let mut doc = get_json::<CourseBatchPayload>(pool, Table::CourseBatches, &batch_id)?
            .ok_or_else(|| AppError::NotFound("Course batch not found.".into()))?;
        for l in learners {
            if !doc.payload.learners.iter().any(|x| x.learner_id == l.learner_id) {
                doc.payload.learners.push(crate::domain::sunbird::BatchLearnerProgress {
                    learner_id: l.learner_id,
                    learner_type: l.learner_type,
                    learner_name: l.learner_name,
                    progress_percent: 0.0,
                    best_score_percent: None,
                    completed: false,
                    merit_qualified: false,
                    cpd_hours_logged: false,
                    updated_at: Some(Utc::now().to_rfc3339()),
                });
            }
        }
        upsert_json(pool, Table::CourseBatches, &batch_id, 1, &doc.payload)?;
        Ok(doc)
    })
}

#[tauri::command]
pub fn list_course_batches(
    state: State<'_, AppState>,
    collection_id: Option<String>,
) -> Result<Vec<JsonDocument<CourseBatchPayload>>, AppError> {
    state.with_pool(|pool| {
        let mut docs = list_json::<CourseBatchPayload>(pool, Table::CourseBatches)?;
        if let Some(cid) = collection_id.filter(|s| !s.trim().is_empty()) {
            docs.retain(|d| d.payload.collection_id == cid);
        }
        Ok(docs)
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchEvaluationSummary {
    pub batch_id: String,
    pub completed_count: usize,
    pub merit_count: usize,
    pub cpd_entries_logged: usize,
    pub credentials_issued: usize,
}

#[tauri::command]
pub fn evaluate_batch_completion(
    state: State<'_, AppState>,
    batch_id: String,
) -> Result<BatchEvaluationSummary, AppError> {
    let (actor_id, _, _) = actor_label(&state);
    state.with_pool(|pool| {
        let mut batch = get_json::<CourseBatchPayload>(pool, Table::CourseBatches, &batch_id)?
            .ok_or_else(|| AppError::NotFound("Course batch not found.".into()))?;
        let collection = get_json::<ContentCollectionPayload>(
            pool,
            Table::ContentCollections,
            &batch.payload.collection_id,
        )?;
        let col_title = collection
            .as_ref()
            .map(|c| c.payload.title.clone())
            .unwrap_or_else(|| batch.payload.name.clone());
        let is_cpd = collection
            .as_ref()
            .is_some_and(|c| c.payload.collection_kind == "cpd_training");
        let cpd_hours = collection
            .as_ref()
            .map(|c| c.payload.estimated_hours.max(1.0))
            .unwrap_or(2.0);
        let issuer = school_display_name(pool);

        let mut completed_count = 0usize;
        let mut merit_count = 0usize;
        let mut cpd_entries_logged = 0usize;
        let mut credentials_issued = 0usize;

        for learner in &mut batch.payload.learners {
            let done = evaluate_batch_learner_rule(
                learner.progress_percent,
                learner.best_score_percent,
                batch.payload.completion_rule.min_progress_percent,
                batch.payload.completion_rule.min_score_percent,
            );
            if done {
                let newly_completed = !learner.completed;
                learner.completed = true;
                learner.updated_at = Some(Utc::now().to_rfc3339());
                completed_count += 1;

                // Auto-log teacher CPD hours into `educator_competencies` for NEP 2020 50-hr tracker
                if is_cpd && learner.learner_type == "teacher" && !learner.cpd_hours_logged {
                    let comp_id = format!("cpd_batch_{}_{}", batch.id, learner.learner_id);
                    let academic_year = if batch.payload.academic_year.trim().is_empty() {
                        "2026-2027".to_string()
                    } else {
                        batch.payload.academic_year.clone()
                    };
                    let comp_payload = json!({
                        "teacher_id": learner.learner_id,
                        "record_type": "cpd_training",
                        "title": format!("CPD Batch: {}", col_title),
                        "academic_year": academic_year,
                        "cpd_hours": cpd_hours,
                        "verification_status": "verified",
                        "source_batch_id": batch.id,
                        "completed_at": Utc::now().to_rfc3339(),
                    });
                    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
                    let now = Utc::now().to_rfc3339();
                    conn.execute(
                        "INSERT INTO educator_competencies (id, schema_version, payload, created_at, updated_at)
                         VALUES (?1, 1, ?2, ?3, ?3)
                         ON CONFLICT(id) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
                        params![comp_id, serde_json::to_string(&comp_payload)?, now],
                    )?;
                    learner.cpd_hours_logged = true;
                    cpd_entries_logged += 1;
                }

                if newly_completed && batch.payload.completion_rule.auto_issue_credential {
                    let cert_code = generate_cert_code(if is_cpd { "CPD" } else { "CMP" });
                    let cred = sign_credential_with_pool(
                        pool,
                        &cert_code,
                        if is_cpd { "cpd" } else { "completion" },
                        &learner.learner_type,
                        &learner.learner_id,
                        &learner.learner_name,
                        &issuer,
                        &col_title,
                        "Completed all trackable batch requirements",
                        Some(batch.id.clone()),
                        Some(batch.payload.collection_id.clone()),
                        learner.best_score_percent,
                        if is_cpd { Some(cpd_hours) } else { None },
                    )?;
                    upsert_json(pool, Table::IssuedCredentials, &format!("cred_{}", Uuid::new_v4()), 1, &cred)?;
                    credentials_issued += 1;
                }
            }

            if let Some(ref merit_rule) = batch.payload.merit_rule {
                let merit = evaluate_batch_learner_rule(
                    learner.progress_percent,
                    learner.best_score_percent,
                    merit_rule.min_progress_percent,
                    merit_rule.min_score_percent,
                );
                if merit {
                    let newly_merit = !learner.merit_qualified;
                    learner.merit_qualified = true;
                    merit_count += 1;
                    if newly_merit && merit_rule.auto_issue_credential {
                        let cert_code = generate_cert_code("MRT");
                        let cred = sign_credential_with_pool(
                            pool,
                            &cert_code,
                            "merit",
                            &learner.learner_type,
                            &learner.learner_id,
                            &learner.learner_name,
                            &issuer,
                            &format!("{col_title} — Merit"),
                            "Achieved merit standing in batch evaluation",
                            Some(batch.id.clone()),
                            Some(batch.payload.collection_id.clone()),
                            learner.best_score_percent,
                            None,
                        )?;
                        upsert_json(pool, Table::IssuedCredentials, &format!("cred_{}", Uuid::new_v4()), 1, &cred)?;
                        credentials_issued += 1;
                    }
                }
            }
        }

        upsert_json(pool, Table::CourseBatches, &batch.id, 1, &batch.payload)?;
        let _ = record_audit_event(
            pool,
            "batch_evaluated",
            &actor_id,
            &batch.id,
            json!({ "completed": completed_count, "merit": merit_count, "cpd_logged": cpd_entries_logged }),
        );
        Ok(BatchEvaluationSummary {
            batch_id: batch.id,
            completed_count,
            merit_count,
            cpd_entries_logged,
            credentials_issued,
        })
    })
}

// ===========================================================================
// Phase 4: QuML Import / Export
// ===========================================================================

#[tauri::command]
pub fn export_quml_question_set(
    state: State<'_, AppState>,
    set_name: String,
    question_ids: Vec<String>,
    board_code: Option<String>,
    grade_level: Option<i32>,
    subject_code: Option<String>,
) -> Result<QumlQuestionSet, AppError> {
    state.with_pool(|pool| {
        let mut selected = Vec::new();
        for qid in question_ids {
            if let Some(doc) = get_json::<QuestionPayload>(pool, Table::Questions, &qid)? {
                selected.push((doc.id, doc.payload));
            }
        }
        Ok(export_questions_to_quml(
            &format!("quml_{}", Uuid::new_v4()),
            &set_name,
            board_code.as_deref(),
            grade_level,
            subject_code.as_deref(),
            &selected,
        ))
    })
}

#[tauri::command]
pub fn import_quml_question_set(
    state: State<'_, AppState>,
    raw_json: String,
    commit: bool,
) -> Result<QumlImportResult, AppError> {
    let parsed = import_questions_from_quml(&raw_json)?;
    if commit && !parsed.valid_questions.is_empty() {
        let (actor_id, _, _) = actor_label(&state);
        state.with_pool(|pool| {
            for q in &parsed.valid_questions {
                let id = format!("q_quml_{}", Uuid::new_v4());
                upsert_json(pool, Table::Questions, &id, 1, q)?;
            }
            let _ = record_audit_event(
                pool,
                "quml_questions_imported",
                &actor_id,
                "questions",
                json!({ "imported_count": parsed.valid_questions.len(), "error_count": parsed.errors.len() }),
            );
            Ok(())
        })?;
    }
    Ok(parsed)
}

// ===========================================================================
// Phase 5: Verifiable Credentials (Ed25519 Offline) & Learner Passbook
// ===========================================================================

#[tauri::command]
pub fn ensure_school_signing_key(state: State<'_, AppState>) -> Result<IssuerKeySummary, AppError> {
    state.with_pool(ensure_school_keypair)
}

#[tauri::command]
pub fn export_issuer_public_key(state: State<'_, AppState>) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        let summary = ensure_school_keypair(pool)?;
        let issuer = school_display_name(pool);
        Ok(json!({
            "@context": "https://w3id.org/security/suites/ed25519-2020/v1",
            "issuer_name": issuer,
            "algorithm": summary.algorithm,
            "public_key_b64": summary.public_key_b64,
            "fingerprint": summary.fingerprint,
            "created_at": summary.created_at,
        }))
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssueCredentialInput {
    pub credential_type: String,
    pub recipient_type: String,
    pub recipient_id: String,
    pub recipient_name: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub source_batch_id: Option<String>,
    #[serde(default)]
    pub source_collection_id: Option<String>,
    #[serde(default)]
    pub score_percent: Option<f64>,
    #[serde(default)]
    pub cpd_hours: Option<f64>,
}

#[tauri::command]
pub fn issue_credential(
    state: State<'_, AppState>,
    input: IssueCredentialInput,
) -> Result<JsonDocument<IssuedCredentialPayload>, AppError> {
    let (actor_id, _, _) = actor_label(&state);
    state.with_pool(|pool| {
        let issuer = school_display_name(pool);
        let prefix = match input.credential_type.as_str() {
            "merit" => "MRT",
            "cpd" => "CPD",
            "participation" => "PRT",
            _ => "CMP",
        };
        let cert_code = generate_cert_code(prefix);
        let payload = sign_credential_with_pool(
            pool,
            &cert_code,
            &input.credential_type,
            &input.recipient_type,
            &input.recipient_id,
            &input.recipient_name,
            &issuer,
            &input.title,
            &input.description,
            input.source_batch_id,
            input.source_collection_id,
            input.score_percent,
            input.cpd_hours,
        )?;
        let id = format!("cred_{}", Uuid::new_v4());
        upsert_json(pool, Table::IssuedCredentials, &id, 1, &payload)?;
        let _ = record_audit_event(
            pool,
            "credential_issued",
            &actor_id,
            &id,
            json!({ "cert_code": cert_code, "recipient_id": payload.recipient_id }),
        );
        get_json(pool, Table::IssuedCredentials, &id)?
            .ok_or_else(|| AppError::Database("Failed to reload credential.".into()))
    })
}

pub fn verify_credential_by_code_pool(pool: &DbPool, cert_code: &str) -> Result<CredentialVerificationResult, AppError> {
    let normalized = cert_code.trim().to_ascii_uppercase();
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let id: Option<String> = conn
        .query_row(
            "SELECT id FROM issued_credentials WHERE cert_code = ?1",
            params![normalized],
            |r| r.get(0),
        )
        .ok();
    drop(conn);
    let Some(id) = id else {
        return Ok(CredentialVerificationResult {
            valid: false,
            status: "not_found".into(),
            reason: "No credential found for that certificate code.".into(),
            cert_code: normalized,
            recipient_name: None,
            title: None,
            issuer_name: None,
            issued_at: None,
            credential_type: None,
        });
    };
    let Some(doc) = get_json::<IssuedCredentialPayload>(pool, Table::IssuedCredentials, &id)? else {
        return Ok(CredentialVerificationResult {
            valid: false,
            status: "not_found".into(),
            reason: "Credential record unavailable.".into(),
            cert_code: normalized,
            recipient_name: None,
            title: None,
            issuer_name: None,
            issued_at: None,
            credential_type: None,
        });
    };
    Ok(verify_credential_payload(&doc.payload))
}

#[tauri::command]
pub fn verify_credential(
    state: State<'_, AppState>,
    cert_code: String,
) -> Result<CredentialVerificationResult, AppError> {
    state.with_pool(|pool| verify_credential_by_code_pool(pool, &cert_code))
}

#[tauri::command]
pub fn revoke_credential(
    state: State<'_, AppState>,
    cert_code: String,
    reason: String,
) -> Result<bool, AppError> {
    let _ = require_permission(&state, Permission::BulkReleaseGrades)?;
    let (actor_id, _, _) = actor_label(&state);
    state.with_pool(|pool| {
        let normalized = cert_code.trim().to_ascii_uppercase();
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let id: Option<String> = conn
            .query_row(
                "SELECT id FROM issued_credentials WHERE cert_code = ?1",
                params![normalized],
                |r| r.get(0),
            )
            .ok();
        drop(conn);
        let Some(id) = id else {
            return Ok(false);
        };
        let Some(mut doc) = get_json::<IssuedCredentialPayload>(pool, Table::IssuedCredentials, &id)? else {
            return Ok(false);
        };
        doc.payload.revoked = true;
        doc.payload.revoked_reason = Some(reason);
        doc.payload.revoked_at = Some(Utc::now().to_rfc3339());
        upsert_json(pool, Table::IssuedCredentials, &id, 1, &doc.payload)?;
        let _ = record_audit_event(pool, "credential_revoked", &actor_id, &id, json!({ "cert_code": normalized }));
        Ok(true)
    })
}

#[tauri::command]
pub fn render_credential_certificate_svg(
    state: State<'_, AppState>,
    cert_code: String,
    verify_base_url: Option<String>,
) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let normalized = cert_code.trim().to_ascii_uppercase();
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let id: Option<String> = conn
            .query_row(
                "SELECT id FROM issued_credentials WHERE cert_code = ?1",
                params![normalized],
                |r| r.get(0),
            )
            .ok();
        drop(conn);
        let id = id.ok_or_else(|| AppError::NotFound("Certificate not found.".into()))?;
        let doc = get_json::<IssuedCredentialPayload>(pool, Table::IssuedCredentials, &id)?
            .ok_or_else(|| AppError::NotFound("Certificate record missing.".into()))?;
        let base = verify_base_url
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "http://localhost:8421".into());
        Ok(render_certificate_svg(
            &doc.payload,
            &format!("{}/verify/{}", base.trim_end_matches('/'), doc.payload.cert_code),
        ))
    })
}

#[tauri::command]
pub fn export_credential_certificate_pdf(
    state: State<'_, AppState>,
    cert_code: String,
    out_path: String,
    verify_base_url: Option<String>,
) -> Result<String, AppError> {
    let base = verify_base_url.unwrap_or_else(|| "http://localhost:8421".into());
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let id: String = conn
            .query_row(
                "SELECT id FROM issued_credentials WHERE cert_code = ?1",
                [cert_code.trim().to_ascii_uppercase()],
                |r| r.get(0),
            )
            .map_err(|_| AppError::NotFound("Credential not found.".into()))?;
        drop(conn);
        let doc = get_json::<IssuedCredentialPayload>(pool, Table::IssuedCredentials, &id)?
            .ok_or_else(|| AppError::NotFound("Credential not found.".into()))?;
        let c = &doc.payload;
        let verify_url = format!("{}/verify/{}", base.trim_end_matches('/'), c.cert_code);
        let score_line = if let Some(pct) = c.score_percent {
            format!("Achieved {pct:.1}%")
        } else if let Some(hrs) = c.cpd_hours {
            format!("Completed {hrs:.1} NEP 2020 CPD Hours")
        } else {
            "Successfully completed all requirements".to_string()
        };
        let sig_short: String = c.signature_b64.chars().take(18).collect();
        let issued_date: String = c.issued_at.chars().take(10).collect();
        crate::engines::pdf_exporter::export_certificate_pdf(
            std::path::Path::new(&out_path),
            &c.issuer_name,
            &c.credential_type,
            &c.recipient_name,
            &c.title,
            &c.description,
            &c.cert_code,
            &issued_date,
            &score_line,
            &sig_short,
            &verify_url,
        )?;
        Ok(out_path)
    })
}

#[tauri::command]
pub fn get_learner_passbook(
    state: State<'_, AppState>,
    recipient_type: String,
    recipient_id: String,
) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        let credentials: Vec<JsonDocument<IssuedCredentialPayload>> =
            list_json::<IssuedCredentialPayload>(pool, Table::IssuedCredentials)?
                .into_iter()
                .filter(|c| {
                    c.payload.recipient_type == recipient_type
                        && c.payload.recipient_id == recipient_id
                })
                .collect();

        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut badges = Vec::new();
        if let Ok(mut stmt) = conn.prepare("SELECT id, payload FROM badges WHERE student_id = ?1") {
            if let Ok(rows) = stmt.query_map(params![recipient_id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            }) {
                for row in rows.flatten() {
                    if let Ok(p) = serde_json::from_str::<Value>(&row.1) {
                        badges.push(json!({ "id": row.0, "payload": p }));
                    }
                }
            }
        }

        let mut competencies = Vec::new();
        if recipient_type == "student" {
            if let Ok(mut stmt) = conn.prepare("SELECT id, payload FROM student_competencies WHERE student_id = ?1") {
                if let Ok(rows) = stmt.query_map(params![recipient_id], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                }) {
                    for row in rows.flatten() {
                        if let Ok(p) = serde_json::from_str::<Value>(&row.1) {
                            competencies.push(json!({ "id": row.0, "payload": p }));
                        }
                    }
                }
            }
        }

        Ok(json!({
            "recipient_type": recipient_type,
            "recipient_id": recipient_id,
            "credentials": credentials,
            "badges": badges,
            "competencies": competencies,
        }))
    })
}

// ===========================================================================
// Phase 6: Manage Learn (Programs, Projects, Surveys & Rubric Observations)
// ===========================================================================

#[tauri::command]
pub fn upsert_ml_program(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: MlProgramPayload,
) -> Result<JsonDocument<MlProgramPayload>, AppError> {
    let _ = require_permission(&state, Permission::ManageEoms)?;
    let rec_id = id.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("mlp_{}", Uuid::new_v4()));
    state.with_pool(|pool| {
        upsert_json(pool, Table::MlPrograms, &rec_id, 1, &payload)?;
        get_json(pool, Table::MlPrograms, &rec_id)?
            .ok_or_else(|| AppError::Database("Failed to reload program.".into()))
    })
}

#[tauri::command]
pub fn list_ml_programs(state: State<'_, AppState>) -> Result<Vec<JsonDocument<MlProgramPayload>>, AppError> {
    let _ = require_permission(&state, Permission::ViewEoms)?;
    state.with_pool(|pool| list_json(pool, Table::MlPrograms))
}

#[tauri::command]
pub fn upsert_ml_project(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: MlProjectPayload,
) -> Result<JsonDocument<MlProjectPayload>, AppError> {
    let _ = require_permission(&state, Permission::ViewEoms)?;
    let rec_id = id.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("mlj_{}", Uuid::new_v4()));
    state.with_pool(|pool| {
        upsert_json(pool, Table::MlProjects, &rec_id, 1, &payload)?;
        get_json(pool, Table::MlProjects, &rec_id)?
            .ok_or_else(|| AppError::Database("Failed to reload project.".into()))
    })
}

#[tauri::command]
pub fn list_ml_projects(
    state: State<'_, AppState>,
    program_id: Option<String>,
) -> Result<Vec<JsonDocument<MlProjectPayload>>, AppError> {
    let _ = require_permission(&state, Permission::ViewEoms)?;
    state.with_pool(|pool| {
        let mut docs = list_json::<MlProjectPayload>(pool, Table::MlProjects)?;
        if let Some(pid) = program_id.filter(|s| !s.trim().is_empty()) {
            docs.retain(|d| d.payload.program_id.as_deref() == Some(pid.as_str()));
        }
        Ok(docs)
    })
}

#[tauri::command]
pub fn upsert_ml_observation_survey(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: MlObservationSurveyPayload,
) -> Result<JsonDocument<MlObservationSurveyPayload>, AppError> {
    let _ = require_permission(&state, Permission::ViewEoms)?;
    let rec_id = id.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| format!("mlo_{}", Uuid::new_v4()));
    state.with_pool(|pool| {
        upsert_json(pool, Table::MlObservationsSurveys, &rec_id, 1, &payload)?;
        get_json(pool, Table::MlObservationsSurveys, &rec_id)?
            .ok_or_else(|| AppError::Database("Failed to reload observation/survey.".into()))
    })
}

#[tauri::command]
pub fn list_ml_observations_surveys(
    state: State<'_, AppState>,
    entry_kind: Option<String>,
) -> Result<Vec<JsonDocument<MlObservationSurveyPayload>>, AppError> {
    let _ = require_permission(&state, Permission::ViewEoms)?;
    state.with_pool(|pool| {
        let mut docs = list_json::<MlObservationSurveyPayload>(pool, Table::MlObservationsSurveys)?;
        if let Some(k) = entry_kind.filter(|s| !s.trim().is_empty()) {
            docs.retain(|d| d.payload.entry_kind == k);
        }
        Ok(docs)
    })
}

#[tauri::command]
pub fn create_improvement_project_from_observation(
    state: State<'_, AppState>,
    observation_id: String,
    owner_id: String,
    due_date: Option<String>,
) -> Result<JsonDocument<MlProjectPayload>, AppError> {
    let _ = require_permission(&state, Permission::ViewEoms)?;
    state.with_pool(|pool| {
        let mut obs = get_json::<MlObservationSurveyPayload>(
            pool,
            Table::MlObservationsSurveys,
            &observation_id,
        )?
        .ok_or_else(|| AppError::NotFound("Observation not found.".into()))?;

        let tasks: Vec<MlProjectTask> = if obs.payload.flagged_items.is_empty() {
            vec![MlProjectTask {
                id: format!("t_{}", Uuid::new_v4()),
                title: format!("Review findings from '{}'", obs.payload.title),
                status: "todo".into(),
                due_date: due_date.clone(),
                evidence_note: None,
                evidence_ref: None,
            }]
        } else {
            obs.payload
                .flagged_items
                .iter()
                .map(|item| MlProjectTask {
                    id: format!("t_{}", Uuid::new_v4()),
                    title: format!("Address flagged item: {item}"),
                    status: "todo".into(),
                    due_date: due_date.clone(),
                    evidence_note: None,
                    evidence_ref: None,
                })
                .collect()
        };

        let proj_id = format!("mlj_{}", Uuid::new_v4());
        let project = MlProjectPayload {
            program_id: obs.payload.program_id.clone(),
            linked_observation_id: Some(obs.id.clone()),
            linked_capa_id: obs.payload.escalated_capa_id.clone(),
            title: format!("Improvement: {}", obs.payload.title),
            objective: "Observation-led school improvement action plan.".into(),
            owner_id,
            owner_name: obs.payload.subject_teacher_name.clone(),
            status: "not_started".into(),
            due_date,
            tasks,
        };
        upsert_json(pool, Table::MlProjects, &proj_id, 1, &project)?;
        obs.payload.linked_project_id = Some(proj_id.clone());
        upsert_json(pool, Table::MlObservationsSurveys, &obs.id, 1, &obs.payload)?;
        get_json(pool, Table::MlProjects, &proj_id)?
            .ok_or_else(|| AppError::Database("Failed to reload created project.".into()))
    })
}

#[tauri::command]
pub fn escalate_observation_to_capa(
    state: State<'_, AppState>,
    observation_id: String,
    severity: Option<String>,
    owner_id: String,
    due_date: String,
) -> Result<Value, AppError> {
    let _ = require_permission(&state, Permission::ManageEoms)?;
    let (actor_id, _, _) = actor_label(&state);
    state.with_pool(|pool| {
        let mut obs = get_json::<MlObservationSurveyPayload>(
            pool,
            Table::MlObservationsSurveys,
            &observation_id,
        )?
        .ok_or_else(|| AppError::NotFound("Observation not found.".into()))?;

        let capa_id = format!("capa_obs_{}", Uuid::new_v4());
        let now = Utc::now().to_rfc3339();
        let capa_payload = crate::engines::iso21001_eoms::build_observation_capa_payload(
            &obs.id,
            &obs.payload.title,
            &obs.payload.flagged_items,
            severity.as_deref(),
            &owner_id,
            &due_date,
            &actor_id,
        );
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        conn.execute(
            "INSERT INTO eoms_nonconformities_capa (id, schema_version, payload, created_at, updated_at)
             VALUES (?1, 1, ?2, ?3, ?3)",
            params![capa_id, serde_json::to_string(&capa_payload)?, now],
        )?;
        drop(conn);

        obs.payload.escalated_capa_id = Some(capa_id.clone());
        upsert_json(pool, Table::MlObservationsSurveys, &obs.id, 1, &obs.payload)?;
        let _ = record_audit_event(pool, "observation_escalated_to_capa", &actor_id, &capa_id, json!({ "observation_id": obs.id }));
        Ok(json!({ "id": capa_id, "payload": capa_payload, "created_at": now }))
    })
}

// ===========================================================================
// Phase 7: Local DPDP-Compliant Telemetry & Observability
// ===========================================================================

#[tauri::command]
pub fn get_telemetry_settings(state: State<'_, AppState>) -> Result<TelemetrySettings, AppError> {
    state.with_pool(|pool| Ok(get_app_setting_json(pool, SETTING_TELEMETRY_SETTINGS)?.unwrap_or_default()))
}

#[tauri::command]
pub fn update_telemetry_settings(
    state: State<'_, AppState>,
    settings: TelemetrySettings,
) -> Result<TelemetrySettings, AppError> {
    let _ = require_permission(&state, Permission::DpdpManage)?;
    let clamped = TelemetrySettings {
        enabled: settings.enabled,
        retention_days: settings.retention_days.clamp(7, 730),
    };
    state.with_pool(|pool| {
        set_app_setting_json(pool, SETTING_TELEMETRY_SETTINGS, &clamped)?;
        Ok(clamped)
    })
}

#[tauri::command]
pub fn log_telemetry_event(
    state: State<'_, AppState>,
    event: TelemetryEventInput,
) -> Result<(), AppError> {
    let (actor_id, _, _) = actor_label(&state);
    state.with_pool(|pool| log_telemetry_internal(pool, &actor_id, &event))
}

#[tauri::command]
pub fn prune_telemetry_events(
    state: State<'_, AppState>,
    retention_days: Option<u32>,
) -> Result<usize, AppError> {
    state.with_pool(|pool| {
        let days = match retention_days {
            Some(d) => d,
            None => get_app_setting_json::<TelemetrySettings>(pool, SETTING_TELEMETRY_SETTINGS)?
                .unwrap_or_default()
                .retention_days,
        };
        prune_telemetry_events_pool(pool, days)
    })
}

#[tauri::command]
pub fn purge_all_telemetry(state: State<'_, AppState>) -> Result<usize, AppError> {
    let _ = require_permission(&state, Permission::DpdpManage)?;
    let (actor_id, _, _) = actor_label(&state);
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let count = conn.execute("DELETE FROM telemetry_events", [])?;
        drop(conn);
        let _ = record_audit_event(pool, "telemetry_purged", &actor_id, "telemetry_events", json!({ "deleted": count }));
        Ok(count)
    })
}

#[tauri::command]
pub fn get_telemetry_summary(state: State<'_, AppState>, days: Option<u32>) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        let lookback = days.unwrap_or(30).clamp(1, 365);
        let cutoff = Utc::now().timestamp_millis() - (lookback as i64 * 86_400_000);
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;

        let total_events: i64 = conn
            .query_row("SELECT COUNT(*) FROM telemetry_events WHERE ets >= ?1", params![cutoff], |r| r.get(0))
            .unwrap_or(0);
        let assess_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM telemetry_events WHERE ets >= ?1 AND eid = 'ASSESS'",
                params![cutoff],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let dial_scans: i64 = conn
            .query_row("SELECT COALESCE(SUM(scan_count), 0) FROM dial_codes", [], |r| r.get(0))
            .unwrap_or(0);
        let cpd_hours_total: f64 = conn
            .query_row("SELECT COALESCE(SUM(cpd_hours), 0.0) FROM educator_competencies", [], |r| r.get(0))
            .unwrap_or(0.0);

        let mut by_module = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT module_id, COUNT(*), COALESCE(SUM(duration_ms), 0)
             FROM telemetry_events
             WHERE ets >= ?1
             GROUP BY module_id
             ORDER BY COUNT(*) DESC
             LIMIT 12",
        ) {
            if let Ok(rows) = stmt.query_map(params![cutoff], |r| {
                Ok(json!({
                    "module_id": r.get::<_, String>(0)?,
                    "event_count": r.get::<_, i64>(1)?,
                    "duration_ms": r.get::<_, i64>(2)?,
                }))
            }) {
                for row in rows.flatten() {
                    by_module.push(row);
                }
            }
        }

        let mut by_event = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT eid, COUNT(*) FROM telemetry_events WHERE ets >= ?1 GROUP BY eid ORDER BY COUNT(*) DESC",
        ) {
            if let Ok(rows) = stmt.query_map(params![cutoff], |r| {
                Ok(json!({ "eid": r.get::<_, String>(0)?, "count": r.get::<_, i64>(1)? }))
            }) {
                for row in rows.flatten() {
                    by_event.push(row);
                }
            }
        }

        Ok(json!({
            "days": lookback,
            "total_events": total_events,
            "assess_count": assess_count,
            "dial_scans": dial_scans,
            "cpd_hours_total": (cpd_hours_total * 10.0).round() / 10.0,
            "by_module": by_module,
            "by_event": by_event,
        }))
    })
}

// ===========================================================================
// Phase 8: CoKreat Asset Sourcing & Two-Level Review Queue
// ===========================================================================

#[tauri::command]
pub fn submit_asset_for_review(
    state: State<'_, AppState>,
    entity_type: String,
    entity_id: String,
    title: String,
    department: Option<String>,
    comment: Option<String>,
) -> Result<JsonDocument<SourcingReviewPayload>, AppError> {
    let (actor_id, actor_name, actor_role) = actor_label(&state);
    let rec_id = format!("rev_{}", Uuid::new_v4());
    let payload = SourcingReviewPayload {
        entity_type,
        entity_id,
        title,
        stage: "submitted".into(),
        contributor_id: actor_id.clone(),
        contributor_name: actor_name.clone(),
        reviewer_id: None,
        department,
        history: vec![SourcingReviewNote {
            actor_id,
            actor_name,
            actor_role,
            from_stage: "draft".into(),
            to_stage: "submitted".into(),
            comment: comment.unwrap_or_else(|| "Submitted for department review.".into()),
            at: Utc::now().to_rfc3339(),
        }],
    };
    state.with_pool(|pool| {
        upsert_json(pool, Table::SourcingReviews, &rec_id, 1, &payload)?;
        get_json(pool, Table::SourcingReviews, &rec_id)?
            .ok_or_else(|| AppError::Database("Failed to reload review submission.".into()))
    })
}

#[tauri::command]
pub fn transition_sourcing_review(
    state: State<'_, AppState>,
    review_id: String,
    next_stage: String,
    comment: String,
) -> Result<JsonDocument<SourcingReviewPayload>, AppError> {
    let (actor_id, actor_name, actor_role) = actor_label(&state);
    let is_reviewer = actor_role == "principal" || actor_role == "hod";
    if !is_reviewer {
        return Err(AppError::Forbidden(
            "Only HOD or Principal/Admin roles can review or publish submitted assets.".into(),
        ));
    }
    if next_stage == "published" && actor_role != "principal" {
        return Err(AppError::Forbidden(
            "Only Principal/Admin can give final publish approval (level 2 review).".into(),
        ));
    }
    let valid_stage = matches!(
        next_stage.as_str(),
        "dept_review" | "admin_review" | "published" | "changes_requested" | "rejected"
    );
    if !valid_stage {
        return Err(AppError::Validation(format!("Invalid review stage: {next_stage}")));
    }

    state.with_pool(|pool| {
        let mut doc = get_json::<SourcingReviewPayload>(pool, Table::SourcingReviews, &review_id)?
            .ok_or_else(|| AppError::NotFound("Review item not found.".into()))?;

        // Prevent contributor self-approval on non-admin accounts
        if doc.payload.contributor_id == actor_id && actor_role != "principal" {
            return Err(AppError::Forbidden("Contributors cannot approve their own submissions.".into()));
        }

        let prev = doc.payload.stage.clone();
        doc.payload.stage = next_stage.clone();
        doc.payload.reviewer_id = Some(actor_id.clone());
        doc.payload.history.push(SourcingReviewNote {
            actor_id: actor_id.clone(),
            actor_name,
            actor_role,
            from_stage: prev,
            to_stage: next_stage.clone(),
            comment,
            at: Utc::now().to_rfc3339(),
        });
        upsert_json(pool, Table::SourcingReviews, &review_id, 1, &doc.payload)?;

        // Sync collection review_status if linked to a collection
        if doc.payload.entity_type == "collection" {
            if let Some(mut col) = get_json::<ContentCollectionPayload>(pool, Table::ContentCollections, &doc.payload.entity_id)? {
                col.payload.review_status = next_stage.clone();
                upsert_json(pool, Table::ContentCollections, &col.id, 1, &col.payload)?;
            }
        }
        let _ = record_audit_event(
            pool,
            "sourcing_review_transitioned",
            &actor_id,
            &review_id,
            json!({ "next_stage": next_stage }),
        );
        Ok(doc)
    })
}

#[tauri::command]
pub fn list_sourcing_reviews(
    state: State<'_, AppState>,
    stage: Option<String>,
) -> Result<Vec<JsonDocument<SourcingReviewPayload>>, AppError> {
    state.with_pool(|pool| {
        let mut docs = list_json::<SourcingReviewPayload>(pool, Table::SourcingReviews)?;
        if let Some(st) = stage.filter(|s| !s.trim().is_empty()) {
            docs.retain(|d| d.payload.stage == st);
        }
        Ok(docs)
    })
}

// ===========================================================================
// Phase 9: Declarative Form Configs (SB-Forms Pattern)
// ===========================================================================

pub fn default_form_configs() -> Vec<FormConfigPayload> {
    vec![
        FormConfigPayload {
            form_key: "classroom_observation_v1".into(),
            title: "Classroom Observation Rubric Form".into(),
            description: "Structured NEP 2020 & SQAAF classroom walkthrough checklist.".into(),
            module_scope: "eoms_observation".into(),
            is_active: true,
            fields: vec![
                FormFieldConfig {
                    key: "lesson_objective_clarity".into(),
                    label: "Learning objectives clearly displayed & shared".into(),
                    field_type: "rubric_scale".into(),
                    required: true,
                    placeholder: None,
                    help_text: Some("1 = Emerging, 4 = Exemplary".into()),
                    options: vec![],
                    min: Some(1.0),
                    max: Some(4.0),
                    pattern: None,
                    visible_when: None,
                },
                FormFieldConfig {
                    key: "student_engagement".into(),
                    label: "Active learner participation & questioning".into(),
                    field_type: "rating".into(),
                    required: true,
                    placeholder: None,
                    help_text: None,
                    options: vec![],
                    min: Some(1.0),
                    max: Some(5.0),
                    pattern: None,
                    visible_when: None,
                },
                FormFieldConfig {
                    key: "inclusive_support".into(),
                    label: "Differentiation / IEP accommodations observed".into(),
                    field_type: "checkbox".into(),
                    required: false,
                    placeholder: None,
                    help_text: None,
                    options: vec![],
                    min: None,
                    max: None,
                    pattern: None,
                    visible_when: None,
                },
                FormFieldConfig {
                    key: "followup_needed".into(),
                    label: "Coaching follow-up needed?".into(),
                    field_type: "radio".into(),
                    required: true,
                    placeholder: None,
                    help_text: None,
                    options: vec![
                        FormFieldOption { value: "no".into(), label: "No".into() },
                        FormFieldOption { value: "yes".into(), label: "Yes — schedule coaching".into() },
                    ],
                    min: None,
                    max: None,
                    pattern: None,
                    visible_when: None,
                },
                FormFieldConfig {
                    key: "coaching_notes".into(),
                    label: "Actionable coaching notes".into(),
                    field_type: "textarea".into(),
                    required: false,
                    placeholder: Some("Specific pedagogical action items…".into()),
                    help_text: None,
                    options: vec![],
                    min: None,
                    max: None,
                    pattern: None,
                    visible_when: Some(FormVisibleWhen {
                        field: "followup_needed".into(),
                        equals: json!("yes"),
                    }),
                },
            ],
        },
        FormConfigPayload {
            form_key: "parent_pulse_survey_v1".into(),
            title: "Parent & Beneficiary Pulse Survey".into(),
            description: "Quick ISO 21001 Clause 9.1.2 satisfaction check-in.".into(),
            module_scope: "eoms_survey".into(),
            is_active: true,
            fields: vec![
                FormFieldConfig {
                    key: "communication_rating".into(),
                    label: "Clarity of school communication".into(),
                    field_type: "rating".into(),
                    required: true,
                    placeholder: None,
                    help_text: None,
                    options: vec![],
                    min: Some(1.0),
                    max: Some(5.0),
                    pattern: None,
                    visible_when: None,
                },
                FormFieldConfig {
                    key: "safety_comfort".into(),
                    label: "School safety & student well-being".into(),
                    field_type: "rating".into(),
                    required: true,
                    placeholder: None,
                    help_text: None,
                    options: vec![],
                    min: Some(1.0),
                    max: Some(5.0),
                    pattern: None,
                    visible_when: None,
                },
                FormFieldConfig {
                    key: "suggestion".into(),
                    label: "Suggestions for improvement".into(),
                    field_type: "textarea".into(),
                    required: false,
                    placeholder: Some("Share feedback…".into()),
                    help_text: None,
                    options: vec![],
                    min: None,
                    max: None,
                    pattern: None,
                    visible_when: None,
                },
            ],
        },
        FormConfigPayload {
            form_key: "nep_cpd_reflection_v1".into(),
            title: "NEP 2020 CPD Reflection Form".into(),
            description: "Post-workshop reflection for teacher 50-hour CPD logging.".into(),
            module_scope: "cpd_reflection".into(),
            is_active: true,
            fields: vec![
                FormFieldConfig {
                    key: "module_topic".into(),
                    label: "Training / Workshop Topic".into(),
                    field_type: "text".into(),
                    required: true,
                    placeholder: None,
                    help_text: None,
                    options: vec![],
                    min: None,
                    max: None,
                    pattern: None,
                    visible_when: None,
                },
                FormFieldConfig {
                    key: "confidence_gain".into(),
                    label: "Classroom readiness gain".into(),
                    field_type: "rubric_scale".into(),
                    required: true,
                    placeholder: None,
                    help_text: None,
                    options: vec![],
                    min: Some(1.0),
                    max: Some(4.0),
                    pattern: None,
                    visible_when: None,
                },
                FormFieldConfig {
                    key: "implementation_plan".into(),
                    label: "How will you apply this in class next week?".into(),
                    field_type: "textarea".into(),
                    required: true,
                    placeholder: None,
                    help_text: None,
                    options: vec![],
                    min: None,
                    max: None,
                    pattern: None,
                    visible_when: None,
                },
            ],
        },
    ]
}

fn ensure_default_form_configs(pool: &DbPool) -> Result<(), AppError> {
    for cfg in default_form_configs() {
        let id = format!("frm_{}", cfg.form_key);
        if get_json::<FormConfigPayload>(pool, Table::FormConfigs, &id)?.is_none() {
            upsert_json(pool, Table::FormConfigs, &id, 1, &cfg)?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn upsert_form_config(
    state: State<'_, AppState>,
    payload: FormConfigPayload,
) -> Result<JsonDocument<FormConfigPayload>, AppError> {
    let _ = require_permission(&state, Permission::ManageEoms)?;
    let id = format!("frm_{}", payload.form_key);
    state.with_pool(|pool| {
        upsert_json(pool, Table::FormConfigs, &id, 1, &payload)?;
        get_json(pool, Table::FormConfigs, &id)?
            .ok_or_else(|| AppError::Database("Failed to reload form config.".into()))
    })
}

#[tauri::command]
pub fn get_form_config(
    state: State<'_, AppState>,
    form_key: String,
) -> Result<Option<JsonDocument<FormConfigPayload>>, AppError> {
    state.with_pool(|pool| {
        let _ = ensure_default_form_configs(pool);
        let id = format!("frm_{form_key}");
        get_json(pool, Table::FormConfigs, &id)
    })
}

#[tauri::command]
pub fn list_form_configs(
    state: State<'_, AppState>,
    module_scope: Option<String>,
) -> Result<Vec<JsonDocument<FormConfigPayload>>, AppError> {
    state.with_pool(|pool| {
        let _ = ensure_default_form_configs(pool);
        let mut docs = list_json::<FormConfigPayload>(pool, Table::FormConfigs)?;
        if let Some(scope) = module_scope.filter(|s| !s.trim().is_empty()) {
            docs.retain(|d| d.payload.module_scope == scope);
        }
        Ok(docs)
    })
}

// ===========================================================================
// Phase 10: Deterministic Offline Chatbot Flows (UCI Pattern)
// ===========================================================================

pub fn default_chatbot_flows() -> Vec<ChatbotFlowPayload> {
    use crate::domain::sunbird::ChatbotChoice;
    vec![ChatbotFlowPayload {
        flow_key: "mcraft_study_faq_v1".into(),
        title: "MCraft Study & School FAQ Assistant".into(),
        description: "Offline decision-tree helper for DIAL code lookup, quick revision drills, and school FAQs.".into(),
        audience_type: "all".into(),
        is_active: true,
        start_node_id: "welcome".into(),
        nodes: vec![
            ChatbotNode {
                id: "welcome".into(),
                kind: "choice".into(),
                text: "Namaste! How can I help offline right now?".into(),
                choices: vec![
                    ChatbotChoice { label: "Look up a textbook DIAL code".into(), next_node_id: "dial_prompt".into(), value: Some("dial".into()) },
                    ChatbotChoice { label: "Quick Science Revision Check".into(), next_node_id: "sci_q1".into(), value: Some("science".into()) },
                    ChatbotChoice { label: "Attendance & NEP 2020 FAQ".into(), next_node_id: "faq_menu".into(), value: Some("faq".into()) },
                ],
                next_node_id: None,
                correct_option: None,
                explanation: None,
                branch_contains: None,
                branch_false_node_id: None,
            },
            ChatbotNode {
                id: "dial_prompt".into(),
                kind: "dial_lookup".into(),
                text: "Enter the printed DIAL code from your textbook or worksheet (e.g. MC-CB10-SCI-4F9A):".into(),
                choices: vec![],
                next_node_id: Some("welcome".into()),
                correct_option: None,
                explanation: None,
                branch_contains: None,
                branch_false_node_id: None,
            },
            ChatbotNode {
                id: "sci_q1".into(),
                kind: "quiz_question".into(),
                text: "Quick Check (Class 10 Science): What is the SI unit of electrical resistance?".into(),
                choices: vec![
                    ChatbotChoice { label: "Ohm".into(), next_node_id: "welcome".into(), value: Some("Ohm".into()) },
                    ChatbotChoice { label: "Volt".into(), next_node_id: "welcome".into(), value: Some("Volt".into()) },
                    ChatbotChoice { label: "Ampere".into(), next_node_id: "welcome".into(), value: Some("Ampere".into()) },
                ],
                next_node_id: Some("welcome".into()),
                correct_option: Some("Ohm".into()),
                explanation: Some("By Ohm's Law, R = V / I, measured in Ohms (Ω).".into()),
                branch_contains: None,
                branch_false_node_id: None,
            },
            ChatbotNode {
                id: "faq_menu".into(),
                kind: "choice".into(),
                text: "Select a school policy FAQ:".into(),
                choices: vec![
                    ChatbotChoice { label: "Minimum attendance requirement".into(), next_node_id: "faq_att".into(), value: Some("attendance".into()) },
                    ChatbotChoice { label: "NEP 2020 Teacher CPD hours".into(), next_node_id: "faq_cpd".into(), value: Some("cpd".into()) },
                    ChatbotChoice { label: "Back to main menu".into(), next_node_id: "welcome".into(), value: Some("back".into()) },
                ],
                next_node_id: None,
                correct_option: None,
                explanation: None,
                branch_contains: None,
                branch_false_node_id: None,
            },
            ChatbotNode {
                id: "faq_att".into(),
                kind: "message".into(),
                text: "CBSE and most Indian boards require 75% minimum attendance. Condonation requests can be tracked inside Attendance & EOMS.".into(),
                choices: vec![],
                next_node_id: Some("faq_menu".into()),
                correct_option: None,
                explanation: None,
                branch_contains: None,
                branch_false_node_id: None,
            },
            ChatbotNode {
                id: "faq_cpd".into(),
                kind: "message".into(),
                text: "Under NEP 2020, teachers complete 50 hours of Continuous Professional Development (CPD) annually. Completing trackable CPD Course Batches in MCraft auto-logs those hours.".into(),
                choices: vec![],
                next_node_id: Some("faq_menu".into()),
                correct_option: None,
                explanation: None,
                branch_contains: None,
                branch_false_node_id: None,
            },
        ],
    }]
}

pub fn ensure_default_chatbot_flows(pool: &DbPool) -> Result<(), AppError> {
    for flow in default_chatbot_flows() {
        let id = format!("bot_{}", flow.flow_key);
        if get_json::<ChatbotFlowPayload>(pool, Table::ChatbotFlows, &id)?.is_none() {
            upsert_json(pool, Table::ChatbotFlows, &id, 1, &flow)?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn upsert_chatbot_flow(
    state: State<'_, AppState>,
    payload: ChatbotFlowPayload,
) -> Result<JsonDocument<ChatbotFlowPayload>, AppError> {
    let _ = require_permission(&state, Permission::ManageEoms)?;
    let id = format!("bot_{}", payload.flow_key);
    state.with_pool(|pool| {
        upsert_json(pool, Table::ChatbotFlows, &id, 1, &payload)?;
        get_json(pool, Table::ChatbotFlows, &id)?
            .ok_or_else(|| AppError::Database("Failed to reload chatbot flow.".into()))
    })
}

#[tauri::command]
pub fn list_chatbot_flows(state: State<'_, AppState>) -> Result<Vec<JsonDocument<ChatbotFlowPayload>>, AppError> {
    state.with_pool(|pool| {
        let _ = ensure_default_chatbot_flows(pool);
        list_json(pool, Table::ChatbotFlows)
    })
}

#[tauri::command]
pub async fn step_chatbot_flow(
    state: State<'_, AppState>,
    flow_key: String,
    current_node_id: Option<String>,
    user_input: Option<String>,
) -> Result<ChatbotStepResult, AppError> {
    let mut step = state.with_pool(|pool| {
        let _ = ensure_default_chatbot_flows(pool);
        let id = format!("bot_{flow_key}");
        let doc = get_json::<ChatbotFlowPayload>(pool, Table::ChatbotFlows, &id)?
            .ok_or_else(|| AppError::NotFound(format!("Chatbot flow '{flow_key}' not found.")))?;
        Ok(step_flow(
            &doc.payload,
            current_node_id.as_deref(),
            user_input.as_deref(),
        ))
    })?;

    if step.needs_ai_fallback {
        if let Some(q) = user_input.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let settings = crate::commands::lms_v2_cmd::get_ai_settings_lan_core(&state)
                .unwrap_or_default();
            if let Some(ai_reply) =
                crate::engines::ai_gateway::run_bot_fallback_if_enabled(&settings, q).await
            {
                step.feedback = Some(ai_reply);
                step.needs_ai_fallback = false;
            }
        }
    }
    Ok(step)
}
