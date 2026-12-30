use crate::error::AppError;
use crate::storage::db::DbPool;
use chrono::Utc;
use rusqlite::params;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{value::RawValue, Value};

#[derive(Debug, Clone, Serialize)]
pub struct JsonDocument<T> {
    pub id: String,
    pub schema_version: i64,
    pub payload: T,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct RawJsonDocument {
    pub id: String,
    pub schema_version: i64,
    pub payload: Box<RawValue>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy)]
pub enum Table {
    CoursesClasses,
    Teachers,
    Rooms,
    Students,
    Timetables,
    StudyPlans,
    Questions,
    TestsExams,
    TestSubmissions,
    Assignments,
    GradebookEntries,
    AttendanceRecords,
    FacultyAttendance,
    AttendanceHolidays,
    MindMaps,
    NcertBooks,
    BoardNews,
    CourseModules,
    HolisticProgressCards,
    StudentGroups,
    CompetencyFrameworks,
    StudentCompetencies,
    AttendanceCondonations,
    Badges,
    Glossaries,
    ClassroomActivities,
    ReportTemplates,
    Presentations,
    PreparedNotes,
    NoteWorkspaces,
    NoteFolders,
    NoteFilters,
    NotePlanners,
    NoteWritingHistory,
    GradebookCategories,
    Rubrics,
    ActivityCompletions,
    QuestionBanks,
    QuestionCategories,
    PeerReviews,
    ClassForums,
    ForumPosts,
    Cohorts,
    UserProfiles,
    BadgeRules,
    InterventionLogs,
    ScormPackages,
    PyqPapers,
    SyllabusChapters,
    GeneratedExamPapers,
    TaxonomyMappings,
    DialCodes,
    ContentCollections,
    CourseBatches,
    IssuedCredentials,
    MlPrograms,
    MlProjects,
    MlObservationsSurveys,
    SourcingReviews,
    FormConfigs,
    ChatbotFlows,
}

impl Table {
    pub const fn as_str(self) -> &'static str {
        match self {
            Table::CoursesClasses => "courses_classes",
            Table::Teachers => "teachers",
            Table::Rooms => "rooms",
            Table::Students => "students",
            Table::Timetables => "timetables",
            Table::StudyPlans => "study_plans",
            Table::Questions => "questions",
            Table::TestsExams => "tests_exams",
            Table::TestSubmissions => "test_submissions",
            Table::Assignments => "assignments",
            Table::GradebookEntries => "gradebook_entries",
            Table::AttendanceRecords => "attendance_records",
            Table::FacultyAttendance => "faculty_attendance",
            Table::AttendanceHolidays => "attendance_holidays",
            Table::MindMaps => "mind_maps",
            Table::NcertBooks => "ncert_books",
            Table::BoardNews => "board_news",
            Table::CourseModules => "course_modules",
            Table::HolisticProgressCards => "holistic_progress_cards",
            Table::StudentGroups => "student_groups",
            Table::CompetencyFrameworks => "competency_frameworks",
            Table::StudentCompetencies => "student_competencies",
            Table::AttendanceCondonations => "attendance_condonations",
            Table::Badges => "badges",
            Table::Glossaries => "glossaries",
            Table::ClassroomActivities => "classroom_activities",
            Table::ReportTemplates => "report_templates",
            Table::Presentations => "presentations",
            Table::PreparedNotes => "prepared_notes",
            Table::NoteWorkspaces => "note_workspaces",
            Table::NoteFolders => "note_folders",
            Table::NoteFilters => "note_filters",
            Table::NotePlanners => "note_planners",
            Table::NoteWritingHistory => "note_writing_history",
            Table::GradebookCategories => "gradebook_categories",
            Table::Rubrics => "rubrics",
            Table::ActivityCompletions => "activity_completions",
            Table::QuestionBanks => "question_banks",
            Table::QuestionCategories => "question_categories",
            Table::PeerReviews => "peer_reviews",
            Table::ClassForums => "class_forums",
            Table::ForumPosts => "forum_posts",
            Table::Cohorts => "cohorts",
            Table::UserProfiles => "user_profiles",
            Table::BadgeRules => "badge_rules",
            Table::InterventionLogs => "intervention_logs",
            Table::ScormPackages => "scorm_packages",
            Table::PyqPapers => "pyq_papers",
            Table::SyllabusChapters => "syllabus_chapters",
            Table::GeneratedExamPapers => "generated_exam_papers",
            Table::TaxonomyMappings => "taxonomy_mappings",
            Table::DialCodes => "dial_codes",
            Table::ContentCollections => "content_collections",
            Table::CourseBatches => "course_batches",
            Table::IssuedCredentials => "issued_credentials",
            Table::MlPrograms => "ml_programs",
            Table::MlProjects => "ml_projects",
            Table::MlObservationsSurveys => "ml_observations_surveys",
            Table::SourcingReviews => "sourcing_reviews",
            Table::FormConfigs => "form_configs",
            Table::ChatbotFlows => "chatbot_flows",
        }
    }
}

pub fn upsert_json<T: Serialize>(
    pool: &DbPool,
    table: Table,
    id: &str,
    schema_version: i64,
    payload: &T,
) -> Result<(), AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let json_str = serde_json::to_string(payload)?;
    let now = Utc::now().to_rfc3339();
    let sql = format!(
        "INSERT INTO {t} (id, schema_version, payload, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4)
         ON CONFLICT(id) DO UPDATE SET
             schema_version = excluded.schema_version,
             payload = excluded.payload,
             updated_at = excluded.updated_at",
        t = table.as_str()
    );
    conn.execute(&sql, params![id, schema_version, json_str, now])?;
    Ok(())
}

pub fn get_json<T: DeserializeOwned>(
    pool: &DbPool,
    table: Table,
    id: &str,
) -> Result<Option<JsonDocument<T>>, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let sql = format!(
        "SELECT id, schema_version, payload, created_at, updated_at FROM {t} WHERE id = ?1",
        t = table.as_str()
    );
    let mut stmt = conn.prepare_cached(&sql)?;
    let mut rows = stmt.query(params![id])?;
    if let Some(row) = rows.next()? {
        let payload_str: String = row.get(2)?;
        let payload: T = serde_json::from_str(&payload_str)?;
        Ok(Some(JsonDocument {
            id: row.get(0)?,
            schema_version: row.get(1)?,
            payload,
            created_at: row.get(3)?,
            updated_at: row.get(4)?,
        }))
    } else {
        Ok(None)
    }
}

pub fn list_json<T: DeserializeOwned>(
    pool: &DbPool,
    table: Table,
) -> Result<Vec<JsonDocument<T>>, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let sql = format!(
        "SELECT id, schema_version, payload, created_at, updated_at FROM {t} ORDER BY updated_at DESC",
        t = table.as_str()
    );
    let mut stmt = conn.prepare_cached(&sql)?;
    let rows = stmt.query_map([], |row| {
        let payload_str: String = row.get(2)?;
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            payload_str,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
        ))
    })?;
    let mut out = Vec::new();
    for r in rows {
        let (id, schema_version, payload_str, created_at, updated_at) = r?;
        let payload: T = serde_json::from_str(&payload_str)?;
        out.push(JsonDocument {
            id,
            schema_version,
            payload,
            created_at,
            updated_at,
        });
    }
    Ok(out)
}

pub fn list_json_raw(pool: &DbPool, table: Table) -> Result<Vec<RawJsonDocument>, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let sql = format!(
        "SELECT id, schema_version, payload, created_at, updated_at FROM {t} ORDER BY updated_at DESC",
        t = table.as_str()
    );
    let mut stmt = conn.prepare_cached(&sql)?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
        ))
    })?;
    let mut out = Vec::new();
    for r in rows {
        let (id, schema_version, payload_str, created_at, updated_at) = r?;
        let raw = RawValue::from_string(payload_str)?;
        out.push(RawJsonDocument {
            id,
            schema_version,
            payload: raw,
            created_at,
            updated_at,
        });
    }
    Ok(out)
}

pub fn delete_by_id(pool: &DbPool, table: Table, id: &str) -> Result<bool, AppError> {
    let mut conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let tx = conn.transaction()?;
    let sql = format!("DELETE FROM {t} WHERE id = ?1", t = table.as_str());
    let rows = tx.execute(&sql, params![id])?;
    if rows > 0 {
        let _ = tx.execute("DELETE FROM global_search_fts WHERE entity_id = ?1", params![id]);
        match table {
            Table::TestsExams => {
                tx.execute("DELETE FROM test_submissions WHERE test_id = ?1", params![id])?;
                let _ = tx.execute(
                    "DELETE FROM dial_codes WHERE target_entity_type = 'test_exam' AND target_entity_id = ?1",
                    params![id],
                );
                let _ = tx.execute(
                    "DELETE FROM taxonomy_mappings WHERE entity_type = 'test_exam' AND entity_id = ?1",
                    params![id],
                );
                let _ = tx.execute(
                    "DELETE FROM sourcing_reviews WHERE entity_type = 'test_exam' AND entity_id = ?1",
                    params![id],
                );
            }
            Table::Questions => {
                let _ = tx.execute(
                    "DELETE FROM dial_codes WHERE target_entity_type = 'question' AND target_entity_id = ?1",
                    params![id],
                );
                let _ = tx.execute(
                    "DELETE FROM taxonomy_mappings WHERE entity_type = 'question' AND entity_id = ?1",
                    params![id],
                );
                // Scrub deleted question ID from all tests_exams sections so no paper has dangling refs
                let exam_rows: Vec<(String, String)> = {
                    let mut stmt = tx.prepare("SELECT id, payload FROM tests_exams")?;
                    let mapped = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
                    mapped.filter_map(Result::ok).collect()
                };
                let now = Utc::now().to_rfc3339();
                for (exam_id, raw_payload) in exam_rows {
                    if let Ok(mut val) = serde_json::from_str::<Value>(&raw_payload) {
                        let mut changed = false;
                        if let Some(secs) = val.get_mut("sections").and_then(|s| s.as_array_mut()) {
                            for sec in secs {
                                if let Some(qids) = sec.get_mut("question_ids").and_then(|q| q.as_array_mut()) {
                                    let before = qids.len();
                                    qids.retain(|q| q.as_str() != Some(id));
                                    if qids.len() != before {
                                        changed = true;
                                    }
                                }
                            }
                        }
                        if changed {
                            if let Ok(updated_json) = serde_json::to_string(&val) {
                                let _ = tx.execute(
                                    "UPDATE tests_exams SET payload = ?1, updated_at = ?2 WHERE id = ?3",
                                    params![updated_json, now, exam_id],
                                );
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    tx.commit()?;
    Ok(rows > 0)
}

pub fn patch_json_path(
    pool: &DbPool,
    table: Table,
    id: &str,
    json_path: &str,
    new_value: &Value,
) -> Result<(), AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let now = Utc::now().to_rfc3339();
    let val_json = serde_json::to_string(new_value)?;
    let sql = format!(
        "UPDATE {t}
         SET payload = json_set(payload, ?1, json(?2)), updated_at = ?3
         WHERE id = ?4",
        t = table.as_str()
    );
    conn.execute(&sql, params![json_path, val_json, now, id])?;
    Ok(())
}

pub fn index_fts_tx(
    conn: &rusqlite::Connection,
    entity_type: &str,
    entity_id: &str,
    title: &str,
    body_text: &str,
    tags: &str,
) -> Result<(), AppError> {
    let mut del_stmt = conn.prepare_cached(
        "DELETE FROM global_search_fts WHERE entity_id = ?1 AND entity_type = ?2",
    )?;
    del_stmt.execute(params![entity_id, entity_type])?;
    let mut ins_stmt = conn.prepare_cached(
        "INSERT INTO global_search_fts (entity_type, entity_id, title, body_text, tags)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    ins_stmt.execute(params![entity_type, entity_id, title, body_text, tags])?;
    Ok(())
}

pub fn index_fts(
    pool: &DbPool,
    entity_type: &str,
    entity_id: &str,
    title: &str,
    body_text: &str,
    tags: &str,
) -> Result<(), AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    index_fts_tx(&conn, entity_type, entity_id, title, body_text, tags)
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub entity_type: String,
    pub entity_id: String,
    pub title: String,
    pub preview: String,
}

pub fn search_fts(pool: &DbPool, query: &str, limit: usize) -> Result<Vec<SearchHit>, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let mut stmt = conn.prepare_cached(
        "SELECT entity_type, entity_id, title,
                snippet(global_search_fts, 3, '<mark>', '</mark>', '…', 18) AS preview
         FROM global_search_fts
         WHERE global_search_fts MATCH ?1
         ORDER BY bm25(global_search_fts)
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![query, limit as i64], |row| {
        Ok(SearchHit {
            entity_type: row.get(0)?,
            entity_id: row.get(1)?,
            title: row.get(2)?,
            preview: row.get(3)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn get_app_setting_json<T: DeserializeOwned>(
    pool: &DbPool,
    key: &str,
) -> Result<Option<T>, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let mut stmt = conn.prepare_cached("SELECT payload FROM app_settings WHERE key = ?1")?;
    let mut rows = stmt.query(params![key])?;
    if let Some(row) = rows.next()? {
        let raw: String = row.get(0)?;
        Ok(Some(serde_json::from_str(&raw)?))
    } else {
        Ok(None)
    }
}

pub fn set_app_setting_json<T: Serialize>(
    pool: &DbPool,
    key: &str,
    payload: &T,
) -> Result<(), AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let now = Utc::now().to_rfc3339();
    let json_str = serde_json::to_string(payload)?;
    conn.execute(
        "INSERT INTO app_settings (key, schema_version, payload, updated_at)
         VALUES (?1, 1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
        params![key, json_str, now],
    )?;
    Ok(())
}
