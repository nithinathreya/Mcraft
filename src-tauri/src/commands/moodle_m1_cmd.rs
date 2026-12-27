//! Milestone 1 Moodle Parity Commands:
//! - Indian Board Weighted Gradebook (CBSE 80+20, CBSE 70+30, ICSE, State CCE)
//! - Structured Rubrics & PARAKH HPC Grading
//! - Activity Completion & Progress Matrix
//! - Unified Academic Calendar & iCalendar (.ics) Export

use crate::domain::attendance::AttendanceHolidayPayload;
use crate::domain::lms::{AssignmentPayload, GradebookEntryPayload, StudentPayload};
use crate::domain::lms_v2::CourseModulePayload;
use crate::domain::test_exam::{TestExamPayload, TestSubmissionPayload};
use crate::engines::completion_engine::ActivityCompletionPayload;
use crate::engines::gradebook_engine::{
    compute_class_gradebook, seed_board_gradebook_categories, ClassGradebookMatrix,
    GradebookCategoryPayload, IndianBoardScheme,
};
use crate::engines::rubric_engine::{score_rubric_selection, RubricPayload, RubricScoreResult};
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{get_json, list_json, upsert_json, JsonDocument, Table};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use tauri::State;
use uuid::Uuid;

pub(crate) fn seed_indian_board_gradebook_lan_core(state: &AppState, class_id: String, subject_code: String, academic_year: String, board_scheme: String) -> Result<Vec<JsonDocument<GradebookCategoryPayload>>, AppError> {
    let scheme = IndianBoardScheme::from_str_lossy(&board_scheme);
    let presets = seed_board_gradebook_categories(scheme, &class_id, &subject_code, &academic_year);

    state.with_pool(|pool| {
        let existing: Vec<JsonDocument<GradebookCategoryPayload>> =
            list_json(pool, Table::GradebookCategories)?;
        let mut created = Vec::new();
        for cat in presets {
            let existing_id = existing
                .iter()
                .find(|d| {
                    d.payload.class_id == class_id
                        && d.payload.subject_code == subject_code
                        && d.payload.academic_year == academic_year
                        && d.payload.category_code == cat.category_code
                })
                .map(|d| d.id.clone());
            let doc_id = existing_id.unwrap_or_else(|| Uuid::new_v4().to_string());
            upsert_json(pool, Table::GradebookCategories, &doc_id, 1, &cat)?;
            if let Some(doc) = get_json(pool, Table::GradebookCategories, &doc_id)? {
                created.push(doc);
            }
        }
        Ok(created)
    })
}

#[tauri::command]
pub fn seed_indian_board_gradebook(
    state: State<'_, AppState>,
    class_id: String,
    subject_code: String,
    academic_year: String,
    board_scheme: String,
) -> Result<Vec<JsonDocument<GradebookCategoryPayload>>, AppError> {
    crate::commands::moodle_m1_cmd::seed_indian_board_gradebook_lan_core(&state, class_id, subject_code, academic_year, board_scheme)
}

pub(crate) fn upsert_gradebook_category_lan_core(state: &AppState, id: Option<String>, payload: GradebookCategoryPayload) -> Result<JsonDocument<GradebookCategoryPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::GradebookCategories, &doc_id, 1, &payload)?;
        get_json(pool, Table::GradebookCategories, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Gradebook category not found".into()))
    })
}

#[tauri::command]
pub fn upsert_gradebook_category(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: GradebookCategoryPayload,
) -> Result<JsonDocument<GradebookCategoryPayload>, AppError> {
    crate::commands::moodle_m1_cmd::upsert_gradebook_category_lan_core(&state, id, payload)
}

#[tauri::command]
pub fn list_gradebook_categories(
    state: State<'_, AppState>,
    class_id: String,
    subject_code: String,
) -> Result<Vec<JsonDocument<GradebookCategoryPayload>>, AppError> {
    state.with_pool(|pool| {
        let mut all: Vec<JsonDocument<GradebookCategoryPayload>> =
            list_json(pool, Table::GradebookCategories)?;
        all.retain(|d| {
            (class_id.is_empty() || d.payload.class_id == class_id)
                && (subject_code.is_empty() || d.payload.subject_code == subject_code)
        });
        all.sort_by_key(|d| d.payload.display_order);
        Ok(all)
    })
}

pub(crate) fn compute_weighted_gradebook_lan_core(state: &AppState, class_id: String, subject_code: String, academic_year: String) -> Result<ClassGradebookMatrix, AppError> {
    state.with_pool(|pool| {
        let cats: Vec<GradebookCategoryPayload> =
            list_json::<GradebookCategoryPayload>(pool, Table::GradebookCategories)?
                .into_iter()
                .map(|d| d.payload)
                .filter(|c| {
                    c.class_id == class_id
                        && c.subject_code == subject_code
                        && (academic_year.is_empty() || c.academic_year == academic_year)
                })
                .collect();

        let entries: Vec<GradebookEntryPayload> =
            list_json::<GradebookEntryPayload>(pool, Table::GradebookEntries)?
                .into_iter()
                .map(|d| d.payload)
                .collect();

        let students: Vec<(String, StudentPayload)> =
            list_json::<StudentPayload>(pool, Table::Students)?
                .into_iter()
                .filter(|s| class_id.is_empty() || s.payload.class_id == class_id)
                .map(|s| (s.id, s.payload))
                .collect();

        Ok(compute_class_gradebook(
            &class_id,
            &subject_code,
            &academic_year,
            &cats,
            &entries,
            &students,
        ))
    })
}

#[tauri::command]
pub fn compute_weighted_gradebook(
    state: State<'_, AppState>,
    class_id: String,
    subject_code: String,
    academic_year: String,
) -> Result<ClassGradebookMatrix, AppError> {
    crate::commands::moodle_m1_cmd::compute_weighted_gradebook_lan_core(&state, class_id, subject_code, academic_year)
}

#[tauri::command]
pub fn upsert_rubric(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: RubricPayload,
) -> Result<JsonDocument<RubricPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::Rubrics, &doc_id, 1, &payload)?;
        get_json(pool, Table::Rubrics, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Rubric not found".into()))
    })
}

#[tauri::command]
pub fn list_rubrics(
    state: State<'_, AppState>,
    subject_code: Option<String>,
) -> Result<Vec<JsonDocument<RubricPayload>>, AppError> {
    state.with_pool(|pool| {
        let mut all: Vec<JsonDocument<RubricPayload>> = list_json(pool, Table::Rubrics)?;
        if let Some(subj) = subject_code.filter(|s| !s.trim().is_empty()) {
            all.retain(|d| d.payload.subject_code.eq_ignore_ascii_case(&subj));
        }
        Ok(all)
    })
}

pub(crate) fn apply_rubric_grade_lan_core(state: &AppState, submission_id: String, rubric_id: String, selections: HashMap<String, usize>) -> Result<RubricScoreResult, AppError> {
    state.with_pool(|pool| {
        let rubric: JsonDocument<RubricPayload> = get_json(pool, Table::Rubrics, &rubric_id)?
            .ok_or_else(|| AppError::NotFound("Rubric not found".into()))?;
        let result = score_rubric_selection(&rubric.payload, &selections);

        if let Some(mut sub) = get_json::<TestSubmissionPayload>(pool, Table::TestSubmissions, &submission_id)? {
            sub.payload.total_score = result.earned_marks;
            sub.payload.max_score = result.max_marks;
            sub.payload.review_status = "graded".to_string();
            sub.payload.graded_by = "rubric_grader".to_string();
            sub.payload.graded_at = Some(Utc::now().to_rfc3339());
            upsert_json(pool, Table::TestSubmissions, &submission_id, 1, &sub.payload)?;
        }

        Ok(result)
    })
}

#[tauri::command]
pub fn apply_rubric_grade(
    state: State<'_, AppState>,
    submission_id: String,
    rubric_id: String,
    selections: HashMap<String, usize>,
) -> Result<RubricScoreResult, AppError> {
    crate::commands::moodle_m1_cmd::apply_rubric_grade_lan_core(&state, submission_id, rubric_id, selections)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassCompletionMatrix {
    pub class_id: String,
    pub total_modules: usize,
    pub total_students: usize,
    pub overall_completion_pct: f64,
    pub records: Vec<ActivityCompletionPayload>,
}

pub(crate) fn upsert_activity_completion_lan_core(state: &AppState, class_id: String, module_id: String, student_id: String, status: String, score_pct: Option<f64>) -> Result<JsonDocument<ActivityCompletionPayload>, AppError> {
    let doc_id = format!("cmp_{}_{}_{}", class_id, module_id, student_id);
    let completed_at = if status == "completed" || status == "passed" {
        Some(Utc::now().to_rfc3339())
    } else {
        None
    };
    let payload = ActivityCompletionPayload {
        class_id,
        module_id,
        student_id,
        status,
        score_pct,
        completed_at,
    };
    state.with_pool(|pool| {
        upsert_json(pool, Table::ActivityCompletions, &doc_id, 1, &payload)?;
        get_json(pool, Table::ActivityCompletions, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Completion record not found".into()))
    })
}

#[tauri::command]
pub fn upsert_activity_completion(
    state: State<'_, AppState>,
    class_id: String,
    module_id: String,
    student_id: String,
    status: String,
    score_pct: Option<f64>,
) -> Result<JsonDocument<ActivityCompletionPayload>, AppError> {
    crate::commands::moodle_m1_cmd::upsert_activity_completion_lan_core(&state, class_id, module_id, student_id, status, score_pct)
}

pub(crate) fn get_class_completion_matrix_lan_core(state: &AppState, class_id: String) -> Result<ClassCompletionMatrix, AppError> {
    state.with_pool(|pool| {
        let modules_count = list_json::<CourseModulePayload>(pool, Table::CourseModules)?
            .into_iter()
            .filter(|m| m.payload.class_id == class_id)
            .count();
        let students_count = list_json::<StudentPayload>(pool, Table::Students)?
            .into_iter()
            .filter(|s| s.payload.class_id == class_id)
            .count();
        let records: Vec<ActivityCompletionPayload> =
            list_json::<ActivityCompletionPayload>(pool, Table::ActivityCompletions)?
                .into_iter()
                .map(|d| d.payload)
                .filter(|r| r.class_id == class_id)
                .collect();

        let done_count = records
            .iter()
            .filter(|r| r.status == "completed" || r.status == "passed")
            .count();
        let denom = modules_count * students_count;
        let pct = if denom > 0 {
            ((done_count as f64 / denom as f64) * 10000.0).round() / 100.0
        } else {
            0.0
        };

        Ok(ClassCompletionMatrix {
            class_id,
            total_modules: modules_count,
            total_students: students_count,
            overall_completion_pct: pct,
            records,
        })
    })
}

#[tauri::command]
pub fn get_class_completion_matrix(
    state: State<'_, AppState>,
    class_id: String,
) -> Result<ClassCompletionMatrix, AppError> {
    crate::commands::moodle_m1_cmd::get_class_completion_matrix_lan_core(&state, class_id)
}

use crate::engines::indian_holiday_engine::{
    check_date_conflict, compute_working_days_summary, deterministic_holiday_id,
    fetch_holidays_range, find_next_holiday, region_label, seed_offline_national_holidays,
    AcademicCalendarConfig, DateConflictCheck, HolidaySyncResult, NextHolidayInfo,
    WorkingDaysSummary,
};
use crate::storage::repo::delete_by_id;
use chrono::{Duration, NaiveDate};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcademicCalendarEvent {
    pub id: String,
    pub event_type: String, // "exam" | "assignment" | "holiday"
    pub title: String,
    pub date: String, // YYYY-MM-DD
    pub class_id: Option<String>,
    pub subject_code: Option<String>,
    pub meta: String,
    #[serde(default)]
    pub holiday_kind: Option<String>,
    #[serde(default)]
    pub region_code: Option<String>,
    #[serde(default)]
    pub is_optional: Option<bool>,
    #[serde(default)]
    pub end_date: Option<String>,
}

fn load_calendar_config(pool: &crate::storage::db::DbPool) -> AcademicCalendarConfig {
    let Ok(conn) = pool.get() else {
        return AcademicCalendarConfig::default();
    };
    let res: Result<String, _> = conn.query_row(
        "SELECT payload FROM app_settings WHERE key = 'academic_calendar_config'",
        [],
        |row| row.get(0),
    );
    res.ok()
        .and_then(|s| serde_json::from_str::<AcademicCalendarConfig>(&s).ok())
        .unwrap_or_default()
}

fn save_calendar_config_db(
    pool: &crate::storage::db::DbPool,
    cfg: &AcademicCalendarConfig,
) -> Result<(), AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let payload = serde_json::to_string(cfg)?;
    conn.execute(
        "INSERT INTO app_settings (key, schema_version, payload, updated_at)
         VALUES ('academic_calendar_config', 1, ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
        rusqlite::params![payload, Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

fn collect_calendar_events(
    pool: &crate::storage::db::DbPool,
    from_date: &str,
    to_date: &str,
    class_id: Option<&str>,
) -> Result<Vec<AcademicCalendarEvent>, AppError> {
    let in_range = |d: &str| {
        let day = d.chars().take(10).collect::<String>();
        (from_date.is_empty() || day.as_str() >= from_date)
            && (to_date.is_empty() || day.as_str() <= to_date)
    };
    let mut events = Vec::new();

    for exam in list_json::<TestExamPayload>(pool, Table::TestsExams)? {
        if let Some(cid) = class_id.filter(|s| !s.is_empty()) {
            if exam.payload.class_id != cid {
                continue;
            }
        }
        if in_range(&exam.payload.exam_date) {
            events.push(AcademicCalendarEvent {
                id: format!("exam_{}", exam.id),
                event_type: "exam".into(),
                title: exam.payload.title,
                date: exam.payload.exam_date.chars().take(10).collect(),
                class_id: Some(exam.payload.class_id),
                subject_code: Some(exam.payload.subject_code),
                meta: format!("{} min • {} marks", exam.payload.duration_minutes, exam.payload.max_marks),
                holiday_kind: None,
                region_code: None,
                is_optional: None,
                end_date: None,
            });
        }
    }

    for asn in list_json::<AssignmentPayload>(pool, Table::Assignments)? {
        if let Some(cid) = class_id.filter(|s| !s.is_empty()) {
            if asn.payload.class_id != cid {
                continue;
            }
        }
        if in_range(&asn.payload.due_date) {
            events.push(AcademicCalendarEvent {
                id: format!("asn_{}", asn.id),
                event_type: "assignment".into(),
                title: asn.payload.title,
                date: asn.payload.due_date.chars().take(10).collect(),
                class_id: Some(asn.payload.class_id),
                subject_code: Some(asn.payload.subject_code),
                meta: format!("Due • {} marks", asn.payload.max_marks),
                holiday_kind: None,
                region_code: None,
                is_optional: None,
                end_date: None,
            });
        }
    }

    for hol in list_json::<AttendanceHolidayPayload>(pool, Table::AttendanceHolidays)? {
        let day = hol.payload.date.chars().take(10).collect::<String>();
        let end_day = hol
            .payload
            .end_date
            .as_deref()
            .map(|s| s.chars().take(10).collect::<String>());
        let overlaps = (from_date.is_empty()
            || end_day.as_deref().unwrap_or(day.as_str()) >= from_date)
            && (to_date.is_empty() || day.as_str() <= to_date);
        if overlaps {
            events.push(AcademicCalendarEvent {
                id: format!("hol_{}", hol.id),
                event_type: "holiday".into(),
                title: hol.payload.name,
                date: day,
                class_id: None,
                subject_code: None,
                meta: hol
                    .payload
                    .description
                    .unwrap_or_else(|| hol.payload.kind.replace('_', " ")),
                holiday_kind: Some(hol.payload.kind),
                region_code: hol.payload.region_code,
                is_optional: Some(hol.payload.is_optional),
                end_date: end_day,
            });
        }
    }

    events.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.title.cmp(&b.title)));
    Ok(events)
}

pub fn build_rfc5545_ics(
    events: &[AcademicCalendarEvent],
    cal_name: &str,
) -> String {
    let mut ics = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//MCraft//Academic Calendar//EN\r\nCALSCALE:GREGORIAN\r\nX-WR-CALNAME:{}\r\nX-WR-TIMEZONE:Asia/Kolkata\r\n",
        cal_name.replace(['\r', '\n'], " ")
    );
    for ev in events {
        let Some(start_nd) = NaiveDate::parse_from_str(&ev.date, "%Y-%m-%d").ok() else {
            continue;
        };
        let end_inclusive = ev
            .end_date
            .as_deref()
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .filter(|&e| e >= start_nd)
            .unwrap_or(start_nd);
        let dt_end_exclusive = end_inclusive + Duration::days(1);
        let summary = ev.title.replace(['\r', '\n'], " ").replace(',', "\\,");
        let desc = ev.meta.replace(['\r', '\n'], " ").replace(',', "\\,");
        let cat = match ev.event_type.as_str() {
            "exam" => "EXAM",
            "assignment" => "ASSIGNMENT",
            _ => match ev.holiday_kind.as_deref().unwrap_or("gazetted_holiday") {
                "restricted_holiday" => "RESTRICTED_HOLIDAY",
                "school_event" | "exam_prep" | "vacation" => "SCHOOL_EVENT",
                _ => "GAZETTED_HOLIDAY",
            },
        };
        ics.push_str(&format!(
            "BEGIN:VEVENT\r\nUID:{}@mcraft.local\r\nDTSTART;VALUE=DATE:{}\r\nDTEND;VALUE=DATE:{}\r\nSUMMARY:{}\r\nDESCRIPTION:{}\r\nCATEGORIES:{}\r\nEND:VEVENT\r\n",
            ev.id,
            start_nd.format("%Y%m%d"),
            dt_end_exclusive.format("%Y%m%d"),
            summary,
            desc,
            cat
        ));
    }
    ics.push_str("END:VCALENDAR\r\n");
    ics
}

#[tauri::command]
pub fn get_academic_calendar_config(
    state: State<'_, AppState>,
) -> Result<AcademicCalendarConfig, AppError> {
    state.with_pool(|pool| Ok(load_calendar_config(pool)))
}

pub(crate) fn save_academic_calendar_config_lan_core(state: &AppState, config: AcademicCalendarConfig) -> Result<AcademicCalendarConfig, AppError> {
    state.with_pool(|pool| {
        save_calendar_config_db(pool, &config)?;
        Ok(config)
    })
}

#[tauri::command]
pub fn save_academic_calendar_config(
    state: State<'_, AppState>,
    config: AcademicCalendarConfig,
) -> Result<AcademicCalendarConfig, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageCalendarConfig,)?;
    crate::commands::moodle_m1_cmd::save_academic_calendar_config_lan_core(&state, config)
}

pub(crate) async fn sync_indian_holidays_lan_core(state: &AppState, region_code: String, academic_year: String, term_start: String, term_end: String, include_central: bool, include_restricted: bool) -> Result<HolidaySyncResult, AppError> {
    let mut cfg = state.with_pool(|pool| Ok(load_calendar_config(pool)))?;
    let base_url = cfg.api_base_url.clone();

    let start_year = term_start.get(0..4).and_then(|s| s.parse::<i32>().ok()).unwrap_or(2026);
    let end_year = term_end.get(0..4).and_then(|s| s.parse::<i32>().ok()).unwrap_or(start_year);
    let sync_start = format!("{start_year}-01-01");
    let sync_end = format!("{end_year}-12-31");

    let (mut fetched, source, warning) = match fetch_holidays_range(
        base_url.as_deref(),
        &sync_start,
        &sync_end,
        &region_code,
        &academic_year,
        include_central,
    )
    .await
    {
        Ok(mut list) if !list.is_empty() => {
            let mut missing_years = Vec::new();
            for y in start_year..=end_year {
                let prefix = format!("{y}-");
                if !list.iter().any(|h| h.date.starts_with(&prefix)) {
                    missing_years.push(y.to_string());
                    list.extend(seed_offline_national_holidays(
                        &format!("{y}-01-01"),
                        &format!("{y}-12-31"),
                        &academic_year,
                    ));
                }
            }
            let warn = if missing_years.is_empty() {
                None
            } else {
                Some(format!(
                    "Upstream API has no holidays published yet for {}; seeded statutory Indian national holidays for those year(s).",
                    missing_years.join(", ")
                ))
            };
            (list, "india_calendar_api".to_string(), warn)
        }
        Ok(_) => (
            seed_offline_national_holidays(&sync_start, &sync_end, &academic_year),
            "offline_fallback".to_string(),
            Some("Calendar API returned no holidays; seeded statutory Indian national holidays locally.".to_string()),
        ),
        Err(err) => (
            seed_offline_national_holidays(&sync_start, &sync_end, &academic_year),
            "offline_fallback".to_string(),
            Some(format!("Offline mode ({err}). Seeded statutory Indian national holidays locally.")),
        ),
    };

    if !include_restricted {
        fetched.retain(|h| !h.is_optional && h.kind != "restricted_holiday");
    }

    let gazetted_count = fetched
        .iter()
        .filter(|h| !h.is_optional && h.kind != "restricted_holiday")
        .count();
    let restricted_count = fetched.len().saturating_sub(gazetted_count);
    let now_ts = Utc::now().to_rfc3339();

    state.with_pool(|pool| {
        for h in &fetched {
            let reg = h.region_code.as_deref().unwrap_or(&region_code);
            let doc_id = deterministic_holiday_id(reg, &h.date, &h.name);
            // Never clobber manual school events if ID somehow collides
            if let Some(existing) = get_json::<AttendanceHolidayPayload>(pool, Table::AttendanceHolidays, &doc_id)? {
                if existing.payload.source.as_deref() == Some("manual") {
                    continue;
                }
            }
            upsert_json(pool, Table::AttendanceHolidays, &doc_id, 1, h)?;
        }
        cfg.academic_year = academic_year;
        cfg.term_start_date = term_start;
        cfg.term_end_date = term_end;
        cfg.region_code = region_code.to_ascii_uppercase();
        cfg.include_central = include_central;
        cfg.include_restricted = include_restricted;
        cfg.last_synced_at = Some(now_ts.clone());
        save_calendar_config_db(pool, &cfg)?;
        Ok(())
    })?;

    Ok(HolidaySyncResult {
        synced_count: fetched.len(),
        gazetted_count,
        restricted_count,
        source,
        last_synced_at: now_ts,
        warning,
    })
}

#[tauri::command]
pub async fn sync_indian_holidays(
    state: State<'_, AppState>,
    region_code: String,
    academic_year: String,
    term_start: String,
    term_end: String,
    include_central: bool,
    include_restricted: bool,
) -> Result<HolidaySyncResult, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageCalendarConfig,)?;
    crate::commands::moodle_m1_cmd::sync_indian_holidays_lan_core(&state, region_code, academic_year, term_start, term_end, include_central, include_restricted).await
}

pub(crate) fn get_working_days_summary_lan_core(state: &AppState, from_date: Option<String>, to_date: Option<String>, class_id: Option<String>) -> Result<WorkingDaysSummary, AppError> {
    state.with_pool(|pool| {
        let cfg = load_calendar_config(pool);
        let from = from_date.filter(|s| !s.is_empty()).unwrap_or_else(|| cfg.term_start_date.clone());
        let to = to_date.filter(|s| !s.is_empty()).unwrap_or_else(|| cfg.term_end_date.clone());
        let holidays: Vec<AttendanceHolidayPayload> =
            list_json::<AttendanceHolidayPayload>(pool, Table::AttendanceHolidays)?
                .into_iter()
                .map(|d| d.payload)
                .collect();
        let exam_dates: std::collections::HashSet<String> =
            list_json::<TestExamPayload>(pool, Table::TestsExams)?
                .into_iter()
                .filter(|e| class_id.as_deref().filter(|s| !s.is_empty()).is_none_or(|cid| e.payload.class_id == cid))
                .map(|e| e.payload.exam_date.chars().take(10).collect())
                .collect();
        compute_working_days_summary(&from, &to, &cfg, &holidays, &exam_dates)
    })
}

#[tauri::command]
pub fn get_working_days_summary(
    state: State<'_, AppState>,
    from_date: Option<String>,
    to_date: Option<String>,
    class_id: Option<String>,
) -> Result<WorkingDaysSummary, AppError> {
    crate::commands::moodle_m1_cmd::get_working_days_summary_lan_core(&state, from_date, to_date, class_id)
}

pub(crate) fn check_academic_date_conflict_lan_core(state: &AppState, date: String, class_id: Option<String>) -> Result<DateConflictCheck, AppError> {
    let day = date.chars().take(10).collect::<String>();
    state.with_pool(|pool| {
        let cfg = load_calendar_config(pool);
        let holidays: Vec<AttendanceHolidayPayload> =
            list_json::<AttendanceHolidayPayload>(pool, Table::AttendanceHolidays)?
                .into_iter()
                .map(|d| d.payload)
                .collect();
        let cid_opt = class_id.as_deref().filter(|s| !s.is_empty());
        let exams = list_json::<TestExamPayload>(pool, Table::TestsExams)?
            .into_iter()
            .filter(|e| {
                cid_opt.is_none_or(|cid| e.payload.class_id == cid)
                    && e.payload.exam_date.starts_with(&day)
            })
            .count();
        let asns = list_json::<AssignmentPayload>(pool, Table::Assignments)?
            .into_iter()
            .filter(|a| {
                cid_opt.is_none_or(|cid| a.payload.class_id == cid)
                    && a.payload.due_date.starts_with(&day)
            })
            .count();
        check_date_conflict(&day, &cfg, &holidays, exams, asns)
    })
}

#[tauri::command]
pub fn check_academic_date_conflict(
    state: State<'_, AppState>,
    date: String,
    class_id: Option<String>,
) -> Result<DateConflictCheck, AppError> {
    crate::commands::moodle_m1_cmd::check_academic_date_conflict_lan_core(&state, date, class_id)
}

pub(crate) fn get_next_upcoming_holiday_lan_core(state: &AppState, include_restricted: Option<bool>) -> Result<Option<NextHolidayInfo>, AppError> {
    state.with_pool(|pool| {
        let holidays: Vec<AttendanceHolidayPayload> =
            list_json::<AttendanceHolidayPayload>(pool, Table::AttendanceHolidays)?
                .into_iter()
                .map(|d| d.payload)
                .collect();
        Ok(find_next_holiday(&holidays, None, include_restricted.unwrap_or(false)))
    })
}

#[tauri::command]
pub fn get_next_upcoming_holiday(
    state: State<'_, AppState>,
    include_restricted: Option<bool>,
) -> Result<Option<NextHolidayInfo>, AppError> {
    crate::commands::moodle_m1_cmd::get_next_upcoming_holiday_lan_core(&state, include_restricted)
}

#[tauri::command]
pub fn upsert_school_calendar_event(
    state: State<'_, AppState>,
    id: Option<String>,
    mut payload: AttendanceHolidayPayload,
) -> Result<JsonDocument<AttendanceHolidayPayload>, AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::ManageCalendarEvents,
    )?;
    let doc_id = id.unwrap_or_else(|| format!("sch_evt_{}", Uuid::new_v4().simple()));
    if payload.source.is_none() {
        payload.source = Some("manual".to_string());
    }
    if payload.holiday_scope.is_none() {
        payload.holiday_scope = Some("school".to_string());
    }
    payload.is_optional = payload.kind == "restricted_holiday";
    state.with_pool(|pool| {
        upsert_json(pool, Table::AttendanceHolidays, &doc_id, 1, &payload)?;
        get_json(pool, Table::AttendanceHolidays, &doc_id)?
            .ok_or_else(|| AppError::NotFound("School calendar event not found".into()))
    })
}

#[tauri::command]
pub fn delete_school_calendar_event(
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::ManageCalendarEvents,
    )?;
    let clean_id = id.strip_prefix("hol_").unwrap_or(&id);
    state.with_pool(|pool| delete_by_id(pool, Table::AttendanceHolidays, clean_id))
}

pub(crate) fn get_unified_academic_calendar_lan_core(state: &AppState, from_date: String, to_date: String, class_id: Option<String>) -> Result<Vec<AcademicCalendarEvent>, AppError> {
    state.with_pool(|pool| collect_calendar_events(pool, &from_date, &to_date, class_id.as_deref()))
}

#[tauri::command]
pub fn get_unified_academic_calendar(
    state: State<'_, AppState>,
    from_date: String,
    to_date: String,
    class_id: Option<String>,
) -> Result<Vec<AcademicCalendarEvent>, AppError> {
    crate::commands::moodle_m1_cmd::get_unified_academic_calendar_lan_core(&state, from_date, to_date, class_id)
}

#[tauri::command]
pub fn export_academic_calendar_ics(
    state: State<'_, AppState>,
    from_date: String,
    to_date: String,
    output_path: String,
    class_id: Option<String>,
    include_exams: Option<bool>,
    include_assignments: Option<bool>,
    include_gazetted: Option<bool>,
    include_restricted: Option<bool>,
    include_school_events: Option<bool>,
) -> Result<String, AppError> {
    let (events, cfg) = state.with_pool(|pool| {
        let cfg = load_calendar_config(pool);
        let evs = collect_calendar_events(pool, &from_date, &to_date, class_id.as_deref())?;
        Ok((evs, cfg))
    })?;

    let filtered: Vec<AcademicCalendarEvent> = events
        .into_iter()
        .filter(|ev| match ev.event_type.as_str() {
            "exam" => include_exams.unwrap_or(true),
            "assignment" => include_assignments.unwrap_or(true),
            "holiday" => match ev.holiday_kind.as_deref().unwrap_or("gazetted_holiday") {
                "restricted_holiday" => include_restricted.unwrap_or(true),
                "school_event" | "exam_prep" | "vacation" => include_school_events.unwrap_or(true),
                _ => include_gazetted.unwrap_or(true),
            },
            _ => true,
        })
        .collect();

    let cal_name = format!(
        "MCraft Academic Calendar ({} • {})",
        cfg.academic_year,
        region_label(&cfg.region_code)
    );
    let ics = build_rfc5545_ics(&filtered, &cal_name);

    let out = PathBuf::from(&output_path);
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&out, ics)?;
    Ok(output_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ics_export_rfc5545_all_day_dtend_and_categories() {
        let events = vec![AcademicCalendarEvent {
            id: "hol_1".into(),
            event_type: "holiday".into(),
            title: "Republic Day".into(),
            date: "2027-01-26".into(),
            class_id: None,
            subject_code: None,
            meta: "National Gazetted Holiday".into(),
            holiday_kind: Some("gazetted_holiday".into()),
            region_code: Some("CENTRAL".into()),
            is_optional: Some(false),
            end_date: None,
        }];
        let ics = build_rfc5545_ics(&events, "MCraft Academic Calendar (2026-2027 • Karnataka)");
        assert!(ics.contains("X-WR-TIMEZONE:Asia/Kolkata"));
        assert!(ics.contains("DTSTART;VALUE=DATE:20270126"));
        assert!(ics.contains("DTEND;VALUE=DATE:20270127"));
        assert!(ics.contains("CATEGORIES:GAZETTED_HOLIDAY"));
    }
}
