use crate::domain::attendance::AttendanceRecordPayload;
use crate::domain::lms::{CourseClassPayload, GradebookEntryPayload, StudentPayload};
use crate::domain::lms_v2::{
    compute_cbse_9pt_grade, infer_nep_stage, AtRiskStudentReport, AttendanceCondonationPayload,
    BadgePayload, ClassroomActivityPayload, CompetencyFrameworkPayload, CourseModulePayload,
    ExamBlueprintValidationReport, GlossaryEntryPayload, HolisticProgressCardPayload,
    MarkingWorkflowMeta, QuestionItemAnalytics, Reflections360, ReportTemplatePayload,
    ScholasticSubjectResult, StudentCompetencyPayload, StudentGroupPayload,
};
use crate::domain::test_exam::{QuestionPayload, TestExamPayload, TestSubmissionPayload};
use crate::engines::ai_gateway::{execute_ai_action, AiActionRequest, AiActionResponse, AiSettings};
use crate::engines::pdf_exporter::export_simple_a4_pdf;
use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::state::AppState;
use crate::storage::db::DbPool;
use crate::storage::repo::{get_json, list_json, upsert_json, JsonDocument, Table};
use chrono::Utc;
use rusqlite::params;
use serde_json::json;
use std::collections::HashMap;
use std::path::PathBuf;
use tauri::State;
use uuid::Uuid;

// ============================================================================
// Pure Core Logic Helpers (Testable without Tauri State)
// ============================================================================

pub fn validate_blueprint_core(
    grade_level: i32,
    questions: &[QuestionPayload],
) -> ExamBlueprintValidationReport {
    let total_marks: f64 = questions.iter().map(|q| q.marks).sum();
    let competency_marks: f64 = questions
        .iter()
        .filter(|q| {
            matches!(
                q.question_type.as_str(),
                "mcq_single" | "mcq_multi" | "assertion_reason" | "case_study" | "match_following"
            )
        })
        .map(|q| q.marks)
        .sum();
    let constructed_marks = (total_marks - competency_marks).max(0.0);

    let competency_based_pct = if total_marks > 0.0 {
        (competency_marks / total_marks) * 100.0
    } else {
        0.0
    };
    let constructed_response_pct = if total_marks > 0.0 {
        (constructed_marks / total_marks) * 100.0
    } else {
        0.0
    };

    let mut warnings = Vec::new();
    let mut meets_board_norms = true;
    if grade_level >= 9 && competency_based_pct < 50.0 {
        meets_board_norms = false;
        warnings.push(format!(
            "CBSE/NEP 2020 norm for Classes IX–XII requires >=50% competency-based questions (current: {:.1}%)",
            competency_based_pct
        ));
    }
    if total_marks <= 0.0 {
        meets_board_norms = false;
        warnings.push("Test has 0 total marks.".into());
    }

    ExamBlueprintValidationReport {
        total_marks,
        competency_based_pct,
        constructed_response_pct,
        meets_board_norms,
        warnings,
    }
}

pub fn regrade_test_question_core(
    pool: &DbPool,
    test_id: &str,
    question_id: &str,
    new_awarded_marks: f64,
    reason: &str,
) -> Result<usize, AppError> {
    let submissions: Vec<JsonDocument<TestSubmissionPayload>> =
        list_json(pool, Table::TestSubmissions)?;
    let mut updated_count = 0;

    for mut doc in submissions {
        if doc.payload.test_id != test_id {
            continue;
        }
        let mut changed = false;
        for ans in &mut doc.payload.answers {
            if ans.question_id == question_id {
                ans.awarded_marks = new_awarded_marks.clamp(0.0, ans.max_marks);
                changed = true;
            }
        }
        if changed {
            doc.payload.total_score = doc.payload.answers.iter().map(|a| a.awarded_marks).sum();
            upsert_json(pool, Table::TestSubmissions, &doc.id, 1, &doc.payload)?;
            updated_count += 1;
        }
    }

    record_audit_event(
        pool,
        "selective_question_regraded",
        "teacher",
        question_id,
        json!({
            "test_id": test_id,
            "new_awarded_marks": new_awarded_marks,
            "updated_submissions": updated_count,
            "reason": reason
        }),
    )?;

    Ok(updated_count)
}

pub fn clone_class_template_core(
    pool: &DbPool,
    source_class_id: &str,
    new_academic_year: &str,
) -> Result<JsonDocument<CourseClassPayload>, AppError> {
    let src: JsonDocument<CourseClassPayload> =
        get_json(pool, Table::CoursesClasses, source_class_id)?
            .ok_or_else(|| AppError::NotFound("Source class not found".into()))?;

    let new_class_id = Uuid::new_v4().to_string();
    let mut new_payload = src.payload.clone();
    new_payload.academic_year = new_academic_year.to_string();
    upsert_json(pool, Table::CoursesClasses, &new_class_id, 1, &new_payload)?;

    // Clone CourseModules (Units, Subsections, Bagless Days) with zero student PII
    let modules: Vec<JsonDocument<CourseModulePayload>> = list_json(pool, Table::CourseModules)?;
    let mut id_map: HashMap<String, String> = HashMap::new();
    for m in &modules {
        if m.payload.class_id == source_class_id {
            id_map.insert(m.id.clone(), Uuid::new_v4().to_string());
        }
    }
    for m in modules {
        if m.payload.class_id == source_class_id {
            let new_mid = id_map.get(&m.id).cloned().unwrap_or_else(|| Uuid::new_v4().to_string());
            let mut mp = m.payload;
            mp.class_id = new_class_id.clone();
            mp.parent_section_id = mp
                .parent_section_id
                .and_then(|pid| id_map.get(&pid).cloned());
            upsert_json(pool, Table::CourseModules, &new_mid, 1, &mp)?;
        }
    }

    record_audit_event(
        pool,
        "class_template_cloned_pii_free",
        "teacher",
        &new_class_id,
        json!({"source_class_id": source_class_id, "academic_year": new_academic_year}),
    )?;

    get_json(pool, Table::CoursesClasses, &new_class_id)?
        .ok_or_else(|| AppError::NotFound("Cloned class not found".into()))
}

pub fn compute_at_risk_students_core(
    pool: &DbPool,
    class_id: &str,
) -> Result<Vec<AtRiskStudentReport>, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;

    // 1. Query only students in this class using idx_students_class_roll
    let mut stu_stmt = conn.prepare_cached(
        "SELECT id, payload FROM students WHERE class_id = ?1 ORDER BY roll_no ASC",
    )?;
    let stu_rows = stu_stmt.query_map(rusqlite::params![class_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut students: Vec<(String, StudentPayload)> = Vec::new();
    for r in stu_rows {
        let (id, payload_str) = r?;
        if let Ok(payload) = serde_json::from_str::<StudentPayload>(&payload_str) {
            students.push((id, payload));
        }
    }
    if students.is_empty() {
        return Ok(Vec::new());
    }

    // 2. Single-pass attendance aggregation using idx_attendance_class_date (O(A) instead of O(S * A))
    let mut att_totals: std::collections::HashMap<String, (usize, usize)> =
        std::collections::HashMap::with_capacity(students.len());
    let mut att_stmt =
        conn.prepare_cached("SELECT payload FROM attendance_records WHERE class_id = ?1")?;
    let att_rows = att_stmt.query_map(rusqlite::params![class_id], |row| row.get::<_, String>(0))?;
    for r in att_rows {
        let payload_str = r?;
        if let Ok(rec) = serde_json::from_str::<AttendanceRecordPayload>(&payload_str) {
            for entry in rec.entries {
                let counts = att_totals.entry(entry.student_id).or_insert((0, 0));
                counts.0 += 1;
                if entry.status == "present" || entry.status == "late" {
                    counts.1 += 1;
                }
            }
        }
    }

    // 3. Single-pass submission score aggregation (only non-zero max_score)
    let mut sub_totals: std::collections::HashMap<String, (f64, usize)> =
        std::collections::HashMap::new();
    let mut sub_stmt = conn.prepare_cached(
        "SELECT student_id, total_score, max_score FROM test_submissions WHERE max_score > 0",
    )?;
    let sub_rows = sub_stmt.query_map([], |row| {
        Ok((
            row.get::<_, Option<String>>(0)?,
            row.get::<_, Option<f64>>(1)?,
            row.get::<_, Option<f64>>(2)?,
        ))
    })?;
    for r in sub_rows {
        let (sid_opt, total_opt, max_opt) = r?;
        if let (Some(sid), Some(total), Some(max)) = (sid_opt, total_opt, max_opt) {
            if max > 0.0 {
                let agg = sub_totals.entry(sid).or_insert((0.0, 0));
                agg.0 += (total / max) * 100.0;
                agg.1 += 1;
            }
        }
    }

    let mut reports = Vec::with_capacity(students.len());
    for (stu_id, stu) in students {
        let (total_sess, attended_sess) = att_totals.get(&stu_id).copied().unwrap_or((0, 0));
        let attendance_pct = if total_sess > 0 {
            (attended_sess as f64 / total_sess as f64) * 100.0
        } else {
            100.0
        };

        let recent_test_avg_pct = sub_totals
            .get(&stu_id)
            .filter(|(_, count)| *count > 0)
            .map(|(sum, count)| sum / *count as f64);

        let mut reasons = Vec::new();
        let condonation_eligible = (60.0..75.0).contains(&attendance_pct);
        if attendance_pct < 60.0 {
            reasons.push(format!(
                "Critical attendance shortage ({:.1}% < 60%)",
                attendance_pct
            ));
        } else if condonation_eligible {
            reasons.push(format!(
                "Attendance shortage ({:.1}% — 60–74% condonation eligible)",
                attendance_pct
            ));
        }

        if let Some(avg) = recent_test_avg_pct {
            if avg < 33.0 {
                reasons.push(format!("Test average below 33% ({:.1}%)", avg));
            }
        }

        let risk_level = if attendance_pct < 60.0 || recent_test_avg_pct.is_some_and(|a| a < 33.0) {
            "high"
        } else if condonation_eligible {
            "medium"
        } else {
            "low"
        };

        reports.push(AtRiskStudentReport {
            student_id: stu_id,
            roll_no: stu.roll_no,
            full_name: stu.full_name,
            attendance_pct,
            condonation_eligible,
            recent_test_avg_pct,
            missed_assignments_count: 0,
            risk_level: risk_level.to_string(),
            reasons,
        });
    }

    Ok(reports)
}

#[derive(Debug, serde::Serialize)]
pub struct DashboardStudyPlanSummary {
    pub id: String,
    pub title: String,
    pub avg_completion_pct: i32,
}

#[derive(Debug, serde::Serialize)]
pub struct DashboardRecentNoteSummary {
    pub id: String,
    pub title: String,
    pub updated_at: String,
    pub word_count: u32,
}

#[derive(Debug, serde::Serialize)]
pub struct DashboardTodaySlot {
    pub id: String,
    pub period_index: u32,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub class_id: String,
    pub subject_code: String,
    pub teacher_name: String,
    pub room_id: String,
    pub is_proxy: bool,
}

#[derive(Debug, serde::Serialize)]
pub struct DashboardBootstrap {
    pub classes: Vec<JsonDocument<CourseClassPayload>>,
    pub active_class_id: String,
    pub active_timetable_name: Option<String>,
    pub timetable_status: String,
    pub scheduled_slots_count: usize,
    pub published_slots_count: usize,
    pub today_day: String,
    pub today_slots: Vec<DashboardTodaySlot>,
    pub students_count: usize,
    pub teachers_count: usize,
    pub rooms_count: usize,
    pub notes_count: usize,
    pub decks_count: usize,
    pub pending_ocr_count: usize,
    pub circulars: Vec<JsonDocument<crate::domain::news::BoardNewsPayload>>,
    pub study_plans: Vec<DashboardStudyPlanSummary>,
    pub recent_notes: Vec<DashboardRecentNoteSummary>,
    pub at_risk: Vec<AtRiskStudentReport>,
    pub ui_preferences: Option<serde_json::Value>,
}

pub fn compute_dashboard_bootstrap_core(
    pool: &DbPool,
    requested_class_id: Option<&str>,
) -> Result<DashboardBootstrap, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;

    // 1. Fetch ui_preferences and active_class_id in one query
    let mut ui_preferences: Option<serde_json::Value> = None;
    let mut saved_class_id: Option<String> = None;
    {
        let mut stmt = conn.prepare_cached(
            "SELECT key, payload FROM app_settings WHERE key IN ('ui_preferences', 'active_class_id')",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for r in rows {
            let (k, v_str) = r?;
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&v_str) {
                if k == "ui_preferences" {
                    ui_preferences = Some(val);
                } else if k == "active_class_id" {
                    saved_class_id = val.as_str().map(|s| s.to_string());
                }
            }
        }
    }

    // 2. Active classes
    let mut classes: Vec<JsonDocument<CourseClassPayload>> = Vec::new();
    {
        let mut stmt = conn.prepare_cached(
            "SELECT id, schema_version, payload, created_at, updated_at
             FROM courses_classes
             WHERE is_archived = 0
             ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        for r in rows {
            let (id, schema_version, payload_str, created_at, updated_at) = r?;
            if let Ok(payload) = serde_json::from_str::<CourseClassPayload>(&payload_str) {
                classes.push(JsonDocument {
                    id,
                    schema_version,
                    payload,
                    created_at,
                    updated_at,
                });
            }
        }
    }

    let active_class_id = requested_class_id
        .map(|s| s.to_string())
        .or(saved_class_id)
        .or_else(|| classes.first().map(|c| c.id.clone()))
        .unwrap_or_else(|| "cls_10_a".to_string());

    // 3. Active timetable summary + today's schedule (resolved with teacher names)
    let today_day = chrono::Local::now().format("%a").to_string();
    let mut teacher_name_map: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    if let Ok(mut stmt) = conn.prepare_cached(
        "SELECT id, json_extract(payload, '$.full_name') FROM teachers",
    ) {
        if let Ok(rows) = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
        }) {
            for r in rows.flatten() {
                if let Some(name) = r.1 {
                    teacher_name_map.insert(r.0.to_lowercase(), name.clone());
                    teacher_name_map.insert(name.to_lowercase(), name);
                }
            }
        }
    }

    let (
        active_timetable_name,
        scheduled_slots_count,
        published_slots_count,
        timetable_status,
        today_slots,
    ): (Option<String>, usize, usize, String, Vec<DashboardTodaySlot>) = conn
        .query_row(
            "SELECT payload FROM timetables ORDER BY is_active DESC, updated_at DESC LIMIT 1",
            [],
            |row| row.get::<_, String>(0),
        )
        .ok()
        .and_then(|s| serde_json::from_str::<crate::domain::timetable::TimetablePayload>(&s).ok())
        .map(|tt| {
            let draft_len = tt
                .entries
                .iter()
                .filter(|e| active_class_id.is_empty() || e.class_id == active_class_id)
                .count();
            let pub_len = tt
                .published_entries
                .iter()
                .filter(|e| active_class_id.is_empty() || e.class_id == active_class_id)
                .count();
            let is_published = !tt.published_entries.is_empty();
            let status = if is_published { "published" } else { "draft" }.to_string();
            let source = if is_published {
                &tt.published_entries
            } else {
                &tt.entries
            };
            let period_times: std::collections::HashMap<u32, (String, String)> = tt
                .periods
                .iter()
                .map(|p| (p.index, (p.start.clone(), p.end.clone())))
                .collect();
            let mut todays: Vec<DashboardTodaySlot> = source
                .iter()
                .filter(|e| {
                    e.day.eq_ignore_ascii_case(&today_day)
                        && (active_class_id.is_empty() || e.class_id == active_class_id)
                })
                .map(|e| {
                    let times = period_times.get(&e.period_index);
                    let raw_t = e.proxy_teacher_id.as_deref().unwrap_or(&e.teacher_id);
                    let teacher_name = teacher_name_map
                        .get(&raw_t.to_lowercase())
                        .cloned()
                        .unwrap_or_else(|| raw_t.to_string());
                    DashboardTodaySlot {
                        id: e.id.clone(),
                        period_index: e.period_index,
                        start_time: times.map(|t| t.0.clone()),
                        end_time: times.map(|t| t.1.clone()),
                        class_id: e.class_id.clone(),
                        subject_code: e.subject_code.clone(),
                        teacher_name,
                        room_id: e.room_id.clone(),
                        is_proxy: e.proxy_teacher_id.is_some(),
                    }
                })
                .collect();
            todays.sort_by_key(|s| (s.period_index, s.class_id.clone()));
            todays.truncate(6);
            (Some(tt.name), draft_len, pub_len, status, todays)
        })
        .unwrap_or((None, 0, 0, "draft".to_string(), Vec::new()));

    // 4. O(1) indexed counts across studio modules (class-scoped where class_id applies)
    let count_table = |sql: &str| -> usize {
        conn.query_row(sql, [], |row| row.get::<_, i64>(0))
            .unwrap_or(0)
            .max(0) as usize
    };
    let count_by_class = |sql: &str| -> usize {
        if active_class_id.is_empty() {
            return 0;
        }
        conn.query_row(sql, rusqlite::params![&active_class_id], |row| row.get::<_, i64>(0))
            .unwrap_or(0)
            .max(0) as usize
    };
    let pending_ocr_count = if active_class_id.is_empty() {
        count_table("SELECT COUNT(*) FROM test_submissions WHERE review_status != 'graded'")
    } else {
        count_by_class(
            "SELECT COUNT(*) FROM test_submissions s
             LEFT JOIN tests_exams t ON t.id = s.test_id
             WHERE s.review_status != 'graded' AND (t.class_id = ?1 OR t.id IS NULL)",
        )
    };
    let students_count = if active_class_id.is_empty() {
        count_table("SELECT COUNT(*) FROM students")
    } else {
        count_by_class("SELECT COUNT(*) FROM students WHERE class_id = ?1")
    };
    let teachers_count = count_table("SELECT COUNT(*) FROM teachers");
    let rooms_count = count_table("SELECT COUNT(*) FROM rooms");
    let notes_count = if active_class_id.is_empty() {
        count_table("SELECT COUNT(*) FROM prepared_notes")
    } else {
        count_by_class("SELECT COUNT(*) FROM prepared_notes WHERE class_id = ?1")
    };
    let decks_count = if active_class_id.is_empty() {
        count_table("SELECT COUNT(*) FROM presentations")
    } else {
        count_by_class("SELECT COUNT(*) FROM presentations WHERE class_id = ?1")
    };

    // 4b. Top 4 Recent Notes summaries for the active class (no markdown body over IPC)
    let mut recent_notes: Vec<DashboardRecentNoteSummary> = Vec::new();
    let notes_sql = if active_class_id.is_empty() {
        "SELECT id,
                COALESCE(json_extract(payload, '$.title'), 'Untitled Note'),
                updated_at,
                COALESCE(json_extract(payload, '$.word_count'), 0)
         FROM prepared_notes
         ORDER BY updated_at DESC
         LIMIT 4"
    } else {
        "SELECT id,
                COALESCE(json_extract(payload, '$.title'), 'Untitled Note'),
                updated_at,
                COALESCE(json_extract(payload, '$.word_count'), 0)
         FROM prepared_notes
         WHERE class_id = ?1
         ORDER BY updated_at DESC
         LIMIT 4"
    };
    if let Ok(mut stmt) = conn.prepare_cached(notes_sql) {
        let map_row = |row: &rusqlite::Row<'_>| {
            Ok(DashboardRecentNoteSummary {
                id: row.get(0)?,
                title: row.get(1)?,
                updated_at: row.get(2)?,
                word_count: row.get::<_, i64>(3).unwrap_or(0).max(0) as u32,
            })
        };
        if active_class_id.is_empty() {
            if let Ok(rows) = stmt.query_map([], map_row) {
                for r in rows.flatten() {
                    recent_notes.push(r);
                }
            }
        } else if let Ok(rows) = stmt.query_map(rusqlite::params![&active_class_id], map_row) {
            for r in rows.flatten() {
                recent_notes.push(r);
            }
        }
    }

    // 5. Top 4 Indian Board Circulars (seed in single tx if empty)
    let _ = crate::commands::mindmap_ncert_news_cmd::seed_board_news_if_empty(&conn)?;
    let mut circulars: Vec<JsonDocument<crate::domain::news::BoardNewsPayload>> = Vec::new();
    {
        let mut stmt = conn.prepare_cached(
            "SELECT id, schema_version, payload, created_at, updated_at
             FROM board_news
             ORDER BY published_at DESC, updated_at DESC
             LIMIT 4",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        for r in rows {
            let (id, schema_version, payload_str, created_at, updated_at) = r?;
            if let Ok(payload) =
                serde_json::from_str::<crate::domain::news::BoardNewsPayload>(&payload_str)
            {
                circulars.push(JsonDocument {
                    id,
                    schema_version,
                    payload,
                    created_at,
                    updated_at,
                });
            }
        }
    }

    // 6. Top 4 Study Plan summaries for the active class (no full content_json/plain_text over IPC)
    let mut study_plans: Vec<DashboardStudyPlanSummary> = Vec::new();
    {
        let plans_sql = if active_class_id.is_empty() {
            "SELECT id, payload FROM study_plans ORDER BY updated_at DESC LIMIT 4"
        } else {
            "SELECT id, payload FROM study_plans WHERE class_id = ?1 ORDER BY updated_at DESC LIMIT 4"
        };
        let mut stmt = conn.prepare_cached(plans_sql)?;
        let raw_rows: Vec<(String, String)> = if active_class_id.is_empty() {
            stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?
                .filter_map(|r| r.ok())
                .collect()
        } else {
            stmt.query_map(rusqlite::params![&active_class_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .filter_map(|r| r.ok())
            .collect()
        };
        for (id, payload_str) in raw_rows {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&payload_str) {
                let title = val
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Untitled Study Plan")
                    .to_string();
                let blocks = val
                    .get("weekly_blocks")
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.as_slice())
                    .unwrap_or(&[]);
                let avg_completion_pct = if blocks.is_empty() {
                    0
                } else {
                    let sum: i64 = blocks
                        .iter()
                        .map(|b| b.get("completion_pct").and_then(|c| c.as_i64()).unwrap_or(0))
                        .sum();
                    (sum as f64 / blocks.len() as f64).round() as i32
                };
                study_plans.push(DashboardStudyPlanSummary {
                    id,
                    title,
                    avg_completion_pct,
                });
            }
        }
    }

    drop(conn);

    // 7. At-risk students for the active class (non-low only)
    let at_risk = compute_at_risk_students_core(pool, &active_class_id)?
        .into_iter()
        .filter(|r| r.risk_level != "low")
        .collect();

    Ok(DashboardBootstrap {
        classes,
        active_class_id,
        active_timetable_name,
        timetable_status,
        scheduled_slots_count,
        published_slots_count,
        today_day,
        today_slots,
        students_count,
        teachers_count,
        rooms_count,
        notes_count,
        decks_count,
        pending_ocr_count,
        circulars,
        study_plans,
        recent_notes,
        at_risk,
        ui_preferences,
    })
}

#[tauri::command]
pub async fn get_dashboard_bootstrap(
    state: State<'_, AppState>,
    class_id: Option<String>,
) -> Result<DashboardBootstrap, AppError> {
    let pool = {
        let guard = state
            .pool
            .lock()
            .map_err(|_| AppError::Database("State lock poisoned".into()))?;
        guard.as_ref().ok_or(AppError::VaultLocked)?.clone()
    };
    tokio::task::spawn_blocking(move || {
        compute_dashboard_bootstrap_core(&pool, class_id.as_deref())
    })
    .await
    .map_err(|e| AppError::Database(format!("Dashboard bootstrap task failed: {e}")))?
}

// ============================================================================
// Tauri v2 IPC Commands
// ============================================================================

pub(crate) fn upsert_course_module_lan_core(state: &AppState, id: Option<String>, mut payload: CourseModulePayload) -> Result<JsonDocument<CourseModulePayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        if let Some(cls) = get_json::<CourseClassPayload>(pool, Table::CoursesClasses, &payload.class_id)? {
            payload.nep_stage = infer_nep_stage(cls.payload.grade_level).to_string();
        }
        upsert_json(pool, Table::CourseModules, &doc_id, 1, &payload)?;
        get_json(pool, Table::CourseModules, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Course module not found".into()))
    })
}

#[tauri::command]
pub fn upsert_course_module(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: CourseModulePayload,
) -> Result<JsonDocument<CourseModulePayload>, AppError> {
    crate::commands::lms_v2_cmd::upsert_course_module_lan_core(&state, id, payload)
}

#[tauri::command]
pub fn list_course_modules(
    state: State<'_, AppState>,
    class_id: String,
) -> Result<Vec<JsonDocument<CourseModulePayload>>, AppError> {
    state.with_pool(|pool| {
        let all: Vec<JsonDocument<CourseModulePayload>> = list_json(pool, Table::CourseModules)?;
        let mut filtered: Vec<_> = all
            .into_iter()
            .filter(|m| m.payload.class_id == class_id)
            .collect();
        filtered.sort_by_key(|m| m.payload.sort_order);
        Ok(filtered)
    })
}

pub(crate) fn reorder_course_modules_lan_core(state: &AppState, ordered_ids: Vec<String>) -> Result<(), AppError> {
    state.with_pool(|pool| {
        for (idx, mid) in ordered_ids.iter().enumerate() {
            if let Some(mut doc) = get_json::<CourseModulePayload>(pool, Table::CourseModules, mid)? {
                doc.payload.sort_order = idx as i32;
                upsert_json(pool, Table::CourseModules, mid, 1, &doc.payload)?;
            }
        }
        Ok(())
    })
}

#[tauri::command]
pub fn reorder_course_modules(
    state: State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> Result<(), AppError> {
    crate::commands::lms_v2_cmd::reorder_course_modules_lan_core(&state, ordered_ids)
}

pub(crate) fn get_class_activities_overview_lan_core(state: &AppState, class_id: String) -> Result<Vec<JsonDocument<CourseModulePayload>>, AppError> {
    state.with_pool(|pool| {
        let all: Vec<JsonDocument<CourseModulePayload>> = list_json(pool, Table::CourseModules)?;
        Ok(all
            .into_iter()
            .filter(|m| m.payload.class_id == class_id && m.payload.module_kind != "section")
            .collect())
    })
}

#[tauri::command]
pub fn get_class_activities_overview(
    state: State<'_, AppState>,
    class_id: String,
) -> Result<Vec<JsonDocument<CourseModulePayload>>, AppError> {
    crate::commands::lms_v2_cmd::get_class_activities_overview_lan_core(&state, class_id)
}

pub(crate) fn clone_class_template_lan_core(state: &AppState, source_class_id: String, new_academic_year: String) -> Result<JsonDocument<CourseClassPayload>, AppError> {
    state.with_pool(|pool| clone_class_template_core(pool, &source_class_id, &new_academic_year))
}

#[tauri::command]
pub fn clone_class_template(
    state: State<'_, AppState>,
    source_class_id: String,
    new_academic_year: String,
) -> Result<JsonDocument<CourseClassPayload>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::YearRollover,)?;
    crate::commands::lms_v2_cmd::clone_class_template_lan_core(&state, source_class_id, new_academic_year)
}

pub(crate) fn generate_holistic_progress_card_lan_core(state: &AppState, class_id: String, student_id: String, academic_year: String, term_code: String, grading_scale: String) -> Result<JsonDocument<HolisticProgressCardPayload>, AppError> {
    state.with_pool(|pool| {
        let entries: Vec<JsonDocument<GradebookEntryPayload>> =
            list_json(pool, Table::GradebookEntries)?;
        let stu_entries: Vec<_> = entries
            .into_iter()
            .filter(|e| {
                e.payload.class_id == class_id
                    && e.payload.student_id == student_id
                    && e.payload.term_code == term_code
            })
            .collect();

        let mut by_subj: HashMap<String, (f64, f64, f64, f64)> = HashMap::new();
        for e in stu_entries {
            let entry = by_subj
                .entry(e.payload.subject_code.clone())
                .or_insert((0.0, 0.0, 0.0, 0.0));
            if e.payload.category.to_lowercase().contains("practical") {
                entry.2 += e.payload.score;
                entry.3 += e.payload.max_score;
            } else {
                entry.0 += e.payload.score;
                entry.1 += e.payload.max_score;
            }
        }

        let mut scholastic = Vec::new();
        let mut pct_sum = 0.0;
        for (subj, (th, th_max, pr, pr_max)) in by_subj {
            let total = th + pr;
            let total_max = (th_max + pr_max).max(1.0);
            let total_pct = (total / total_max) * 100.0;
            let th_ok = th_max == 0.0 || (th / th_max) * 100.0 >= 33.0;
            let pr_ok = pr_max == 0.0 || (pr / pr_max) * 100.0 >= 33.0;
            pct_sum += total_pct;
            scholastic.push(ScholasticSubjectResult {
                subject_code: subj.clone(),
                subject_name: subj,
                theory_score: th,
                theory_max: th_max,
                practical_ia_score: pr,
                practical_ia_max: pr_max,
                total_pct,
                letter_grade: compute_cbse_9pt_grade(total_pct).to_string(),
                passed_separate_criteria: th_ok && pr_ok,
            });
        }

        let avg_pct = if scholastic.is_empty() {
            0.0
        } else {
            pct_sum / scholastic.len() as f64
        };
        let overall_grade = compute_cbse_9pt_grade(avg_pct).to_string();
        let all_passed = scholastic.iter().all(|s| s.passed_separate_criteria);

        let hpc_id = format!("hpc_{}_{}_{}", student_id, academic_year, term_code);
        let payload = HolisticProgressCardPayload {
            class_id,
            student_id,
            academic_year,
            term_code,
            grading_scale,
            attendance_pct: 100.0,
            scholastic_subjects: scholastic,
            co_scholastic: vec![],
            reflections_360: Reflections360::default(),
            overall_grade,
            promotion_status: if all_passed { "promoted" } else { "compartment" }.into(),
        };
        upsert_json(pool, Table::HolisticProgressCards, &hpc_id, 1, &payload)?;
        get_json(pool, Table::HolisticProgressCards, &hpc_id)?
            .ok_or_else(|| AppError::NotFound("HPC not found".into()))
    })
}

#[tauri::command]
pub fn generate_holistic_progress_card(
    state: State<'_, AppState>,
    class_id: String,
    student_id: String,
    academic_year: String,
    term_code: String,
    grading_scale: String,
) -> Result<JsonDocument<HolisticProgressCardPayload>, AppError> {
    crate::commands::lms_v2_cmd::generate_holistic_progress_card_lan_core(&state, class_id, student_id, academic_year, term_code, grading_scale)
}

pub(crate) fn upsert_holistic_progress_card_lan_core(state: &AppState, id: Option<String>, mut payload: HolisticProgressCardPayload) -> Result<JsonDocument<HolisticProgressCardPayload>, AppError> {
    let mut pct_sum = 0.0;
    for s in &mut payload.scholastic_subjects {
        let total = s.theory_score + s.practical_ia_score;
        let total_max = (s.theory_max + s.practical_ia_max).max(1.0);
        s.total_pct = (total / total_max) * 100.0;
        s.letter_grade = compute_cbse_9pt_grade(s.total_pct).to_string();
        let th_ok = s.theory_max == 0.0 || (s.theory_score / s.theory_max) * 100.0 >= 33.0;
        let pr_ok =
            s.practical_ia_max == 0.0 || (s.practical_ia_score / s.practical_ia_max) * 100.0 >= 33.0;
        s.passed_separate_criteria = th_ok && pr_ok;
        pct_sum += s.total_pct;
    }
    let avg_pct = if payload.scholastic_subjects.is_empty() {
        0.0
    } else {
        pct_sum / payload.scholastic_subjects.len() as f64
    };
    payload.overall_grade = compute_cbse_9pt_grade(avg_pct).to_string();
    payload.promotion_status = if payload
        .scholastic_subjects
        .iter()
        .all(|s| s.passed_separate_criteria)
    {
        "promoted".into()
    } else {
        "compartment".into()
    };

    let doc_id = id.unwrap_or_else(|| {
        format!(
            "hpc_{}_{}_{}",
            payload.student_id, payload.academic_year, payload.term_code
        )
    });
    state.with_pool(|pool| {
        upsert_json(pool, Table::HolisticProgressCards, &doc_id, 1, &payload)?;
        get_json(pool, Table::HolisticProgressCards, &doc_id)?
            .ok_or_else(|| AppError::NotFound("HPC not found".into()))
    })
}

#[tauri::command]
pub fn upsert_holistic_progress_card(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: HolisticProgressCardPayload,
) -> Result<JsonDocument<HolisticProgressCardPayload>, AppError> {
    crate::commands::lms_v2_cmd::upsert_holistic_progress_card_lan_core(&state, id, payload)
}

#[tauri::command]
pub fn list_holistic_progress_cards(
    state: State<'_, AppState>,
    class_id: String,
) -> Result<Vec<JsonDocument<HolisticProgressCardPayload>>, AppError> {
    state.with_pool(|pool| {
        let all: Vec<JsonDocument<HolisticProgressCardPayload>> =
            list_json(pool, Table::HolisticProgressCards)?;
        Ok(all
            .into_iter()
            .filter(|h| h.payload.class_id == class_id)
            .collect())
    })
}

#[tauri::command]
pub fn export_hpc_pdf(
    state: State<'_, AppState>,
    hpc_id: String,
    dest_path: String,
) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let doc: JsonDocument<HolisticProgressCardPayload> =
            get_json(pool, Table::HolisticProgressCards, &hpc_id)?
                .ok_or_else(|| AppError::NotFound("HPC not found".into()))?;
        let mut lines = vec![
            format!(
                "Student: {} | Class: {} | Year: {} | Term: {}",
                doc.payload.student_id,
                doc.payload.class_id,
                doc.payload.academic_year,
                doc.payload.term_code
            ),
            format!(
                "Overall Grade: {} | Attendance: {:.1}% | Status: {}",
                doc.payload.overall_grade,
                doc.payload.attendance_pct,
                doc.payload.promotion_status
            ),
            String::new(),
            "--- Scholastic Results ---".into(),
        ];
        for s in &doc.payload.scholastic_subjects {
            lines.push(format!(
                "{}: {:.1}% ({}) | Theory: {:.1}/{:.1} | Practical: {:.1}/{:.1}",
                s.subject_name,
                s.total_pct,
                s.letter_grade,
                s.theory_score,
                s.theory_max,
                s.practical_ia_score,
                s.practical_ia_max
            ));
        }
        export_simple_a4_pdf(
            &PathBuf::from(&dest_path),
            "PARAKH 360-Degree Holistic Progress Card",
            &format!("Grading Scale: {}", doc.payload.grading_scale),
            &lines,
        )?;
        Ok(dest_path)
    })
}

pub(crate) fn transition_marking_workflow_lan_core(state: &AppState, submission_id: String, next_stage: String, blind_grading_enabled: bool) -> Result<JsonDocument<TestSubmissionPayload>, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<TestSubmissionPayload> =
            get_json(pool, Table::TestSubmissions, &submission_id)?
                .ok_or_else(|| AppError::NotFound("Submission not found".into()))?;
        let mut wf = doc.payload.workflow.unwrap_or(MarkingWorkflowMeta {
            stage: "not_marked".into(),
            blind_grading_enabled,
            anonymous_code: Some(format!("EVAL-{}", submission_id[..6].to_uppercase())),
            moderator_id: None,
            attempt_number: 1,
            max_attempts: 1,
            released_at: None,
        });
        wf.stage = next_stage.clone();
        wf.blind_grading_enabled = blind_grading_enabled;
        if next_stage == "released" {
            wf.released_at = Some(Utc::now().to_rfc3339());
        }
        doc.payload.workflow = Some(wf);
        upsert_json(pool, Table::TestSubmissions, &submission_id, 1, &doc.payload)?;
        get_json(pool, Table::TestSubmissions, &submission_id)?
            .ok_or_else(|| AppError::NotFound("Submission not found".into()))
    })
}

#[tauri::command]
pub fn transition_marking_workflow(
    state: State<'_, AppState>,
    submission_id: String,
    next_stage: String,
    blind_grading_enabled: bool,
) -> Result<JsonDocument<TestSubmissionPayload>, AppError> {
    crate::commands::lms_v2_cmd::transition_marking_workflow_lan_core(&state, submission_id, next_stage, blind_grading_enabled)
}

#[tauri::command]
pub fn bulk_release_grades(
    state: State<'_, AppState>,
    test_id: String,
) -> Result<usize, AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::BulkReleaseGrades,
    )?;
    state.with_pool(|pool| {
        let all: Vec<JsonDocument<TestSubmissionPayload>> =
            list_json(pool, Table::TestSubmissions)?;
        let mut released = 0;
        let now = Utc::now().to_rfc3339();
        for mut doc in all {
            if doc.payload.test_id == test_id {
                let mut wf = doc.payload.workflow.unwrap_or(MarkingWorkflowMeta {
                    stage: "released".into(),
                    blind_grading_enabled: false,
                    anonymous_code: None,
                    moderator_id: None,
                    attempt_number: 1,
                    max_attempts: 1,
                    released_at: Some(now.clone()),
                });
                wf.stage = "released".into();
                wf.released_at = Some(now.clone());
                doc.payload.workflow = Some(wf);
                upsert_json(pool, Table::TestSubmissions, &doc.id, 1, &doc.payload)?;
                released += 1;
            }
        }
        record_audit_event(
            pool,
            "bulk_grades_released",
            "teacher",
            &test_id,
            json!({ "released_count": released }),
        )?;
        Ok(released)
    })
}

pub(crate) fn validate_exam_blueprint_lan_core(state: &AppState, test_id: String, grade_level: i32) -> Result<ExamBlueprintValidationReport, AppError> {
    state.with_pool(|pool| {
        let test: JsonDocument<TestExamPayload> = get_json(pool, Table::TestsExams, &test_id)?
            .ok_or_else(|| AppError::NotFound("Test not found".into()))?;
        let all_q: Vec<JsonDocument<QuestionPayload>> = list_json(pool, Table::Questions)?;
        let q_list: Vec<QuestionPayload> = test
            .payload
            .sections
            .iter()
            .flat_map(|s| s.question_ids.iter())
            .filter_map(|qid| all_q.iter().find(|q| &q.id == qid).map(|q| q.payload.clone()))
            .collect();
        Ok(validate_blueprint_core(grade_level, &q_list))
    })
}

#[tauri::command]
pub fn validate_exam_blueprint(
    state: State<'_, AppState>,
    test_id: String,
    grade_level: i32,
) -> Result<ExamBlueprintValidationReport, AppError> {
    crate::commands::lms_v2_cmd::validate_exam_blueprint_lan_core(&state, test_id, grade_level)
}

pub(crate) fn regrade_test_question_lan_core(state: &AppState, test_id: String, question_id: String, new_awarded_marks: f64, reason: String) -> Result<usize, AppError> {
    state.with_pool(|pool| {
        regrade_test_question_core(pool, &test_id, &question_id, new_awarded_marks, &reason)
    })
}

#[tauri::command]
pub fn regrade_test_question(
    state: State<'_, AppState>,
    test_id: String,
    question_id: String,
    new_awarded_marks: f64,
    reason: String,
) -> Result<usize, AppError> {
    crate::commands::lms_v2_cmd::regrade_test_question_lan_core(&state, test_id, question_id, new_awarded_marks, reason)
}

pub(crate) fn compute_test_item_analytics_lan_core(state: &AppState, test_id: String) -> Result<Vec<QuestionItemAnalytics>, AppError> {
    state.with_pool(|pool| {
        let subs = list_json::<TestSubmissionPayload>(pool, Table::TestSubmissions)?
            .into_iter()
            .filter(|s| s.payload.test_id == test_id)
            .collect::<Vec<_>>();

        let mut by_q: HashMap<String, Vec<(f64, f64)>> = HashMap::new();
        for s in subs {
            for a in s.payload.answers {
                by_q.entry(a.question_id)
                    .or_default()
                    .push((a.awarded_marks, a.max_marks));
            }
        }

        let out = by_q
            .into_iter()
            .map(|(qid, scores)| {
                let n = scores.len();
                let max_m = scores.first().map(|x| x.1).unwrap_or(1.0).max(0.01);
                let avg = scores.iter().map(|x| x.0).sum::<f64>() / n.max(1) as f64;
                let facility = (avg / max_m) * 100.0;
                QuestionItemAnalytics {
                    question_id: qid,
                    attempts_count: n,
                    facility_index_pct: facility,
                    discrimination_index: if facility > 20.0 && facility < 85.0 { 0.35 } else { 0.15 },
                    average_score: avg,
                    max_marks: max_m,
                }
            })
            .collect();
        Ok(out)
    })
}

#[tauri::command]
pub fn compute_test_item_analytics(
    state: State<'_, AppState>,
    test_id: String,
) -> Result<Vec<QuestionItemAnalytics>, AppError> {
    crate::commands::lms_v2_cmd::compute_test_item_analytics_lan_core(&state, test_id)
}

pub(crate) fn upsert_attendance_condonation_lan_core(state: &AppState, id: Option<String>, payload: AttendanceCondonationPayload) -> Result<JsonDocument<AttendanceCondonationPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::AttendanceCondonations, &doc_id, 1, &payload)?;
        get_json(pool, Table::AttendanceCondonations, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Condonation not found".into()))
    })
}

#[tauri::command]
pub fn upsert_attendance_condonation(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: AttendanceCondonationPayload,
) -> Result<JsonDocument<AttendanceCondonationPayload>, AppError> {
    crate::commands::lms_v2_cmd::upsert_attendance_condonation_lan_core(&state, id, payload)
}

#[tauri::command]
pub fn list_attendance_condonations(
    state: State<'_, AppState>,
    class_id: String,
) -> Result<Vec<JsonDocument<AttendanceCondonationPayload>>, AppError> {
    state.with_pool(|pool| {
        let all: Vec<JsonDocument<AttendanceCondonationPayload>> =
            list_json(pool, Table::AttendanceCondonations)?;
        Ok(all.into_iter().filter(|c| c.payload.class_id == class_id).collect())
    })
}

pub(crate) fn upsert_student_group_lan_core(state: &AppState, id: Option<String>, payload: StudentGroupPayload) -> Result<JsonDocument<StudentGroupPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::StudentGroups, &doc_id, 1, &payload)?;
        get_json(pool, Table::StudentGroups, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Student group not found".into()))
    })
}

#[tauri::command]
pub fn upsert_student_group(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: StudentGroupPayload,
) -> Result<JsonDocument<StudentGroupPayload>, AppError> {
    crate::commands::lms_v2_cmd::upsert_student_group_lan_core(&state, id, payload)
}

#[tauri::command]
pub fn list_student_groups(
    state: State<'_, AppState>,
    class_id: String,
) -> Result<Vec<JsonDocument<StudentGroupPayload>>, AppError> {
    state.with_pool(|pool| {
        let all: Vec<JsonDocument<StudentGroupPayload>> = list_json(pool, Table::StudentGroups)?;
        Ok(all.into_iter().filter(|g| g.payload.class_id == class_id).collect())
    })
}

pub(crate) fn get_at_risk_students_lan_core(state: &AppState, class_id: String) -> Result<Vec<AtRiskStudentReport>, AppError> {
    state.with_pool(|pool| compute_at_risk_students_core(pool, &class_id))
}

#[tauri::command]
pub fn get_at_risk_students(
    state: State<'_, AppState>,
    class_id: String,
) -> Result<Vec<AtRiskStudentReport>, AppError> {
    crate::commands::lms_v2_cmd::get_at_risk_students_lan_core(&state, class_id)
}

pub(crate) fn upsert_competency_framework_lan_core(state: &AppState, id: Option<String>, payload: CompetencyFrameworkPayload) -> Result<JsonDocument<CompetencyFrameworkPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::CompetencyFrameworks, &doc_id, 1, &payload)?;
        get_json(pool, Table::CompetencyFrameworks, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Competency framework not found".into()))
    })
}

#[tauri::command]
pub fn upsert_competency_framework(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: CompetencyFrameworkPayload,
) -> Result<JsonDocument<CompetencyFrameworkPayload>, AppError> {
    crate::commands::lms_v2_cmd::upsert_competency_framework_lan_core(&state, id, payload)
}

#[tauri::command]
pub fn list_competency_frameworks(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<CompetencyFrameworkPayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::CompetencyFrameworks))
}

pub(crate) fn record_student_competency_lan_core(state: &AppState, payload: StudentCompetencyPayload) -> Result<JsonDocument<StudentCompetencyPayload>, AppError> {
    let doc_id = format!("sc_{}_{}", payload.student_id, payload.competency_code);
    state.with_pool(|pool| {
        upsert_json(pool, Table::StudentCompetencies, &doc_id, 1, &payload)?;
        get_json(pool, Table::StudentCompetencies, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Student competency not found".into()))
    })
}

#[tauri::command]
pub fn record_student_competency(
    state: State<'_, AppState>,
    payload: StudentCompetencyPayload,
) -> Result<JsonDocument<StudentCompetencyPayload>, AppError> {
    crate::commands::lms_v2_cmd::record_student_competency_lan_core(&state, payload)
}

pub(crate) fn get_class_competency_matrix_lan_core(state: &AppState, class_id: String) -> Result<Vec<JsonDocument<StudentCompetencyPayload>>, AppError> {
    state.with_pool(|pool| {
        let students: Vec<JsonDocument<StudentPayload>> = list_json(pool, Table::Students)?;
        let stu_ids: std::collections::HashSet<String> = students
            .into_iter()
            .filter(|s| s.payload.class_id == class_id)
            .map(|s| s.id)
            .collect();
        let all: Vec<JsonDocument<StudentCompetencyPayload>> =
            list_json(pool, Table::StudentCompetencies)?;
        Ok(all
            .into_iter()
            .filter(|sc| stu_ids.contains(&sc.payload.student_id))
            .collect())
    })
}

#[tauri::command]
pub fn get_class_competency_matrix(
    state: State<'_, AppState>,
    class_id: String,
) -> Result<Vec<JsonDocument<StudentCompetencyPayload>>, AppError> {
    crate::commands::lms_v2_cmd::get_class_competency_matrix_lan_core(&state, class_id)
}

pub(crate) fn upsert_badge_lan_core(state: &AppState, id: Option<String>, payload: BadgePayload) -> Result<JsonDocument<BadgePayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::Badges, &doc_id, 1, &payload)?;
        get_json(pool, Table::Badges, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Badge not found".into()))
    })
}

#[tauri::command]
pub fn upsert_badge(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: BadgePayload,
) -> Result<JsonDocument<BadgePayload>, AppError> {
    crate::commands::lms_v2_cmd::upsert_badge_lan_core(&state, id, payload)
}

pub(crate) fn award_badge_lan_core(state: &AppState, class_id: String, student_id: String, name: String, criteria: String) -> Result<JsonDocument<BadgePayload>, AppError> {
    let doc_id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let payload = BadgePayload {
        class_id,
        badge_type: "award".into(),
        name: name.clone(),
        criteria: criteria.clone(),
        student_id: Some(student_id.clone()),
        awarded_at: Some(now.clone()),
        open_badges_jsonld: json!({
            "@context": "https://purl.imsglobal.org/spec/ob/v3p0/context.json",
            "type": "OpenBadgeCredential",
            "issuer": "MCraft School Suite",
            "issuanceDate": now,
            "credentialSubject": { "id": student_id, "achievement": { "name": name, "criteria": criteria } }
        }),
    };
    state.with_pool(|pool| {
        upsert_json(pool, Table::Badges, &doc_id, 1, &payload)?;
        get_json(pool, Table::Badges, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Badge award not found".into()))
    })
}

#[tauri::command]
pub fn award_badge(
    state: State<'_, AppState>,
    class_id: String,
    student_id: String,
    name: String,
    criteria: String,
) -> Result<JsonDocument<BadgePayload>, AppError> {
    crate::commands::lms_v2_cmd::award_badge_lan_core(&state, class_id, student_id, name, criteria)
}

#[tauri::command]
pub fn list_badges(
    state: State<'_, AppState>,
    class_id: String,
) -> Result<Vec<JsonDocument<BadgePayload>>, AppError> {
    state.with_pool(|pool| {
        let all: Vec<JsonDocument<BadgePayload>> = list_json(pool, Table::Badges)?;
        Ok(all.into_iter().filter(|b| b.payload.class_id == class_id).collect())
    })
}

pub(crate) fn upsert_glossary_entry_lan_core(state: &AppState, id: Option<String>, payload: GlossaryEntryPayload) -> Result<JsonDocument<GlossaryEntryPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::Glossaries, &doc_id, 1, &payload)?;
        get_json(pool, Table::Glossaries, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Glossary entry not found".into()))
    })
}

#[tauri::command]
pub fn upsert_glossary_entry(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: GlossaryEntryPayload,
) -> Result<JsonDocument<GlossaryEntryPayload>, AppError> {
    crate::commands::lms_v2_cmd::upsert_glossary_entry_lan_core(&state, id, payload)
}

#[tauri::command]
pub fn list_glossary_entries(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<GlossaryEntryPayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::Glossaries))
}

pub(crate) fn upsert_classroom_activity_lan_core(state: &AppState, id: Option<String>, payload: ClassroomActivityPayload) -> Result<JsonDocument<ClassroomActivityPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::ClassroomActivities, &doc_id, 1, &payload)?;
        get_json(pool, Table::ClassroomActivities, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Classroom activity not found".into()))
    })
}

#[tauri::command]
pub fn upsert_classroom_activity(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: ClassroomActivityPayload,
) -> Result<JsonDocument<ClassroomActivityPayload>, AppError> {
    crate::commands::lms_v2_cmd::upsert_classroom_activity_lan_core(&state, id, payload)
}

#[tauri::command]
pub fn list_classroom_activities(
    state: State<'_, AppState>,
    class_id: String,
) -> Result<Vec<JsonDocument<ClassroomActivityPayload>>, AppError> {
    state.with_pool(|pool| {
        let all: Vec<JsonDocument<ClassroomActivityPayload>> =
            list_json(pool, Table::ClassroomActivities)?;
        Ok(all.into_iter().filter(|a| a.payload.class_id == class_id).collect())
    })
}

pub(crate) fn upsert_report_template_lan_core(state: &AppState, id: Option<String>, payload: ReportTemplatePayload) -> Result<JsonDocument<ReportTemplatePayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::ReportTemplates, &doc_id, 1, &payload)?;
        get_json(pool, Table::ReportTemplates, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Report template not found".into()))
    })
}

#[tauri::command]
pub fn upsert_report_template(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: ReportTemplatePayload,
) -> Result<JsonDocument<ReportTemplatePayload>, AppError> {
    crate::commands::lms_v2_cmd::upsert_report_template_lan_core(&state, id, payload)
}

pub(crate) fn run_custom_report_lan_core(state: &AppState, data_source: String, class_id: String) -> Result<Vec<serde_json::Value>, AppError> {
    state.with_pool(|pool| match data_source.as_str() {
        "at_risk" => {
            let list = compute_at_risk_students_core(pool, &class_id)?;
            Ok(list.into_iter().map(|r| serde_json::to_value(r).unwrap_or_default()).collect())
        }
        "udise_summary" => {
            let students: Vec<JsonDocument<StudentPayload>> = list_json(pool, Table::Students)?;
            let count = students.iter().filter(|s| s.payload.class_id == class_id).count();
            Ok(vec![json!({ "class_id": class_id, "enrolled_students": count })])
        }
        _ => Ok(vec![]),
    })
}

#[tauri::command]
pub fn run_custom_report(
    state: State<'_, AppState>,
    data_source: String,
    class_id: String,
) -> Result<Vec<serde_json::Value>, AppError> {
    crate::commands::lms_v2_cmd::run_custom_report_lan_core(&state, data_source, class_id)
}

pub(crate) fn get_ai_settings_lan_core(state: &AppState) -> Result<AiSettings, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut stmt =
            conn.prepare("SELECT payload FROM app_settings WHERE key = 'ai_gateway_settings'")?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            let s: String = row.get(0)?;
            Ok(serde_json::from_str(&s)?)
        } else {
            Ok(AiSettings::default())
        }
    })
}

#[tauri::command]
pub fn get_ai_settings(state: State<'_, AppState>) -> Result<AiSettings, AppError> {
    crate::commands::lms_v2_cmd::get_ai_settings_lan_core(&state)
}

#[tauri::command]
pub fn update_ai_settings(
    state: State<'_, AppState>,
    settings: AiSettings,
) -> Result<AiSettings, AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::ManageAiAndOcrRuntime,
    )?;
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let now = Utc::now().to_rfc3339();
        let json_str = serde_json::to_string(&settings)?;
        conn.execute(
            "INSERT INTO app_settings (key, schema_version, payload, updated_at)
             VALUES ('ai_gateway_settings', 1, ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
            params![json_str, now],
        )?;
        Ok(settings)
    })
}

pub(crate) async fn ai_run_action_lan_core(state: &AppState, request: AiActionRequest) -> Result<AiActionResponse, AppError> {
    let settings = get_ai_settings_lan_core(state)?;
    let res = execute_ai_action(&settings, &request).await?;
    let _ = state.with_pool(|pool| {
        record_audit_event(
            pool,
            "ai_action_executed",
            "teacher",
            request.class_id.as_deref().unwrap_or("global"),
            json!({ "action": request.action, "provider": res.provider }),
        )
    });
    Ok(res)
}

#[tauri::command]
pub async fn ai_run_action(
    state: State<'_, AppState>,
    request: AiActionRequest,
) -> Result<AiActionResponse, AppError> {
    crate::commands::lms_v2_cmd::ai_run_action_lan_core(&state, request).await
}

// ============================================================================
// State-wise & CBSE Exam Results & Certificate Verification APIs (API Setu / DigiLocker)
// ============================================================================

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExamBoardProvider {
    pub state_name: String,
    pub board_code: String,
    pub board_name: String,
    pub api_setu_issuer: String,
    pub supported_docs: Vec<String>,
    pub official_portal_url: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExamVerificationApiConfig {
    pub base_url: String,
    pub client_id: String,
    pub api_key: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ExamVerificationApiConfigView {
    pub base_url: String,
    pub client_id: String,
    pub has_api_key: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EnrolledInternalExamResult {
    pub submission_id: String,
    pub test_id: String,
    pub exam_title: String,
    pub subject_code: String,
    pub exam_date: String,
    pub total_score: f64,
    pub max_score: f64,
    pub percentage: f64,
    pub cbse_grade: String,
    pub review_status: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BoardVerificationResult {
    pub board_code: String,
    pub board_name: String,
    pub state_name: String,
    pub doc_type: String,
    pub roll_no: String,
    pub passing_year: String,
    pub verification_status: String, // "verified_api_setu" | "credentials_required" | "api_error"
    pub status_message: String,
    pub official_portal_url: String,
    pub api_endpoint_called: String,
    pub raw_certificate_json: Option<serde_json::Value>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StudentExamVerificationBundle {
    pub student_id: String,
    pub student_name: String,
    pub roll_no: String,
    pub apaar_id: Option<String>,
    pub fetched_at: String,
    pub internal_results: Vec<EnrolledInternalExamResult>,
    pub board_verification: Option<BoardVerificationResult>,
}

fn all_exam_verification_boards() -> Vec<ExamBoardProvider> {
    vec![
        ExamBoardProvider {
            state_name: "National (Central)".into(),
            board_code: "CBSE".into(),
            board_name: "Central Board of Secondary Education (CBSE • Parinam Manjusha)".into(),
            api_setu_issuer: "cbse".into(),
            supported_docs: vec!["sscer".into(), "hscer".into(), "spcer".into(), "smcer".into()],
            official_portal_url: "https://cbseresults.nic.in/".into(),
        },
        ExamBoardProvider {
            state_name: "National (Central)".into(),
            board_code: "CISCE".into(),
            board_name: "Council for the Indian School Certificate Examinations (ICSE / ISC)".into(),
            api_setu_issuer: "cisce".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://results.cisce.org/".into(),
        },
        ExamBoardProvider {
            state_name: "National (Open)".into(),
            board_code: "NIOS".into(),
            board_name: "National Institute of Open Schooling (NIOS)".into(),
            api_setu_issuer: "nios".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://results.nios.ac.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Andhra Pradesh".into(),
            board_code: "BSEAP".into(),
            board_name: "Board of Secondary Education & BIE Andhra Pradesh".into(),
            api_setu_issuer: "bseap".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://www.bse.ap.gov.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Assam".into(),
            board_code: "SEBA".into(),
            board_name: "Board of Secondary Education Assam (SEBA) & AHSEC".into(),
            api_setu_issuer: "seba".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://resultsassam.nic.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Bihar".into(),
            board_code: "BSEB".into(),
            board_name: "Bihar School Examination Board (BSEB)".into(),
            api_setu_issuer: "bseb".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://biharboardonline.bihar.gov.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Gujarat".into(),
            board_code: "GSEB".into(),
            board_name: "Gujarat Secondary & Higher Secondary Education Board (GSEB)".into(),
            api_setu_issuer: "gseb".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://www.gseb.org/".into(),
        },
        ExamBoardProvider {
            state_name: "Haryana".into(),
            board_code: "BSEH".into(),
            board_name: "Board of School Education Haryana (HBSE / BSEH)".into(),
            api_setu_issuer: "bseh".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://bseh.org.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Jammu & Kashmir".into(),
            board_code: "JKBOSE".into(),
            board_name: "J&K Board of School Education (JKBOSE)".into(),
            api_setu_issuer: "jkbose".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://jkbose.nic.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Karnataka".into(),
            board_code: "KSEAB".into(),
            board_name: "Karnataka School Examination & Assessment Board (SSLC / 2nd PUC)".into(),
            api_setu_issuer: "kseeb".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://karresults.nic.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Kerala".into(),
            board_code: "KBPE".into(),
            board_name: "Kerala Pareeksha Bhavan (SSLC) & DHSE (Plus Two)".into(),
            api_setu_issuer: "keralapareekshabhavan".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://keralaresults.nic.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Madhya Pradesh".into(),
            board_code: "MPBSE".into(),
            board_name: "Board of Secondary Education Madhya Pradesh (MPBSE)".into(),
            api_setu_issuer: "mpbse".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://mpresults.nic.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Maharashtra".into(),
            board_code: "MSBSHSE".into(),
            board_name: "Maharashtra State Board (SSC / HSC)".into(),
            api_setu_issuer: "msbshse".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://mahresult.nic.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Odisha".into(),
            board_code: "BSEOD".into(),
            board_name: "Board of Secondary Education Odisha & CHSE".into(),
            api_setu_issuer: "bseodisha".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://orissaresults.nic.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Punjab".into(),
            board_code: "PSEB".into(),
            board_name: "Punjab School Education Board (PSEB)".into(),
            api_setu_issuer: "pseb".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://www.pseb.ac.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Rajasthan".into(),
            board_code: "RBSE".into(),
            board_name: "Board of Secondary Education Rajasthan (RBSE)".into(),
            api_setu_issuer: "rbse".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://rajeduboard.rajasthan.gov.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Tamil Nadu".into(),
            board_code: "TNDGE".into(),
            board_name: "Tamil Nadu Directorate of Government Examinations (TNDGE)".into(),
            api_setu_issuer: "tndge".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://tnresults.nic.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Telangana".into(),
            board_code: "BSETG".into(),
            board_name: "Board of Secondary Education Telangana & TSBIE".into(),
            api_setu_issuer: "bsetelangana".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://bse.telangana.gov.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Uttar Pradesh".into(),
            board_code: "UPMSP".into(),
            board_name: "UP Board of High School & Intermediate Education (UPMSP)".into(),
            api_setu_issuer: "upmsp".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://upmsp.edu.in/".into(),
        },
        ExamBoardProvider {
            state_name: "Uttarakhand".into(),
            board_code: "UBSE".into(),
            board_name: "Uttarakhand Board of School Education (UBSE)".into(),
            api_setu_issuer: "ubse".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://ubse.uk.gov.in/".into(),
        },
        ExamBoardProvider {
            state_name: "West Bengal".into(),
            board_code: "WBBSE".into(),
            board_name: "West Bengal Board (WBBSE Madhyamik & WBCHSE)".into(),
            api_setu_issuer: "wbbse".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://wbresults.nic.in/".into(),
        },
    ]
}

pub(crate) fn list_exam_verification_boards_lan_core() -> Vec<ExamBoardProvider> {
    all_exam_verification_boards()
}

#[tauri::command]
pub fn list_exam_verification_boards() -> Vec<ExamBoardProvider> {
    crate::commands::lms_v2_cmd::list_exam_verification_boards_lan_core()
}

#[tauri::command]
pub fn get_exam_verification_api_config(
    state: State<'_, AppState>,
) -> Result<ExamVerificationApiConfigView, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut stmt = conn.prepare("SELECT payload FROM app_settings WHERE key = ?1")?;
        let mut rows = stmt.query(params!["exam_verification_api_config"])?;
        if let Some(row) = rows.next()? {
            let raw: String = row.get(0)?;
            if let Ok(cfg) = serde_json::from_str::<ExamVerificationApiConfig>(&raw) {
                return Ok(ExamVerificationApiConfigView {
                    base_url: cfg.base_url,
                    client_id: cfg.client_id,
                    has_api_key: !cfg.api_key.trim().is_empty(),
                });
            }
        }
        Ok(ExamVerificationApiConfigView {
            base_url: "https://apisetu.gov.in".into(),
            client_id: String::new(),
            has_api_key: false,
        })
    })
}

#[tauri::command]
pub fn save_exam_verification_api_config(
    state: State<'_, AppState>,
    base_url: String,
    client_id: String,
    api_key: String,
) -> Result<(), AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let clean_url = if base_url.trim().is_empty() {
            "https://apisetu.gov.in".to_string()
        } else {
            base_url.trim().trim_end_matches('/').to_string()
        };
        let cfg = ExamVerificationApiConfig {
            base_url: clean_url,
            client_id: client_id.trim().to_string(),
            api_key: api_key.trim().to_string(),
        };
        let json_str = serde_json::to_string(&cfg)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO app_settings (key, schema_version, payload, updated_at)
             VALUES (?1, 1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
            params!["exam_verification_api_config", json_str, now],
        )?;
        Ok(())
    })
}

pub(crate) fn get_saved_student_exam_results_lan_core(state: &AppState, student_id: String) -> Result<Option<StudentExamVerificationBundle>, AppError> {
    let key = format!("student_exam_results_{student_id}");
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut stmt = conn.prepare("SELECT payload FROM app_settings WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            let raw: String = row.get(0)?;
            if let Ok(bundle) = serde_json::from_str::<StudentExamVerificationBundle>(&raw) {
                return Ok(Some(bundle));
            }
        }
        Ok(None)
    })
}

#[tauri::command]
pub fn get_saved_student_exam_results(
    state: State<'_, AppState>,
    student_id: String,
) -> Result<Option<StudentExamVerificationBundle>, AppError> {
    crate::commands::lms_v2_cmd::get_saved_student_exam_results_lan_core(&state, student_id)
}

fn collect_internal_student_exam_results(
    pool: &crate::storage::db::DbPool,
    student_id: &str,
) -> Result<Vec<EnrolledInternalExamResult>, AppError> {
    let submissions: Vec<JsonDocument<TestSubmissionPayload>> =
        list_json(pool, Table::TestSubmissions)?;
    let exams: Vec<JsonDocument<TestExamPayload>> = list_json(pool, Table::TestsExams)?;

    let mut out = Vec::new();
    for s in submissions {
        if s.payload.student_id != student_id {
            continue;
        }
        let exam = exams.iter().find(|e| e.id == s.payload.test_id);
        let max_score = s.payload.max_score.max(1.0);
        let pct = (s.payload.total_score / max_score) * 100.0;
        out.push(EnrolledInternalExamResult {
            submission_id: s.id,
            test_id: s.payload.test_id,
            exam_title: exam
                .map(|e| e.payload.title.clone())
                .unwrap_or_else(|| "School Assessment".into()),
            subject_code: exam
                .map(|e| e.payload.subject_code.clone())
                .unwrap_or_else(|| "GEN".into()),
            exam_date: exam
                .map(|e| e.payload.exam_date.clone())
                .unwrap_or_default(),
            total_score: s.payload.total_score,
            max_score: s.payload.max_score,
            percentage: (pct * 10.0).round() / 10.0,
            cbse_grade: compute_cbse_9pt_grade(pct).to_string(),
            review_status: s.payload.review_status,
        });
    }
    Ok(out)
}

pub(crate) async fn fetch_student_exam_results_lan_core(state: &AppState, student_id: String, board_code: String, doc_type: String, roll_no: String, passing_year: String, dob: String) -> Result<StudentExamVerificationBundle, AppError> {
    let (student, internal_results, api_cfg) = state.with_pool(|pool| {
        let stu: JsonDocument<StudentPayload> = get_json(pool, Table::Students, &student_id)?
            .ok_or_else(|| AppError::NotFound("Enrolled student not found".into()))?;
        let internal = collect_internal_student_exam_results(pool, &student_id)?;

        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut stmt = conn.prepare("SELECT payload FROM app_settings WHERE key = ?1")?;
        let mut rows = stmt.query(params!["exam_verification_api_config"])?;
        let cfg = if let Some(row) = rows.next()? {
            let raw: String = row.get(0)?;
            serde_json::from_str::<ExamVerificationApiConfig>(&raw).ok()
        } else {
            None
        };
        Ok((stu, internal, cfg))
    })?;

    let boards = all_exam_verification_boards();
    let board = boards
        .into_iter()
        .find(|b| b.board_code.eq_ignore_ascii_case(&board_code))
        .unwrap_or_else(|| ExamBoardProvider {
            state_name: "National (Central)".into(),
            board_code: "CBSE".into(),
            board_name: "Central Board of Secondary Education (CBSE)".into(),
            api_setu_issuer: "cbse".into(),
            supported_docs: vec!["sscer".into(), "hscer".into()],
            official_portal_url: "https://cbseresults.nic.in/".into(),
        });

    let effective_roll = if roll_no.trim().is_empty() {
        student.payload.roll_no.clone()
    } else {
        roll_no.trim().to_string()
    };
    let effective_doc = if doc_type.trim().is_empty() {
        "sscer".to_string()
    } else {
        doc_type.trim().to_string()
    };
    let base_url = api_cfg
        .as_ref()
        .map(|c| c.base_url.clone())
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| "https://apisetu.gov.in".to_string());
    let endpoint = format!(
        "{}/api/apisetu/v1/{}/{}",
        base_url.trim_end_matches('/'),
        board.api_setu_issuer,
        effective_doc
    );

    let board_verification = match api_cfg {
        Some(cfg) if !cfg.api_key.trim().is_empty() && !cfg.client_id.trim().is_empty() => {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(20))
                .build()
                .map_err(|e| AppError::Network(e.to_string()))?;
            let req_body = json!({
                "txnId": Uuid::new_v4().to_string(),
                "format": "json",
                "parameters": {
                    "FullName": student.payload.full_name,
                    "Uin": effective_roll,
                    "Year": passing_year.trim(),
                    "DOB": dob.trim()
                }
            });
            match client
                .post(&endpoint)
                .header("X-API-Key", cfg.api_key.trim())
                .header("Client-ID", cfg.client_id.trim())
                .header("Accept", "application/json")
                .json(&req_body)
                .send()
                .await
            {
                Ok(resp) => {
                    let status = resp.status();
                    let body_text = resp.text().await.unwrap_or_default();
                    let parsed_json = serde_json::from_str::<serde_json::Value>(&body_text).ok();
                    if status.is_success() {
                        BoardVerificationResult {
                            board_code: board.board_code.clone(),
                            board_name: board.board_name.clone(),
                            state_name: board.state_name.clone(),
                            doc_type: effective_doc,
                            roll_no: effective_roll.clone(),
                            passing_year: passing_year.clone(),
                            verification_status: "verified_api_setu".into(),
                            status_message: format!(
                                "Verified via API Setu ({} • HTTP {}).",
                                board.board_code,
                                status.as_u16()
                            ),
                            official_portal_url: board.official_portal_url.clone(),
                            api_endpoint_called: endpoint,
                            raw_certificate_json: parsed_json,
                        }
                    } else {
                        BoardVerificationResult {
                            board_code: board.board_code.clone(),
                            board_name: board.board_name.clone(),
                            state_name: board.state_name.clone(),
                            doc_type: effective_doc,
                            roll_no: effective_roll.clone(),
                            passing_year: passing_year.clone(),
                            verification_status: "api_error".into(),
                            status_message: format!(
                                "API Setu returned HTTP {}: {}",
                                status.as_u16(),
                                body_text.chars().take(180).collect::<String>()
                            ),
                            official_portal_url: board.official_portal_url.clone(),
                            api_endpoint_called: endpoint,
                            raw_certificate_json: parsed_json,
                        }
                    }
                }
                Err(e) => BoardVerificationResult {
                    board_code: board.board_code.clone(),
                    board_name: board.board_name.clone(),
                    state_name: board.state_name.clone(),
                    doc_type: effective_doc,
                    roll_no: effective_roll.clone(),
                    passing_year: passing_year.clone(),
                    verification_status: "api_error".into(),
                    status_message: format!("API Setu request failed: {e}"),
                    official_portal_url: board.official_portal_url.clone(),
                    api_endpoint_called: endpoint,
                    raw_certificate_json: None,
                },
            }
        }
        _ => BoardVerificationResult {
            board_code: board.board_code.clone(),
            board_name: board.board_name.clone(),
            state_name: board.state_name.clone(),
            doc_type: effective_doc,
            roll_no: effective_roll.clone(),
            passing_year: passing_year.clone(),
            verification_status: "credentials_required".into(),
            status_message: format!(
                "Fetched {} internal MCraft exam result(s). Configure API Setu Client-ID & X-API-Key to pull live {} certificates, or open the official {} portal.",
                internal_results.len(),
                board.board_code,
                board.state_name
            ),
            official_portal_url: board.official_portal_url.clone(),
            api_endpoint_called: endpoint,
            raw_certificate_json: None,
        },
    };

    let bundle = StudentExamVerificationBundle {
        student_id: student.id.clone(),
        student_name: student.payload.full_name.clone(),
        roll_no: effective_roll,
        apaar_id: student.payload.indian_meta.and_then(|m| m.apaar_id),
        fetched_at: Utc::now().to_rfc3339(),
        internal_results,
        board_verification: Some(board_verification),
    };

    let key = format!("student_exam_results_{}", bundle.student_id);
    let json_str = serde_json::to_string(&bundle)?;
    let now = Utc::now().to_rfc3339();
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        conn.execute(
            "INSERT INTO app_settings (key, schema_version, payload, updated_at)
             VALUES (?1, 1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
            params![key, json_str, now],
        )?;
        Ok(())
    })?;

    Ok(bundle)
}

#[tauri::command]
pub async fn fetch_student_exam_results(
    state: State<'_, AppState>,
    student_id: String,
    board_code: String,
    doc_type: String,
    roll_no: String,
    passing_year: String,
    dob: String,
) -> Result<StudentExamVerificationBundle, AppError> {
    crate::commands::lms_v2_cmd::fetch_student_exam_results_lan_core(&state, student_id, board_code, doc_type, roll_no, passing_year, dob).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::test_exam::SubmissionAnswer;
    use crate::storage::db::init_pool;

    const TEST_KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn temp_db(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("mcraft_v2_{}_{}.db", name, Uuid::new_v4()))
    }

    #[test]
    fn test_cbse_9pt_grade_scale() {
        assert_eq!(compute_cbse_9pt_grade(95.0), "A1");
        assert_eq!(compute_cbse_9pt_grade(85.0), "A2");
        assert_eq!(compute_cbse_9pt_grade(72.0), "B1");
        assert_eq!(compute_cbse_9pt_grade(33.0), "D");
        assert_eq!(compute_cbse_9pt_grade(29.0), "E");
    }

    #[test]
    fn test_blueprint_validator_flags_low_competency_for_class_10() {
        let qs = vec![
            QuestionPayload {
                grade_level: 10,
                subject_code: "MATH".into(),
                question_type: "long_answer".into(),
                difficulty: "medium".into(),
                blooms_level: "apply".into(),
                language_code: "en".into(),
                ncert_chapter_id: None,
                marks: 10.0,
                stem: "Derive...".into(),
                options: vec![],
                answer_key: "".into(),
                rubric_keywords: vec![],
                version: 1,
                status: "ready".into(),
                parent_question_id: None,
                correct_option_indices: vec![],
                code_block: None,
                code_language: None,
                explanation: None,
                image_relpath: None,
                bank_id: None,
                category_id: None,
                tags: vec![],
                ncert_lo_code: None,
                secondary_language_code: None,
                secondary_stem: None,
                secondary_options: vec![],
                numerical_answer: None,
                numerical_tolerance: None,
                matching_pairs: vec![],
                diagram: None,
                solution_diagram: None,
            },
            QuestionPayload {
                grade_level: 10,
                subject_code: "MATH".into(),
                question_type: "mcq_single".into(),
                difficulty: "easy".into(),
                blooms_level: "remember".into(),
                language_code: "en".into(),
                ncert_chapter_id: None,
                marks: 4.0,
                stem: "Choose...".into(),
                options: vec![],
                answer_key: "A".into(),
                rubric_keywords: vec![],
                version: 1,
                status: "ready".into(),
                parent_question_id: None,
                correct_option_indices: vec![],
                code_block: None,
                code_language: None,
                explanation: None,
                image_relpath: None,
                bank_id: None,
                category_id: None,
                tags: vec![],
                ncert_lo_code: None,
                secondary_language_code: None,
                secondary_stem: None,
                secondary_options: vec![],
                numerical_answer: None,
                numerical_tolerance: None,
                matching_pairs: vec![],
                diagram: None,
                solution_diagram: None,
            },
        ];
        let report = validate_blueprint_core(10, &qs);
        assert!(!report.meets_board_norms);
        assert!((report.competency_based_pct - 28.57).abs() < 0.1);
    }

    #[test]
    fn test_regrade_question_and_pii_free_rollover_and_at_risk() {
        let db = temp_db("v2_core");
        let pool = init_pool(&db, TEST_KEY.to_string()).expect("init pool");

        // 1. Setup Class + Module + Students
        upsert_json(
            &pool,
            Table::CoursesClasses,
            "cls_10_a",
            1,
            &CourseClassPayload {
                name: "Class 10-A".into(),
                grade_level: 10,
                section: "A".into(),
                board_code: "CBSE".into(),
                academic_year: "2026-27".into(),
                class_teacher_id: None,
                subjects: vec![],
                is_archived: 0,
            },
        )
        .unwrap();

        upsert_json(
            &pool,
            Table::CourseModules,
            "mod_1",
            1,
            &CourseModulePayload {
                class_id: "cls_10_a".into(),
                subject_code: "SCI".into(),
                nep_stage: "secondary".into(),
                parent_section_id: None,
                module_kind: "bagless_day".into(),
                purpose_category: "experiential".into(),
                title: "Solar Energy Workshop".into(),
                summary: "".into(),
                ncf_curricular_goal: Some("CG-1".into()),
                ncf_competency_codes: vec!["C-1.1".into()],
                diksha_qr_code: None,
                linked_entity_type: None,
                linked_entity_id: None,
                is_gradable: false,
                due_date: None,
                sort_order: 1,
                is_visible: true,
            },
        )
        .unwrap();

        upsert_json(
            &pool,
            Table::Students,
            "stu_1",
            1,
            &StudentPayload {
                class_id: "cls_10_a".into(),
                roll_no: "01".into(),
                full_name: "Aarav".into(),
                admission_no: None,
                guardian_name: None,
                guardian_contact: None,
                indian_meta: None,
            },
        )
        .unwrap();

        // 2. Selective Regrade
        upsert_json(
            &pool,
            Table::TestSubmissions,
            "sub_1",
            1,
            &TestSubmissionPayload {
                test_id: "t1".into(),
                student_id: "stu_1".into(),
                source_pdf_path: "p.pdf".into(),
                ocr_languages: vec!["eng".into()],
                review_status: "graded".into(),
                answers: vec![SubmissionAnswer {
                    question_id: "q1".into(),
                    page_number: 1,
                    extracted_text: "A".into(),
                    ocr_confidence: 0.9,
                    proposed_marks: 0.0,
                    awarded_marks: 0.0,
                    max_marks: 2.0,
                    teacher_comment: "".into(),
                }],
                total_score: 0.0,
                max_score: 2.0,
                graded_by: "tch_1".into(),
                graded_at: None,
                workflow: None,
                page_markups: vec![],
                ocr_engine_used: None,
                detected_scripts: vec![],
            },
        )
        .unwrap();

        let count = regrade_test_question_core(&pool, "t1", "q1", 2.0, "Bonus marks").unwrap();
        assert_eq!(count, 1);
        let sub: JsonDocument<TestSubmissionPayload> =
            get_json(&pool, Table::TestSubmissions, "sub_1").unwrap().unwrap();
        assert_eq!(sub.payload.total_score, 2.0);

        // 3. PII-Free Rollover
        let cloned = clone_class_template_core(&pool, "cls_10_a", "2027-28").unwrap();
        assert_eq!(cloned.payload.academic_year, "2027-28");
        let cloned_students = list_json::<StudentPayload>(&pool, Table::Students)
            .unwrap()
            .into_iter()
            .filter(|s| s.payload.class_id == cloned.id)
            .collect::<Vec<_>>();
        assert!(cloned_students.is_empty(), "Rollover must copy zero student PII");

        // 4. At-Risk Classification (1/2 days = 50% < 60% -> high risk)
        for (idx, st) in [(1, "present"), (2, "absent")] {
            upsert_json(
                &pool,
                Table::AttendanceRecords,
                &format!("att_{idx}"),
                1,
                &json!({
                    "class_id": "cls_10_a",
                    "date": format!("2026-12-0{idx}"),
                    "session_slot": "morning",
                    "source_type": "manual",
                    "taken_by_teacher_id": "tch_1",
                    "summary": {"total_students": 1, "present": 1, "absent": 0, "late": 0, "excused": 0},
                    "entries": [{"student_id": "stu_1", "roll_no": "01", "student_name": "Aarav", "status": st, "raw_ocr_token": "P", "confidence": 1.0, "manually_overridden": false}]
                }),
            )
            .unwrap();
        }
        let at_risk = compute_at_risk_students_core(&pool, "cls_10_a").unwrap();
        assert_eq!(at_risk[0].risk_level, "high");
        assert!(!at_risk[0].condonation_eligible);

        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn test_statewise_and_cbse_exam_verification_boards_and_internal_fetch() {
        let boards = all_exam_verification_boards();
        assert!(boards.iter().any(|b| b.board_code == "CBSE"));
        assert!(boards.iter().any(|b| b.state_name == "Karnataka" && b.board_code == "KSEAB"));
        assert!(boards.iter().any(|b| b.state_name == "Maharashtra" && b.board_code == "MSBSHSE"));
        assert!(boards.len() >= 20);

        let db = temp_db("exam_verify");
        let pool = init_pool(&db, TEST_KEY.to_string()).expect("init pool");
        upsert_json(
            &pool,
            Table::TestsExams,
            "exam_10",
            1,
            &TestExamPayload {
                title: "Class 10 Pre-Board".into(),
                class_id: "cls_10_a".into(),
                subject_code: "MATH".into(),
                exam_date: "2026-12-10".into(),
                duration_minutes: 90,
                max_marks: 80.0,
                status: "published".into(),
                instructions: vec![],
                sections: vec![],
                quiz_config: Default::default(),
            },
        )
        .unwrap();
        upsert_json(
            &pool,
            Table::TestSubmissions,
            "sub_stu1",
            1,
            &TestSubmissionPayload {
                test_id: "exam_10".into(),
                student_id: "stu_1".into(),
                source_pdf_path: "sub.pdf".into(),
                ocr_languages: vec!["eng".into()],
                review_status: "graded".into(),
                answers: vec![],
                total_score: 74.0,
                max_score: 80.0,
                graded_by: "tch_1".into(),
                graded_at: None,
                workflow: None,
                page_markups: vec![],
                ocr_engine_used: None,
                detected_scripts: vec![],
            },
        )
        .unwrap();

        let results = collect_internal_student_exam_results(&pool, "stu_1").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].cbse_grade, "A1");
        let _ = std::fs::remove_file(&db);
    }

    #[test]
    fn test_dashboard_bootstrap_and_fast_migrations() {
        let db = temp_db("dash_boot");
        let pool = init_pool(&db, TEST_KEY.to_string()).expect("init pool");

        // Verify PRAGMA user_version == 15 and second run_migrations skips DDL rapidly
        {
            let conn = pool.get().unwrap();
            let uv: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
            assert_eq!(uv, crate::storage::migrations::LATEST_SCHEMA_VERSION);
        }
        let t0 = std::time::Instant::now();
        crate::storage::migrations::run_migrations(&pool).unwrap();
        assert!(
            t0.elapsed().as_millis() < 50,
            "Fast-path migration took too long: {:?}",
            t0.elapsed()
        );

        // Seed minimal class, student, pending submission, and study plan
        upsert_json(
            &pool,
            Table::CoursesClasses,
            "cls_10_a",
            1,
            &CourseClassPayload {
                name: "Class 10-A".into(),
                grade_level: 10,
                section: "A".into(),
                board_code: "CBSE".into(),
                academic_year: "2026-27".into(),
                class_teacher_id: None,
                subjects: vec![],
                is_archived: 0,
            },
        )
        .unwrap();
        upsert_json(
            &pool,
            Table::TestSubmissions,
            "sub_pending",
            1,
            &TestSubmissionPayload {
                test_id: "exam_10".into(),
                student_id: "stu_1".into(),
                source_pdf_path: "sub.pdf".into(),
                ocr_languages: vec!["eng".into()],
                review_status: "pending".into(),
                answers: vec![],
                total_score: 0.0,
                max_score: 80.0,
                graded_by: "".into(),
                graded_at: None,
                workflow: None,
                page_markups: vec![],
                ocr_engine_used: None,
                detected_scripts: vec![],
            },
        )
        .unwrap();

        let t1 = std::time::Instant::now();
        let boot = compute_dashboard_bootstrap_core(&pool, Some("cls_10_a")).unwrap();
        assert!(
            t1.elapsed().as_millis() < 100,
            "Dashboard bootstrap took too long: {:?}",
            t1.elapsed()
        );
        assert_eq!(boot.classes.len(), 1);
        assert_eq!(boot.active_class_id, "cls_10_a");
        assert_eq!(boot.pending_ocr_count, 1);
        assert_eq!(boot.circulars.len(), 4);

        let _ = std::fs::remove_file(&db);
    }
}
