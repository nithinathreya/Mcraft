//! Extended School LAN JSON-RPC dispatcher.
//!
//! Auto-wired directly to the exact `*_lan_core(&AppState, ...)` command bodies so
//! Desktop Tauri and School LAN share 100% identical business logic with zero drift,
//! strict RBAC isolation (`lan.user`, NEVER `state.active_session`), and zero host
//! filesystem path exposure.

use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::security::rbac::{require_permission_for_session, Permission};
use crate::state::{AppState, LanSyncEvent, LanTeacherSession};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use crate::commands::mindmap_ncert_news_cmd::MindMapNewFile;
use crate::commands::moodle_m2_cmd::QuestionCategoryPayload;
use crate::commands::moodle_m3_cmd::ClassForumPayload;
use crate::commands::moodle_m3_cmd::CohortPayload;
use crate::commands::moodle_m3_cmd::ForumPostPayload;
use crate::commands::moodle_m4_cmd::InterventionLogPayload;
use crate::domain::attendance::AttendanceHolidayPayload;
use crate::domain::attendance::AttendancePolicy;
use crate::domain::exam_prep::GenerateExamPaperRequest;
use crate::domain::lms_v2::AttendanceCondonationPayload;
use crate::domain::lms_v2::BadgePayload;
use crate::domain::lms_v2::ClassroomActivityPayload;
use crate::domain::lms_v2::CompetencyFrameworkPayload;
use crate::domain::lms_v2::CourseModulePayload;
use crate::domain::lms_v2::GlossaryEntryPayload;
use crate::domain::lms_v2::HolisticProgressCardPayload;
use crate::domain::lms_v2::ReportTemplatePayload;
use crate::domain::lms_v2::StudentCompetencyPayload;
use crate::domain::lms_v2::StudentGroupPayload;
use crate::domain::mindmap::MindMapPayload;
use crate::domain::ncert::NcertHighlight;
use crate::domain::ncert::NcertMarkup;
use crate::domain::prepare_notes::NoteFilterPayload;
use crate::domain::prepare_notes::NoteMetaPatch;
use crate::domain::prepare_notes::NotePlannerPayload;
use crate::domain::prepare_notes::PreparedNotePayload;
use crate::domain::prepare_notes::ProofingIssue;
use crate::domain::slideshow::SlideDeckPayload;
use crate::domain::slideshow::SlideExportRequest;
use crate::domain::test_exam::QuestionPayload;
use crate::domain::test_exam::SubmissionAnswer;
use crate::domain::timetable::PeriodSlotDef;
use crate::domain::timetable::TimetableRequirement;
use crate::engines::ai_gateway::AiActionRequest;
use crate::engines::gradebook_engine::GradebookCategoryPayload;
use crate::engines::indian_holiday_engine::AcademicCalendarConfig;
use crate::engines::indic_proofread::ProofreadPageRequest;
use crate::engines::ollama_provider::OllamaGenerateRequest;
use std::collections::HashMap;

fn check_perm(lan: &LanTeacherSession, perm: Permission) -> Result<(), AppError> {
    require_permission_for_session(Some(&lan.user), perm.as_key())?;
    Ok(())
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

/// Dispatches extended School LAN RPC commands by delegating to the exact `*_lan_core`
/// command implementations. Returns `None` if `cmd` is not in the extended allowlist.
pub async fn dispatch_lan_rpc_ext(
    cmd: &str,
    args: &Value,
    lan: &LanTeacherSession,
    state: &AppState,
) -> Option<Result<Value, AppError>> {
    let res: Result<Option<Result<Value, AppError>>, AppError> = (async {
        Ok(match cmd {
        "check_grammar" => {
            let text: String = arg_typed(args, &["text"])?;
            let language_code: String = arg_typed(args, &["languageCode", "language_code"])?;
            let res = crate::commands::study_plan_cmd::check_grammar_lan_core(text, language_code).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "analyze_writing" => {
            let text: String = arg_typed(args, &["text"])?;
            let language_code: String = arg_typed(args, &["languageCode", "language_code"])?;
            let res = crate::commands::study_plan_cmd::analyze_writing_lan_core(text, language_code).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "list_grammar_providers" => {
            let res = crate::commands::study_plan_cmd::list_grammar_providers_lan_core();
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "generate_timetable" => {
            check_perm(lan, crate::security::rbac::Permission::ManageTimetable,)?;
            let name: String = arg_typed(args, &["name"])?;
            let scope_type: String = arg_typed(args, &["scopeType", "scope_type"])?;
            let academic_term: String = arg_typed(args, &["academicTerm", "academic_term"])?;
            let working_days: Vec<String> = arg_typed(args, &["workingDays", "working_days"])?;
            let periods: Vec<PeriodSlotDef> = arg_typed(args, &["periods"])?;
            let requirements: Vec<TimetableRequirement> = arg_typed(args, &["requirements"])?;
            let res = crate::commands::timetable_cmd::generate_timetable_lan_core(state, name, scope_type, academic_term, working_days, periods, requirements)?;
            log_lan_audit(state, lan, "lan_generate_timetable", "generate_timetable", json!({}));
            emit_invalidate(state, lan, "timetable");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_teacher_timetable" => {
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let teacher_id: String = arg_typed(args, &["teacherId", "teacher_id"])?;
            let res = crate::commands::timetable_cmd::get_teacher_timetable_lan_core(state, timetable_id, teacher_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_class_timetable" => {
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let res = crate::commands::timetable_cmd::get_class_timetable_lan_core(state, timetable_id, class_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "suggest_proxy_teacher" => {
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let day: String = arg_typed(args, &["day"])?;
            let period_index: u32 = arg_typed(args, &["periodIndex", "period_index"])?;
            let absent_teacher_id: String = arg_typed(args, &["absentTeacherId", "absent_teacher_id"])?;
            let subject_code: String = arg_typed(args, &["subjectCode", "subject_code"])?;
            let res = crate::commands::timetable_cmd::suggest_proxy_teacher_lan_core(state, timetable_id, day, period_index, absent_teacher_id, subject_code)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "build_eight_period_schedule" => {
            check_perm(lan, crate::security::rbac::Permission::ManageTimetable,)?;
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let start_time: String = arg_typed(args, &["startTime", "start_time"])?;
            let period_minutes: u32 = arg_typed(args, &["periodMinutes", "period_minutes"])?;
            let assembly_minutes: u32 = arg_typed(args, &["assemblyMinutes", "assembly_minutes"])?;
            let tiffin_minutes: u32 = arg_typed(args, &["tiffinMinutes", "tiffin_minutes"])?;
            let lunch_minutes: u32 = arg_typed(args, &["lunchMinutes", "lunch_minutes"])?;
            let res = crate::commands::timetable_cmd::build_eight_period_schedule_lan_core(state, timetable_id, start_time, period_minutes, assembly_minutes, tiffin_minutes, lunch_minutes)?;
            log_lan_audit(state, lan, "lan_build_eight_period_schedule", "build_eight_period_schedule", json!({}));
            emit_invalidate(state, lan, "timetable");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "swap_timetable_slots" => {
            check_perm(lan, crate::security::rbac::Permission::ManageTimetable,)?;
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let source_day: String = arg_typed(args, &["sourceDay", "source_day"])?;
            let source_period: u32 = arg_typed(args, &["sourcePeriod", "source_period"])?;
            let target_day: String = arg_typed(args, &["targetDay", "target_day"])?;
            let target_period: u32 = arg_typed(args, &["targetPeriod", "target_period"])?;
            let res = crate::commands::timetable_cmd::swap_timetable_slots_lan_core(state, timetable_id, source_day, source_period, target_day, target_period)?;
            log_lan_audit(state, lan, "lan_swap_timetable_slots", "swap_timetable_slots", json!({}));
            emit_invalidate(state, lan, "timetable");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "generate_class_timetable_draft" => {
            check_perm(lan, crate::security::rbac::Permission::ManageTimetable,)?;
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let class_id: Option<String> = arg_typed_opt(args, &["classId", "class_id"])?;
            let working_days: Vec<String> = arg_typed(args, &["workingDays", "working_days"])?;
            let periods_per_day: Option<u32> = arg_typed_opt(args, &["periodsPerDay", "periods_per_day"])?;
            let res = crate::commands::timetable_studio_cmd::generate_class_timetable_draft_lan_core(state, timetable_id, class_id, working_days, periods_per_day)?;
            log_lan_audit(state, lan, "lan_generate_class_timetable_draft", "generate_class_timetable_draft", json!({}));
            emit_invalidate(state, lan, "timetable");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "detect_timetable_conflicts_cmd" => {
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let status: String = arg_typed(args, &["status"])?;
            let res = crate::commands::timetable_studio_cmd::detect_timetable_conflicts_cmd_lan_core(state, timetable_id, status)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "publish_timetable" => {
            check_perm(lan, crate::security::rbac::Permission::ManageTimetable,)?;
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let class_id: Option<String> = arg_typed_opt(args, &["classId", "class_id"])?;
            let res = crate::commands::timetable_studio_cmd::publish_timetable_lan_core(state, timetable_id, class_id)?;
            log_lan_audit(state, lan, "lan_publish_timetable", "publish_timetable", json!({}));
            emit_invalidate(state, lan, "timetable");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "clone_published_to_draft" => {
            check_perm(lan, crate::security::rbac::Permission::ManageTimetable,)?;
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let res = crate::commands::timetable_studio_cmd::clone_published_to_draft_lan_core(state, timetable_id)?;
            log_lan_audit(state, lan, "lan_clone_published_to_draft", "clone_published_to_draft", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "assign_proxy_slot" => {
            check_perm(lan, crate::security::rbac::Permission::ManageTimetable,)?;
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let entry_id: String = arg_typed(args, &["entryId", "entry_id"])?;
            let proxy_teacher_id: String = arg_typed(args, &["proxyTeacherId", "proxy_teacher_id"])?;
            let proxy_date: String = arg_typed(args, &["proxyDate", "proxy_date"])?;
            let res = crate::commands::timetable_studio_cmd::assign_proxy_slot_lan_core(state, timetable_id, entry_id, proxy_teacher_id, proxy_date)?;
            log_lan_audit(state, lan, "lan_assign_proxy_slot", "assign_proxy_slot", json!({}));
            emit_invalidate(state, lan, "timetable");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "clear_proxy_slot" => {
            check_perm(lan, crate::security::rbac::Permission::ManageTimetable,)?;
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let entry_id: String = arg_typed(args, &["entryId", "entry_id"])?;
            let res = crate::commands::timetable_studio_cmd::clear_proxy_slot_lan_core(state, timetable_id, entry_id)?;
            log_lan_audit(state, lan, "lan_clear_proxy_slot", "clear_proxy_slot", json!({}));
            emit_invalidate(state, lan, "timetable");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "delete_timetable_room" => {
            check_perm(lan, crate::security::rbac::Permission::ManageRooms,)?;
            let id: String = arg_typed(args, &["id"])?;
            let res = crate::commands::timetable_studio_cmd::delete_timetable_room_lan_core(state, id)?;
            log_lan_audit(state, lan, "lan_delete_timetable_room", "delete_timetable_room", json!({}));
            emit_invalidate(state, lan, "timetable");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "auto_assign_free_room" => {
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let entry_id: String = arg_typed(args, &["entryId", "entry_id"])?;
            let res = crate::commands::timetable_studio_cmd::auto_assign_free_room_lan_core(state, timetable_id, entry_id)?;
            log_lan_audit(state, lan, "lan_auto_assign_free_room", "auto_assign_free_room", json!({}));
            emit_invalidate(state, lan, "timetable");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_timetable_reports" => {
            let timetable_id: String = arg_typed(args, &["timetableId", "timetable_id"])?;
            let status: String = arg_typed(args, &["status"])?;
            let res = crate::commands::timetable_studio_cmd::get_timetable_reports_lan_core(state, timetable_id, status)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "scan_attendance_photo" => {
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let image_bytes: Vec<u8> = arg_typed(args, &["imageBytes", "image_bytes"])?;
            let languages: Vec<String> = arg_typed(args, &["languages"])?;
            let res = crate::commands::attendance_cmd::scan_attendance_photo_lan_core(state, class_id, image_bytes, languages)?;
            log_lan_audit(state, lan, "lan_scan_attendance_photo", "scan_attendance_photo", json!({}));
            emit_invalidate(state, lan, "attendance");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_attendance_policy" => {
            check_perm(lan, crate::security::rbac::Permission::ManageAttendancePolicy,)?;
            let policy: AttendancePolicy = arg_typed(args, &["policy"])?;
            let res = crate::commands::attendance_cmd::save_attendance_policy_lan_core(state, policy)?;
            log_lan_audit(state, lan, "lan_save_attendance_policy", "save_attendance_policy", json!({}));
            emit_invalidate(state, lan, "attendance");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_attendance_holiday" => {
            check_perm(lan, crate::security::rbac::Permission::ManageCalendarEvents,)?;
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: AttendanceHolidayPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::attendance_cmd::upsert_attendance_holiday_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_attendance_holiday", "upsert_attendance_holiday", json!({}));
            emit_invalidate(state, lan, "attendance");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "delete_attendance_holiday" => {
            check_perm(lan, crate::security::rbac::Permission::ManageCalendarEvents,)?;
            let id: String = arg_typed(args, &["id"])?;
            let res = crate::commands::attendance_cmd::delete_attendance_holiday_lan_core(state, id)?;
            log_lan_audit(state, lan, "lan_delete_attendance_holiday", "delete_attendance_holiday", json!({}));
            emit_invalidate(state, lan, "attendance");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_admin_attendance_overview" => {
            let date: String = arg_typed(args, &["date"])?;
            let res = crate::commands::attendance_cmd::get_admin_attendance_overview_lan_core(state, date)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_student_attendance_report" => {
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let student_id: String = arg_typed(args, &["studentId", "student_id"])?;
            let from_date: Option<String> = arg_typed_opt(args, &["fromDate", "from_date"])?;
            let to_date: Option<String> = arg_typed_opt(args, &["toDate", "to_date"])?;
            let res = crate::commands::attendance_cmd::get_student_attendance_report_lan_core(state, class_id, student_id, from_date, to_date)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_faculty_attendance_summary" => {
            check_perm(lan, crate::security::rbac::Permission::ManageFacultyAttendance,)?;
            let from_date: String = arg_typed(args, &["fromDate", "from_date"])?;
            let to_date: String = arg_typed(args, &["toDate", "to_date"])?;
            let res = crate::commands::attendance_cmd::get_faculty_attendance_summary_lan_core(state, from_date, to_date)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "bulk_import_class_roster_csv" => {
            check_perm(lan, crate::security::rbac::Permission::ManageAttendancePolicy,)?;
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let csv_text: String = arg_typed(args, &["csvText", "csv_text"])?;
            let res = crate::commands::attendance_cmd::bulk_import_class_roster_csv_lan_core(state, class_id, csv_text)?;
            log_lan_audit(state, lan, "lan_bulk_import_class_roster_csv", "bulk_import_class_roster_csv", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "seed_indian_board_gradebook" => {
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let subject_code: String = arg_typed(args, &["subjectCode", "subject_code"])?;
            let academic_year: String = arg_typed(args, &["academicYear", "academic_year"])?;
            let board_scheme: String = arg_typed(args, &["boardScheme", "board_scheme"])?;
            let res = crate::commands::moodle_m1_cmd::seed_indian_board_gradebook_lan_core(state, class_id, subject_code, academic_year, board_scheme)?;
            log_lan_audit(state, lan, "lan_seed_indian_board_gradebook", "seed_indian_board_gradebook", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_gradebook_category" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: GradebookCategoryPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::moodle_m1_cmd::upsert_gradebook_category_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_gradebook_category", "upsert_gradebook_category", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "compute_weighted_gradebook" => {
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let subject_code: String = arg_typed(args, &["subjectCode", "subject_code"])?;
            let academic_year: String = arg_typed(args, &["academicYear", "academic_year"])?;
            let res = crate::commands::moodle_m1_cmd::compute_weighted_gradebook_lan_core(state, class_id, subject_code, academic_year)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "apply_rubric_grade" => {
            let submission_id: String = arg_typed(args, &["submissionId", "submission_id"])?;
            let rubric_id: String = arg_typed(args, &["rubricId", "rubric_id"])?;
            let selections: HashMap<String, usize> = arg_typed(args, &["selections"])?;
            let res = crate::commands::moodle_m1_cmd::apply_rubric_grade_lan_core(state, submission_id, rubric_id, selections)?;
            log_lan_audit(state, lan, "lan_apply_rubric_grade", "apply_rubric_grade", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_activity_completion" => {
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let module_id: String = arg_typed(args, &["moduleId", "module_id"])?;
            let student_id: String = arg_typed(args, &["studentId", "student_id"])?;
            let status: String = arg_typed(args, &["status"])?;
            let score_pct: Option<f64> = arg_typed_opt(args, &["scorePct", "score_pct"])?;
            let res = crate::commands::moodle_m1_cmd::upsert_activity_completion_lan_core(state, class_id, module_id, student_id, status, score_pct)?;
            log_lan_audit(state, lan, "lan_upsert_activity_completion", "upsert_activity_completion", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_class_completion_matrix" => {
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let res = crate::commands::moodle_m1_cmd::get_class_completion_matrix_lan_core(state, class_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_academic_calendar_config" => {
            check_perm(lan, crate::security::rbac::Permission::ManageCalendarConfig,)?;
            let config: AcademicCalendarConfig = arg_typed(args, &["config"])?;
            let res = crate::commands::moodle_m1_cmd::save_academic_calendar_config_lan_core(state, config)?;
            log_lan_audit(state, lan, "lan_save_academic_calendar_config", "save_academic_calendar_config", json!({}));
            emit_invalidate(state, lan, "notices");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "sync_indian_holidays" => {
            check_perm(lan, crate::security::rbac::Permission::ManageCalendarConfig,)?;
            let region_code: String = arg_typed(args, &["regionCode", "region_code"])?;
            let academic_year: String = arg_typed(args, &["academicYear", "academic_year"])?;
            let term_start: String = arg_typed(args, &["termStart", "term_start"])?;
            let term_end: String = arg_typed(args, &["termEnd", "term_end"])?;
            let include_central: bool = arg_typed(args, &["includeCentral", "include_central"])?;
            let include_restricted: bool = arg_typed(args, &["includeRestricted", "include_restricted"])?;
            let res = crate::commands::moodle_m1_cmd::sync_indian_holidays_lan_core(state, region_code, academic_year, term_start, term_end, include_central, include_restricted).await?;
            log_lan_audit(state, lan, "lan_sync_indian_holidays", "sync_indian_holidays", json!({}));
            emit_invalidate(state, lan, "attendance");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_working_days_summary" => {
            let from_date: Option<String> = arg_typed_opt(args, &["fromDate", "from_date"])?;
            let to_date: Option<String> = arg_typed_opt(args, &["toDate", "to_date"])?;
            let class_id: Option<String> = arg_typed_opt(args, &["classId", "class_id"])?;
            let res = crate::commands::moodle_m1_cmd::get_working_days_summary_lan_core(state, from_date, to_date, class_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "check_academic_date_conflict" => {
            let date: String = arg_typed(args, &["date"])?;
            let class_id: Option<String> = arg_typed_opt(args, &["classId", "class_id"])?;
            let res = crate::commands::moodle_m1_cmd::check_academic_date_conflict_lan_core(state, date, class_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_next_upcoming_holiday" => {
            let include_restricted: Option<bool> = arg_typed_opt(args, &["includeRestricted", "include_restricted"])?;
            let res = crate::commands::moodle_m1_cmd::get_next_upcoming_holiday_lan_core(state, include_restricted)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_unified_academic_calendar" => {
            let from_date: String = arg_typed(args, &["fromDate", "from_date"])?;
            let to_date: String = arg_typed(args, &["toDate", "to_date"])?;
            let class_id: Option<String> = arg_typed_opt(args, &["classId", "class_id"])?;
            let res = crate::commands::moodle_m1_cmd::get_unified_academic_calendar_lan_core(state, from_date, to_date, class_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_question_category" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: QuestionCategoryPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::moodle_m2_cmd::upsert_question_category_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_question_category", "upsert_question_category", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "search_shared_questions" => {
            let query: String = arg_typed(args, &["query"])?;
            let bank_id: Option<String> = arg_typed_opt(args, &["bankId", "bank_id"])?;
            let category_id: Option<String> = arg_typed_opt(args, &["categoryId", "category_id"])?;
            let tag: Option<String> = arg_typed_opt(args, &["tag"])?;
            let res = crate::commands::moodle_m2_cmd::search_shared_questions_lan_core(state, query, bank_id, category_id, tag)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "import_moodle_xml_questions" => {
            let xml_text: String = arg_typed(args, &["xmlText", "xml_text"])?;
            let bank_id: Option<String> = arg_typed_opt(args, &["bankId", "bank_id"])?;
            let category_id: Option<String> = arg_typed_opt(args, &["categoryId", "category_id"])?;
            let subject_code: Option<String> = arg_typed_opt(args, &["subjectCode", "subject_code"])?;
            let res = crate::commands::moodle_m2_cmd::import_moodle_xml_questions_lan_core(state, xml_text, bank_id, category_id, subject_code)?;
            log_lan_audit(state, lan, "lan_import_moodle_xml_questions", "import_moodle_xml_questions", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "export_moodle_xml_questions" => {
            let bank_id: Option<String> = arg_typed_opt(args, &["bankId", "bank_id"])?;
            let res = crate::commands::moodle_m2_cmd::export_moodle_xml_questions_lan_core(state, bank_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "import_gift_questions" => {
            let gift_text: String = arg_typed(args, &["giftText", "gift_text"])?;
            let bank_id: Option<String> = arg_typed_opt(args, &["bankId", "bank_id"])?;
            let category_id: Option<String> = arg_typed_opt(args, &["categoryId", "category_id"])?;
            let subject_code: Option<String> = arg_typed_opt(args, &["subjectCode", "subject_code"])?;
            let res = crate::commands::moodle_m2_cmd::import_gift_questions_lan_core(state, gift_text, bank_id, category_id, subject_code)?;
            log_lan_audit(state, lan, "lan_import_gift_questions", "import_gift_questions", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "create_peer_workshop" => {
            let assignment_id: String = arg_typed(args, &["assignmentId", "assignment_id"])?;
            let student_ids: Vec<String> = arg_typed(args, &["studentIds", "student_ids"])?;
            let reviewers_per_student: usize = arg_typed(args, &["reviewersPerStudent", "reviewers_per_student"])?;
            let res = crate::commands::moodle_m2_cmd::create_peer_workshop_lan_core(state, assignment_id, student_ids, reviewers_per_student)?;
            log_lan_audit(state, lan, "lan_create_peer_workshop", "create_peer_workshop", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "submit_peer_review" => {
            let review_id: String = arg_typed(args, &["reviewId", "review_id"])?;
            let score: f64 = arg_typed(args, &["score"])?;
            let max_score: f64 = arg_typed(args, &["maxScore", "max_score"])?;
            let feedback: String = arg_typed(args, &["feedback"])?;
            let res = crate::commands::moodle_m2_cmd::submit_peer_review_lan_core(state, review_id, score, max_score, feedback)?;
            log_lan_audit(state, lan, "lan_submit_peer_review", "submit_peer_review", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_class_forum" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: ClassForumPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::moodle_m3_cmd::upsert_class_forum_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_class_forum", "upsert_class_forum", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "create_forum_post" => {
            let payload: ForumPostPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::moodle_m3_cmd::create_forum_post_lan_core(state, payload)?;
            log_lan_audit(state, lan, "lan_create_forum_post", "create_forum_post", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "moderate_forum_post" => {
            let post_id: String = arg_typed(args, &["postId", "post_id"])?;
            let moderation_status: String = arg_typed(args, &["moderationStatus", "moderation_status"])?;
            let res = crate::commands::moodle_m3_cmd::moderate_forum_post_lan_core(state, post_id, moderation_status)?;
            log_lan_audit(state, lan, "lan_moderate_forum_post", "moderate_forum_post", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_cohort" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: CohortPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::moodle_m3_cmd::upsert_cohort_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_cohort", "upsert_cohort", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "scorm_commit_cmi" => {
            let student_id: Option<String> = arg_typed_opt(args, &["studentId", "student_id"])?;
            let package_id: Option<String> = arg_typed_opt(args, &["packageId", "package_id"])?;
            let course_id: Option<String> = arg_typed_opt(args, &["courseId", "course_id"])?;
            let cmi_data: HashMap<String, String> = arg_typed(args, &["cmiData", "cmi_data"])?;
            let res = crate::commands::moodle_m4_cmd::scorm_commit_cmi_lan_core(state, student_id, package_id, course_id, cmi_data)?;
            log_lan_audit(state, lan, "lan_scorm_commit_cmi", "scorm_commit_cmi", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "export_open_badge_v3" => {
            let badge_name: String = arg_typed(args, &["badgeName", "badge_name"])?;
            let badge_description: String = arg_typed(args, &["badgeDescription", "badge_description"])?;
            let recipient_display: String = arg_typed(args, &["recipientDisplay", "recipient_display"])?;
            let issuer_school_name: String = arg_typed(args, &["issuerSchoolName", "issuer_school_name"])?;
            let res = crate::commands::moodle_m4_cmd::export_open_badge_v3_lan_core(badge_name, badge_description, recipient_display, issuer_school_name)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_intervention_log" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: InterventionLogPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::moodle_m4_cmd::upsert_intervention_log_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_intervention_log", "upsert_intervention_log", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "ollama_generate_local" => {
            let req: OllamaGenerateRequest = arg_typed(args, &["req"])?;
            let res = crate::commands::moodle_m4_cmd::ollama_generate_local_lan_core(req).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "check_indic_ocr_runtime" => {
            let res = crate::commands::test_ocr_cmd::check_indic_ocr_runtime_lan_core()?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "run_submission_ocr" => {
            let submission_id: String = arg_typed(args, &["submissionId", "submission_id"])?;
            let languages: Vec<String> = arg_typed(args, &["languages"])?;
            let engine: Option<String> = arg_typed_opt(args, &["engine"])?;
            let res = crate::commands::test_ocr_cmd::run_submission_ocr_lan_core(state, submission_id, languages, engine).await?;
            log_lan_audit(state, lan, "lan_run_submission_ocr", "run_submission_ocr", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_submission_markups" => {
            let submission_id: String = arg_typed(args, &["submissionId", "submission_id"])?;
            let page_markups: Vec<crate::domain::ncert::NcertMarkup> = arg_typed(args, &["pageMarkups", "page_markups"])?;
            let res = crate::commands::test_ocr_cmd::save_submission_markups_lan_core(state, submission_id, page_markups)?;
            log_lan_audit(state, lan, "lan_save_submission_markups", "save_submission_markups", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "approve_submission_grade" => {
            let submission_id: String = arg_typed(args, &["submissionId", "submission_id"])?;
            let answers: Vec<SubmissionAnswer> = arg_typed(args, &["answers"])?;
            let teacher_id: String = arg_typed(args, &["teacherId", "teacher_id"])?;
            let res = crate::commands::test_ocr_cmd::approve_submission_grade_lan_core(state, submission_id, answers, teacher_id)?;
            log_lan_audit(state, lan, "lan_approve_submission_grade", "approve_submission_grade", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "read_submission_pdf_bytes" => {
            let submission_id: String = arg_typed(args, &["submissionId", "submission_id"])?;
            let res = crate::commands::test_ocr_cmd::read_submission_pdf_bytes_lan_core(state, submission_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_ocr_workbench_bundle" => {
            let res = crate::commands::test_ocr_cmd::get_ocr_workbench_bundle_lan_core(state)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "populate_submission_manual_sheet" => {
            let submission_id: String = arg_typed(args, &["submissionId", "submission_id"])?;
            let res = crate::commands::test_ocr_cmd::populate_submission_manual_sheet_lan_core(state, submission_id)?;
            log_lan_audit(state, lan, "lan_populate_submission_manual_sheet", "populate_submission_manual_sheet", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "translate_test_question" => {
            let question_id: String = arg_typed(args, &["questionId", "question_id"])?;
            let target_lang: String = arg_typed(args, &["targetLang", "target_lang"])?;
            let save_as_copy: bool = arg_typed(args, &["saveAsCopy", "save_as_copy"])?;
            let res = crate::commands::test_ocr_cmd::translate_test_question_lan_core(state, question_id, target_lang, save_as_copy).await?;
            log_lan_audit(state, lan, "lan_translate_test_question", "translate_test_question", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "translate_entire_test_paper" => {
            let test_id: String = arg_typed(args, &["testId", "test_id"])?;
            let target_lang: String = arg_typed(args, &["targetLang", "target_lang"])?;
            let res = crate::commands::test_ocr_cmd::translate_entire_test_paper_lan_core(state, test_id, target_lang).await?;
            log_lan_audit(state, lan, "lan_translate_entire_test_paper", "translate_entire_test_paper", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "parse_bulk_questions_text" => {
            let raw_text: String = arg_typed(args, &["rawText", "raw_text"])?;
            let defaults: Option<crate::engines::question_parser::BulkImportDefaults> = arg_typed_opt(args, &["defaults"])?;
            let res = crate::commands::test_ocr_cmd::parse_bulk_questions_text_lan_core(raw_text, defaults)?;
            log_lan_audit(state, lan, "lan_parse_bulk_questions_text", "parse_bulk_questions_text", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "commit_bulk_questions" => {
            let questions: Vec<QuestionPayload> = arg_typed(args, &["questions"])?;
            let res = crate::commands::test_ocr_cmd::commit_bulk_questions_lan_core(state, questions)?;
            log_lan_audit(state, lan, "lan_commit_bulk_questions", "commit_bulk_questions", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "import_refloow_json_questions" => {
            let json_text: String = arg_typed(args, &["jsonText", "json_text"])?;
            let defaults: Option<crate::engines::question_parser::BulkImportDefaults> = arg_typed_opt(args, &["defaults"])?;
            let res = crate::commands::test_ocr_cmd::import_refloow_json_questions_lan_core(json_text, defaults)?;
            log_lan_audit(state, lan, "lan_import_refloow_json_questions", "import_refloow_json_questions", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "export_exam_json" => {
            let test_id: String = arg_typed(args, &["testId", "test_id"])?;
            let res = crate::commands::test_ocr_cmd::export_exam_json_lan_core(state, test_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "start_interactive_quiz_session" => {
            let test_id: String = arg_typed(args, &["testId", "test_id"])?;
            let seed: Option<u64> = arg_typed_opt(args, &["seed"])?;
            let res = crate::commands::test_ocr_cmd::start_interactive_quiz_session_lan_core(state, test_id, seed)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "grade_interactive_quiz_attempt" => {
            let test_id: String = arg_typed(args, &["testId", "test_id"])?;
            let seed: u64 = arg_typed(args, &["seed"])?;
            let answers: Vec<crate::engines::quiz_engine::QuizAnswerSubmission> = arg_typed(args, &["answers"])?;
            let student_id: Option<String> = arg_typed_opt(args, &["studentId", "student_id"])?;
            let res = crate::commands::test_ocr_cmd::grade_interactive_quiz_attempt_lan_core(state, test_id, seed, answers, student_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "list_indian_exam_boards" => {
            let res = crate::commands::exam_prep_cmd::list_indian_exam_boards_lan_core()?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "sync_official_pyq_index" => {
            let board_code: String = arg_typed(args, &["boardCode", "board_code"])?;
            let grade_or_exam: String = arg_typed(args, &["gradeOrExam", "grade_or_exam"])?;
            let from_year: Option<u32> = arg_typed_opt(args, &["fromYear", "from_year"])?;
            let to_year: Option<u32> = arg_typed_opt(args, &["toYear", "to_year"])?;
            let res = crate::commands::exam_prep_cmd::sync_official_pyq_index_lan_core(state, board_code, grade_or_exam, from_year, to_year).await?;
            log_lan_audit(state, lan, "lan_sync_official_pyq_index", "sync_official_pyq_index", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "sync_github_pyq_index" => {
            let board_code: String = arg_typed(args, &["boardCode", "board_code"])?;
            let grade_or_exam: String = arg_typed(args, &["gradeOrExam", "grade_or_exam"])?;
            let from_year: Option<u32> = arg_typed_opt(args, &["fromYear", "from_year"])?;
            let to_year: Option<u32> = arg_typed_opt(args, &["toYear", "to_year"])?;
            let res = crate::commands::exam_prep_cmd::sync_github_pyq_index_lan_core(state, board_code, grade_or_exam, from_year, to_year).await?;
            log_lan_audit(state, lan, "lan_sync_github_pyq_index", "sync_github_pyq_index", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "one_click_generate_exam_paper" => {
            let request: GenerateExamPaperRequest = arg_typed(args, &["request"])?;
            let res = crate::commands::exam_prep_cmd::one_click_generate_exam_paper_lan_core(state, request).await?;
            log_lan_audit(state, lan, "lan_one_click_generate_exam_paper", "one_click_generate_exam_paper", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "remove_question_from_generated_paper" => {
            let paper_id: String = arg_typed(args, &["paperId", "paper_id"])?;
            let question_id: String = arg_typed(args, &["questionId", "question_id"])?;
            let res = crate::commands::exam_prep_cmd::remove_question_from_generated_paper_lan_core(state, paper_id, question_id)?;
            log_lan_audit(state, lan, "lan_remove_question_from_generated_paper", "remove_question_from_generated_paper", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "send_exam_paper_to_test_maker" => {
            let paper_id: String = arg_typed(args, &["paperId", "paper_id"])?;
            let target_class_id: Option<String> = arg_typed_opt(args, &["targetClassId", "target_class_id"])?;
            let res = crate::commands::exam_prep_cmd::send_exam_paper_to_test_maker_lan_core(state, paper_id, target_class_id)?;
            log_lan_audit(state, lan, "lan_send_exam_paper_to_test_maker", "send_exam_paper_to_test_maker", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "fetch_pyq_pdf_and_ingest" => {
            let paper_id: String = arg_typed(args, &["paperId", "paper_id"])?;
            let pdf_url: Option<String> = arg_typed_opt(args, &["pdfUrl", "pdf_url"])?;
            let kind: String = arg_typed(args, &["kind"])?;
            let res = crate::commands::exam_prep_cmd::fetch_pyq_pdf_and_ingest_lan_core(state, paper_id, pdf_url, kind).await?;
            log_lan_audit(state, lan, "lan_fetch_pyq_pdf_and_ingest", "fetch_pyq_pdf_and_ingest", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "read_pyq_pdf_data_url" => {
            let paper_id: String = arg_typed(args, &["paperId", "paper_id"])?;
            let kind: String = arg_typed(args, &["kind"])?;
            let res = crate::commands::exam_prep_cmd::read_pyq_pdf_data_url_lan_core(state, paper_id, kind)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "hydrate_mindmap_scene" => {
            let map_id: String = arg_typed(args, &["mapId", "map_id"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::hydrate_mindmap_scene_lan_core(state, map_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_mindmap_bundle" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: MindMapPayload = arg_typed(args, &["payload"])?;
            let new_files: std::collections::HashMap<String, MindMapNewFile> = arg_typed(args, &["newFiles", "new_files"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::save_mindmap_bundle_lan_core(state, id, payload, new_files)?;
            log_lan_audit(state, lan, "lan_save_mindmap_bundle", "save_mindmap_bundle", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "build_study_plan_mermaid" => {
            let study_plan_id: String = arg_typed(args, &["studyPlanId", "study_plan_id"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::build_study_plan_mermaid_lan_core(state, study_plan_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_or_seed_mindmap_library" => {
            let res = crate::commands::mindmap_ncert_news_cmd::get_or_seed_mindmap_library_lan_core(state)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_mindmap_asset" => {
            let map_id: String = arg_typed(args, &["mapId", "map_id"])?;
            let file_id: String = arg_typed(args, &["fileId", "file_id"])?;
            let mime_type: String = arg_typed(args, &["mimeType", "mime_type"])?;
            let raw_bytes: Vec<u8> = arg_typed(args, &["rawBytes", "raw_bytes"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::save_mindmap_asset_lan_core(state, map_id, file_id, mime_type, raw_bytes)?;
            log_lan_audit(state, lan, "lan_save_mindmap_asset", "save_mindmap_asset", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "load_mindmap_asset" => {
            let rel_path: String = arg_typed(args, &["relPath", "rel_path"])?;
            if rel_path.contains("..") || rel_path.starts_with('/') || rel_path.starts_with('\\') { return Err(AppError::Forbidden("Path traversal blocked.".into())); }
            let res = crate::commands::mindmap_ncert_news_cmd::load_mindmap_asset_lan_core(state, rel_path)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "generate_mind_map_from_study_plan" => {
            let study_plan_id: String = arg_typed(args, &["studyPlanId", "study_plan_id"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::generate_mind_map_from_study_plan_lan_core(state, study_plan_id)?;
            log_lan_audit(state, lan, "lan_generate_mind_map_from_study_plan", "generate_mind_map_from_study_plan", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "download_ncert_chapter_pdf" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let chapter_number: u32 = arg_typed(args, &["chapterNumber", "chapter_number"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::download_ncert_chapter_pdf_lan_core(state, book_id, chapter_number).await?;
            log_lan_audit(state, lan, "lan_download_ncert_chapter_pdf", "download_ncert_chapter_pdf", json!({}));
            emit_invalidate(state, lan, "notices");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "read_ncert_pdf_bytes" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let chapter_number: Option<u32> = arg_typed_opt(args, &["chapterNumber", "chapter_number"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::read_ncert_pdf_bytes_vec_lan_core(state, book_id, chapter_number)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "convert_indic_script_bhasini" => {
            let text: String = arg_typed(args, &["text"])?;
            let source_script: Option<String> = arg_typed_opt(args, &["sourceScript", "source_script"])?;
            let target_lang: String = arg_typed(args, &["targetLang", "target_lang"])?;
            let native_digits: Option<bool> = arg_typed_opt(args, &["nativeDigits", "native_digits"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::convert_indic_script_bhasini_lan_core(text, source_script, target_lang, native_digits)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "decode_legacy_indic_text" => {
            let text: String = arg_typed(args, &["text"])?;
            let encoding: String = arg_typed(args, &["encoding"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::decode_legacy_indic_text_lan_core(text, encoding)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "read_ncert_pdf_pages" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let chapter_number: Option<u32> = arg_typed_opt(args, &["chapterNumber", "chapter_number"])?;
            let force_ocr: Option<bool> = arg_typed_opt(args, &["forceOcr", "force_ocr"])?;
            let force_encoding: Option<String> = arg_typed_opt(args, &["forceEncoding", "force_encoding"])?;
            let ocr_engine: Option<String> = arg_typed_opt(args, &["ocrEngine", "ocr_engine"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::read_ncert_pdf_pages_lan_core(state, book_id, chapter_number, force_ocr, force_encoding, ocr_engine).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_ncert_annotation" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let chapter_id: String = arg_typed(args, &["chapterId", "chapter_id"])?;
            let page: u32 = arg_typed(args, &["page"])?;
            let note_text: String = arg_typed(args, &["noteText", "note_text"])?;
            let x: Option<f64> = arg_typed_opt(args, &["x"])?;
            let y: Option<f64> = arg_typed_opt(args, &["y"])?;
            let color: Option<String> = arg_typed_opt(args, &["color"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::save_ncert_annotation_lan_core(state, book_id, chapter_id, page, note_text, x, y, color)?;
            log_lan_audit(state, lan, "lan_save_ncert_annotation", "save_ncert_annotation", json!({}));
            emit_invalidate(state, lan, "notices");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "delete_ncert_annotation" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let annotation_id: String = arg_typed(args, &["annotationId", "annotation_id"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::delete_ncert_annotation_lan_core(state, book_id, annotation_id)?;
            log_lan_audit(state, lan, "lan_delete_ncert_annotation", "delete_ncert_annotation", json!({}));
            emit_invalidate(state, lan, "notices");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_ncert_highlight" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let highlight: NcertHighlight = arg_typed(args, &["highlight"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::save_ncert_highlight_lan_core(state, book_id, highlight)?;
            log_lan_audit(state, lan, "lan_save_ncert_highlight", "save_ncert_highlight", json!({}));
            emit_invalidate(state, lan, "notices");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "delete_ncert_highlight" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let highlight_id: String = arg_typed(args, &["highlightId", "highlight_id"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::delete_ncert_highlight_lan_core(state, book_id, highlight_id)?;
            log_lan_audit(state, lan, "lan_delete_ncert_highlight", "delete_ncert_highlight", json!({}));
            emit_invalidate(state, lan, "notices");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_ncert_markup" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let markup: NcertMarkup = arg_typed(args, &["markup"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::save_ncert_markup_lan_core(state, book_id, markup)?;
            log_lan_audit(state, lan, "lan_save_ncert_markup", "save_ncert_markup", json!({}));
            emit_invalidate(state, lan, "notices");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_ncert_markup" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let markup: NcertMarkup = arg_typed(args, &["markup"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::upsert_ncert_markup_lan_core(state, book_id, markup)?;
            log_lan_audit(state, lan, "lan_upsert_ncert_markup", "upsert_ncert_markup", json!({}));
            emit_invalidate(state, lan, "notices");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "replace_chapter_markups" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let chapter_id: String = arg_typed(args, &["chapterId", "chapter_id"])?;
            let highlights: Vec<NcertHighlight> = arg_typed(args, &["highlights"])?;
            let markups: Vec<NcertMarkup> = arg_typed(args, &["markups"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::replace_chapter_markups_lan_core(state, book_id, chapter_id, highlights, markups)?;
            log_lan_audit(state, lan, "lan_replace_chapter_markups", "replace_chapter_markups", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "delete_ncert_markup" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let markup_id: String = arg_typed(args, &["markupId", "markup_id"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::delete_ncert_markup_lan_core(state, book_id, markup_id)?;
            log_lan_audit(state, lan, "lan_delete_ncert_markup", "delete_ncert_markup", json!({}));
            emit_invalidate(state, lan, "notices");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "list_board_sources" => {
            let res = crate::commands::mindmap_ncert_news_cmd::list_board_sources_lan_core()?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "refresh_board_news" => {
            let board_code_filter: Option<String> = arg_typed_opt(args, &["boardCodeFilter", "board_code_filter"])?;
            let state_code_filter: Option<String> = arg_typed_opt(args, &["stateCodeFilter", "state_code_filter"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::refresh_board_news_lan_core(state, board_code_filter, state_code_filter).await?;
            log_lan_audit(state, lan, "lan_refresh_board_news", "refresh_board_news", json!({}));
            emit_invalidate(state, lan, "notices");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "toggle_bookmark_news" => {
            let news_id: String = arg_typed(args, &["newsId", "news_id"])?;
            let is_bookmarked: i32 = arg_typed(args, &["isBookmarked", "is_bookmarked"])?;
            let res = crate::commands::mindmap_ncert_news_cmd::toggle_bookmark_news_lan_core(state, news_id, is_bookmarked)?;
            log_lan_audit(state, lan, "lan_toggle_bookmark_news", "toggle_bookmark_news", json!({}));
            emit_invalidate(state, lan, "notices");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_course_module" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: CourseModulePayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::lms_v2_cmd::upsert_course_module_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_course_module", "upsert_course_module", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "reorder_course_modules" => {
            let ordered_ids: Vec<String> = arg_typed(args, &["orderedIds", "ordered_ids"])?;
            let res = crate::commands::lms_v2_cmd::reorder_course_modules_lan_core(state, ordered_ids)?;
            log_lan_audit(state, lan, "lan_reorder_course_modules", "reorder_course_modules", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_class_activities_overview" => {
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let res = crate::commands::lms_v2_cmd::get_class_activities_overview_lan_core(state, class_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "clone_class_template" => {
            check_perm(lan, crate::security::rbac::Permission::YearRollover,)?;
            let source_class_id: String = arg_typed(args, &["sourceClassId", "source_class_id"])?;
            let new_academic_year: String = arg_typed(args, &["newAcademicYear", "new_academic_year"])?;
            let res = crate::commands::lms_v2_cmd::clone_class_template_lan_core(state, source_class_id, new_academic_year)?;
            log_lan_audit(state, lan, "lan_clone_class_template", "clone_class_template", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "generate_holistic_progress_card" => {
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let student_id: String = arg_typed(args, &["studentId", "student_id"])?;
            let academic_year: String = arg_typed(args, &["academicYear", "academic_year"])?;
            let term_code: String = arg_typed(args, &["termCode", "term_code"])?;
            let grading_scale: String = arg_typed(args, &["gradingScale", "grading_scale"])?;
            let res = crate::commands::lms_v2_cmd::generate_holistic_progress_card_lan_core(state, class_id, student_id, academic_year, term_code, grading_scale)?;
            log_lan_audit(state, lan, "lan_generate_holistic_progress_card", "generate_holistic_progress_card", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_holistic_progress_card" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: HolisticProgressCardPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::lms_v2_cmd::upsert_holistic_progress_card_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_holistic_progress_card", "upsert_holistic_progress_card", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "transition_marking_workflow" => {
            let submission_id: String = arg_typed(args, &["submissionId", "submission_id"])?;
            let next_stage: String = arg_typed(args, &["nextStage", "next_stage"])?;
            let blind_grading_enabled: bool = arg_typed(args, &["blindGradingEnabled", "blind_grading_enabled"])?;
            let res = crate::commands::lms_v2_cmd::transition_marking_workflow_lan_core(state, submission_id, next_stage, blind_grading_enabled)?;
            log_lan_audit(state, lan, "lan_transition_marking_workflow", "transition_marking_workflow", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "validate_exam_blueprint" => {
            let test_id: String = arg_typed(args, &["testId", "test_id"])?;
            let grade_level: i32 = arg_typed(args, &["gradeLevel", "grade_level"])?;
            let res = crate::commands::lms_v2_cmd::validate_exam_blueprint_lan_core(state, test_id, grade_level)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "regrade_test_question" => {
            let test_id: String = arg_typed(args, &["testId", "test_id"])?;
            let question_id: String = arg_typed(args, &["questionId", "question_id"])?;
            let new_awarded_marks: f64 = arg_typed(args, &["newAwardedMarks", "new_awarded_marks"])?;
            let reason: String = arg_typed(args, &["reason"])?;
            let res = crate::commands::lms_v2_cmd::regrade_test_question_lan_core(state, test_id, question_id, new_awarded_marks, reason)?;
            log_lan_audit(state, lan, "lan_regrade_test_question", "regrade_test_question", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "compute_test_item_analytics" => {
            let test_id: String = arg_typed(args, &["testId", "test_id"])?;
            let res = crate::commands::lms_v2_cmd::compute_test_item_analytics_lan_core(state, test_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_attendance_condonation" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: AttendanceCondonationPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::lms_v2_cmd::upsert_attendance_condonation_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_attendance_condonation", "upsert_attendance_condonation", json!({}));
            emit_invalidate(state, lan, "attendance");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_student_group" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: StudentGroupPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::lms_v2_cmd::upsert_student_group_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_student_group", "upsert_student_group", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_at_risk_students" => {
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let res = crate::commands::lms_v2_cmd::get_at_risk_students_lan_core(state, class_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_competency_framework" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: CompetencyFrameworkPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::lms_v2_cmd::upsert_competency_framework_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_competency_framework", "upsert_competency_framework", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "record_student_competency" => {
            let payload: StudentCompetencyPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::lms_v2_cmd::record_student_competency_lan_core(state, payload)?;
            log_lan_audit(state, lan, "lan_record_student_competency", "record_student_competency", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_class_competency_matrix" => {
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let res = crate::commands::lms_v2_cmd::get_class_competency_matrix_lan_core(state, class_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_badge" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: BadgePayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::lms_v2_cmd::upsert_badge_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_badge", "upsert_badge", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "award_badge" => {
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let student_id: String = arg_typed(args, &["studentId", "student_id"])?;
            let name: String = arg_typed(args, &["name"])?;
            let criteria: String = arg_typed(args, &["criteria"])?;
            let res = crate::commands::lms_v2_cmd::award_badge_lan_core(state, class_id, student_id, name, criteria)?;
            log_lan_audit(state, lan, "lan_award_badge", "award_badge", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_glossary_entry" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: GlossaryEntryPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::lms_v2_cmd::upsert_glossary_entry_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_glossary_entry", "upsert_glossary_entry", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_classroom_activity" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: ClassroomActivityPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::lms_v2_cmd::upsert_classroom_activity_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_classroom_activity", "upsert_classroom_activity", json!({}));
            emit_invalidate(state, lan, "timetable");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_report_template" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: ReportTemplatePayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::lms_v2_cmd::upsert_report_template_lan_core(state, id, payload)?;
            log_lan_audit(state, lan, "lan_upsert_report_template", "upsert_report_template", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "run_custom_report" => {
            let data_source: String = arg_typed(args, &["dataSource", "data_source"])?;
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let res = crate::commands::lms_v2_cmd::run_custom_report_lan_core(state, data_source, class_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_ai_settings" => {
            let res = crate::commands::lms_v2_cmd::get_ai_settings_lan_core(state)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "ai_run_action" => {
            let request: AiActionRequest = arg_typed(args, &["request"])?;
            let res = crate::commands::lms_v2_cmd::ai_run_action_lan_core(state, request).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "list_exam_verification_boards" => {
            let res = crate::commands::lms_v2_cmd::list_exam_verification_boards_lan_core();
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_saved_student_exam_results" => {
            let student_id: String = arg_typed(args, &["studentId", "student_id"])?;
            let res = crate::commands::lms_v2_cmd::get_saved_student_exam_results_lan_core(state, student_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "fetch_student_exam_results" => {
            let student_id: String = arg_typed(args, &["studentId", "student_id"])?;
            let board_code: String = arg_typed(args, &["boardCode", "board_code"])?;
            let doc_type: String = arg_typed(args, &["docType", "doc_type"])?;
            let roll_no: String = arg_typed(args, &["rollNo", "roll_no"])?;
            let passing_year: String = arg_typed(args, &["passingYear", "passing_year"])?;
            let dob: String = arg_typed(args, &["dob"])?;
            let res = crate::commands::lms_v2_cmd::fetch_student_exam_results_lan_core(state, student_id, board_code, doc_type, roll_no, passing_year, dob).await?;
            log_lan_audit(state, lan, "lan_fetch_student_exam_results", "fetch_student_exam_results", json!({}));
            emit_invalidate(state, lan, "tests");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_get_readiness_report" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let academic_year: String = arg_typed(args, &["academicYear", "academic_year"])?;
            let res = crate::commands::eoms_cmd::eoms_get_readiness_report_lan_core(state, academic_year)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_upsert_governance_record" => {
            check_perm(lan, crate::security::rbac::Permission::ManageEoms)?;
            let payload: Value = arg_typed(args, &["payload"])?;
            let res = crate::commands::eoms_cmd::eoms_upsert_governance_record_lan_core(state, payload)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_list_governance_records" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let record_kind: Option<String> = arg_typed_opt(args, &["recordKind", "record_kind"])?;
            let academic_year: Option<String> = arg_typed_opt(args, &["academicYear", "academic_year"])?;
            let res = crate::commands::eoms_cmd::eoms_list_governance_records_lan_core(state, record_kind, academic_year)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_upsert_planning_item" => {
            check_perm(lan, crate::security::rbac::Permission::ManageEoms)?;
            let payload: Value = arg_typed(args, &["payload"])?;
            let res = crate::commands::eoms_cmd::eoms_upsert_planning_item_lan_core(state, payload)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_list_planning_items" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let item_kind: Option<String> = arg_typed_opt(args, &["itemKind", "item_kind"])?;
            let status: Option<String> = arg_typed_opt(args, &["status"])?;
            let res = crate::commands::eoms_cmd::eoms_list_planning_items_lan_core(state, item_kind, status)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_upsert_educator_competency" => {
            check_perm(lan, crate::security::rbac::Permission::ManageEoms)?;
            let payload: Value = arg_typed(args, &["payload"])?;
            let res = crate::commands::eoms_cmd::eoms_upsert_educator_competency_lan_core(state, payload)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_get_educator_cpd_summary" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let academic_year: String = arg_typed(args, &["academicYear", "academic_year"])?;
            let res = crate::commands::eoms_cmd::eoms_get_educator_cpd_summary_lan_core(state, academic_year)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_upsert_documented_info" => {
            check_perm(lan, crate::security::rbac::Permission::ManageEoms)?;
            let payload: Value = arg_typed(args, &["payload"])?;
            let res = crate::commands::eoms_cmd::eoms_upsert_documented_info_lan_core(state, payload)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_list_documented_info" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let lifecycle_status: Option<String> = arg_typed_opt(args, &["lifecycleStatus", "lifecycle_status"])?;
            let res = crate::commands::eoms_cmd::eoms_list_documented_info_lan_core(state, lifecycle_status)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_upsert_external_provider" => {
            check_perm(lan, crate::security::rbac::Permission::ManageEoms)?;
            let payload: Value = arg_typed(args, &["payload"])?;
            let res = crate::commands::eoms_cmd::eoms_upsert_external_provider_lan_core(state, payload)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_list_external_providers" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let res = crate::commands::eoms_cmd::eoms_list_external_providers_lan_core(state)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_upsert_student_iep" => {
            check_perm(lan, crate::security::rbac::Permission::ManageEoms)?;
            let payload: Value = arg_typed(args, &["payload"])?;
            let res = crate::commands::eoms_cmd::eoms_upsert_student_iep_lan_core(state, payload)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_list_student_ieps" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let class_id: Option<String> = arg_typed_opt(args, &["classId", "class_id"])?;
            let academic_year: Option<String> = arg_typed_opt(args, &["academicYear", "academic_year"])?;
            let res = crate::commands::eoms_cmd::eoms_list_student_ieps_lan_core(state, class_id, academic_year)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_resolve_exam_accommodations" => {
            let student_id: String = arg_typed(args, &["studentId", "student_id"])?;
            let base_duration_mins: u32 = arg_typed(args, &["baseDurationMins", "base_duration_mins"])?;
            let res = crate::commands::eoms_cmd::eoms_resolve_exam_accommodations_lan_core(state, student_id, base_duration_mins)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_upsert_assessment_governance" => {
            check_perm(lan, crate::security::rbac::Permission::ManageEoms)?;
            let payload: Value = arg_typed(args, &["payload"])?;
            let res = crate::commands::eoms_cmd::eoms_upsert_assessment_governance_lan_core(state, payload)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_list_assessment_governance" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let gov_kind: Option<String> = arg_typed_opt(args, &["govKind", "gov_kind"])?;
            let target_entity_id: Option<String> = arg_typed_opt(args, &["targetEntityId", "target_entity_id"])?;
            let res = crate::commands::eoms_cmd::eoms_list_assessment_governance_lan_core(state, gov_kind, target_entity_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_check_grader_coi" => {
            let grader_id: String = arg_typed(args, &["graderId", "grader_id"])?;
            let student_id: String = arg_typed(args, &["studentId", "student_id"])?;
            let res = crate::commands::eoms_cmd::eoms_check_grader_coi_lan_core(state, grader_id, student_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_submit_satisfaction_survey" => {
            check_perm(lan, crate::security::rbac::Permission::ManageEoms)?;
            let payload: Value = arg_typed(args, &["payload"])?;
            let res = crate::commands::eoms_cmd::eoms_submit_satisfaction_survey_lan_core(state, payload)?;
            log_lan_audit(state, lan, "lan_eoms_submit_satisfaction_survey", "eoms_submit_satisfaction_survey", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_get_satisfaction_summary" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let academic_year: String = arg_typed(args, &["academicYear", "academic_year"])?;
            let res = crate::commands::eoms_cmd::eoms_get_satisfaction_summary_lan_core(state, academic_year)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_upsert_internal_audit" => {
            check_perm(lan, crate::security::rbac::Permission::ManageEoms)?;
            let payload: Value = arg_typed(args, &["payload"])?;
            let res = crate::commands::eoms_cmd::eoms_upsert_internal_audit_lan_core(state, payload)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_list_internal_audits" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let audit_cycle: Option<String> = arg_typed_opt(args, &["auditCycle", "audit_cycle"])?;
            let res = crate::commands::eoms_cmd::eoms_list_internal_audits_lan_core(state, audit_cycle)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_validate_auditor_independence" => {
            let auditor_id: String = arg_typed(args, &["auditorId", "auditor_id"])?;
            let clause_ref: String = arg_typed(args, &["clauseRef", "clause_ref"])?;
            let owner_id: Option<String> = arg_typed_opt(args, &["ownerId", "owner_id"])?;
            let res = crate::commands::eoms_cmd::eoms_validate_auditor_independence_lan_core(state, auditor_id, clause_ref, owner_id)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_upsert_capa" => {
            check_perm(lan, crate::security::rbac::Permission::ManageEoms)?;
            let payload: Value = arg_typed(args, &["payload"])?;
            let res = crate::commands::eoms_cmd::eoms_upsert_capa_lan_core(state, payload)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_list_capas" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let status: Option<String> = arg_typed_opt(args, &["status"])?;
            let res = crate::commands::eoms_cmd::eoms_list_capas_lan_core(state, status)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_generate_management_review_packet" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let academic_year: String = arg_typed(args, &["academicYear", "academic_year"])?;
            let res = crate::commands::eoms_cmd::eoms_generate_management_review_packet_lan_core(state, academic_year)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_save_management_review" => {
            check_perm(lan, crate::security::rbac::Permission::ManageEoms)?;
            let payload: Value = arg_typed(args, &["payload"])?;
            let res = crate::commands::eoms_cmd::eoms_save_management_review_lan_core(state, payload)?;
            log_lan_audit(state, lan, "lan_eoms_save_management_review", "eoms_save_management_review", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_list_management_reviews" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let res = crate::commands::eoms_cmd::eoms_list_management_reviews_lan_core(state)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "eoms_query_audit_trail" => {
            check_perm(lan, crate::security::rbac::Permission::ViewEoms)?;
            let event_type: Option<String> = arg_typed_opt(args, &["eventType", "event_type"])?;
            let actor_id: Option<String> = arg_typed_opt(args, &["actorId", "actor_id"])?;
            let search: Option<String> = arg_typed_opt(args, &["search"])?;
            let limit: Option<usize> = arg_typed_opt(args, &["limit"])?;
            let res = crate::commands::eoms_cmd::eoms_query_audit_trail_lan_core(state, event_type, actor_id, search, limit)?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "indic_list_languages" => {
            let res = crate::commands::indic_ime_cmd::indic_list_languages_lan_core(state).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "indic_transliterate" => {
            let lang_code: String = arg_typed(args, &["langCode", "lang_code"])?;
            let input: String = arg_typed(args, &["input"])?;
            let limit: Option<u32> = arg_typed_opt(args, &["limit"])?;
            let res = crate::commands::indic_ime_cmd::indic_transliterate_lan_core(state, lang_code, input, limit).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "indic_reverse_transliterate" => {
            let lang_code: String = arg_typed(args, &["langCode", "lang_code"])?;
            let indic_text: String = arg_typed(args, &["indicText", "indic_text"])?;
            let res = crate::commands::indic_ime_cmd::indic_reverse_transliterate_lan_core(lang_code, indic_text).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "indic_learn_word" => {
            let lang_code: String = arg_typed(args, &["langCode", "lang_code"])?;
            let roman_key: String = arg_typed(args, &["romanKey", "roman_key"])?;
            let indic_word: String = arg_typed(args, &["indicWord", "indic_word"])?;
            let res = crate::commands::indic_ime_cmd::indic_learn_word_lan_core(state, lang_code, roman_key, indic_word).await?;
            log_lan_audit(state, lan, "lan_indic_learn_word", "indic_learn_word", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "indic_unlearn_word" => {
            let lang_code: String = arg_typed(args, &["langCode", "lang_code"])?;
            let indic_word: String = arg_typed(args, &["indicWord", "indic_word"])?;
            let res = crate::commands::indic_ime_cmd::indic_unlearn_word_lan_core(state, lang_code, indic_word).await?;
            log_lan_audit(state, lan, "lan_indic_unlearn_word", "indic_unlearn_word", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "indic_recent_learned" => {
            let lang_code: String = arg_typed(args, &["langCode", "lang_code"])?;
            let page: u32 = arg_typed(args, &["page"])?;
            let page_size: u32 = arg_typed(args, &["pageSize", "page_size"])?;
            let res = crate::commands::indic_ime_cmd::indic_recent_learned_lan_core(state, lang_code, page, page_size).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "indic_train_from_ncert_book" => {
            let lang_code: String = arg_typed(args, &["langCode", "lang_code"])?;
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let res = crate::commands::indic_ime_cmd::indic_train_from_ncert_book_lan_core(state, lang_code, book_id).await?;
            log_lan_audit(state, lan, "lan_indic_train_from_ncert_book", "indic_train_from_ncert_book", json!({}));
            emit_invalidate(state, lan, "notices");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "proofread_indic_page_layout" => {
            let req: ProofreadPageRequest = arg_typed(args, &["req"])?;
            let res = crate::commands::indic_ime_cmd::proofread_indic_page_layout_lan_core(state, req).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "proofread_indic_text" => {
            let lang_code: Option<String> = arg_typed_opt(args, &["langCode", "lang_code"])?;
            let text: String = arg_typed(args, &["text"])?;
            let res = crate::commands::indic_ime_cmd::proofread_indic_text_lan_core(state, lang_code, text).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_indic_proofread_override" => {
            let lang_code: String = arg_typed(args, &["langCode", "lang_code"])?;
            let surface_form: String = arg_typed(args, &["surfaceForm", "surface_form"])?;
            let resolved_form: String = arg_typed(args, &["resolvedForm", "resolved_form"])?;
            let action: String = arg_typed(args, &["action"])?;
            let res = crate::commands::indic_ime_cmd::save_indic_proofread_override_lan_core(state, lang_code, surface_form, resolved_form, action).await?;
            log_lan_audit(state, lan, "lan_save_indic_proofread_override", "save_indic_proofread_override", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "translate_text_sarvam" => {
            let req: crate::engines::sarvam_translate::SarvamTranslateRequest = arg_typed(args, &["req"])?;
            let res = crate::commands::indic_ime_cmd::translate_text_sarvam_lan_core(state, req).await?;
            log_lan_audit(state, lan, "lan_translate_text_sarvam", "translate_text_sarvam", json!({}));
            emit_invalidate(state, lan, "classes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "stardict_list_catalog" => {
            let res = crate::commands::stardict_cmd::stardict_list_catalog_lan_core(state).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "stardict_list_installed_packs" => {
            let res = crate::commands::stardict_cmd::stardict_list_installed_packs_lan_core(state).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "stardict_lookup_word" => {
            let query: String = arg_typed(args, &["query"])?;
            let lang_code: Option<String> = arg_typed_opt(args, &["langCode", "lang_code"])?;
            let limit: Option<u32> = arg_typed_opt(args, &["limit"])?;
            let res = crate::commands::stardict_cmd::stardict_lookup_word_lan_core(state, query, lang_code, limit).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "stardict_suggest_headwords" => {
            let prefix: String = arg_typed(args, &["prefix"])?;
            let lang_code: Option<String> = arg_typed_opt(args, &["langCode", "lang_code"])?;
            let limit: Option<u32> = arg_typed_opt(args, &["limit"])?;
            let res = crate::commands::stardict_cmd::stardict_suggest_headwords_lan_core(state, prefix, lang_code, limit).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_slide_engine_status" => {
            let res = crate::commands::slideshow_cmd::get_slide_engine_status_lan_core(state).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "create_slide_deck" => {
            let title: String = arg_typed(args, &["title"])?;
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let subject_code: String = arg_typed(args, &["subjectCode", "subject_code"])?;
            let template: Option<String> = arg_typed_opt(args, &["template"])?;
            let theme_id: Option<String> = arg_typed_opt(args, &["themeId", "theme_id"])?;
            let res = crate::commands::slideshow_cmd::create_slide_deck_lan_core(state, title, class_id, subject_code, template, theme_id).await?;
            log_lan_audit(state, lan, "lan_create_slide_deck", "create_slide_deck", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "read_slide_deck_bytes" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let res = crate::commands::slideshow_cmd::read_slide_deck_bytes_lan_core(state, deck_id).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_slide_deck_bytes" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let raw_bytes: Vec<u8> = arg_typed(args, &["rawBytes", "raw_bytes"])?;
            let metadata_patch: Option<SlideDeckPayload> = arg_typed_opt(args, &["metadataPatch", "metadata_patch"])?;
            let res = crate::commands::slideshow_cmd::save_slide_deck_bytes_lan_core(state, deck_id, raw_bytes, metadata_patch).await?;
            log_lan_audit(state, lan, "lan_save_slide_deck_bytes", "save_slide_deck_bytes", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "export_slide_deck" => {
            let mut req: SlideExportRequest = arg_typed(args, &["req"])?;
            let fmt = req.format.to_ascii_lowercase();
            let ext = match fmt.as_str() {
                "jpeg" => "jpg",
                other => other,
            };
            let raw_name = std::path::Path::new(&req.dest_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("presentation");
            let safe_stem: String = raw_name
                .trim_end_matches(&format!(".{ext}"))
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' })
                .collect();
            let filename = format!(
                "{}.{}",
                if safe_stem.is_empty() { "presentation" } else { &safe_stem },
                ext
            );
            let export_dir = state.lan_exports_dir();
            std::fs::create_dir_all(&export_dir)?;
            let tmp_path = export_dir.join(format!("tmp_slide_{}.{}", uuid::Uuid::new_v4().simple(), ext));
            req.dest_path = tmp_path.to_string_lossy().to_string();
            let res = crate::commands::slideshow_cmd::export_slide_deck_lan_core(state, req).await;
            let bytes = match res {
                Ok(_) => {
                    let b = std::fs::read(&tmp_path);
                    let _ = std::fs::remove_file(&tmp_path);
                    b?
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp_path);
                    return Err(e);
                }
            };
            let mime = match fmt.as_str() {
                "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
                "potx" => "application/vnd.openxmlformats-officedocument.presentationml.template",
                "ppsx" => "application/vnd.openxmlformats-officedocument.presentationml.slideshow",
                "pdf" => "application/pdf",
                "png" => "image/png",
                "jpeg" | "jpg" => "image/jpeg",
                "gif" => "image/gif",
                "md" => "text/markdown; charset=utf-8",
                "txt" => "text/plain; charset=utf-8",
                "rtf" => "application/rtf",
                _ => "application/octet-stream",
            };
            let mut ticket = crate::engines::school_lan_rpc::register_download_ticket(
                state,
                lan,
                &filename,
                mime,
                &bytes,
            )?;
            if let Some(obj) = ticket.as_object_mut() {
                obj.insert("path".into(), json!(filename));
                obj.insert("format".into(), json!(fmt));
                obj.insert("bytes".into(), json!(bytes.len()));
            }
            Some(Ok(ticket))
        }
        "slide_ir_export_html" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let raw_dest: String = arg_typed_opt(args, &["destPath", "dest_path"])?.unwrap_or_else(|| "presentation.html".into());
            let raw_name = std::path::Path::new(&raw_dest)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("presentation.html");
            let safe_stem: String = raw_name
                .trim_end_matches(".html")
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' })
                .collect();
            let filename = format!("{}.html", if safe_stem.is_empty() { "presentation" } else { &safe_stem });
            let export_dir = state.lan_exports_dir();
            std::fs::create_dir_all(&export_dir)?;
            let tmp_path = export_dir.join(format!("tmp_slide_{}.html", uuid::Uuid::new_v4().simple()));
            let tmp_str = tmp_path.to_string_lossy().to_string();
            let res = crate::commands::slideshow_cmd::slide_ir_export_html_lan_core(state, deck_id, tmp_str).await;
            let bytes = match res {
                Ok(_) => {
                    let b = std::fs::read(&tmp_path);
                    let _ = std::fs::remove_file(&tmp_path);
                    b?
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp_path);
                    return Err(e);
                }
            };
            let mut ticket = crate::engines::school_lan_rpc::register_download_ticket(
                state,
                lan,
                &filename,
                "text/html; charset=utf-8",
                &bytes,
            )?;
            if let Some(obj) = ticket.as_object_mut() {
                obj.insert("path".into(), json!(filename));
                obj.insert("format".into(), json!("html"));
                obj.insert("bytes".into(), json!(bytes.len()));
            }
            Some(Ok(ticket))
        }
        "import_presentation_file" => {
            let file_ref: String = arg_typed(args, &["sourcePath", "source_path"])?;
            let class_id: String = arg_typed_opt(args, &["classId", "class_id"])?.unwrap_or_default();
            let subject_code: String = arg_typed_opt(args, &["subjectCode", "subject_code"])?.unwrap_or_else(|| "GEN".into());
            let (safe_path, original_name) = crate::engines::school_lan_rpc::resolve_lan_upload_ref(state, &file_ref)?;
            let mut res = crate::commands::slideshow_cmd::import_presentation_file_lan_core(
                state,
                safe_path.to_string_lossy().to_string(),
                class_id,
                subject_code,
            )
            .await?;
            // Keep human-readable uploaded filename as deck title instead of temp uuid
            if let Some(stem) = std::path::Path::new(&original_name).file_stem().and_then(|s| s.to_str()) {
                let clean = stem.trim();
                if !clean.is_empty() && res.deck.payload.title != clean {
                    res.deck.payload.title = clean.to_string();
                    let _ = state.with_pool(|pool| {
                        crate::storage::repo::upsert_json(
                            pool,
                            crate::storage::repo::Table::Presentations,
                            &res.deck.id,
                            1,
                            &res.deck.payload,
                        )
                    });
                }
            }
            log_lan_audit(state, lan, "lan_import_presentation_file", &res.deck.id, json!({ "filename": original_name }));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "render_slide_previews" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let slide_index: Option<u32> = arg_typed_opt(args, &["slideIndex", "slide_index"])?;
            let scale: Option<f32> = arg_typed_opt(args, &["scale"])?;
            let res = crate::commands::slideshow_cmd::render_slide_previews_lan_core(state, deck_id, slide_index, scale).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "render_transition_preview" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let slide_index: u32 = arg_typed(args, &["slideIndex", "slide_index"])?;
            let timestamps: Vec<f32> = arg_typed(args, &["timestamps"])?;
            let res = crate::commands::slideshow_cmd::render_transition_preview_lan_core(state, deck_id, slide_index, timestamps).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "execute_slide_commands" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let commands: Vec<Value> = arg_typed(args, &["commands"])?;
            let res = crate::commands::slideshow_cmd::execute_slide_commands_lan_core(state, deck_id, commands).await?;
            log_lan_audit(state, lan, "lan_execute_slide_commands", "execute_slide_commands", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "list_slide_engine_commands" => {
            let filter: Option<String> = arg_typed_opt(args, &["filter"])?;
            let res = crate::commands::slideshow_cmd::list_slide_engine_commands_lan_core(filter).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "inspect_slide_deck" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let res = crate::commands::slideshow_cmd::inspect_slide_deck_lan_core(state, deck_id).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "inspect_slide_shapes" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let slide_index: u32 = arg_typed(args, &["slideIndex", "slide_index"])?;
            let res = crate::commands::slideshow_cmd::inspect_slide_shapes_lan_core(state, deck_id, slide_index).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "generate_deck_from_study_plan" => {
            let study_plan_id: String = arg_typed(args, &["studyPlanId", "study_plan_id"])?;
            let theme_id: Option<String> = arg_typed_opt(args, &["themeId", "theme_id"])?;
            let res = crate::commands::slideshow_cmd::generate_deck_from_study_plan_lan_core(state, study_plan_id, theme_id).await?;
            log_lan_audit(state, lan, "lan_generate_deck_from_study_plan", "generate_deck_from_study_plan", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "generate_deck_from_ncert_chapter" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let chapter_id: String = arg_typed(args, &["chapterId", "chapter_id"])?;
            let theme_id: Option<String> = arg_typed_opt(args, &["themeId", "theme_id"])?;
            let class_id: Option<String> = arg_typed_opt(args, &["classId", "class_id"])?;
            let res = crate::commands::slideshow_cmd::generate_deck_from_ncert_chapter_lan_core(state, book_id, chapter_id, theme_id, class_id).await?;
            log_lan_audit(state, lan, "lan_generate_deck_from_ncert_chapter", "generate_deck_from_ncert_chapter", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "generate_quiz_deck_from_questions" => {
            let question_ids: Vec<String> = arg_typed(args, &["questionIds", "question_ids"])?;
            let title: String = arg_typed(args, &["title"])?;
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let subject_code: String = arg_typed(args, &["subjectCode", "subject_code"])?;
            let theme_id: Option<String> = arg_typed_opt(args, &["themeId", "theme_id"])?;
            let res = crate::commands::slideshow_cmd::generate_quiz_deck_from_questions_lan_core(state, question_ids, title, class_id, subject_code, theme_id).await?;
            log_lan_audit(state, lan, "lan_generate_quiz_deck_from_questions", "generate_quiz_deck_from_questions", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_load" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_load_lan_core(state, deck_id).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_upsert_element" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let h: usize = arg_typed(args, &["h"])?;
            let v: usize = arg_typed(args, &["v"])?;
            let element: crate::engines::slide_studio_rs::SlideElement = arg_typed(args, &["element"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_upsert_element_lan_core(state, deck_id, h, v, element).await?;
            log_lan_audit(state, lan, "lan_slide_ir_upsert_element", "slide_ir_upsert_element", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_delete_element" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let h: usize = arg_typed(args, &["h"])?;
            let v: usize = arg_typed(args, &["v"])?;
            let element_id: String = arg_typed(args, &["elementId", "element_id"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_delete_element_lan_core(state, deck_id, h, v, element_id).await?;
            log_lan_audit(state, lan, "lan_slide_ir_delete_element", "slide_ir_delete_element", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_add_slide" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let h: usize = arg_typed(args, &["h"])?;
            let v: usize = arg_typed(args, &["v"])?;
            let direction: String = arg_typed(args, &["direction"])?;
            let layout: String = arg_typed(args, &["layout"])?;
            let title: String = arg_typed(args, &["title"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_add_slide_lan_core(state, deck_id, h, v, direction, layout, title).await?;
            log_lan_audit(state, lan, "lan_slide_ir_add_slide", "slide_ir_add_slide", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_delete_slide" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let h: usize = arg_typed(args, &["h"])?;
            let v: usize = arg_typed(args, &["v"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_delete_slide_lan_core(state, deck_id, h, v).await?;
            log_lan_audit(state, lan, "lan_slide_ir_delete_slide", "slide_ir_delete_slide", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_duplicate_slide" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let h: usize = arg_typed(args, &["h"])?;
            let v: usize = arg_typed(args, &["v"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_duplicate_slide_lan_core(state, deck_id, h, v).await?;
            log_lan_audit(state, lan, "lan_slide_ir_duplicate_slide", "slide_ir_duplicate_slide", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_reorder_slides" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let from_h: usize = arg_typed(args, &["fromH", "from_h"])?;
            let from_v: usize = arg_typed(args, &["fromV", "from_v"])?;
            let to_h: usize = arg_typed(args, &["toH", "to_h"])?;
            let to_v: usize = arg_typed(args, &["toV", "to_v"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_reorder_slides_lan_core(state, deck_id, from_h, from_v, to_h, to_v).await?;
            log_lan_audit(state, lan, "lan_slide_ir_reorder_slides", "slide_ir_reorder_slides", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_update_slide_meta" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let h: usize = arg_typed(args, &["h"])?;
            let v: usize = arg_typed(args, &["v"])?;
            let patch: crate::engines::slide_studio_rs::SlideMetaPatch = arg_typed(args, &["patch"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_update_slide_meta_lan_core(state, deck_id, h, v, patch).await?;
            log_lan_audit(state, lan, "lan_slide_ir_update_slide_meta", "slide_ir_update_slide_meta", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_undo" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_undo_lan_core(state, deck_id).await?;
            log_lan_audit(state, lan, "lan_slide_ir_undo", "slide_ir_undo", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_redo" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_redo_lan_core(state, deck_id).await?;
            log_lan_audit(state, lan, "lan_slide_ir_redo", "slide_ir_redo", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_compute_auto_animate" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let from_h: usize = arg_typed(args, &["fromH", "from_h"])?;
            let from_v: usize = arg_typed(args, &["fromV", "from_v"])?;
            let to_h: usize = arg_typed(args, &["toH", "to_h"])?;
            let to_v: usize = arg_typed(args, &["toV", "to_v"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_compute_auto_animate_lan_core(state, deck_id, from_h, from_v, to_h, to_v).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_compile_markdown" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let markdown: String = arg_typed(args, &["markdown"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_compile_markdown_lan_core(state, deck_id, markdown).await?;
            log_lan_audit(state, lan, "lan_slide_ir_compile_markdown", "slide_ir_compile_markdown", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_read_media_data_url" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let relpath: String = arg_typed(args, &["relpath"])?;
            if relpath.contains("..") || relpath.starts_with('/') || relpath.starts_with('\\') { return Err(AppError::Forbidden("Path traversal blocked.".into())); }
            let res = crate::commands::slideshow_cmd::slide_ir_read_media_data_url_lan_core(state, deck_id, relpath).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_save_media" => {
            let deck_id: String = arg_typed(args, &["deckId", "deck_id"])?;
            let filename: String = arg_typed(args, &["filename"])?;
            let base64_data: String = arg_typed(args, &["base64Data", "base64_data"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_save_media_lan_core(state, deck_id, filename, base64_data).await?;
            log_lan_audit(state, lan, "lan_slide_ir_save_media", "slide_ir_save_media", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "slide_ir_clone_slides" => {
            let target_deck_id: String = arg_typed(args, &["targetDeckId", "target_deck_id"])?;
            let source_deck_id: String = arg_typed(args, &["sourceDeckId", "source_deck_id"])?;
            let slide_indices: Vec<usize> = arg_typed(args, &["slideIndices", "slide_indices"])?;
            let keep_source_theme: Option<bool> = arg_typed_opt(args, &["keepSourceTheme", "keep_source_theme"])?;
            let res = crate::commands::slideshow_cmd::slide_ir_clone_slides_lan_core(state, target_deck_id, source_deck_id, slide_indices, keep_source_theme).await?;
            log_lan_audit(state, lan, "lan_slide_ir_clone_slides", "slide_ir_clone_slides", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_notes_engine_status" => {
            let res = crate::commands::prepare_notes_cmd::get_notes_engine_status_lan_core(state).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "create_prepared_note" => {
            let title: String = arg_typed(args, &["title"])?;
            let class_id: String = arg_typed(args, &["classId", "class_id"])?;
            let subject_code: String = arg_typed(args, &["subjectCode", "subject_code"])?;
            let language_code: String = arg_typed(args, &["languageCode", "language_code"])?;
            let template: Option<String> = arg_typed_opt(args, &["template"])?;
            let res = crate::commands::prepare_notes_cmd::create_prepared_note_lan_core(state, title, class_id, subject_code, language_code, template).await?;
            log_lan_audit(state, lan, "lan_create_prepared_note", "create_prepared_note", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "read_prepared_note_bytes" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let res = crate::commands::prepare_notes_cmd::read_prepared_note_bytes_lan_core(state, note_id).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "read_prepared_note_text" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let res = crate::commands::prepare_notes_cmd::read_prepared_note_text_lan_core(state, note_id).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_prepared_note_bytes" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let raw_bytes: Vec<u8> = arg_typed(args, &["rawBytes", "raw_bytes"])?;
            let metadata_patch: Option<PreparedNotePayload> = arg_typed_opt(args, &["metadataPatch", "metadata_patch"])?;
            let res = crate::commands::prepare_notes_cmd::save_prepared_note_bytes_lan_core(state, note_id, raw_bytes, metadata_patch).await?;
            log_lan_audit(state, lan, "lan_save_prepared_note_bytes", "save_prepared_note_bytes", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_prepared_note_markdown" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let markdown: String = arg_typed(args, &["markdown"])?;
            let res = crate::commands::prepare_notes_cmd::save_prepared_note_markdown_lan_core(state, note_id, markdown).await?;
            log_lan_audit(state, lan, "lan_save_prepared_note_markdown", "save_prepared_note_markdown", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "read_prepared_note_markdown" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let res = crate::commands::prepare_notes_cmd::read_prepared_note_markdown_lan_core(state, note_id).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "render_prepared_note_preview" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let page: Option<u32> = arg_typed_opt(args, &["page"])?;
            let scale: Option<f32> = arg_typed_opt(args, &["scale"])?;
            let res = crate::commands::prepare_notes_cmd::render_prepared_note_preview_lan_core(state, note_id, page, scale).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "delete_prepared_note" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let res = crate::commands::prepare_notes_cmd::delete_prepared_note_lan_core(state, note_id).await?;
            log_lan_audit(state, lan, "lan_delete_prepared_note", "delete_prepared_note", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "execute_note_commands" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let commands: Vec<Value> = arg_typed(args, &["commands"])?;
            let author: Option<String> = arg_typed_opt(args, &["author"])?;
            let res = crate::commands::prepare_notes_cmd::execute_note_commands_lan_core(state, note_id, commands, author).await?;
            log_lan_audit(state, lan, "lan_execute_note_commands", "execute_note_commands", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "list_note_engine_commands" => {
            let filter: Option<String> = arg_typed_opt(args, &["filter"])?;
            let res = crate::commands::prepare_notes_cmd::list_note_engine_commands_lan_core(filter).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "draft_note_from_ncert_chapter" => {
            let book_id: String = arg_typed(args, &["bookId", "book_id"])?;
            let chapter_id: String = arg_typed(args, &["chapterId", "chapter_id"])?;
            let language_code: String = arg_typed(args, &["languageCode", "language_code"])?;
            let res = crate::commands::prepare_notes_cmd::draft_note_from_ncert_chapter_lan_core(state, book_id, chapter_id, language_code).await?;
            log_lan_audit(state, lan, "lan_draft_note_from_ncert_chapter", "draft_note_from_ncert_chapter", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "draft_note_from_study_plan" => {
            let study_plan_id: String = arg_typed(args, &["studyPlanId", "study_plan_id"])?;
            let language_code: String = arg_typed(args, &["languageCode", "language_code"])?;
            let res = crate::commands::prepare_notes_cmd::draft_note_from_study_plan_lan_core(state, study_plan_id, language_code).await?;
            log_lan_audit(state, lan, "lan_draft_note_from_study_plan", "draft_note_from_study_plan", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "send_note_to_slideshow" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let theme_id: Option<String> = arg_typed_opt(args, &["themeId", "theme_id"])?;
            let res = crate::commands::prepare_notes_cmd::send_note_to_slideshow_lan_core(state, note_id, theme_id).await?;
            log_lan_audit(state, lan, "lan_send_note_to_slideshow", "send_note_to_slideshow", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "create_note_workspace" => {
            let name: String = arg_typed(args, &["name"])?;
            let template: String = arg_typed(args, &["template"])?;
            let res = crate::commands::prepare_notes_studio_cmd::create_note_workspace_lan_core(state, name, template).await?;
            log_lan_audit(state, lan, "lan_create_note_workspace", "create_note_workspace", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "upsert_note_filter" => {
            let id: Option<String> = arg_typed_opt(args, &["id"])?;
            let payload: NoteFilterPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::prepare_notes_studio_cmd::upsert_note_filter_lan_core(state, id, payload).await?;
            log_lan_audit(state, lan, "lan_upsert_note_filter", "upsert_note_filter", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "delete_note_filter" => {
            let filter_id: String = arg_typed(args, &["filterId", "filter_id"])?;
            let res = crate::commands::prepare_notes_studio_cmd::delete_note_filter_lan_core(state, filter_id).await?;
            log_lan_audit(state, lan, "lan_delete_note_filter", "delete_note_filter", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "update_prepared_note_meta" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let patch: NoteMetaPatch = arg_typed(args, &["patch"])?;
            let res = crate::commands::prepare_notes_studio_cmd::update_prepared_note_meta_lan_core(state, note_id, patch).await?;
            log_lan_audit(state, lan, "lan_update_prepared_note_meta", "update_prepared_note_meta", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "duplicate_prepared_note" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let res = crate::commands::prepare_notes_studio_cmd::duplicate_prepared_note_lan_core(state, note_id).await?;
            log_lan_audit(state, lan, "lan_duplicate_prepared_note", "duplicate_prepared_note", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "glue_prepared_notes" => {
            let primary_note_id: String = arg_typed(args, &["primaryNoteId", "primary_note_id"])?;
            let secondary_note_id: String = arg_typed(args, &["secondaryNoteId", "secondary_note_id"])?;
            let res = crate::commands::prepare_notes_studio_cmd::glue_prepared_notes_lan_core(state, primary_note_id, secondary_note_id).await?;
            log_lan_audit(state, lan, "lan_glue_prepared_notes", "glue_prepared_notes", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "create_note_snapshot" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let label: String = arg_typed(args, &["label"])?;
            let content: String = arg_typed(args, &["content"])?;
            let res = crate::commands::prepare_notes_studio_cmd::create_note_snapshot_lan_core(state, note_id, label, content).await?;
            log_lan_audit(state, lan, "lan_create_note_snapshot", "create_note_snapshot", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "restore_note_snapshot" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let snapshot_id: String = arg_typed(args, &["snapshotId", "snapshot_id"])?;
            let res = crate::commands::prepare_notes_studio_cmd::restore_note_snapshot_lan_core(state, note_id, snapshot_id).await?;
            log_lan_audit(state, lan, "lan_restore_note_snapshot", "restore_note_snapshot", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "list_note_backlinks" => {
            let note_id: String = arg_typed(args, &["noteId", "note_id"])?;
            let res = crate::commands::prepare_notes_studio_cmd::list_note_backlinks_lan_core(state, note_id).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "analyze_note_writing" => {
            let text: String = arg_typed(args, &["text"])?;
            let language_code: String = arg_typed(args, &["languageCode", "language_code"])?;
            let include_deep_grammar: bool = arg_typed(args, &["includeDeepGrammar", "include_deep_grammar"])?;
            let res = crate::commands::prepare_notes_studio_cmd::analyze_note_writing_lan_core(state, text, language_code, include_deep_grammar).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "apply_note_proofing_fix" => {
            let text: String = arg_typed(args, &["text"])?;
            let issue: ProofingIssue = arg_typed(args, &["issue"])?;
            let res = crate::commands::prepare_notes_studio_cmd::apply_note_proofing_fix_lan_core(text, issue).await?;
            log_lan_audit(state, lan, "lan_apply_note_proofing_fix", "apply_note_proofing_fix", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "apply_note_writing_transform" => {
            let text: String = arg_typed(args, &["text"])?;
            let kind: String = arg_typed(args, &["kind"])?;
            let res = crate::commands::prepare_notes_studio_cmd::apply_note_writing_transform_lan_core(text, kind).await?;
            log_lan_audit(state, lan, "lan_apply_note_writing_transform", "apply_note_writing_transform", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "list_note_writing_history" => {
            let days: Option<usize> = arg_typed_opt(args, &["days"])?;
            let res = crate::commands::prepare_notes_studio_cmd::list_note_writing_history_lan_core(state, days).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "record_note_writing_progress" => {
            let words_delta: u32 = arg_typed(args, &["wordsDelta", "words_delta"])?;
            let total_words: u32 = arg_typed(args, &["totalWords", "total_words"])?;
            let sprint_minutes: u32 = arg_typed(args, &["sprintMinutes", "sprint_minutes"])?;
            let res = crate::commands::prepare_notes_studio_cmd::record_note_writing_progress_lan_core(state, words_delta, total_words, sprint_minutes).await?;
            log_lan_audit(state, lan, "lan_record_note_writing_progress", "record_note_writing_progress", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "get_note_planner" => {
            let workspace_id: String = arg_typed(args, &["workspaceId", "workspace_id"])?;
            let res = crate::commands::prepare_notes_studio_cmd::get_note_planner_lan_core(state, workspace_id).await?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "save_note_planner" => {
            let workspace_id: String = arg_typed(args, &["workspaceId", "workspace_id"])?;
            let payload: NotePlannerPayload = arg_typed(args, &["payload"])?;
            let res = crate::commands::prepare_notes_studio_cmd::save_note_planner_lan_core(state, workspace_id, payload).await?;
            log_lan_audit(state, lan, "lan_save_note_planner", "save_note_planner", json!({}));
            emit_invalidate(state, lan, "notes");
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
        "check_mirage_ocr_status" => {
            let res = crate::commands::mirage_ocr_cmd::check_mirage_ocr_status_lan_core()?;
            Some(serde_json::to_value(res).map_err(AppError::from))
        }
            _ => None,
        })
    }).await;
    match res {
        Ok(opt) => opt,
        Err(e) => Some(Err(e)),
    }
}
