//! First-Run Organization & Admin Setup Wizard + Profile Sign-In & RBAC Commands.

use crate::commands::moodle_m3_cmd::{UserProfilePayload, UserProfilePublic};
use crate::domain::lms::TeacherPayload;
use crate::engines::classroom_lan_server::{hash_local_pin, verify_local_pin};
use crate::engines::indian_holiday_engine::AcademicCalendarConfig;
use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::security::rbac::{is_valid_role, permission_keys_for_role, require_permission, Permission};
use crate::state::{ActiveUserSession, AppState};
use crate::storage::repo::{
    delete_by_id, get_app_setting_json, get_json, list_json, set_app_setting_json, upsert_json,
    JsonDocument, Table,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::State;
use uuid::Uuid;

pub const SETTING_SETUP_STATE: &str = "setup_state";
pub const SETTING_ORG_PROFILE: &str = "organization_profile";
pub const SETTING_LEGACY_SCHOOL_PROFILE: &str = "school_profile";
pub const SETTING_CALENDAR_CONFIG: &str = "academic_calendar_config";

fn default_attendance_threshold() -> u32 {
    75
}

fn default_one_u32() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupState {
    pub completed: bool,
    #[serde(default = "default_one_u32")]
    pub schema_version: u32,
    #[serde(default)]
    pub completed_at: Option<String>,
    #[serde(default)]
    pub primary_admin_profile_id: Option<String>,
    #[serde(default)]
    pub require_profile_login_on_launch: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganizationProfile {
    pub school_name: String,
    #[serde(default = "default_inst_type")]
    pub institution_type: String,
    #[serde(default = "default_board")]
    pub board_code: String,
    #[serde(default = "default_region")]
    pub region_code: String,
    #[serde(default = "default_calendar")]
    pub academic_calendar: String,
    #[serde(default = "default_year")]
    pub academic_year: String,
    #[serde(default = "default_attendance_threshold")]
    pub attendance_threshold: u32,
    #[serde(default)]
    pub udise_code: Option<String>,
    #[serde(default)]
    pub affiliation_no: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub contact_email: Option<String>,
    #[serde(default)]
    pub contact_phone: Option<String>,
}

fn default_inst_type() -> String {
    "school_k12".to_string()
}
fn default_board() -> String {
    "CBSE".to_string()
}
fn default_region() -> String {
    "CENTRAL".to_string()
}
fn default_calendar() -> String {
    "april_march".to_string()
}
fn default_year() -> String {
    "2026-2027".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapAuthState {
    pub vault_initialized: bool,
    pub vault_unlocked: bool,
    pub setup_completed: bool,
    pub needs_legacy_migration: bool,
    pub organization_profile: Option<OrganizationProfile>,
    pub active_session: Option<ActiveUserSession>,
    pub available_profiles: Vec<UserProfilePublic>,
    pub require_profile_login_on_launch: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitialTeacherInput {
    pub display_name: String,
    pub role: String,
    pub raw_pin: String,
    #[serde(default)]
    pub designation: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub subjects: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompleteInitialSetupInput {
    pub organization: OrganizationProfile,
    pub admin_name: String,
    #[serde(default)]
    pub admin_designation: Option<String>,
    #[serde(default)]
    pub admin_email: Option<String>,
    pub admin_pin: String,
    #[serde(default)]
    pub initial_teachers: Vec<InitialTeacherInput>,
    #[serde(default)]
    pub load_demo_dataset: bool,
    #[serde(default)]
    pub require_profile_login_on_launch: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminUpsertStaffInput {
    #[serde(default)]
    pub id: Option<String>,
    pub display_name: String,
    pub role: String,
    #[serde(default)]
    pub designation: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub employee_code: Option<String>,
    #[serde(default)]
    pub linked_teacher_id: Option<String>,
    #[serde(default)]
    pub assigned_class_ids: Vec<String>,
    #[serde(default)]
    pub assigned_subjects: Vec<String>,
    #[serde(default = "default_active_i32")]
    pub is_active: i32,
    #[serde(default)]
    pub raw_pin: Option<String>,
    #[serde(default)]
    pub create_linked_teacher: bool,
}

fn default_active_i32() -> i32 {
    1
}

pub fn validate_pin(pin: &str) -> Result<String, AppError> {
    let trimmed = pin.trim();
    if !(4..=6).contains(&trimmed.len()) || !trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::Validation(
            "PIN must be 4 to 6 numeric digits.".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn session_from_doc(doc: &JsonDocument<UserProfilePayload>) -> ActiveUserSession {
    ActiveUserSession {
        profile_id: doc.id.clone(),
        display_name: doc.payload.display_name.clone(),
        role: doc.payload.role.clone(),
        is_primary_admin: doc.payload.is_primary_admin,
        designation: doc.payload.designation.clone(),
        linked_teacher_id: doc.payload.linked_teacher_id.clone(),
        assigned_class_ids: doc.payload.assigned_class_ids.clone(),
        assigned_subjects: doc.payload.assigned_subjects.clone(),
        must_change_pin: doc.payload.must_change_pin,
        permissions: permission_keys_for_role(&doc.payload.role),
    }
}

fn mirror_legacy_school_profile(
    pool: &crate::storage::db::DbPool,
    org: &OrganizationProfile,
) -> Result<(), AppError> {
    let legacy = json!({
        "school_name": org.school_name,
        "board_code": org.board_code,
        "region_code": org.region_code,
        "academic_year": org.academic_year,
        "academic_calendar": org.academic_calendar,
        "attendance_threshold": org.attendance_threshold,
        "udise_code": org.udise_code,
        "affiliation_no": org.affiliation_no,
        "city": org.city,
    });
    set_app_setting_json(pool, SETTING_LEGACY_SCHOOL_PROFILE, &legacy)
}

fn derive_term_dates(academic_year: &str, academic_calendar: &str) -> (String, String) {
    let start_year: i32 = academic_year
        .split('-')
        .next()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(2026);
    if academic_calendar == "june_april" {
        (format!("{start_year}-06-01"), format!("{}-04-30", start_year + 1))
    } else {
        (format!("{start_year}-04-01"), format!("{}-03-31", start_year + 1))
    }
}

fn count_table_rows(pool: &crate::storage::db::DbPool, table: &str) -> i64 {
    let Ok(conn) = pool.get() else {
        return 0;
    };
    let sql = format!("SELECT COUNT(*) FROM {table}");
    conn.query_row(&sql, [], |r| r.get(0)).unwrap_or(0)
}

pub fn load_org_profile_with_legacy(pool: &crate::storage::db::DbPool) -> Option<OrganizationProfile> {
    if let Ok(Some(org)) = get_app_setting_json::<OrganizationProfile>(pool, SETTING_ORG_PROFILE) {
        return Some(org);
    }
    if let Ok(Some(legacy)) = get_app_setting_json::<Value>(pool, SETTING_LEGACY_SCHOOL_PROFILE) {
        let name = legacy
            .get("school_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if !name.is_empty() {
            return Some(OrganizationProfile {
                school_name: name,
                institution_type: default_inst_type(),
                board_code: legacy
                    .get("board_code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("CBSE")
                    .to_string(),
                region_code: legacy
                    .get("region_code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("CENTRAL")
                    .to_string(),
                academic_calendar: legacy
                    .get("academic_calendar")
                    .and_then(|v| v.as_str())
                    .unwrap_or("april_march")
                    .to_string(),
                academic_year: legacy
                    .get("academic_year")
                    .and_then(|v| v.as_str())
                    .unwrap_or("2026-2027")
                    .to_string(),
                attendance_threshold: legacy
                    .get("attendance_threshold")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(75) as u32,
                udise_code: legacy
                    .get("udise_code")
                    .and_then(|v| v.as_str())
                    .map(String::from),
                affiliation_no: legacy
                    .get("affiliation_no")
                    .and_then(|v| v.as_str())
                    .map(String::from),
                city: legacy.get("city").and_then(|v| v.as_str()).map(String::from),
                address: None,
                contact_email: None,
                contact_phone: None,
            });
        }
    }
    None
}

fn build_bootstrap_state(state: &AppState) -> Result<BootstrapAuthState, AppError> {
    let vault_initialized = state.vault_root.join("vault_meta.json").exists();
    let vault_unlocked = state
        .pool
        .lock()
        .map_err(|_| AppError::Database("Lock poisoned".into()))?
        .is_some();

    if !vault_unlocked {
        return Ok(BootstrapAuthState {
            vault_initialized,
            vault_unlocked: false,
            setup_completed: false,
            needs_legacy_migration: false,
            organization_profile: None,
            active_session: None,
            available_profiles: Vec::new(),
            require_profile_login_on_launch: false,
        });
    }

    let (setup_state, org_profile, all_docs, needs_legacy_migration) = state.with_pool(|pool| {
        let setup = get_app_setting_json::<SetupState>(pool, SETTING_SETUP_STATE)?;
        let org = load_org_profile_with_legacy(pool);
        let docs: Vec<JsonDocument<UserProfilePayload>> = list_json(pool, Table::UserProfiles)?;
        let completed = setup.as_ref().map(|s| s.completed).unwrap_or(false);
        let legacy_data = !completed
            && (count_table_rows(pool, "courses_classes") > 0 || !docs.is_empty());
        Ok((setup, org, docs, legacy_data))
    })?;

    let setup_completed = setup_state.as_ref().map(|s| s.completed).unwrap_or(false);
    let require_login = setup_state
        .as_ref()
        .map(|s| s.require_profile_login_on_launch)
        .unwrap_or(false);

    let active_docs: Vec<&JsonDocument<UserProfilePayload>> =
        all_docs.iter().filter(|d| d.payload.is_active != 0).collect();

    let mut active_session = state.current_session();

    // If the currently stored session points to a deleted or deactivated profile, drop it.
    if let Some(ref cur) = active_session {
        if !active_docs.iter().any(|d| d.id == cur.profile_id) {
            state.set_session(None);
            active_session = None;
        }
    }

    // Single-user convenience: auto-resume sole Principal when login screen isn't required.
    if setup_completed
        && active_session.is_none()
        && !require_login
        && active_docs.len() == 1
        && active_docs[0].payload.role == "principal"
    {
        let sess = session_from_doc(active_docs[0]);
        state.set_session(Some(sess.clone()));
        active_session = Some(sess);
    }

    let available_profiles: Vec<UserProfilePublic> =
        active_docs.iter().map(|d| UserProfilePublic::from_doc(d)).collect();

    Ok(BootstrapAuthState {
        vault_initialized,
        vault_unlocked: true,
        setup_completed,
        needs_legacy_migration,
        organization_profile: org_profile,
        active_session,
        available_profiles,
        require_profile_login_on_launch: require_login || active_docs.len() >= 2,
    })
}

fn ensure_not_last_active_principal(
    docs: &[JsonDocument<UserProfilePayload>],
    target_id: &str,
    next_role: Option<&str>,
    next_active: Option<i32>,
) -> Result<(), AppError> {
    let target = docs.iter().find(|d| d.id == target_id);
    let was_active_principal = target
        .map(|d| d.payload.role == "principal" && d.payload.is_active != 0)
        .unwrap_or(false);
    if !was_active_principal {
        return Ok(());
    }
    let stays_active_principal = next_role.unwrap_or("principal") == "principal"
        && next_active.unwrap_or(1) != 0;
    if stays_active_principal {
        return Ok(());
    }
    let active_principal_count = docs
        .iter()
        .filter(|d| d.payload.role == "principal" && d.payload.is_active != 0)
        .count();
    if active_principal_count <= 1 {
        return Err(AppError::Validation(
            "Cannot remove, deactivate, or demote the last active Principal / Admin profile."
                .to_string(),
        ));
    }
    Ok(())
}

#[tauri::command]
pub fn get_bootstrap_auth_state(state: State<'_, AppState>) -> Result<BootstrapAuthState, AppError> {
    build_bootstrap_state(&state)
}

#[tauri::command]
pub fn complete_initial_setup(
    state: State<'_, AppState>,
    input: CompleteInitialSetupInput,
) -> Result<BootstrapAuthState, AppError> {
    complete_initial_setup_inner(&state, input)
}

pub fn complete_initial_setup_inner(
    state: &AppState,
    input: CompleteInitialSetupInput,
) -> Result<BootstrapAuthState, AppError> {
    let school_name = input.organization.school_name.trim().to_string();
    if school_name.is_empty() {
        return Err(AppError::Validation("Organization / School name is required.".into()));
    }
    let admin_name = input.admin_name.trim().to_string();
    if admin_name.is_empty() {
        return Err(AppError::Validation("Administrator full name is required.".into()));
    }
    let admin_pin = validate_pin(&input.admin_pin)?;
    let admin_pin_hash = hash_local_pin(&admin_pin).map_err(AppError::Security)?;

    // Validate optional initial teachers before writing anything.
    let mut prepared_teachers = Vec::with_capacity(input.initial_teachers.len());
    for t in &input.initial_teachers {
        let name = t.display_name.trim();
        if name.is_empty() {
            continue;
        }
        let role = if is_valid_role(&t.role) && t.role != "principal" {
            t.role.clone()
        } else {
            "subject_teacher".to_string()
        };
        let pin = validate_pin(&t.raw_pin)?;
        let pin_hash = hash_local_pin(&pin).map_err(AppError::Security)?;
        prepared_teachers.push((t.clone(), role, pin_hash));
    }

    let mut org = input.organization;
    org.school_name = school_name;
    org.attendance_threshold = org.attendance_threshold.clamp(50, 100);

    let vault_root = state.vault_root.clone();
    let admin_id = format!("admin_{}", Uuid::new_v4().simple());
    let now = Utc::now().to_rfc3339();
    let require_login =
        input.require_profile_login_on_launch || !prepared_teachers.is_empty() || input.load_demo_dataset;

    let admin_doc = state.with_pool(|pool| {
        if let Some(existing_setup) = get_app_setting_json::<SetupState>(pool, SETTING_SETUP_STATE)? {
            if existing_setup.completed {
                return Err(AppError::Validation(
                    "Initial setup has already been completed.".into(),
                ));
            }
        }

        // 1. Organization profile + legacy mirror + calendar config
        set_app_setting_json(pool, SETTING_ORG_PROFILE, &org)?;
        mirror_legacy_school_profile(pool, &org)?;
        let (term_start, term_end) = derive_term_dates(&org.academic_year, &org.academic_calendar);
        let cal_cfg = AcademicCalendarConfig {
            academic_year: org.academic_year.clone(),
            term_start_date: term_start,
            term_end_date: term_end,
            region_code: org.region_code.clone(),
            include_central: true,
            include_restricted: true,
            saturday_policy: "second_fourth_off".to_string(),
            target_instructional_days: 220,
            api_base_url: None,
            last_synced_at: None,
        };
        let _ = set_app_setting_json(pool, SETTING_CALENDAR_CONFIG, &cal_cfg);

        // 2. Primary Admin profile
        let admin_payload = UserProfilePayload {
            display_name: admin_name.clone(),
            role: "principal".to_string(),
            pin_hash: admin_pin_hash,
            is_active: 1,
            is_primary_admin: true,
            designation: input
                .admin_designation
                .clone()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| Some("Principal / Administrator".to_string())),
            email: input.admin_email.clone().filter(|s| !s.trim().is_empty()),
            employee_code: Some("ADMIN-001".to_string()),
            linked_teacher_id: None,
            assigned_class_ids: Vec::new(),
            assigned_subjects: Vec::new(),
            must_change_pin: false,
            last_login_at: Some(now.clone()),
        };
        upsert_json(pool, Table::UserProfiles, &admin_id, 1, &admin_payload)?;

        // 3. Optional initial teachers (+ linked teachers rows)
        for (t, role, pin_hash) in &prepared_teachers {
            let teacher_id = format!("tch_{}", Uuid::new_v4().simple());
            let emp_code = format!("TCH-{}", &teacher_id[4..10].to_uppercase());
            upsert_json(
                pool,
                Table::Teachers,
                &teacher_id,
                1,
                &TeacherPayload {
                    employee_code: Some(emp_code.clone()),
                    full_name: t.display_name.trim().to_string(),
                    email: t.email.clone().filter(|s| !s.trim().is_empty()),
                    subjects: t.subjects.clone(),
                    max_periods_per_day: 6,
                    max_periods_per_week: 30,
                    unavailable_slots: Vec::new(),
                    is_active: 1,
                },
            )?;
            let profile_id = format!("prof_{}", Uuid::new_v4().simple());
            let profile = UserProfilePayload {
                display_name: t.display_name.trim().to_string(),
                role: role.clone(),
                pin_hash: pin_hash.clone(),
                is_active: 1,
                is_primary_admin: false,
                designation: t.designation.clone().filter(|s| !s.trim().is_empty()),
                email: t.email.clone().filter(|s| !s.trim().is_empty()),
                employee_code: Some(emp_code),
                linked_teacher_id: Some(teacher_id),
                assigned_class_ids: Vec::new(),
                assigned_subjects: t.subjects.clone(),
                must_change_pin: true,
                last_login_at: None,
            };
            upsert_json(pool, Table::UserProfiles, &profile_id, 1, &profile)?;
        }

        // 4. Optional demo dataset (only if opted in)
        if input.load_demo_dataset {
            let _ = crate::engines::demo_seeder::seed_full_demo_dataset(pool, &vault_root);
        }

        // 5. Mark setup completed
        let setup_state = SetupState {
            completed: true,
            schema_version: 1,
            completed_at: Some(now.clone()),
            primary_admin_profile_id: Some(admin_id.clone()),
            require_profile_login_on_launch: require_login,
        };
        set_app_setting_json(pool, SETTING_SETUP_STATE, &setup_state)?;

        let actor = format!("principal:{admin_id}");
        let _ = record_audit_event(
            pool,
            "organization_setup_completed",
            &actor,
            &admin_id,
            json!({
                "school_name": org.school_name,
                "board_code": org.board_code,
                "region_code": org.region_code,
                "initial_teachers_count": prepared_teachers.len(),
                "loaded_demo": input.load_demo_dataset,
            }),
        );

        get_json::<UserProfilePayload>(pool, Table::UserProfiles, &admin_id)?
            .ok_or_else(|| AppError::NotFound("Created admin profile not found".into()))
    })?;

    state.set_session(Some(session_from_doc(&admin_doc)));
    build_bootstrap_state(state)
}

#[tauri::command]
pub fn sign_in_profile(
    state: State<'_, AppState>,
    profile_id: String,
    pin: String,
) -> Result<ActiveUserSession, AppError> {
    sign_in_profile_inner(&state, &profile_id, &pin)
}

pub fn sign_in_profile_inner(
    state: &AppState,
    profile_id: &str,
    pin: &str,
) -> Result<ActiveUserSession, AppError> {
    let now = Utc::now().to_rfc3339();
    let doc = state.with_pool(|pool| {
        let mut doc: JsonDocument<UserProfilePayload> =
            get_json(pool, Table::UserProfiles, profile_id)?
                .ok_or_else(|| AppError::NotFound("Profile not found.".into()))?;
        if doc.payload.is_active == 0 {
            return Err(AppError::Validation("This profile is deactivated.".into()));
        }
        if !doc.payload.pin_hash.is_empty() && !verify_local_pin(pin.trim(), &doc.payload.pin_hash) {
            let _ = record_audit_event(
                pool,
                "profile_sign_in_failed",
                profile_id,
                profile_id,
                json!({ "role": doc.payload.role }),
            );
            return Err(AppError::Validation("Incorrect PIN. Please try again.".into()));
        }
        doc.payload.last_login_at = Some(now.clone());
        upsert_json(pool, Table::UserProfiles, profile_id, 1, &doc.payload)?;
        let actor = format!("{}:{}", doc.payload.role, doc.id);
        let _ = record_audit_event(
            pool,
            "profile_signed_in",
            &actor,
            &doc.id,
            json!({ "display_name": doc.payload.display_name, "role": doc.payload.role }),
        );
        Ok(doc)
    })?;

    let session = session_from_doc(&doc);
    state.set_session(Some(session.clone()));
    Ok(session)
}

#[tauri::command]
pub fn sign_out_profile(state: State<'_, AppState>) -> Result<(), AppError> {
    let prev = state.current_session();
    state.set_session(None);
    if let Some(s) = prev {
        let actor = format!("{}:{}", s.role, s.profile_id);
        let _ = state.with_pool(|pool| {
            record_audit_event(pool, "profile_signed_out", &actor, &s.profile_id, json!({}))
        });
    }
    Ok(())
}

#[tauri::command]
pub fn get_active_session(state: State<'_, AppState>) -> Result<Option<ActiveUserSession>, AppError> {
    Ok(state.current_session())
}

#[tauri::command]
pub fn update_my_pin(
    state: State<'_, AppState>,
    current_pin: String,
    new_pin: String,
) -> Result<ActiveUserSession, AppError> {
    let session = state.current_session().ok_or_else(|| {
        AppError::Forbidden("No active user profile. Please sign in.".to_string())
    })?;
    let validated_new = validate_pin(&new_pin)?;
    let new_hash = hash_local_pin(&validated_new).map_err(AppError::Security)?;

    let updated = state.with_pool(|pool| {
        let mut doc: JsonDocument<UserProfilePayload> =
            get_json(pool, Table::UserProfiles, &session.profile_id)?
                .ok_or_else(|| AppError::NotFound("Profile not found.".into()))?;
        if !doc.payload.pin_hash.is_empty()
            && !verify_local_pin(current_pin.trim(), &doc.payload.pin_hash)
        {
            return Err(AppError::Validation("Current PIN is incorrect.".into()));
        }
        doc.payload.pin_hash = new_hash;
        doc.payload.must_change_pin = false;
        upsert_json(pool, Table::UserProfiles, &doc.id, 1, &doc.payload)?;
        let actor = format!("{}:{}", doc.payload.role, doc.id);
        let _ = record_audit_event(pool, "profile_pin_updated", &actor, &doc.id, json!({}));
        Ok(doc)
    })?;

    let next_session = session_from_doc(&updated);
    state.set_session(Some(next_session.clone()));
    Ok(next_session)
}

#[tauri::command]
pub fn admin_upsert_staff_profile(
    state: State<'_, AppState>,
    input: AdminUpsertStaffInput,
) -> Result<UserProfilePublic, AppError> {
    let actor = require_permission(&state, Permission::ManageUsers)?;
    if !is_valid_role(&input.role) {
        return Err(AppError::Validation(format!("Invalid role: {}", input.role)));
    }
    let name = input.display_name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::Validation("Staff display name is required.".into()));
    }

    let doc_id = input
        .id
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("prof_{}", Uuid::new_v4().simple()));

    let updated_doc = state.with_pool(|pool| {
        let all_docs: Vec<JsonDocument<UserProfilePayload>> = list_json(pool, Table::UserProfiles)?;
        ensure_not_last_active_principal(&all_docs, &doc_id, Some(&input.role), Some(input.is_active))?;

        let existing = all_docs.into_iter().find(|d| d.id == doc_id);
        let pin_hash = match input.raw_pin.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(p) => {
                let valid = validate_pin(p)?;
                hash_local_pin(&valid).map_err(AppError::Security)?
            }
            None => existing
                .as_ref()
                .map(|d| d.payload.pin_hash.clone())
                .unwrap_or_default(),
        };

        let mut linked_teacher_id = input
            .linked_teacher_id
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| existing.as_ref().and_then(|d| d.payload.linked_teacher_id.clone()));

        if input.create_linked_teacher && linked_teacher_id.is_none() {
            let tid = format!("tch_{}", Uuid::new_v4().simple());
            let emp = input
                .employee_code
                .clone()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| Some(format!("TCH-{}", &tid[4..10].to_uppercase())));
            upsert_json(
                pool,
                Table::Teachers,
                &tid,
                1,
                &TeacherPayload {
                    employee_code: emp,
                    full_name: name.clone(),
                    email: input.email.clone().filter(|s| !s.trim().is_empty()),
                    subjects: input.assigned_subjects.clone(),
                    max_periods_per_day: 6,
                    max_periods_per_week: 30,
                    unavailable_slots: Vec::new(),
                    is_active: input.is_active,
                },
            )?;
            linked_teacher_id = Some(tid);
        }

        let payload = UserProfilePayload {
            display_name: name.clone(),
            role: input.role.clone(),
            pin_hash,
            is_active: if input.is_active == 0 { 0 } else { 1 },
            is_primary_admin: existing
                .as_ref()
                .map(|d| d.payload.is_primary_admin)
                .unwrap_or(false),
            designation: input.designation.clone().filter(|s| !s.trim().is_empty()),
            email: input.email.clone().filter(|s| !s.trim().is_empty()),
            employee_code: input.employee_code.clone().filter(|s| !s.trim().is_empty()),
            linked_teacher_id,
            assigned_class_ids: input.assigned_class_ids.clone(),
            assigned_subjects: input.assigned_subjects.clone(),
            must_change_pin: existing
                .as_ref()
                .map(|d| d.payload.must_change_pin)
                .unwrap_or(input.raw_pin.is_some()),
            last_login_at: existing.and_then(|d| d.payload.last_login_at),
        };
        upsert_json(pool, Table::UserProfiles, &doc_id, 1, &payload)?;

        let actor_id = format!("{}:{}", actor.role, actor.profile_id);
        let _ = record_audit_event(
            pool,
            "staff_profile_upserted",
            &actor_id,
            &doc_id,
            json!({ "display_name": name, "role": input.role, "is_active": payload.is_active }),
        );

        get_json::<UserProfilePayload>(pool, Table::UserProfiles, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Profile not found".into()))
    })?;

    if actor.profile_id == updated_doc.id {
        state.set_session(Some(session_from_doc(&updated_doc)));
    }
    Ok(UserProfilePublic::from_doc(&updated_doc))
}

#[tauri::command]
pub fn admin_delete_staff_profile(
    state: State<'_, AppState>,
    profile_id: String,
) -> Result<bool, AppError> {
    admin_delete_staff_profile_inner(&state, &profile_id)
}

pub fn admin_delete_staff_profile_inner(
    state: &AppState,
    profile_id: &str,
) -> Result<bool, AppError> {
    let actor = require_permission(state, Permission::ManageUsers)?;
    if actor.profile_id == profile_id {
        return Err(AppError::Validation(
            "You cannot delete your own currently signed-in profile.".into(),
        ));
    }

    state.with_pool(|pool| {
        let all_docs: Vec<JsonDocument<UserProfilePayload>> = list_json(pool, Table::UserProfiles)?;
        let target = all_docs
            .iter()
            .find(|d| d.id == profile_id)
            .ok_or_else(|| AppError::NotFound("Profile not found.".into()))?;
        if target.payload.is_primary_admin {
            return Err(AppError::Validation(
                "The Primary Admin profile cannot be deleted.".into(),
            ));
        }
        ensure_not_last_active_principal(&all_docs, profile_id, None, Some(0))?;
        let deleted = delete_by_id(pool, Table::UserProfiles, profile_id)?;
        let actor_id = format!("{}:{}", actor.role, actor.profile_id);
        let _ = record_audit_event(
            pool,
            "staff_profile_deleted",
            &actor_id,
            profile_id,
            json!({ "role": target.payload.role }),
        );
        Ok(deleted)
    })
}

#[tauri::command]
pub fn admin_reset_staff_pin(
    state: State<'_, AppState>,
    profile_id: String,
    temp_pin: String,
) -> Result<UserProfilePublic, AppError> {
    let actor = require_permission(&state, Permission::ManageUsers)?;
    let valid_pin = validate_pin(&temp_pin)?;
    let hash = hash_local_pin(&valid_pin).map_err(AppError::Security)?;

    state.with_pool(|pool| {
        let mut doc: JsonDocument<UserProfilePayload> =
            get_json(pool, Table::UserProfiles, &profile_id)?
                .ok_or_else(|| AppError::NotFound("Profile not found.".into()))?;
        doc.payload.pin_hash = hash;
        doc.payload.must_change_pin = true;
        upsert_json(pool, Table::UserProfiles, &profile_id, 1, &doc.payload)?;
        let actor_id = format!("{}:{}", actor.role, actor.profile_id);
        let _ = record_audit_event(
            pool,
            "staff_pin_reset",
            &actor_id,
            &profile_id,
            json!({ "role": doc.payload.role }),
        );
        Ok(UserProfilePublic::from_doc(&doc))
    })
}

#[tauri::command]
pub fn update_organization_profile(
    state: State<'_, AppState>,
    organization: OrganizationProfile,
    require_profile_login_on_launch: Option<bool>,
) -> Result<OrganizationProfile, AppError> {
    let actor = require_permission(&state, Permission::ManageOrganization)?;
    let mut org = organization;
    org.school_name = org.school_name.trim().to_string();
    if org.school_name.is_empty() {
        return Err(AppError::Validation("Organization / School name is required.".into()));
    }
    org.attendance_threshold = org.attendance_threshold.clamp(50, 100);

    state.with_pool(|pool| {
        set_app_setting_json(pool, SETTING_ORG_PROFILE, &org)?;
        mirror_legacy_school_profile(pool, &org)?;
        if let Some(req_login) = require_profile_login_on_launch {
            let mut setup = get_app_setting_json::<SetupState>(pool, SETTING_SETUP_STATE)?
                .unwrap_or(SetupState {
                    completed: true,
                    schema_version: 1,
                    completed_at: Some(Utc::now().to_rfc3339()),
                    primary_admin_profile_id: Some(actor.profile_id.clone()),
                    require_profile_login_on_launch: req_login,
                });
            setup.require_profile_login_on_launch = req_login;
            set_app_setting_json(pool, SETTING_SETUP_STATE, &setup)?;
        }
        let actor_id = format!("{}:{}", actor.role, actor.profile_id);
        let _ = record_audit_event(
            pool,
            "organization_profile_updated",
            &actor_id,
            SETTING_ORG_PROFILE,
            json!({ "school_name": org.school_name, "board_code": org.board_code }),
        );
        Ok(org)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::db::init_pool;

    fn test_state() -> (AppState, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("mcraft_onboard_test_{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("test.db");
        let pool = init_pool(&db_path, "0".repeat(64)).unwrap();
        let state = AppState::new(dir.clone());
        *state.pool.lock().unwrap() = Some(pool);
        (state, dir)
    }

    fn cleanup(dir: std::path::PathBuf) {
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn setup_signin_signout_and_primary_admin_protection() {
        let (state, dir) = test_state();

        let res = complete_initial_setup_inner(
            &state,
            CompleteInitialSetupInput {
                organization: OrganizationProfile {
                    school_name: "Sunrise Public School".into(),
                    institution_type: "school_k12".into(),
                    board_code: "CBSE".into(),
                    region_code: "KA".into(),
                    academic_calendar: "april_march".into(),
                    academic_year: "2026-2027".into(),
                    attendance_threshold: 75,
                    udise_code: Some("292001".into()),
                    affiliation_no: None,
                    city: Some("Bengaluru".into()),
                    address: None,
                    contact_email: None,
                    contact_phone: None,
                },
                admin_name: "Dr. Meera Iyer".into(),
                admin_designation: Some("Principal".into()),
                admin_email: None,
                admin_pin: "4321".into(),
                initial_teachers: vec![InitialTeacherInput {
                    display_name: "Rohan Rao".into(),
                    role: "subject_teacher".into(),
                    raw_pin: "1234".into(),
                    designation: Some("Math Teacher".into()),
                    email: None,
                    subjects: vec!["Mathematics".into()],
                }],
                load_demo_dataset: false,
                require_profile_login_on_launch: true,
            },
        )
        .expect("setup succeeds");

        assert!(res.setup_completed);
        assert_eq!(res.available_profiles.len(), 2);
        assert_eq!(res.organization_profile.unwrap().school_name, "Sunrise Public School");
        let admin_id = res
            .available_profiles
            .iter()
            .find(|p| p.is_primary_admin)
            .unwrap()
            .id
            .clone();
        let teacher_id = res
            .available_profiles
            .iter()
            .find(|p| p.role == "subject_teacher")
            .unwrap()
            .id
            .clone();

        // Admin cannot delete primary admin / self
        assert!(admin_delete_staff_profile_inner(&state, &admin_id).is_err());

        // Sign out and verify bad PIN rejected, valid PIN accepted
        state.set_session(None);
        assert!(sign_in_profile_inner(&state, &teacher_id, "9999").is_err());
        let teacher_sess = sign_in_profile_inner(&state, &teacher_id, "1234").expect("valid pin");
        assert_eq!(teacher_sess.role, "subject_teacher");

        // Teacher is denied admin delete action
        assert!(matches!(
            admin_delete_staff_profile_inner(&state, &admin_id),
            Err(AppError::Forbidden(_))
        ));

        cleanup(dir);
    }
}
