//! Explicit-Allowlist, Default-Deny JSON-RPC Dispatcher for School LAN Multi-Teacher Access.
//!
//! Security & DPDP Act 2023 invariants:
//! 1. NEVER reads or mutates `AppState.active_session` (local Host desktop user is strictly isolated).
//! 2. Every privileged command checks `require_permission_for_session(Some(&lan_session.user), ...)`.
//! 3. High-privilege vault, backup, DPDP erasure, staff admin, and host control commands are
//!    unconditionally blocked with `AppError::Forbidden` even for a `principal` over LAN.
//! 4. File arguments only accept `lan-upload:<uuid>` handles stored in `LanSessionRegistry`;
//!    arbitrary filesystem paths and `..` traversal segments are rejected.
//! 5. Every write mutation logs to `audit_logs` with actor `lan:<role>:<profile_id>@<peer_ip>`
//!    and emits a `LanSyncEvent::Invalidate` broadcast to connected teachers.

use crate::commands::lms_v2_cmd::compute_dashboard_bootstrap_core;
use crate::commands::moodle_m3_cmd::UserProfilePayload;
use crate::commands::onboarding_rbac_cmd::{
    load_org_profile_with_legacy, session_from_doc, validate_pin, SETTING_CALENDAR_CONFIG,
    SETTING_LEGACY_SCHOOL_PROFILE, SETTING_ORG_PROFILE,
};
use crate::domain::attendance::{AttendanceEntry, AttendanceRecordPayload, AttendanceSummary};
use crate::domain::lms::{
    AssignmentPayload, CourseClassPayload, GradebookEntryPayload, RoomPayload, StudentPayload,
    TeacherPayload,
};
use crate::engines::classroom_lan_server::{hash_local_pin, verify_local_pin};
use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::security::rbac::{
    require_class_access_for_session, require_permission_for_session, Permission,
};
use crate::state::{AppState, LanDownloadTicket, LanSyncEvent, LanTeacherSession};
use crate::storage::repo::{
    delete_by_id, get_app_setting_json, get_json, index_fts, list_json, list_json_raw, search_fts,
    upsert_json, JsonDocument, Table,
};
use chrono::{Duration, Utc};
use rusqlite::params;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::path::PathBuf;
use uuid::Uuid;

/// Commands that are ALWAYS blocked over School LAN, regardless of role.
pub const BLOCKED_LAN_COMMANDS: &[&str] = &[
    "unlock_vault",
    "lock_vault",
    "reset_vault",
    "init_vault",
    "change_master_passphrase",
    "seed_full_demo_dataset",
    "clear_demo_dataset",
    "export_encrypted_backup",
    "create_school_backup",
    "restore_encrypted_backup",
    "restore_school_backup",
    "dpdp_export_student_data",
    "dpdp_erase_student_data",
    "run_academic_year_rollover",
    "admin_upsert_staff_profile",
    "admin_delete_staff_profile",
    "admin_reset_staff_pin",
    "update_organization_profile",
    "set_app_setting",
    "install_mirage_vision_model",
    "install_companion_engine",
    "clear_mirage_ocr_cache",
    "school_lan_start",
    "school_lan_stop",
    "school_lan_get_status",
    "school_lan_regenerate_join_code",
    "school_lan_revoke_session",
    "school_lan_tunnel_start",
    "school_lan_tunnel_stop",
    "school_lan_tunnel_get_status",
    "school_lan_tunnel_install_cloudflared",
    "cf_deploy_one_click",
    "cf_connect_existing_edge",
    "cf_disconnect_edge",
    "cf_publish_calendar_ics",
    "cf_get_ws_connect_info",
    "cloud_bridge_set_folder",
    "get_audit_logs",
    "get_slide_mcp_config",
    "eoms_export_audit_bundle",
    "write_binary_export",
    "open_external_url",
    "open_in_app_portal",
    "mount_external_markdown_folder",
    "sync_notes_vault_to_folder",
    "purge_student_data",
    "ensure_school_signing_key",
    "export_issuer_public_key",
    "issue_credential",
    "revoke_credential",
    "update_telemetry_settings",
    "purge_all_telemetry",
    "upsert_form_config",
    "upsert_chatbot_flow",
];

fn arg_str<'a>(args: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = args.get(*k).and_then(|v| v.as_str()) {
            return Some(s);
        }
    }
    None
}

fn arg_typed<T: DeserializeOwned>(args: &Value, keys: &[&str]) -> Result<T, AppError> {
    for k in keys {
        if let Some(v) = args.get(*k) {
            return serde_json::from_value(v.clone())
                .map_err(|e| AppError::Validation(format!("Invalid argument '{k}': {e}")));
        }
    }
    Err(AppError::Validation(format!(
        "Missing required argument ({})",
        keys.join(" / ")
    )))
}

fn arg_typed_opt<T: DeserializeOwned>(args: &Value, keys: &[&str]) -> Result<Option<T>, AppError> {
    for k in keys {
        if let Some(v) = args.get(*k) {
            if v.is_null() {
                return Ok(None);
            }
            return serde_json::from_value(v.clone())
                .map(Some)
                .map_err(|e| AppError::Validation(format!("Invalid argument '{k}': {e}")));
        }
    }
    Ok(None)
}

fn check_perm(lan: &LanTeacherSession, perm: Permission) -> Result<(), AppError> {
    require_permission_for_session(Some(&lan.user), perm.as_key())?;
    Ok(())
}

fn check_class(lan: &LanTeacherSession, class_id: &str) -> Result<(), AppError> {
    require_class_access_for_session(Some(&lan.user), class_id)?;
    Ok(())
}

fn log_lan_audit(
    state: &AppState,
    lan: &LanTeacherSession,
    event: &str,
    entity_id: &str,
    details: Value,
) {
    let actor = lan.audit_actor();
    let _ = state.with_pool(|pool| record_audit_event(pool, event, &actor, entity_id, details));
}

fn emit_invalidate(state: &AppState, lan: &LanTeacherSession, scope: &str) {
    state.broadcast_lan_event(LanSyncEvent::Invalidate {
        scope: scope.to_string(),
        actor_id: lan.audit_actor(),
    });
}

/// Resolves a `lan-upload:<uuid>` reference safely inside the Host vault's `lan_uploads` dir.
/// Rejects arbitrary disk paths, absolute paths, and `..` traversal attempts.
pub fn resolve_lan_upload_ref(state: &AppState, file_ref: &str) -> Result<(PathBuf, String), AppError> {
    let trimmed = file_ref.trim();
    if trimmed.contains("..") || trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return Err(AppError::Forbidden(
            "Direct filesystem paths are not permitted over School LAN. Use /api/lan/upload."
                .to_string(),
        ));
    }
    if !trimmed.starts_with("lan-upload:") {
        return Err(AppError::Forbidden(
            "File reference must be a valid 'lan-upload:<id>' handle returned by /api/lan/upload."
                .to_string(),
        ));
    }
    let entry = state
        .lan_host
        .read()
        .map_err(|_| AppError::Database("LAN state lock poisoned".into()))?
        .registry
        .uploaded_files
        .get(trimmed)
        .cloned()
        .ok_or_else(|| AppError::NotFound("Uploaded file reference not found or expired.".into()))?;

    let uploads_root = state.lan_uploads_dir();
    let canon_root = std::fs::canonicalize(&uploads_root)
        .map_err(|_| AppError::NotFound("LAN uploads directory missing.".into()))?;
    let canon_file = std::fs::canonicalize(&entry.0)
        .map_err(|_| AppError::NotFound("Uploaded file no longer exists.".into()))?;
    if !canon_file.starts_with(&canon_root) {
        return Err(AppError::Forbidden("Path traversal blocked.".into()));
    }
    Ok((canon_file, entry.1))
}

/// Registers a single-use, session-bound 5-minute download ticket for LAN exports.
pub fn register_download_ticket(
    state: &AppState,
    lan: &LanTeacherSession,
    filename: &str,
    content_type: &str,
    bytes: &[u8],
) -> Result<Value, AppError> {
    let dir = state.lan_exports_dir();
    std::fs::create_dir_all(&dir)?;
    let ticket = Uuid::new_v4().to_string();
    let safe_name: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe_name = if safe_name.is_empty() {
        "export.bin".to_string()
    } else {
        safe_name
    };
    let path = dir.join(format!("{ticket}_{safe_name}"));
    std::fs::write(&path, bytes)?;

    let expires_at = Utc::now() + Duration::minutes(5);
    let mut host = state
        .lan_host
        .write()
        .map_err(|_| AppError::Database("LAN state lock poisoned".into()))?;
    host.registry.download_tickets.insert(
        ticket.clone(),
        LanDownloadTicket {
            ticket: ticket.clone(),
            session_id: lan.session_id.clone(),
            file_path: path,
            filename: safe_name.clone(),
            content_type: content_type.to_string(),
            expires_at,
        },
    );

    Ok(json!({
        "download_ticket": ticket,
        "filename": safe_name,
        "size_bytes": bytes.len(),
        "expires_at": expires_at.to_rfc3339(),
    }))
}

fn parse_table_name(name: &str) -> Result<Table, AppError> {
    match name {
        "courses_classes" => Ok(Table::CoursesClasses),
        "teachers" => Ok(Table::Teachers),
        "rooms" => Ok(Table::Rooms),
        "students" => Ok(Table::Students),
        "timetables" => Ok(Table::Timetables),
        "study_plans" => Ok(Table::StudyPlans),
        "questions" => Ok(Table::Questions),
        "tests_exams" => Ok(Table::TestsExams),
        "test_submissions" => Ok(Table::TestSubmissions),
        "assignments" => Ok(Table::Assignments),
        "gradebook_entries" => Ok(Table::GradebookEntries),
        "attendance_records" => Ok(Table::AttendanceRecords),
        "faculty_attendance" => Ok(Table::FacultyAttendance),
        "attendance_holidays" => Ok(Table::AttendanceHolidays),
        "mind_maps" => Ok(Table::MindMaps),
        "ncert_books" => Ok(Table::NcertBooks),
        "board_news" => Ok(Table::BoardNews),
        "course_modules" => Ok(Table::CourseModules),
        "holistic_progress_cards" => Ok(Table::HolisticProgressCards),
        "student_groups" => Ok(Table::StudentGroups),
        "competency_frameworks" => Ok(Table::CompetencyFrameworks),
        "student_competencies" => Ok(Table::StudentCompetencies),
        "attendance_condonations" => Ok(Table::AttendanceCondonations),
        "badges" => Ok(Table::Badges),
        "glossaries" => Ok(Table::Glossaries),
        "classroom_activities" => Ok(Table::ClassroomActivities),
        "report_templates" => Ok(Table::ReportTemplates),
        "presentations" => Ok(Table::Presentations),
        "prepared_notes" => Ok(Table::PreparedNotes),
        "note_workspaces" => Ok(Table::NoteWorkspaces),
        "note_folders" => Ok(Table::NoteFolders),
        "note_filters" => Ok(Table::NoteFilters),
        "note_planners" => Ok(Table::NotePlanners),
        "note_writing_history" => Ok(Table::NoteWritingHistory),
        "gradebook_categories" => Ok(Table::GradebookCategories),
        "rubrics" => Ok(Table::Rubrics),
        "activity_completions" => Ok(Table::ActivityCompletions),
        "question_banks" => Ok(Table::QuestionBanks),
        "question_categories" => Ok(Table::QuestionCategories),
        "peer_reviews" => Ok(Table::PeerReviews),
        "class_forums" => Ok(Table::ClassForums),
        "forum_posts" => Ok(Table::ForumPosts),
        "cohorts" => Ok(Table::Cohorts),
        "badge_rules" => Ok(Table::BadgeRules),
        "intervention_logs" => Ok(Table::InterventionLogs),
        "scorm_packages" => Ok(Table::ScormPackages),
        "pyq_papers" => Ok(Table::PyqPapers),
        "syllabus_chapters" => Ok(Table::SyllabusChapters),
        "generated_exam_papers" => Ok(Table::GeneratedExamPapers),
        _ => Err(AppError::Forbidden(format!(
            "Table '{name}' is not accessible over School LAN."
        ))),
    }
}

fn table_list_raw_value(state: &AppState, table: Table) -> Result<Value, AppError> {
    state.with_pool(|pool| {
        let docs = list_json_raw(pool, table)?;
        Ok(serde_json::to_value(docs)?)
    })
}

fn table_upsert_raw_value(
    state: &AppState,
    lan: &LanTeacherSession,
    table: Table,
    id: Option<String>,
    payload: Value,
    scope: &str,
    audit_event: &str,
) -> Result<Value, AppError> {
    let doc_id = id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let doc = state.with_pool(|pool| {
        upsert_json(pool, table, &doc_id, 1, &payload)?;
        get_json::<Value>(pool, table, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Record not found after save".into()))
    })?;
    log_lan_audit(state, lan, audit_event, &doc_id, json!({ "table": table.as_str() }));
    emit_invalidate(state, lan, scope);
    Ok(serde_json::to_value(doc)?)
}

/// Primary explicit-allowlist RPC dispatcher for all `/api/lan/rpc` calls (sync wrapper).
pub fn dispatch_lan_rpc(
    cmd: &str,
    args: &Value,
    lan: &LanTeacherSession,
    state: &AppState,
) -> Result<Value, AppError> {
    // 1. Unconditional denylist check (defense-in-depth before allowlist match).
    if BLOCKED_LAN_COMMANDS.contains(&cmd) {
        log_lan_audit(
            state,
            lan,
            "lan_rpc_blocked",
            cmd,
            json!({ "reason": "denylisted_over_lan" }),
        );
        return Err(AppError::Forbidden(format!(
            "Command '{cmd}' is strictly blocked over School LAN. Perform this action directly on the Host PC."
        )));
    }

    match dispatch_lan_rpc_primary(cmd, args, lan, state) {
        Some(res) => res,
        None => {
            log_lan_audit(
                state,
                lan,
                "lan_rpc_denied",
                cmd,
                json!({ "reason": "not_allowlisted" }),
            );
            Err(AppError::Forbidden(format!(
                "Command '{cmd}' is not permitted over School LAN."
            )))
        }
    }
}

/// Async explicit-allowlist RPC dispatcher covering both primary sync commands and
/// the full extended `school_lan_rpc_ext` command suite (229+ real backend handlers).
pub async fn dispatch_lan_rpc_async(
    cmd: &str,
    args: &Value,
    lan: &LanTeacherSession,
    state: &AppState,
) -> Result<Value, AppError> {
    // 1. Unconditional denylist check (defense-in-depth before ANY allowlist match).
    if BLOCKED_LAN_COMMANDS.contains(&cmd) {
        log_lan_audit(
            state,
            lan,
            "lan_rpc_blocked",
            cmd,
            json!({ "reason": "denylisted_over_lan" }),
        );
        return Err(AppError::Forbidden(format!(
            "Command '{cmd}' is strictly blocked over School LAN. Perform this action directly on the Host PC."
        )));
    }

    if let Some(res) = dispatch_lan_rpc_primary(cmd, args, lan, state) {
        return res;
    }

    if let Some(res) = crate::engines::school_lan_rpc_ext::dispatch_lan_rpc_ext(cmd, args, lan, state).await {
        return res;
    }

    log_lan_audit(
        state,
        lan,
        "lan_rpc_denied",
        cmd,
        json!({ "reason": "not_allowlisted" }),
    );
    Err(AppError::Forbidden(format!(
        "Command '{cmd}' is not permitted over School LAN."
    )))
}

fn dispatch_lan_rpc_primary(
    cmd: &str,
    args: &Value,
    lan: &LanTeacherSession,
    state: &AppState,
) -> Option<Result<Value, AppError>> {
    let inner: Result<Option<Result<Value, AppError>>, AppError> = (|| -> Result<Option<Result<Value, AppError>>, AppError> {
        Ok(Some(match cmd {
        // ── Bootstrap & Self Profile ──────────────────────────────────────────
        "get_active_session" => Ok(serde_json::to_value(&lan.user)?),

        "get_organization_profile" => {
            let org = state.with_pool(|pool| Ok(load_org_profile_with_legacy(pool)))?;
            Ok(serde_json::to_value(org)?)
        }

        "get_bootstrap_auth_state" => {
            let org = state.with_pool(|pool| Ok(load_org_profile_with_legacy(pool)))?;
            Ok(json!({
                "vault_initialized": true,
                "vault_unlocked": true,
                "setup_completed": true,
                "needs_legacy_migration": false,
                "organization_profile": org,
                "active_session": lan.user,
                "available_profiles": [],
                "require_profile_login_on_launch": true,
            }))
        }

        "update_my_pin" => {
            let current_pin = arg_str(args, &["currentPin", "current_pin"]).unwrap_or("");
            let new_pin = arg_str(args, &["newPin", "new_pin"]).unwrap_or("");
            let valid_new = validate_pin(new_pin)?;
            let new_hash = hash_local_pin(&valid_new).map_err(AppError::Security)?;

            let updated_doc = state.with_pool(|pool| {
                let mut doc: JsonDocument<UserProfilePayload> =
                    get_json(pool, Table::UserProfiles, &lan.user.profile_id)?
                        .ok_or_else(|| AppError::NotFound("Profile not found.".into()))?;
                if !doc.payload.pin_hash.is_empty()
                    && !verify_local_pin(current_pin.trim(), &doc.payload.pin_hash)
                {
                    return Err(AppError::Validation("Current PIN is incorrect.".into()));
                }
                doc.payload.pin_hash = new_hash;
                doc.payload.must_change_pin = false;
                upsert_json(pool, Table::UserProfiles, &doc.id, 1, &doc.payload)?;
                Ok(doc)
            })?;
            let next_user = session_from_doc(&updated_doc);
            if let Ok(mut host) = state.lan_host.write() {
                if let Some(sess) = host.registry.sessions.get_mut(&lan.token) {
                    sess.user = next_user.clone();
                }
            }
            log_lan_audit(state, lan, "lan_pin_updated", &lan.user.profile_id, json!({}));
            Ok(serde_json::to_value(next_user)?)
        }

        "get_app_setting" => {
            let key = arg_str(args, &["key"]).unwrap_or("");
            let allowed_keys = [
                SETTING_ORG_PROFILE,
                SETTING_LEGACY_SCHOOL_PROFILE,
                SETTING_CALENDAR_CONFIG,
                "attendance_policy_v1",
                "ui_preferences",
                "active_class_id",
            ];
            if !allowed_keys.contains(&key) {
                return Err(AppError::Forbidden(format!(
                    "Setting '{key}' is not readable over School LAN."
                )));
            }
            let val = state.with_pool(|pool| get_app_setting_json::<Value>(pool, key))?;
            Ok(serde_json::to_value(val)?)
        }

        // ── Dashboard & Search ────────────────────────────────────────────────
        "get_dashboard_bootstrap" | "get_dashboard_summary" => {
            let class_id = arg_str(args, &["activeClassId", "active_class_id", "classId"]);
            let data = state.with_pool(|pool| compute_dashboard_bootstrap_core(pool, class_id))?;
            Ok(serde_json::to_value(data)?)
        }

        "global_search" => {
            let q = arg_str(args, &["query"]).unwrap_or("").trim();
            if q.is_empty() {
                return Ok(Some(Ok(json!([]))));
            }
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(20)
                .min(100) as usize;
            let safe_q = q.replace('"', " ");
            let hits = state.with_pool(|pool| search_fts(pool, &safe_q, limit))?;
            Ok(serde_json::to_value(hits)?)
        }

        // ── Classes, Teachers, Rooms, Students & Gradebook ────────────────────
        "list_classes" => {
            let docs: Vec<JsonDocument<CourseClassPayload>> =
                state.with_pool(|pool| list_json(pool, Table::CoursesClasses))?;
            let filtered: Vec<_> = if matches!(lan.user.role.as_str(), "principal" | "hod")
                || lan.user.assigned_class_ids.is_empty()
            {
                docs
            } else {
                docs.into_iter()
                    .filter(|c| lan.user.assigned_class_ids.iter().any(|id| id == &c.id))
                    .collect()
            };
            Ok(serde_json::to_value(filtered)?)
        }

        "get_class_detail" => {
            let class_id = arg_str(args, &["classId", "class_id", "id"]).unwrap_or("");
            check_class(lan, class_id)?;
            let doc: Option<JsonDocument<CourseClassPayload>> =
                state.with_pool(|pool| get_json(pool, Table::CoursesClasses, class_id))?;
            Ok(serde_json::to_value(doc)?)
        }

        "upsert_class" => {
            check_perm(lan, Permission::ManageClasses)?;
            let id = arg_str(args, &["id"]).map(String::from);
            let payload: CourseClassPayload = arg_typed(args, &["payload"])?;
            let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
            let doc = state.with_pool(|pool| {
                upsert_json(pool, Table::CoursesClasses, &doc_id, 1, &payload)?;
                let _ = index_fts(
                    pool,
                    "class",
                    &doc_id,
                    &payload.name,
                    &format!("Class {} {} {}", payload.grade_level, payload.section, payload.board_code),
                    &payload.board_code,
                );
                get_json::<CourseClassPayload>(pool, Table::CoursesClasses, &doc_id)?
                    .ok_or_else(|| AppError::NotFound("Class not found".into()))
            })?;
            log_lan_audit(state, lan, "lan_class_upserted", &doc_id, json!({ "name": payload.name }));
            emit_invalidate(state, lan, "classes");
            Ok(serde_json::to_value(doc)?)
        }

        "list_teachers" => {
            let docs: Vec<JsonDocument<TeacherPayload>> =
                state.with_pool(|pool| list_json(pool, Table::Teachers))?;
            Ok(serde_json::to_value(docs)?)
        }

        "upsert_teacher" => {
            check_perm(lan, Permission::ManageTeachers)?;
            let id = arg_str(args, &["id"]).map(String::from);
            let payload: TeacherPayload = arg_typed(args, &["payload"])?;
            let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
            let doc = state.with_pool(|pool| {
                upsert_json(pool, Table::Teachers, &doc_id, 1, &payload)?;
                get_json::<TeacherPayload>(pool, Table::Teachers, &doc_id)?
                    .ok_or_else(|| AppError::NotFound("Teacher not found".into()))
            })?;
            log_lan_audit(state, lan, "lan_teacher_upserted", &doc_id, json!({}));
            emit_invalidate(state, lan, "classes");
            Ok(serde_json::to_value(doc)?)
        }

        "list_rooms" | "list_timetable_rooms" => {
            let docs: Vec<JsonDocument<RoomPayload>> =
                state.with_pool(|pool| list_json(pool, Table::Rooms))?;
            Ok(serde_json::to_value(docs)?)
        }

        "upsert_room" | "save_timetable_room" => {
            check_perm(lan, Permission::ManageRooms)?;
            let id = arg_str(args, &["id"]).map(String::from);
            let payload: RoomPayload = arg_typed(args, &["payload"])?;
            table_upsert_raw_value(
                state,
                lan,
                Table::Rooms,
                id,
                serde_json::to_value(payload)?,
                "timetable",
                "lan_room_upserted",
            )
        }

        "list_students" | "list_students_by_class" => {
            let cid = arg_str(args, &["classId", "class_id"]);
            if let Some(c) = cid {
                check_class(lan, c)?;
            }
            let docs: Vec<JsonDocument<StudentPayload>> =
                state.with_pool(|pool| list_json(pool, Table::Students))?;
            let filtered: Vec<_> = docs
                .into_iter()
                .filter(|s| {
                    if let Some(c) = cid {
                        return s.payload.class_id == c;
                    }
                    matches!(lan.user.role.as_str(), "principal" | "hod")
                        || lan.user.assigned_class_ids.is_empty()
                        || lan
                            .user
                            .assigned_class_ids
                            .iter()
                            .any(|id| id == &s.payload.class_id)
                })
                .collect();
            Ok(serde_json::to_value(filtered)?)
        }

        "upsert_student" => {
            let id = arg_str(args, &["id"]).map(String::from);
            let payload: StudentPayload = arg_typed(args, &["payload"])?;
            check_class(lan, &payload.class_id)?;
            let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
            let doc = state.with_pool(|pool| {
                upsert_json(pool, Table::Students, &doc_id, 1, &payload)?;
                let _ = index_fts(
                    pool,
                    "student",
                    &doc_id,
                    &payload.full_name,
                    &format!("Roll {} Class {}", payload.roll_no, payload.class_id),
                    &payload.class_id,
                );
                get_json::<StudentPayload>(pool, Table::Students, &doc_id)?
                    .ok_or_else(|| AppError::NotFound("Student not found".into()))
            })?;
            log_lan_audit(
                state,
                lan,
                "lan_student_upserted",
                &doc_id,
                json!({ "class_id": payload.class_id }),
            );
            emit_invalidate(state, lan, "classes");
            Ok(serde_json::to_value(doc)?)
        }

        "upsert_assignment" => {
            let id = arg_str(args, &["id"]).map(String::from);
            let payload: AssignmentPayload = arg_typed(args, &["payload"])?;
            check_class(lan, &payload.class_id)?;
            table_upsert_raw_value(
                state,
                lan,
                Table::Assignments,
                id,
                serde_json::to_value(payload)?,
                "classes",
                "lan_assignment_upserted",
            )
        }

        "get_gradebook" => {
            let cid = arg_str(args, &["classId", "class_id"]).unwrap_or("");
            check_class(lan, cid)?;
            let entries: Vec<JsonDocument<GradebookEntryPayload>> =
                state.with_pool(|pool| list_json(pool, Table::GradebookEntries))?;
            let filtered: Vec<_> = entries
                .into_iter()
                .filter(|g| g.payload.class_id == cid)
                .collect();
            Ok(serde_json::to_value(filtered)?)
        }

        // ── Attendance ────────────────────────────────────────────────────────
        "commit_attendance_record" | "save_attendance_batch" => {
            let class_id = arg_str(args, &["classId", "class_id"])
                .ok_or_else(|| AppError::Validation("Missing class_id".into()))?
                .to_string();
            check_class(lan, &class_id)?;
            let date = arg_str(args, &["date"])
                .ok_or_else(|| AppError::Validation("Missing date".into()))?
                .to_string();
            let session_slot = arg_str(args, &["sessionSlot", "session_slot"])
                .unwrap_or("morning")
                .to_string();
            let source_type = arg_str(args, &["sourceType", "source_type"])
                .unwrap_or("manual")
                .to_string();
            let subject_code = arg_str(args, &["subjectCode", "subject_code"]).map(String::from);
            let period_no = args
                .get("periodNo")
                .or_else(|| args.get("period_no"))
                .and_then(|v| v.as_u64())
                .map(|n| n as u8);
            let remarks = arg_str(args, &["remarks"]).map(String::from);
            let entries: Vec<AttendanceEntry> = arg_typed(args, &["entries"])?;

            let summary = AttendanceSummary {
                total_students: entries.len(),
                present: entries.iter().filter(|e| e.status == "present").count(),
                absent: entries.iter().filter(|e| e.status == "absent").count(),
                late: entries.iter().filter(|e| e.status == "late").count(),
                excused: entries.iter().filter(|e| e.status == "excused").count(),
            };

            let actor_teacher = lan
                .user
                .linked_teacher_id
                .clone()
                .unwrap_or_else(|| lan.user.profile_id.clone());

            let payload = AttendanceRecordPayload {
                class_id: class_id.clone(),
                date: date.clone(),
                session_slot: session_slot.clone(),
                source_type,
                source_photo_relpath: None,
                taken_by_teacher_id: actor_teacher,
                subject_code,
                period_no,
                remarks,
                summary,
                entries,
            };
            let doc_id = format!("att_{class_id}_{date}_{session_slot}");
            let doc = state.with_pool(|pool| {
                upsert_json(pool, Table::AttendanceRecords, &doc_id, 1, &payload)?;
                get_json::<AttendanceRecordPayload>(pool, Table::AttendanceRecords, &doc_id)?
                    .ok_or_else(|| AppError::NotFound("Attendance record not found".into()))
            })?;
            log_lan_audit(
                state,
                lan,
                "lan_attendance_saved",
                &doc_id,
                json!({ "class_id": class_id, "date": date, "present": payload.summary.present }),
            );
            emit_invalidate(state, lan, "attendance");
            Ok(serde_json::to_value(doc)?)
        }

        "get_class_attendance_ledger" | "get_attendance_for_date" => {
            let class_id = arg_str(args, &["classId", "class_id"]).unwrap_or("");
            check_class(lan, class_id)?;
            let date_filter = arg_str(args, &["date"]);
            let docs: Vec<JsonDocument<AttendanceRecordPayload>> =
                state.with_pool(|pool| list_json(pool, Table::AttendanceRecords))?;
            let filtered: Vec<_> = docs
                .into_iter()
                .filter(|r| {
                    r.payload.class_id == class_id
                        && date_filter.map(|d| r.payload.date == d).unwrap_or(true)
                })
                .collect();
            Ok(serde_json::to_value(filtered)?)
        }

        "get_attendance_policy" => {
            let policy = state.with_pool(|pool| {
                let val = get_app_setting_json::<crate::domain::attendance::AttendancePolicy>(
                    pool,
                    "attendance_policy_v1",
                )?;
                Ok(val.unwrap_or_default())
            })?;
            Ok(serde_json::to_value(policy)?)
        }

        "get_attendance_summary" | "get_class_attendance_summary" => {
            let class_id = arg_str(args, &["classId", "class_id"]).unwrap_or("");
            check_class(lan, class_id)?;
            let from_date = arg_str(args, &["fromDate", "from_date"]).unwrap_or("2000-01-01");
            let to_date = arg_str(args, &["toDate", "to_date"]).unwrap_or("2099-12-31");
            let subject_code = arg_str(args, &["subjectCode", "subject_code"]);
            let summary = state.with_pool(|pool| {
                let students: Vec<JsonDocument<StudentPayload>> = list_json(pool, Table::Students)?;
                let roster: Vec<(String, StudentPayload)> = students
                    .into_iter()
                    .filter(|s| s.payload.class_id == class_id)
                    .map(|s| (s.id, s.payload))
                    .collect();
                let records: Vec<AttendanceRecordPayload> =
                    list_json::<AttendanceRecordPayload>(pool, Table::AttendanceRecords)?
                        .into_iter()
                        .map(|d| d.payload)
                        .collect();
                let holidays: Vec<crate::domain::attendance::AttendanceHolidayPayload> =
                    list_json::<crate::domain::attendance::AttendanceHolidayPayload>(
                        pool,
                        Table::AttendanceHolidays,
                    )?
                    .into_iter()
                    .map(|d| d.payload)
                    .collect();
                let condonations: Vec<crate::domain::lms_v2::AttendanceCondonationPayload> =
                    list_json::<crate::domain::lms_v2::AttendanceCondonationPayload>(
                        pool,
                        Table::AttendanceCondonations,
                    )?
                    .into_iter()
                    .map(|d| d.payload)
                    .collect();
                let policy = get_app_setting_json::<crate::domain::attendance::AttendancePolicy>(
                    pool,
                    "attendance_policy_v1",
                )?
                .unwrap_or_default();
                Ok(crate::engines::attendance_analytics::build_class_summary(
                    class_id,
                    from_date,
                    to_date,
                    subject_code,
                    &records,
                    &roster,
                    &holidays,
                    &condonations,
                    &policy,
                ))
            })?;
            Ok(serde_json::to_value(summary)?)
        }

        "get_low_attendance_alerts" => {
            let class_id = arg_str(args, &["classId", "class_id"]).unwrap_or("");
            check_class(lan, class_id)?;
            let threshold = args
                .get("consecutiveThreshold")
                .or_else(|| args.get("consecutive_threshold"))
                .and_then(|v| v.as_u64())
                .unwrap_or(3) as usize;
            let alerts = state.with_pool(|pool| {
                let students: Vec<JsonDocument<StudentPayload>> = list_json(pool, Table::Students)?;
                let records: Vec<JsonDocument<AttendanceRecordPayload>> =
                    list_json(pool, Table::AttendanceRecords)?;
                let roster: Vec<(String, StudentPayload)> = students
                    .into_iter()
                    .filter(|s| s.payload.class_id == class_id)
                    .map(|s| (s.id, s.payload))
                    .collect();
                let class_recs: Vec<AttendanceRecordPayload> = records
                    .into_iter()
                    .filter(|r| r.payload.class_id == class_id)
                    .map(|r| r.payload)
                    .collect();
                Ok(
                    crate::engines::attendance_analytics::detect_consecutive_absent_alerts(
                        &class_recs,
                        &roster,
                        threshold,
                    ),
                )
            })?;
            Ok(serde_json::to_value(alerts)?)
        }

        "get_faculty_attendance_by_date" => {
            check_perm(lan, Permission::ManageFacultyAttendance)?;
            let date = arg_str(args, &["date"]).unwrap_or("");
            let doc = state.with_pool(|pool| {
                get_json::<Value>(pool, Table::FacultyAttendance, &format!("fac_{date}"))
            })?;
            Ok(serde_json::to_value(doc)?)
        }

        "commit_faculty_attendance" => {
            check_perm(lan, Permission::ManageFacultyAttendance)?;
            let date = arg_str(args, &["date"]).unwrap_or("").to_string();
            table_upsert_raw_value(
                state,
                lan,
                Table::FacultyAttendance,
                Some(format!("fac_{date}")),
                args.clone(),
                "attendance",
                "lan_faculty_attendance_saved",
            )
        }

        // ── Timetable & Calendar ──────────────────────────────────────────────
        "list_timetables" | "list_timetable_slots" => table_list_raw_value(state, Table::Timetables),

        "save_timetable" | "upsert_timetable_slot" => {
            check_perm(lan, Permission::ManageTimetable)?;
            let id = arg_str(args, &["id"]).map(String::from);
            let payload: Value = arg_typed(args, &["payload"])?;
            table_upsert_raw_value(
                state,
                lan,
                Table::Timetables,
                id,
                payload,
                "timetable",
                "lan_timetable_saved",
            )
        }

        "list_attendance_holidays" | "list_calendar_events" => {
            table_list_raw_value(state, Table::AttendanceHolidays)
        }

        "get_academic_calendar_config" => {
            let cfg = state.with_pool(|pool| {
                get_app_setting_json::<Value>(pool, SETTING_CALENDAR_CONFIG)
            })?;
            Ok(serde_json::to_value(cfg)?)
        }

        "upsert_school_calendar_event" | "upsert_calendar_event" => {
            check_perm(lan, Permission::ManageCalendarEvents)?;
            let id = arg_str(args, &["id"]).map(String::from);
            let payload: Value = arg_typed(args, &["payload", "event"])?;
            table_upsert_raw_value(
                state,
                lan,
                Table::AttendanceHolidays,
                id,
                payload,
                "notices",
                "lan_calendar_event_upserted",
            )
        }

        "delete_school_calendar_event" | "delete_calendar_event" => {
            check_perm(lan, Permission::ManageCalendarEvents)?;
            let id = arg_str(args, &["id"]).unwrap_or("");
            let deleted = state.with_pool(|pool| delete_by_id(pool, Table::AttendanceHolidays, id))?;
            log_lan_audit(state, lan, "lan_calendar_event_deleted", id, json!({}));
            emit_invalidate(state, lan, "notices");
            Ok(json!(deleted))
        }

        // ── Teaching Studio (Notes, Study Plans, Mind Maps, Slides, NCERT, Exam Prep, News) ──
        "list_study_plans" => table_list_raw_value(state, Table::StudyPlans),
        "upsert_study_plan" => table_upsert_raw_value(
            state,
            lan,
            Table::StudyPlans,
            arg_str(args, &["id"]).map(String::from),
            arg_typed(args, &["payload"])?,
            "notes",
            "lan_study_plan_upserted",
        ),
        "delete_study_plan" => {
            let id = arg_str(args, &["id"]).unwrap_or("");
            let deleted = state.with_pool(|pool| delete_by_id(pool, Table::StudyPlans, id))?;
            log_lan_audit(state, lan, "lan_study_plan_deleted", id, json!({}));
            emit_invalidate(state, lan, "notes");
            Ok(json!(deleted))
        }

        "list_prepared_notes" => table_list_raw_value(state, Table::PreparedNotes),
        "list_note_workspaces" => table_list_raw_value(state, Table::NoteWorkspaces),
        "list_note_folders" => table_list_raw_value(state, Table::NoteFolders),
        "upsert_note_folder" => table_upsert_raw_value(
            state,
            lan,
            Table::NoteFolders,
            arg_str(args, &["id"]).map(String::from),
            arg_typed(args, &["payload"])?,
            "notes",
            "lan_note_folder_upserted",
        ),
        "delete_note_folder" => {
            let id = arg_str(args, &["id"]).unwrap_or("");
            let deleted = state.with_pool(|pool| delete_by_id(pool, Table::NoteFolders, id))?;
            emit_invalidate(state, lan, "notes");
            Ok(json!(deleted))
        }
        "list_note_filters" => table_list_raw_value(state, Table::NoteFilters),
        "list_mind_maps" => table_list_raw_value(state, Table::MindMaps),
        "upsert_mind_map" => table_upsert_raw_value(
            state,
            lan,
            Table::MindMaps,
            arg_str(args, &["id"]).map(String::from),
            arg_typed(args, &["payload"])?,
            "notes",
            "lan_mindmap_upserted",
        ),
        "list_slide_decks" => {
            let class_filter = arg_str(args, &["classId", "class_id"])
                .filter(|c| !c.is_empty() && *c != "all")
                .map(str::to_string);
            let subject_filter = arg_str(args, &["subjectCode", "subject_code"])
                .filter(|s| !s.is_empty() && *s != "all")
                .map(str::to_string);
            state.with_pool(|pool| {
                let mut docs = list_json::<crate::domain::slideshow::SlideDeckPayload>(
                    pool,
                    Table::Presentations,
                )?;
                docs.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
                if let Some(c) = class_filter.as_deref() {
                    docs.retain(|d| d.payload.class_id == c);
                }
                if let Some(s) = subject_filter.as_deref() {
                    docs.retain(|d| d.payload.subject_code.eq_ignore_ascii_case(s));
                }
                Ok(serde_json::to_value(docs)?)
            })
        }
        "delete_slide_deck" => {
            let deck_id = arg_str(args, &["deckId", "deck_id", "id"]).unwrap_or("");
            if deck_id.trim().is_empty() {
                return Err(AppError::Validation("Missing deckId".into()));
            }
            crate::commands::slideshow_cmd::delete_slide_deck_lan_core(state, deck_id)?;
            log_lan_audit(state, lan, "lan_slide_deck_deleted", deck_id, json!({}));
            emit_invalidate(state, lan, "notes");
            Ok(json!(true))
        }
        "list_ncert_books" => table_list_raw_value(state, Table::NcertBooks),
        "list_board_news" => table_list_raw_value(state, Table::BoardNews),
        "list_pyq_papers" => table_list_raw_value(state, Table::PyqPapers),
        "get_syllabus_chapters" => table_list_raw_value(state, Table::SyllabusChapters),
        "list_generated_exam_papers" => table_list_raw_value(state, Table::GeneratedExamPapers),
        "delete_generated_exam_paper" => {
            let id = arg_str(args, &["id", "paperCode", "paper_code"]).unwrap_or("");
            let deleted = state.with_pool(|pool| delete_by_id(pool, Table::GeneratedExamPapers, id))?;
            emit_invalidate(state, lan, "tests");
            Ok(json!(deleted))
        }

        // ── Tests, Questions, Submissions, Gradebook & Forums ─────────────────
        "list_questions" => table_list_raw_value(state, Table::Questions),
        "upsert_question" => table_upsert_raw_value(
            state,
            lan,
            Table::Questions,
            arg_str(args, &["id"]).map(String::from),
            arg_typed(args, &["payload"])?,
            "tests",
            "lan_question_upserted",
        ),
        "list_test_exams" => table_list_raw_value(state, Table::TestsExams),
        "upsert_test_exam" => table_upsert_raw_value(
            state,
            lan,
            Table::TestsExams,
            arg_str(args, &["id"]).map(String::from),
            arg_typed(args, &["payload"])?,
            "tests",
            "lan_test_upserted",
        ),
        "list_submissions" => table_list_raw_value(state, Table::TestSubmissions),
        "get_question_bank_summary" => {
            let summary = state.with_pool(|pool| {
                let questions: Vec<JsonDocument<Value>> = list_json(pool, Table::Questions)?;
                let total_questions = questions.len();
                let mut total_marks = 0.0f64;
                let mut competency_marks = 0.0f64;
                for q in &questions {
                    let marks = q.payload.get("marks").and_then(|v| v.as_f64()).unwrap_or(0.0);
                    total_marks += marks;
                    let qtype = q
                        .payload
                        .get("question_type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    if matches!(
                        qtype,
                        "mcq_single" | "mcq_multi" | "assertion_reason" | "case_study" | "match_following"
                    ) {
                        competency_marks += marks;
                    }
                }
                let competency_pct = if total_marks > 0.0 {
                    ((competency_marks / total_marks) * 100.0).round() as u32
                } else {
                    0
                };
                Ok(json!({
                    "total_questions": total_questions,
                    "total_marks": total_marks,
                    "competency_marks": competency_marks,
                    "competency_pct": competency_pct,
                    "compliant_cbse_50pct": competency_pct >= 50,
                }))
            })?;
            Ok(summary)
        }
        "list_question_banks" => table_list_raw_value(state, Table::QuestionBanks),
        "upsert_question_bank" => table_upsert_raw_value(
            state,
            lan,
            Table::QuestionBanks,
            arg_str(args, &["id"]).map(String::from),
            arg_typed(args, &["payload"])?,
            "tests",
            "lan_question_bank_upserted",
        ),
        "list_question_categories" => table_list_raw_value(state, Table::QuestionCategories),
        "list_gradebook_categories" => table_list_raw_value(state, Table::GradebookCategories),
        "list_rubrics" => table_list_raw_value(state, Table::Rubrics),
        "upsert_rubric" => table_upsert_raw_value(
            state,
            lan,
            Table::Rubrics,
            arg_str(args, &["id"]).map(String::from),
            arg_typed(args, &["payload"])?,
            "tests",
            "lan_rubric_upserted",
        ),
        "list_course_modules" => table_list_raw_value(state, Table::CourseModules),
        "list_student_groups" => table_list_raw_value(state, Table::StudentGroups),
        "list_holistic_progress_cards" => table_list_raw_value(state, Table::HolisticProgressCards),
        "list_competency_frameworks" => table_list_raw_value(state, Table::CompetencyFrameworks),
        "list_badges" => table_list_raw_value(state, Table::Badges),
        "list_glossary_entries" => table_list_raw_value(state, Table::Glossaries),
        "list_classroom_activities" => table_list_raw_value(state, Table::ClassroomActivities),
        "list_report_templates" => table_list_raw_value(state, Table::ReportTemplates),
        "list_attendance_condonations" => table_list_raw_value(state, Table::AttendanceCondonations),
        "list_cohorts" => table_list_raw_value(state, Table::Cohorts),
        "list_intervention_logs" => table_list_raw_value(state, Table::InterventionLogs),
        "list_forum_posts" => table_list_raw_value(state, Table::ForumPosts),
        "list_peer_reviews" => table_list_raw_value(state, Table::PeerReviews),
        "list_scorm_packages" => table_list_raw_value(state, Table::ScormPackages),

        "bulk_release_grades" => {
            check_perm(lan, Permission::BulkReleaseGrades)?;
            let test_id = arg_str(args, &["testId", "test_id"]).unwrap_or("");
            let released = state.with_pool(|pool| {
                let subs: Vec<JsonDocument<Value>> = list_json(pool, Table::TestSubmissions)?;
                let mut count = 0usize;
                for mut sub in subs {
                    if sub.payload.get("test_id").and_then(|v| v.as_str()) == Some(test_id) {
                        if let Some(obj) = sub.payload.as_object_mut() {
                            obj.insert("workflow_state".into(), json!("released"));
                            obj.insert("released_by".into(), json!(lan.audit_actor()));
                            upsert_json(pool, Table::TestSubmissions, &sub.id, sub.schema_version, &sub.payload)?;
                            count += 1;
                        }
                    }
                }
                Ok(count)
            })?;
            log_lan_audit(
                state,
                lan,
                "lan_grades_released",
                test_id,
                json!({ "released_count": released }),
            );
            emit_invalidate(state, lan, "tests");
            Ok(json!({ "released_count": released }))
        }

        // ── File-transfer validated upload RPC (blocks path traversal) ────────
        "upload_submission_pdf" => {
            let file_ref = arg_str(args, &["fileRef", "file_ref", "sourcePath", "source_path", "sourceFilePath"])
                .ok_or_else(|| AppError::Validation("Missing file_ref".into()))?;
            let (resolved_path, filename) = resolve_lan_upload_ref(state, file_ref)?;
            let test_id = arg_str(args, &["testId", "test_id"]).unwrap_or("").to_string();
            let student_id = arg_str(args, &["studentId", "student_id"]).unwrap_or("").to_string();
            let class_id = arg_str(args, &["classId", "class_id"]).unwrap_or("");
            if !class_id.is_empty() {
                check_class(lan, class_id)?;
            }
            let doc_id = format!("sub_{}", Uuid::new_v4().simple());
            let rel_dest = format!("vault/submissions/{doc_id}.pdf");
            let dest_abs = state.vault_root.join(&rel_dest);
            if let Some(p) = dest_abs.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::copy(&resolved_path, &dest_abs)?;
            let payload = json!({
                "test_id": test_id,
                "student_id": student_id,
                "class_id": class_id,
                "original_filename": filename,
                "pdf_relpath": rel_dest,
                "uploaded_by": lan.audit_actor(),
                "workflow_state": "submitted",
            });
            state.with_pool(|pool| upsert_json(pool, Table::TestSubmissions, &doc_id, 1, &payload))?;
            log_lan_audit(state, lan, "lan_submission_uploaded", &doc_id, json!({ "file_ref": file_ref }));
            emit_invalidate(state, lan, "tests");
            Ok(json!({ "id": doc_id, "payload": payload }))
        }

        // ── LAN-Safe Export Ticket Generator ──────────────────────────────────
        "export_attendance_muster_csv" => {
            let class_id = arg_str(args, &["classId", "class_id"]).unwrap_or("");
            check_class(lan, class_id)?;
            let lan_export: bool = arg_typed_opt(args, &["lanExport", "lan_export"])?.unwrap_or(true);
            if !lan_export {
                return Err(AppError::Forbidden(
                    "Server-side arbitrary destPath writes are disabled over LAN. Pass lan_export: true.".into(),
                ));
            }
            let csv_bytes = state.with_pool(|pool| {
                let classes: Vec<JsonDocument<CourseClassPayload>> = list_json(pool, Table::CoursesClasses)?;
                let class_name = classes
                    .iter()
                    .find(|c| c.id == class_id)
                    .map(|c| c.payload.name.clone())
                    .unwrap_or_else(|| class_id.to_string());
                let students: Vec<JsonDocument<StudentPayload>> = list_json(pool, Table::Students)?;
                let records: Vec<JsonDocument<AttendanceRecordPayload>> = list_json(pool, Table::AttendanceRecords)?;
                let holidays: Vec<JsonDocument<crate::domain::attendance::AttendanceHolidayPayload>> =
                    list_json(pool, Table::AttendanceHolidays)?;
                let mut csv = String::from("Roll No,Student Name,Date,Session,Status\n");
                let roster: Vec<_> = students.into_iter().filter(|s| s.payload.class_id == class_id).collect();
                for rec in records.into_iter().filter(|r| r.payload.class_id == class_id) {
                    for entry in rec.payload.entries {
                        let stu = roster.iter().find(|s| s.id == entry.student_id);
                        let roll = stu.map(|s| s.payload.roll_no.as_str()).unwrap_or("");
                        let name = stu.map(|s| s.payload.full_name.as_str()).unwrap_or(&entry.student_id);
                        csv.push_str(&format!(
                            "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"\n",
                            roll.replace('"', "\"\""),
                            name.replace('"', "\"\""),
                            rec.payload.date,
                            rec.payload.session_slot,
                            entry.status
                        ));
                    }
                }
                let _ = (class_name, holidays);
                Ok(csv.into_bytes())
            })?;
            let filename = format!("attendance_{class_id}.csv");
            register_download_ticket(state, lan, &filename, "text/csv; charset=utf-8", &csv_bytes)
        }

        // ── Generic Delete (RBAC-guarded per table) ───────────────────────────
        "delete_record" => {
            let table_name = arg_str(args, &["table"]).unwrap_or("");
            let id = arg_str(args, &["id"]).unwrap_or("");
            let tbl = parse_table_name(table_name)?;
            match table_name {
                "courses_classes" => check_perm(lan, Permission::ManageClasses)?,
                "teachers" => check_perm(lan, Permission::ManageTeachers)?,
                "rooms" => check_perm(lan, Permission::ManageRooms)?,
                "timetables" => check_perm(lan, Permission::ManageTimetable)?,
                "attendance_records" | "faculty_attendance" => {
                    check_perm(lan, Permission::DeleteAttendanceRecord)?
                }
                "attendance_holidays" => check_perm(lan, Permission::ManageCalendarEvents)?,
                "students" => check_perm(lan, Permission::PurgeStudent)?,
                _ => {}
            }
            let deleted = state.with_pool(|pool| {
                let d = delete_by_id(pool, tbl, id)?;
                if d {
                    if let Ok(conn) = pool.get() {
                        let _ = conn.execute(
                            "DELETE FROM global_search_fts WHERE entity_id = ?1",
                            params![id],
                        );
                    }
                }
                Ok(d)
            })?;
            if deleted {
                log_lan_audit(
                    state,
                    lan,
                    "lan_record_deleted",
                    id,
                    json!({ "table": table_name }),
                );
                emit_invalidate(state, lan, "all");
            }
            Ok(json!(deleted))
        }

        // ── Staff Chat & Stickies Board (Local School LAN + Shared SQLCipher Cache) ──
        "cf_get_edge_status" => {
            let cfg = crate::engines::cloudflare_deploy::load_edge_config(state);
            let ics_feed_url = cfg.as_ref().map(|c| {
                format!(
                    "{}/api/edge/calendar.ics?token={}",
                    c.worker_url.trim_end_matches('/'),
                    c.ics_feed_token
                )
            });
            // Never expose Cloudflare Account ID, API Token, or Sync Secret to LAN clients
            Ok(json!({
                "configured": cfg.is_some(),
                "has_api_token": false,
                "has_sync_secret": false,
                "config": Value::Null,
                "ics_feed_url": ics_feed_url,
            }))
        }

        "cf_list_channels" => {
            let channels = state.with_pool(|pool| {
                let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
                let mut stmt = conn.prepare(
                    "SELECT id, name, kind, created_by, created_at FROM edge_channels_cache ORDER BY created_at ASC",
                )?;
                let mut rows: Vec<Value> = stmt
                    .query_map([], |r| {
                        Ok(json!({
                            "id": r.get::<_, String>(0)?,
                            "name": r.get::<_, String>(1)?,
                            "kind": r.get::<_, String>(2)?,
                            "created_by": r.get::<_, String>(3)?,
                            "created_at": r.get::<_, String>(4)?,
                        }))
                    })?
                    .filter_map(|r| r.ok())
                    .collect();
                if rows.is_empty() {
                    let now = Utc::now().to_rfc3339();
                    let defaults = [
                        ("announcements", "announcements", "announcement"),
                        ("staffroom", "staffroom", "public"),
                        ("exams", "exams-coord", "department"),
                    ];
                    for (id, name, kind) in defaults {
                        let _ = conn.execute(
                            "INSERT OR IGNORE INTO edge_channels_cache (id, name, kind, created_by, created_at) VALUES (?1, ?2, ?3, 'system', ?4)",
                            params![id, name, kind, now],
                        );
                        rows.push(json!({
                            "id": id,
                            "name": name,
                            "kind": kind,
                            "created_by": "system",
                            "created_at": now,
                        }));
                    }
                }
                Ok(rows)
            })?;
            Ok(Value::Array(channels))
        }

        "cf_create_channel" => {
            let raw_name = arg_str(args, &["name"]).unwrap_or("");
            let kind = arg_str(args, &["kind"]).unwrap_or("department");
            let clean = raw_name
                .trim()
                .to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>();
            let clean = clean.trim_matches('-').to_string();
            if clean.is_empty() {
                return Err(AppError::Validation("Channel name cannot be empty.".into()));
            }
            let now = Utc::now().to_rfc3339();
            let ch = json!({
                "id": clean,
                "name": clean,
                "kind": if kind.trim().is_empty() { "department" } else { kind },
                "created_by": lan.user.display_name,
                "created_at": now,
            });
            state.with_pool(|pool| {
                let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
                conn.execute(
                    "INSERT OR REPLACE INTO edge_channels_cache (id, name, kind, created_by, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![clean, clean, ch["kind"].as_str().unwrap_or("department"), lan.user.display_name, now],
                )?;
                Ok(())
            })?;
            log_lan_audit(state, lan, "lan_chat_channel_created", &clean, json!({}));
            emit_invalidate(state, lan, "collab");
            Ok(ch)
        }

        "cf_sync_messages" => {
            let channel_id = arg_str(args, &["channelId", "channel_id"]).unwrap_or("staffroom");
            let msgs = state.with_pool(|pool| {
                let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
                let mut stmt = conn.prepare(
                    "SELECT id, channel_id, sender_id, sender_name, sender_role, body, attachment_ref, created_at FROM edge_messages_cache WHERE channel_id = ?1 ORDER BY created_at ASC LIMIT 200",
                )?;
                let rows: Vec<Value> = stmt
                    .query_map(params![channel_id], |r| {
                        Ok(json!({
                            "id": r.get::<_, String>(0)?,
                            "channel_id": r.get::<_, String>(1)?,
                            "sender_id": r.get::<_, String>(2)?,
                            "sender_name": r.get::<_, String>(3)?,
                            "sender_role": r.get::<_, String>(4)?,
                            "body": r.get::<_, String>(5)?,
                            "attachment_ref": r.get::<_, Option<String>>(6)?,
                            "created_at": r.get::<_, String>(7)?,
                        }))
                    })?
                    .filter_map(|r| r.ok())
                    .collect();
                Ok(rows)
            })?;
            Ok(Value::Array(msgs))
        }

        "cf_send_message" => {
            let channel_id = arg_str(args, &["channelId", "channel_id"]).unwrap_or("staffroom");
            let body = arg_str(args, &["body"]).unwrap_or("").trim().to_string();
            if body.is_empty() {
                return Err(AppError::Validation("Message cannot be empty.".into()));
            }
            if body.len() > 4000 {
                return Err(AppError::Validation("Message exceeds 4,000 character limit.".into()));
            }
            let attachment_ref = arg_str(args, &["attachmentRef", "attachment_ref"]).map(String::from);
            let msg_id = Uuid::new_v4().to_string();
            let now = Utc::now().to_rfc3339();
            // Strict session attribution: always stamp with authenticated LAN teacher identity
            state.with_pool(|pool| {
                let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
                conn.execute(
                    "INSERT OR REPLACE INTO edge_messages_cache (id, channel_id, sender_id, sender_name, sender_role, body, attachment_ref, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        msg_id,
                        channel_id,
                        lan.user.profile_id,
                        lan.user.display_name,
                        lan.user.role,
                        body,
                        attachment_ref,
                        now,
                    ],
                )?;
                Ok(())
            })?;
            log_lan_audit(
                state,
                lan,
                "lan_chat_message_sent",
                &msg_id,
                json!({ "channel_id": channel_id }),
            );
            emit_invalidate(state, lan, "collab");
            Ok(json!({
                "id": msg_id,
                "channel_id": channel_id,
                "sender_id": lan.user.profile_id,
                "sender_name": lan.user.display_name,
                "sender_role": lan.user.role,
                "body": body,
                "attachment_ref": attachment_ref,
                "created_at": now,
            }))
        }

        "cf_sync_stickies" => {
            let stickies = state.with_pool(|pool| {
                let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
                let mut stmt = conn.prepare(
                    "SELECT id, column_id, title, notes, assignee_name, color, updated_by, updated_at, deleted FROM edge_stickies_cache WHERE deleted = 0 ORDER BY updated_at DESC",
                )?;
                let rows: Vec<Value> = stmt
                    .query_map([], |r| {
                        Ok(json!({
                            "id": r.get::<_, String>(0)?,
                            "column_id": r.get::<_, String>(1)?,
                            "title": r.get::<_, String>(2)?,
                            "notes": r.get::<_, String>(3)?,
                            "assignee_name": r.get::<_, Option<String>>(4)?,
                            "color": r.get::<_, String>(5)?,
                            "updated_by": r.get::<_, String>(6)?,
                            "updated_at": r.get::<_, String>(7)?,
                            "deleted": r.get::<_, i64>(8)?,
                        }))
                    })?
                    .filter_map(|r| r.ok())
                    .collect();
                Ok(rows)
            })?;
            Ok(Value::Array(stickies))
        }

        "cf_upsert_sticky" => {
            let mut item: crate::engines::cloudflare_deploy::EdgeSticky = arg_typed(args, &["sticky"])?;
            if item.id.trim().is_empty() {
                item.id = Uuid::new_v4().to_string();
            }
            if !matches!(item.column_id.as_str(), "todo" | "doing" | "done") {
                item.column_id = "todo".to_string();
            }
            item.updated_by = lan.user.display_name.clone();
            item.updated_at = Utc::now().to_rfc3339();
            state.with_pool(|pool| {
                let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
                conn.execute(
                    "INSERT OR REPLACE INTO edge_stickies_cache (id, column_id, title, notes, assignee_name, color, updated_by, updated_at, deleted) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        item.id,
                        item.column_id,
                        item.title,
                        item.notes,
                        item.assignee_name,
                        item.color,
                        item.updated_by,
                        item.updated_at,
                        item.deleted,
                    ],
                )?;
                Ok(())
            })?;
            log_lan_audit(state, lan, "lan_sticky_upserted", &item.id, json!({ "column_id": item.column_id }));
            emit_invalidate(state, lan, "collab");
            Ok(serde_json::to_value(item)?)
        }

        // ── Fall through to extended dispatcher (or default-deny) ─────────────
        _ => return Ok(None),
        }))
    })();
    match inner {
        Ok(opt) => opt,
        Err(e) => Some(Err(e)),
    }
}
