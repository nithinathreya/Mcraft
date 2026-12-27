use crate::domain::lms::{
    AssignmentPayload, CourseClassPayload, GradebookEntryPayload, RoomPayload, StudentPayload,
    TeacherPayload,
};
use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::security::rbac::{require_permission, Permission};
use crate::state::AppState;
use crate::storage::repo::{
    get_json, index_fts, list_json, search_fts, upsert_json, JsonDocument, SearchHit, Table,
};
use serde_json::json;
use tauri::State;
use uuid::Uuid;

#[tauri::command]
pub fn upsert_class(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: CourseClassPayload,
) -> Result<JsonDocument<CourseClassPayload>, AppError> {
    require_permission(&state, Permission::ManageClasses)?;
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::CoursesClasses, &doc_id, 1, &payload)?;
        index_fts(
            pool,
            "class",
            &doc_id,
            &payload.name,
            &format!("Class {} {} {}", payload.grade_level, payload.section, payload.board_code),
            &payload.board_code,
        )?;
        get_json(pool, Table::CoursesClasses, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Class not found after upsert".into()))
    })
}

#[tauri::command]
pub fn list_classes(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<CourseClassPayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::CoursesClasses))
}

#[tauri::command]
pub fn upsert_teacher(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: TeacherPayload,
) -> Result<JsonDocument<TeacherPayload>, AppError> {
    require_permission(&state, Permission::ManageTeachers)?;
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::Teachers, &doc_id, 1, &payload)?;
        get_json(pool, Table::Teachers, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Teacher not found".into()))
    })
}

#[tauri::command]
pub fn list_teachers(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<TeacherPayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::Teachers))
}

#[tauri::command]
pub fn upsert_room(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: RoomPayload,
) -> Result<JsonDocument<RoomPayload>, AppError> {
    require_permission(&state, Permission::ManageRooms)?;
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::Rooms, &doc_id, 1, &payload)?;
        get_json(pool, Table::Rooms, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Room not found".into()))
    })
}

#[tauri::command]
pub fn list_rooms(state: State<'_, AppState>) -> Result<Vec<JsonDocument<RoomPayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::Rooms))
}

#[tauri::command]
pub fn upsert_student(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: StudentPayload,
) -> Result<JsonDocument<StudentPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::Students, &doc_id, 1, &payload)?;
        index_fts(
            pool,
            "student",
            &doc_id,
            &payload.full_name,
            &format!("Roll {} Class {}", payload.roll_no, payload.class_id),
            &payload.class_id,
        )?;
        get_json(pool, Table::Students, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Student not found".into()))
    })
}

#[tauri::command]
pub fn list_students(
    state: State<'_, AppState>,
    class_id: Option<String>,
) -> Result<Vec<JsonDocument<StudentPayload>>, AppError> {
    state.with_pool(|pool| {
        let all: Vec<JsonDocument<StudentPayload>> = list_json(pool, Table::Students)?;
        if let Some(cid) = class_id {
            Ok(all.into_iter().filter(|s| s.payload.class_id == cid).collect())
        } else {
            Ok(all)
        }
    })
}

#[tauri::command]
pub fn upsert_assignment(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: AssignmentPayload,
) -> Result<JsonDocument<AssignmentPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::Assignments, &doc_id, 1, &payload)?;
        get_json(pool, Table::Assignments, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Assignment not found".into()))
    })
}

#[tauri::command]
pub fn get_gradebook(
    state: State<'_, AppState>,
    class_id: String,
) -> Result<Vec<JsonDocument<GradebookEntryPayload>>, AppError> {
    state.with_pool(|pool| {
        let all: Vec<JsonDocument<GradebookEntryPayload>> =
            list_json(pool, Table::GradebookEntries)?;
        Ok(all
            .into_iter()
            .filter(|g| g.payload.class_id == class_id)
            .collect())
    })
}

#[tauri::command]
pub fn purge_student_data(
    state: State<'_, AppState>,
    student_id: String,
) -> Result<(), AppError> {
    let session = require_permission(&state, Permission::PurgeStudent)?;
    let actor = format!("{}:{}", session.role, session.profile_id);
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        conn.execute("DELETE FROM students WHERE id = ?1", rusqlite::params![student_id])?;
        conn.execute(
            "DELETE FROM test_submissions WHERE student_id = ?1",
            rusqlite::params![student_id],
        )?;
        conn.execute(
            "DELETE FROM gradebook_entries WHERE student_id = ?1",
            rusqlite::params![student_id],
        )?;
        conn.execute(
            "DELETE FROM global_search_fts WHERE entity_id = ?1",
            rusqlite::params![student_id],
        )?;
        record_audit_event(
            pool,
            "student_data_purged",
            &actor,
            &student_id,
            json!({"compliance": "DPDP_2023"}),
        )?;
        Ok(())
    })
}

#[tauri::command]
pub fn global_search(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<SearchHit>, AppError> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }
    state.with_pool(|pool| search_fts(pool, &query, 25))
}
