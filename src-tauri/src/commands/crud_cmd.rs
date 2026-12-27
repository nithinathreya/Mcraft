use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::security::rbac::{require_permission, Permission};
use crate::state::AppState;
use crate::storage::repo::{self, Table};
use chrono::Utc;
use rusqlite::params;
use serde_json::{json, Value};
use tauri::State;

fn parse_whitelisted_table(name: &str) -> Result<Table, AppError> {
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
        "gradebook_categories" => Ok(Table::GradebookCategories),
        "rubrics" => Ok(Table::Rubrics),
        "activity_completions" => Ok(Table::ActivityCompletions),
        "question_banks" => Ok(Table::QuestionBanks),
        "question_categories" => Ok(Table::QuestionCategories),
        "peer_reviews" => Ok(Table::PeerReviews),
        "class_forums" => Ok(Table::ClassForums),
        "forum_posts" => Ok(Table::ForumPosts),
        "cohorts" => Ok(Table::Cohorts),
        "user_profiles" => Ok(Table::UserProfiles),
        "badge_rules" => Ok(Table::BadgeRules),
        "intervention_logs" => Ok(Table::InterventionLogs),
        "scorm_packages" => Ok(Table::ScormPackages),
        _ => Err(AppError::Validation(format!("Unsupported table: {name}"))),
    }
}

#[tauri::command]
pub fn delete_record(
    state: State<'_, AppState>,
    table: String,
    id: String,
) -> Result<bool, AppError> {
    let tbl = parse_whitelisted_table(&table)?;
    match table.as_str() {
        "courses_classes" => {
            require_permission(&state, Permission::ManageClasses)?;
        }
        "teachers" => {
            require_permission(&state, Permission::ManageTeachers)?;
        }
        "rooms" => {
            require_permission(&state, Permission::ManageRooms)?;
        }
        "timetables" => {
            require_permission(&state, Permission::ManageTimetable)?;
        }
        "attendance_records" | "faculty_attendance" => {
            require_permission(&state, Permission::DeleteAttendanceRecord)?;
        }
        "attendance_holidays" => {
            require_permission(&state, Permission::ManageCalendarEvents)?;
        }
        "user_profiles" => {
            require_permission(&state, Permission::ManageUsers)?;
        }
        "students" => {
            require_permission(&state, Permission::PurgeStudent)?;
        }
        _ => {}
    }
    let actor = state.current_actor_id();
    state.with_pool(|pool| {
        let deleted = repo::delete_by_id(pool, tbl, &id)?;
        if deleted {
            let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
            let _ = conn.execute(
                "DELETE FROM global_search_fts WHERE entity_id = ?1",
                params![id],
            );
            let _ = record_audit_event(
                pool,
                "record_deleted",
                &actor,
                &id,
                json!({ "table": table }),
            );
        }
        Ok(deleted)
    })
}

#[tauri::command]
pub fn get_app_setting(state: State<'_, AppState>, key: String) -> Result<Option<Value>, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut stmt = conn.prepare("SELECT payload FROM app_settings WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            let raw: String = row.get(0)?;
            Ok(Some(serde_json::from_str(&raw)?))
        } else {
            Ok(None)
        }
    })
}

#[tauri::command]
pub fn set_app_setting(
    state: State<'_, AppState>,
    key: String,
    payload: Value,
) -> Result<(), AppError> {
    if matches!(
        key.as_str(),
        "organization_profile" | "school_profile" | "setup_state" | "ai_settings"
    ) {
        require_permission(&state, Permission::ManageOrganization)?;
    }
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let now = Utc::now().to_rfc3339();
        let json_str = serde_json::to_string(&payload)?;
        conn.execute(
            "INSERT INTO app_settings (key, schema_version, payload, updated_at)
             VALUES (?1, 1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
            params![key, json_str, now],
        )?;
        Ok(())
    })
}

#[tauri::command]
pub fn seed_full_demo_dataset(
    state: State<'_, AppState>,
) -> Result<crate::engines::demo_seeder::DemoSeedReport, AppError> {
    require_permission(&state, Permission::ManageDemoData)?;
    let vault = state.vault_root.clone();
    state.with_pool(|pool| crate::engines::demo_seeder::seed_full_demo_dataset(pool, &vault))
}

#[tauri::command]
pub fn clear_demo_dataset(
    state: State<'_, AppState>,
) -> Result<crate::engines::demo_seeder::DemoClearReport, AppError> {
    require_permission(&state, Permission::ManageDemoData)?;
    let vault = state.vault_root.clone();
    state.with_pool(|pool| crate::engines::demo_seeder::clear_demo_dataset(pool, &vault))
}
