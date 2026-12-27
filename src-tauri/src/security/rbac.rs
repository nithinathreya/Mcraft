use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::state::{ActiveUserSession, AppState};
use serde_json::json;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Permission {
    ManageOrganization,
    ManageUsers,
    ManageVault,
    DpdpManage,
    YearRollover,
    ManageClasses,
    ManageTeachers,
    PurgeStudent,
    ManageTimetable,
    ManageRooms,
    ManageAttendancePolicy,
    ManageFacultyAttendance,
    DeleteAttendanceRecord,
    ManageCalendarConfig,
    ManageCalendarEvents,
    ViewEoms,
    ManageEoms,
    ManageAiAndOcrRuntime,
    ManageDemoData,
    ViewAuditLogs,
    BulkReleaseGrades,
    ClassroomTeach,
}

impl Permission {
    pub const fn as_key(self) -> &'static str {
        match self {
            Permission::ManageOrganization => "manage_organization",
            Permission::ManageUsers => "manage_users",
            Permission::ManageVault => "manage_vault",
            Permission::DpdpManage => "dpdp_manage",
            Permission::YearRollover => "year_rollover",
            Permission::ManageClasses => "manage_classes",
            Permission::ManageTeachers => "manage_teachers",
            Permission::PurgeStudent => "purge_student",
            Permission::ManageTimetable => "manage_timetable",
            Permission::ManageRooms => "manage_rooms",
            Permission::ManageAttendancePolicy => "manage_attendance_policy",
            Permission::ManageFacultyAttendance => "manage_faculty_attendance",
            Permission::DeleteAttendanceRecord => "delete_attendance_record",
            Permission::ManageCalendarConfig => "manage_calendar_config",
            Permission::ManageCalendarEvents => "manage_calendar_events",
            Permission::ViewEoms => "view_eoms",
            Permission::ManageEoms => "manage_eoms",
            Permission::ManageAiAndOcrRuntime => "manage_ai_and_ocr_runtime",
            Permission::ManageDemoData => "manage_demo_data",
            Permission::ViewAuditLogs => "view_audit_logs",
            Permission::BulkReleaseGrades => "bulk_release_grades",
            Permission::ClassroomTeach => "classroom_teach",
        }
    }
}

pub const ALL_PERMISSIONS: &[Permission] = &[
    Permission::ManageOrganization,
    Permission::ManageUsers,
    Permission::ManageVault,
    Permission::DpdpManage,
    Permission::YearRollover,
    Permission::ManageClasses,
    Permission::ManageTeachers,
    Permission::PurgeStudent,
    Permission::ManageTimetable,
    Permission::ManageRooms,
    Permission::ManageAttendancePolicy,
    Permission::ManageFacultyAttendance,
    Permission::DeleteAttendanceRecord,
    Permission::ManageCalendarConfig,
    Permission::ManageCalendarEvents,
    Permission::ViewEoms,
    Permission::ManageEoms,
    Permission::ManageAiAndOcrRuntime,
    Permission::ManageDemoData,
    Permission::ViewAuditLogs,
    Permission::BulkReleaseGrades,
    Permission::ClassroomTeach,
];

pub fn is_valid_role(role: &str) -> bool {
    matches!(
        role,
        "principal" | "hod" | "class_teacher" | "subject_teacher" | "lab_assistant"
    )
}

pub fn permissions_for_role(role: &str) -> Vec<Permission> {
    match role {
        "principal" => ALL_PERMISSIONS.to_vec(),
        "hod" => vec![
            Permission::ManageClasses,
            Permission::ManageTeachers,
            Permission::ManageTimetable,
            Permission::ManageFacultyAttendance,
            Permission::ManageCalendarEvents,
            Permission::ViewEoms,
            Permission::BulkReleaseGrades,
            Permission::ClassroomTeach,
        ],
        "class_teacher" => vec![Permission::BulkReleaseGrades, Permission::ClassroomTeach],
        "subject_teacher" => vec![Permission::ClassroomTeach],
        "lab_assistant" => vec![Permission::ClassroomTeach],
        _ => Vec::new(),
    }
}

pub fn permission_keys_for_role(role: &str) -> Vec<String> {
    permissions_for_role(role)
        .into_iter()
        .map(|p| p.as_key().to_string())
        .collect()
}

pub fn permission_from_key(key: &str) -> Option<Permission> {
    ALL_PERMISSIONS.iter().copied().find(|p| p.as_key() == key)
}

/// Validates a permission key against an explicit session snapshot without touching `AppState.active_session`.
/// Used by both local Tauri commands and concurrent School LAN RPC handlers.
pub fn require_permission_for_session(
    session: Option<&ActiveUserSession>,
    required: &str,
) -> Result<ActiveUserSession, AppError> {
    let sess = session.ok_or_else(|| {
        AppError::Forbidden("No active user profile. Please sign in.".to_string())
    })?;

    let perm = permission_from_key(required).ok_or_else(|| {
        AppError::Forbidden(format!("Unknown permission requirement ({required})."))
    })?;

    if !permissions_for_role(&sess.role).contains(&perm) {
        return Err(AppError::Forbidden(format!(
            "Role '{}' is not permitted to perform this action ({required}).",
            sess.role
        )));
    }

    Ok(sess.clone())
}

pub fn require_class_access_for_session(
    session: Option<&ActiveUserSession>,
    class_id: &str,
) -> Result<ActiveUserSession, AppError> {
    let sess = session.ok_or_else(|| {
        AppError::Forbidden("No active user profile. Please sign in.".to_string())
    })?;

    if matches!(sess.role.as_str(), "principal" | "hod") {
        return Ok(sess.clone());
    }

    if sess.assigned_class_ids.is_empty()
        || sess.assigned_class_ids.iter().any(|c| c == class_id)
    {
        return Ok(sess.clone());
    }

    Err(AppError::Forbidden(format!(
        "Role '{}' does not have access to class '{}'.",
        sess.role, class_id
    )))
}

pub fn require_permission(
    state: &AppState,
    perm: Permission,
) -> Result<ActiveUserSession, AppError> {
    let current = state.current_session();
    let perm_key = perm.as_key();
    match require_permission_for_session(current.as_ref(), perm_key) {
        Ok(session) => Ok(session),
        Err(err) => {
            if let Some(session) = current {
                let actor = format!("{}:{}", session.role, session.profile_id);
                let _ = state.with_pool(|pool| {
                    record_audit_event(
                        pool,
                        "rbac_access_denied",
                        &actor,
                        perm_key,
                        json!({
                            "role": session.role,
                            "permission": perm_key,
                        }),
                    )
                });
            }
            Err(err)
        }
    }
}

pub fn require_class_access(state: &AppState, class_id: &str) -> Result<ActiveUserSession, AppError> {
    let current = state.current_session();
    require_class_access_for_session(current.as_ref(), class_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn make_session(role: &str, classes: Vec<&str>) -> ActiveUserSession {
        ActiveUserSession {
            profile_id: format!("p_{role}"),
            display_name: format!("Test {role}"),
            role: role.to_string(),
            is_primary_admin: role == "principal",
            designation: None,
            linked_teacher_id: None,
            assigned_class_ids: classes.into_iter().map(String::from).collect(),
            assigned_subjects: vec![],
            must_change_pin: false,
            permissions: permission_keys_for_role(role),
        }
    }

    #[test]
    fn principal_has_all_permissions() {
        let perms = permissions_for_role("principal");
        for p in ALL_PERMISSIONS {
            assert!(perms.contains(p), "principal missing {:?}", p);
        }
    }

    #[test]
    fn teachers_and_lab_assistant_denied_admin_permissions() {
        let denied = [
            Permission::ManageVault,
            Permission::DpdpManage,
            Permission::YearRollover,
            Permission::ManageUsers,
            Permission::ManageEoms,
            Permission::ViewEoms,
            Permission::ManageTimetable,
            Permission::ManageOrganization,
            Permission::PurgeStudent,
            Permission::ManageClasses,
            Permission::ManageTeachers,
            Permission::ManageRooms,
            Permission::ManageAttendancePolicy,
            Permission::ManageFacultyAttendance,
            Permission::DeleteAttendanceRecord,
            Permission::ManageCalendarConfig,
            Permission::ManageCalendarEvents,
            Permission::ManageAiAndOcrRuntime,
            Permission::ManageDemoData,
            Permission::ViewAuditLogs,
        ];
        for role in ["class_teacher", "subject_teacher", "lab_assistant"] {
            let perms = permissions_for_role(role);
            for p in denied {
                assert!(!perms.contains(&p), "{role} must not have {:?}", p);
            }
            assert!(perms.contains(&Permission::ClassroomTeach));
        }
    }

    #[test]
    fn class_teacher_can_release_grades_but_subject_teacher_cannot() {
        assert!(permissions_for_role("class_teacher").contains(&Permission::BulkReleaseGrades));
        assert!(!permissions_for_role("subject_teacher").contains(&Permission::BulkReleaseGrades));
    }

    #[test]
    fn hod_has_coordinator_permissions_without_vault_or_dpdp() {
        let perms = permissions_for_role("hod");
        assert!(perms.contains(&Permission::ViewEoms));
        assert!(perms.contains(&Permission::ManageTimetable));
        assert!(perms.contains(&Permission::ManageClasses));
        assert!(perms.contains(&Permission::ManageCalendarEvents));
        assert!(!perms.contains(&Permission::ManageVault));
        assert!(!perms.contains(&Permission::DpdpManage));
        assert!(!perms.contains(&Permission::YearRollover));
        assert!(!perms.contains(&Permission::ManageUsers));
        assert!(!perms.contains(&Permission::ManageEoms));
        assert!(!perms.contains(&Permission::ManageOrganization));
    }

    #[test]
    fn require_permission_returns_forbidden_without_session_or_wrong_role() {
        let state = AppState::new(PathBuf::from("/tmp/mcraft_rbac_unit_test"));
        assert!(matches!(
            require_permission(&state, Permission::ManageOrganization),
            Err(AppError::Forbidden(_))
        ));

        state.set_session(Some(make_session("subject_teacher", vec!["cls_1"])));
        assert!(matches!(
            require_permission(&state, Permission::ManageVault),
            Err(AppError::Forbidden(_))
        ));
        assert!(require_permission(&state, Permission::ClassroomTeach).is_ok());
        assert!(require_class_access(&state, "cls_1").is_ok());
        assert!(matches!(
            require_class_access(&state, "cls_2"),
            Err(AppError::Forbidden(_))
        ));

        state.set_session(Some(make_session("principal", vec![])));
        assert!(require_permission(&state, Permission::ManageVault).is_ok());
        assert!(require_class_access(&state, "cls_99").is_ok());
    }
}
