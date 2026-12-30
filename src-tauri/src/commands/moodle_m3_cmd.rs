//! Milestone 3 Moodle Parity Commands:
//! - Zero-Cloud Classroom LAN Session (start/stop/status)
//! - Moderated Class Forums & Announcements
//! - Site-Wide Cohorts & Local RBAC Profiles (SHA-256 PIN switching)
//! - Academic Year Promotion & Archive Rollover

use crate::engines::classroom_lan_server::{
    get_lan_status, hash_local_pin, stop_lan_session, verify_local_pin,
    ClassroomLanSessionStatus,
};
use crate::engines::year_rollover::{run_year_rollover, YearRolloverPlan, YearRolloverResult};
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{get_json, list_json, upsert_json, JsonDocument, Table};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassForumPayload {
    pub class_id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_true")]
    pub require_moderation: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForumPostPayload {
    pub forum_id: String,
    pub author_id: String,
    pub author_name: String,
    pub title: String,
    pub body: String,
    #[serde(default = "default_pending")]
    pub moderation_status: String, // "pending" | "approved" | "hidden"
    #[serde(default)]
    pub posted_at: String,
}

fn default_pending() -> String {
    "pending".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CohortPayload {
    pub name: String,
    pub cohort_type: String, // "stream" | "house" | "remedial" | "club"
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub student_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfilePayload {
    pub display_name: String,
    pub role: String, // "principal" | "hod" | "class_teacher" | "subject_teacher" | "lab_assistant"
    #[serde(default)]
    pub pin_hash: String,
    #[serde(default = "default_one")]
    pub is_active: i32,
    #[serde(default)]
    pub is_primary_admin: bool,
    #[serde(default)]
    pub designation: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub employee_code: Option<String>,
    /// Links this login profile to a row in `teachers` for timetable & attendance auto-scoping.
    #[serde(default)]
    pub linked_teacher_id: Option<String>,
    #[serde(default)]
    pub assigned_class_ids: Vec<String>,
    #[serde(default)]
    pub assigned_subjects: Vec<String>,
    #[serde(default)]
    pub must_change_pin: bool,
    #[serde(default)]
    pub last_login_at: Option<String>,
}

/// Safe public DTO for IPC responses — never exposes `pin_hash` to the frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfilePublic {
    pub id: String,
    pub display_name: String,
    pub role: String,
    pub has_pin: bool,
    pub is_active: i32,
    pub is_primary_admin: bool,
    pub designation: Option<String>,
    pub email: Option<String>,
    pub employee_code: Option<String>,
    pub linked_teacher_id: Option<String>,
    pub assigned_class_ids: Vec<String>,
    pub assigned_subjects: Vec<String>,
    pub must_change_pin: bool,
    pub last_login_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl UserProfilePublic {
    pub fn from_doc(doc: &JsonDocument<UserProfilePayload>) -> Self {
        Self {
            id: doc.id.clone(),
            display_name: doc.payload.display_name.clone(),
            role: doc.payload.role.clone(),
            has_pin: !doc.payload.pin_hash.is_empty(),
            is_active: doc.payload.is_active,
            is_primary_admin: doc.payload.is_primary_admin,
            designation: doc.payload.designation.clone(),
            email: doc.payload.email.clone(),
            employee_code: doc.payload.employee_code.clone(),
            linked_teacher_id: doc.payload.linked_teacher_id.clone(),
            assigned_class_ids: doc.payload.assigned_class_ids.clone(),
            assigned_subjects: doc.payload.assigned_subjects.clone(),
            must_change_pin: doc.payload.must_change_pin,
            last_login_at: doc.payload.last_login_at.clone(),
            created_at: doc.created_at.clone(),
            updated_at: doc.updated_at.clone(),
        }
    }
}

fn default_one() -> i32 {
    1
}

#[tauri::command]
pub async fn start_classroom_lan_session(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    class_id: String,
    active_test_id: Option<String>,
    allow_forum: bool,
    port: Option<u16>,
) -> Result<ClassroomLanSessionStatus, AppError> {
    let pool_opt = state.pool.lock().ok().and_then(|g| g.clone());
    crate::engines::classroom_lan_server::start_lan_session_with_context(
        class_id,
        active_test_id,
        allow_forum,
        port.unwrap_or(8420),
        pool_opt,
        Some(app),
    )
    .await
    .map_err(AppError::Network)
}

#[tauri::command]
pub fn stop_classroom_lan_session() -> Result<ClassroomLanSessionStatus, AppError> {
    Ok(stop_lan_session())
}

#[tauri::command]
pub fn get_classroom_lan_status() -> Result<ClassroomLanSessionStatus, AppError> {
    Ok(get_lan_status())
}

#[tauri::command]
pub fn set_classroom_lan_active_test(
    active_test_id: Option<String>,
) -> Result<ClassroomLanSessionStatus, AppError> {
    Ok(crate::engines::classroom_lan_server::update_lan_active_test(
        active_test_id,
    ))
}

pub(crate) fn upsert_class_forum_lan_core(state: &AppState, id: Option<String>, payload: ClassForumPayload) -> Result<JsonDocument<ClassForumPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::ClassForums, &doc_id, 1, &payload)?;
        get_json(pool, Table::ClassForums, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Forum not found".into()))
    })
}

#[tauri::command]
pub fn upsert_class_forum(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: ClassForumPayload,
) -> Result<JsonDocument<ClassForumPayload>, AppError> {
    crate::commands::moodle_m3_cmd::upsert_class_forum_lan_core(&state, id, payload)
}

#[tauri::command]
pub fn list_forum_posts(
    state: State<'_, AppState>,
    forum_id: String,
) -> Result<Vec<JsonDocument<ForumPostPayload>>, AppError> {
    state.with_pool(|pool| {
        let mut all: Vec<JsonDocument<ForumPostPayload>> = list_json(pool, Table::ForumPosts)?;
        all.retain(|d| forum_id.is_empty() || d.payload.forum_id == forum_id);
        Ok(all)
    })
}

pub(crate) fn create_forum_post_lan_core(state: &AppState, mut payload: ForumPostPayload) -> Result<JsonDocument<ForumPostPayload>, AppError> {
    let doc_id = Uuid::new_v4().to_string();
    if payload.posted_at.is_empty() {
        payload.posted_at = Utc::now().to_rfc3339();
    }
    state.with_pool(|pool| {
        upsert_json(pool, Table::ForumPosts, &doc_id, 1, &payload)?;
        get_json(pool, Table::ForumPosts, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Forum post not found".into()))
    })
}

#[tauri::command]
pub fn create_forum_post(
    state: State<'_, AppState>,
    payload: ForumPostPayload,
) -> Result<JsonDocument<ForumPostPayload>, AppError> {
    crate::commands::moodle_m3_cmd::create_forum_post_lan_core(&state, payload)
}

pub(crate) fn moderate_forum_post_lan_core(state: &AppState, post_id: String, moderation_status: String) -> Result<JsonDocument<ForumPostPayload>, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<ForumPostPayload> = get_json(pool, Table::ForumPosts, &post_id)?
            .ok_or_else(|| AppError::NotFound("Forum post not found".into()))?;
        doc.payload.moderation_status = moderation_status;
        upsert_json(pool, Table::ForumPosts, &post_id, 1, &doc.payload)?;
        get_json(pool, Table::ForumPosts, &post_id)?
            .ok_or_else(|| AppError::NotFound("Forum post not found".into()))
    })
}

#[tauri::command]
pub fn moderate_forum_post(
    state: State<'_, AppState>,
    post_id: String,
    moderation_status: String,
) -> Result<JsonDocument<ForumPostPayload>, AppError> {
    crate::commands::moodle_m3_cmd::moderate_forum_post_lan_core(&state, post_id, moderation_status)
}

pub(crate) fn upsert_cohort_lan_core(state: &AppState, id: Option<String>, payload: CohortPayload) -> Result<JsonDocument<CohortPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::Cohorts, &doc_id, 1, &payload)?;
        get_json(pool, Table::Cohorts, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Cohort not found".into()))
    })
}

#[tauri::command]
pub fn upsert_cohort(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: CohortPayload,
) -> Result<JsonDocument<CohortPayload>, AppError> {
    crate::commands::moodle_m3_cmd::upsert_cohort_lan_core(&state, id, payload)
}

#[tauri::command]
pub fn list_cohorts(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<CohortPayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::Cohorts))
}

#[tauri::command]
pub fn upsert_user_profile(
    state: State<'_, AppState>,
    id: Option<String>,
    display_name: String,
    role: String,
    raw_pin: Option<String>,
) -> Result<UserProfilePublic, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageUsers)?;
    if !crate::security::rbac::is_valid_role(&role) {
        return Err(AppError::Validation(format!("Invalid role: {role}")));
    }
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        let existing = get_json::<UserProfilePayload>(pool, Table::UserProfiles, &doc_id)?;
        let existing_hash = existing
            .as_ref()
            .map(|d| d.payload.pin_hash.clone())
            .unwrap_or_default();
        let pin_hash = match raw_pin.filter(|p| !p.trim().is_empty()) {
            Some(p) => hash_local_pin(p.trim()).map_err(AppError::Security)?,
            None => existing_hash,
        };
        let mut payload = existing
            .map(|d| d.payload)
            .unwrap_or(UserProfilePayload {
                display_name: display_name.clone(),
                role: role.clone(),
                pin_hash: String::new(),
                is_active: 1,
                is_primary_admin: false,
                designation: None,
                email: None,
                employee_code: None,
                linked_teacher_id: None,
                assigned_class_ids: Vec::new(),
                assigned_subjects: Vec::new(),
                must_change_pin: false,
                last_login_at: None,
            });
        payload.display_name = display_name;
        payload.role = role;
        payload.pin_hash = pin_hash;
        payload.is_active = 1;
        upsert_json(pool, Table::UserProfiles, &doc_id, 1, &payload)?;
        let saved = get_json(pool, Table::UserProfiles, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Profile not found".into()))?;
        Ok(UserProfilePublic::from_doc(&saved))
    })
}

#[tauri::command]
pub fn list_user_profiles(
    state: State<'_, AppState>,
) -> Result<Vec<UserProfilePublic>, AppError> {
    state.with_pool(|pool| {
        let docs: Vec<JsonDocument<UserProfilePayload>> = list_json(pool, Table::UserProfiles)?;
        Ok(docs.iter().map(UserProfilePublic::from_doc).collect())
    })
}

#[tauri::command]
pub fn switch_active_profile(
    state: State<'_, AppState>,
    profile_id: String,
    pin: String,
) -> Result<UserProfilePublic, AppError> {
    let doc: JsonDocument<UserProfilePayload> = state.with_pool(|pool| {
        let d: JsonDocument<UserProfilePayload> =
            get_json(pool, Table::UserProfiles, &profile_id)?
                .ok_or_else(|| AppError::NotFound("Profile not found".into()))?;
        if d.payload.is_active == 0 {
            return Err(AppError::Validation("This profile is deactivated.".into()));
        }
        if !d.payload.pin_hash.is_empty() && !verify_local_pin(pin.trim(), &d.payload.pin_hash) {
            return Err(AppError::Validation("Invalid PIN for profile".into()));
        }
        Ok(d)
    })?;
    let session = crate::commands::onboarding_rbac_cmd::session_from_doc(&doc);
    state.set_session(Some(session));
    Ok(UserProfilePublic::from_doc(&doc))
}

#[tauri::command]
pub fn run_academic_year_rollover(
    state: State<'_, AppState>,
    plan: YearRolloverPlan,
) -> Result<YearRolloverResult, AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::YearRollover,
    )?;
    state.with_pool(|pool| run_year_rollover(pool, &plan))
}
