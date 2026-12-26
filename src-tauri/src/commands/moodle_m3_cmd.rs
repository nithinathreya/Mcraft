//! Milestone 3 Moodle Parity Commands:
//! - Zero-Cloud Classroom LAN Session (start/stop/status)
//! - Moderated Class Forums & Announcements
//! - Site-Wide Cohorts & Local RBAC Profiles (SHA-256 PIN switching)
//! - Academic Year Promotion & Archive Rollover

use crate::engines::classroom_lan_server::{
    get_lan_status, hash_local_pin, start_lan_session, stop_lan_session, verify_local_pin,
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
}

fn default_one() -> i32 {
    1
}

#[tauri::command]
pub async fn start_classroom_lan_session(
    class_id: String,
    active_test_id: Option<String>,
    allow_forum: bool,
    port: Option<u16>,
) -> Result<ClassroomLanSessionStatus, AppError> {
    start_lan_session(class_id, active_test_id, allow_forum, port.unwrap_or(8420))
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
pub fn upsert_class_forum(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: ClassForumPayload,
) -> Result<JsonDocument<ClassForumPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::ClassForums, &doc_id, 1, &payload)?;
        get_json(pool, Table::ClassForums, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Forum not found".into()))
    })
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

#[tauri::command]
pub fn create_forum_post(
    state: State<'_, AppState>,
    mut payload: ForumPostPayload,
) -> Result<JsonDocument<ForumPostPayload>, AppError> {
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
pub fn moderate_forum_post(
    state: State<'_, AppState>,
    post_id: String,
    moderation_status: String,
) -> Result<JsonDocument<ForumPostPayload>, AppError> {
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
pub fn upsert_cohort(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: CohortPayload,
) -> Result<JsonDocument<CohortPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::Cohorts, &doc_id, 1, &payload)?;
        get_json(pool, Table::Cohorts, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Cohort not found".into()))
    })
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
) -> Result<JsonDocument<UserProfilePayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        let existing_hash = get_json::<UserProfilePayload>(pool, Table::UserProfiles, &doc_id)?
            .map(|d| d.payload.pin_hash)
            .unwrap_or_default();
        let pin_hash = match raw_pin.filter(|p| !p.trim().is_empty()) {
            Some(p) => hash_local_pin(p.trim()).map_err(AppError::Security)?,
            None => existing_hash,
        };
        let payload = UserProfilePayload {
            display_name,
            role,
            pin_hash,
            is_active: 1,
        };
        upsert_json(pool, Table::UserProfiles, &doc_id, 1, &payload)?;
        get_json(pool, Table::UserProfiles, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Profile not found".into()))
    })
}

#[tauri::command]
pub fn list_user_profiles(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<UserProfilePayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::UserProfiles))
}

#[tauri::command]
pub fn switch_active_profile(
    state: State<'_, AppState>,
    profile_id: String,
    pin: String,
) -> Result<JsonDocument<UserProfilePayload>, AppError> {
    state.with_pool(|pool| {
        let doc: JsonDocument<UserProfilePayload> =
            get_json(pool, Table::UserProfiles, &profile_id)?
                .ok_or_else(|| AppError::NotFound("Profile not found".into()))?;
        if !doc.payload.pin_hash.is_empty() && !verify_local_pin(pin.trim(), &doc.payload.pin_hash) {
            return Err(AppError::Validation("Invalid PIN for profile".into()));
        }
        Ok(doc)
    })
}

#[tauri::command]
pub fn run_academic_year_rollover(
    state: State<'_, AppState>,
    plan: YearRolloverPlan,
) -> Result<YearRolloverResult, AppError> {
    state.with_pool(|pool| run_year_rollover(pool, &plan))
}
