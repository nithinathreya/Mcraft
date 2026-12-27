use crate::commands::timetable_cmd::compute_eight_period_slots;
use crate::domain::lms::{CourseClassPayload, RoomPayload, TeacherPayload};
use crate::domain::timetable::{
    GenerationReport, TimetableAnalyticsBundle, TimetableConflict, TimetablePayload,
    TimetableStatus,
};
use crate::engines::timetable_reports::{
    build_room_utilization_report, build_subject_allocation_report, build_teacher_workload_report,
    export_report_csv, summarize_conflicts,
};
use crate::engines::timetable_solver::{
    detect_timetable_conflicts, find_free_rooms_for_slot, generate_class_or_master_draft,
};
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{delete_by_id, get_json, list_json, upsert_json, JsonDocument, Table};
use chrono::Utc;
use std::collections::HashMap;
use tauri::State;
use uuid::Uuid;

type TeachersBundle = (Vec<JsonDocument<TeacherPayload>>, HashMap<String, TeacherPayload>);

fn load_teachers_map(pool: &crate::storage::db::DbPool) -> Result<TeachersBundle, AppError> {
    let docs: Vec<JsonDocument<TeacherPayload>> = list_json(pool, Table::Teachers)?;
    let map = docs
        .iter()
        .map(|d| (d.id.clone(), d.payload.clone()))
        .collect();
    Ok((docs, map))
}

pub(crate) fn generate_class_timetable_draft_lan_core(state: &AppState, timetable_id: String, class_id: Option<String>, working_days: Vec<String>, periods_per_day: Option<u32>) -> Result<GenerationReport, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<TimetablePayload> =
            get_json(pool, Table::Timetables, &timetable_id)?
                .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        let classes: Vec<JsonDocument<CourseClassPayload>> =
            list_json(pool, Table::CoursesClasses)?;
        let (teachers, _) = load_teachers_map(pool)?;
        let rooms: Vec<JsonDocument<RoomPayload>> = list_json(pool, Table::Rooms)?;

        if doc.payload.periods.iter().filter(|p| p.kind == "class").count() < 8 {
            doc.payload.periods = compute_eight_period_slots("07:30", 40, 20, 10, 20);
        }
        let days = if working_days.is_empty() {
            if doc.payload.working_days.is_empty() {
                vec!["Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
                    .into_iter()
                    .map(String::from)
                    .collect()
            } else {
                doc.payload.working_days.clone()
            }
        } else {
            doc.payload.working_days = working_days.clone();
            working_days
        };

        let target_periods = if let Some(cap) = periods_per_day {
            let mut class_seen = 0_u32;
            doc.payload
                .periods
                .iter()
                .filter(|p| {
                    if p.kind == "class" {
                        class_seen += 1;
                        class_seen <= cap
                    } else {
                        true
                    }
                })
                .cloned()
                .collect()
        } else {
            doc.payload.periods.clone()
        };

        let (entries, conflicts, unscheduled_subjects) = generate_class_or_master_draft(
            class_id.as_deref().filter(|s| !s.is_empty() && *s != "All"),
            &doc.payload.entries,
            &classes,
            &teachers,
            &rooms,
            &days,
            &target_periods,
        );

        let hard_count = conflicts.iter().filter(|c| c.severity == "hard").count();
        let scheduled_count = entries.len();
        doc.payload.entries = entries;
        doc.payload.constraints_summary.hard_violations = hard_count;

        upsert_json(pool, Table::Timetables, &timetable_id, 1, &doc.payload)?;
        let saved = get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;

        Ok(GenerationReport {
            timetable: saved,
            scheduled_count,
            conflicts,
            unscheduled_subjects,
        })
    })
}

#[tauri::command]
pub fn generate_class_timetable_draft(
    state: State<'_, AppState>,
    timetable_id: String,
    class_id: Option<String>,
    working_days: Vec<String>,
    periods_per_day: Option<u32>,
) -> Result<GenerationReport, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageTimetable,)?;
    crate::commands::timetable_studio_cmd::generate_class_timetable_draft_lan_core(&state, timetable_id, class_id, working_days, periods_per_day)
}

pub(crate) fn detect_timetable_conflicts_cmd_lan_core(state: &AppState, timetable_id: String, status: String) -> Result<Vec<TimetableConflict>, AppError> {
    state.with_pool(|pool| {
        let doc: JsonDocument<TimetablePayload> =
            get_json(pool, Table::Timetables, &timetable_id)?
                .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        let (_, teacher_map) = load_teachers_map(pool)?;
        let entries = if status == "published" {
            &doc.payload.published_entries
        } else {
            &doc.payload.entries
        };
        Ok(detect_timetable_conflicts(entries, &teacher_map))
    })
}

#[tauri::command]
pub fn detect_timetable_conflicts_cmd(
    state: State<'_, AppState>,
    timetable_id: String,
    status: String,
) -> Result<Vec<TimetableConflict>, AppError> {
    crate::commands::timetable_studio_cmd::detect_timetable_conflicts_cmd_lan_core(&state, timetable_id, status)
}

/// Zero-conflict publish gate: rejects publishing if any hard conflict (TEACHER / ROOM / CLASS) exists.
pub(crate) fn publish_timetable_lan_core(state: &AppState, timetable_id: String, class_id: Option<String>) -> Result<JsonDocument<TimetablePayload>, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<TimetablePayload> =
            get_json(pool, Table::Timetables, &timetable_id)?
                .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        let (_, teacher_map) = load_teachers_map(pool)?;
        let target_cid = class_id.as_deref().filter(|s| !s.is_empty() && *s != "All");

        let candidate_published = if let Some(cid) = target_cid {
            let mut merged: Vec<_> = doc
                .payload
                .published_entries
                .iter()
                .filter(|e| e.class_id != cid)
                .cloned()
                .collect();
            for mut e in doc
                .payload
                .entries
                .iter()
                .filter(|e| e.class_id == cid)
                .cloned()
            {
                e.status = TimetableStatus::Published;
                merged.push(e);
            }
            merged
        } else {
            doc.payload
                .entries
                .iter()
                .cloned()
                .map(|mut e| {
                    e.status = TimetableStatus::Published;
                    e
                })
                .collect()
        };

        let conflicts = detect_timetable_conflicts(&candidate_published, &teacher_map);
        let hard: Vec<_> = conflicts
            .iter()
            .filter(|c| c.severity == "hard")
            .collect();
        if !hard.is_empty() {
            let summary: Vec<String> = hard.iter().take(4).map(|c| c.details.clone()).collect();
            return Err(AppError::Validation(format!(
                "Cannot publish: {} hard conflict(s) found. {}",
                hard.len(),
                summary.join(" | ")
            )));
        }

        doc.payload.published_entries = candidate_published;
        doc.payload.published_at = Some(Utc::now().to_rfc3339());
        doc.payload.constraints_summary.hard_violations = 0;

        upsert_json(pool, Table::Timetables, &timetable_id, 1, &doc.payload)?;
        get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))
    })
}

#[tauri::command]
pub fn publish_timetable(
    state: State<'_, AppState>,
    timetable_id: String,
    class_id: Option<String>,
) -> Result<JsonDocument<TimetablePayload>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageTimetable,)?;
    crate::commands::timetable_studio_cmd::publish_timetable_lan_core(&state, timetable_id, class_id)
}

pub(crate) fn clone_published_to_draft_lan_core(state: &AppState, timetable_id: String) -> Result<JsonDocument<TimetablePayload>, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<TimetablePayload> =
            get_json(pool, Table::Timetables, &timetable_id)?
                .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        if doc.payload.published_entries.is_empty() {
            return Err(AppError::Validation(
                "No published schedule exists yet to clone.".into(),
            ));
        }
        doc.payload.entries = doc
            .payload
            .published_entries
            .iter()
            .cloned()
            .map(|mut e| {
                e.status = TimetableStatus::Draft;
                e
            })
            .collect();
        upsert_json(pool, Table::Timetables, &timetable_id, 1, &doc.payload)?;
        get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))
    })
}

#[tauri::command]
pub fn clone_published_to_draft(
    state: State<'_, AppState>,
    timetable_id: String,
) -> Result<JsonDocument<TimetablePayload>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageTimetable,)?;
    crate::commands::timetable_studio_cmd::clone_published_to_draft_lan_core(&state, timetable_id)
}

pub(crate) fn assign_proxy_slot_lan_core(state: &AppState, timetable_id: String, entry_id: String, proxy_teacher_id: String, proxy_date: String) -> Result<JsonDocument<TimetablePayload>, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<TimetablePayload> =
            get_json(pool, Table::Timetables, &timetable_id)?
                .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        let mut updated = false;
        for e in &mut doc.payload.entries {
            if e.id == entry_id {
                e.proxy_teacher_id = Some(proxy_teacher_id.clone());
                e.proxy_date = Some(proxy_date.clone());
                updated = true;
            }
        }
        for e in &mut doc.payload.published_entries {
            if e.id == entry_id {
                e.proxy_teacher_id = Some(proxy_teacher_id.clone());
                e.proxy_date = Some(proxy_date.clone());
                updated = true;
            }
        }
        if !updated {
            return Err(AppError::NotFound("Timetable entry not found".into()));
        }
        upsert_json(pool, Table::Timetables, &timetable_id, 1, &doc.payload)?;
        get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))
    })
}

#[tauri::command]
pub fn assign_proxy_slot(
    state: State<'_, AppState>,
    timetable_id: String,
    entry_id: String,
    proxy_teacher_id: String,
    proxy_date: String,
) -> Result<JsonDocument<TimetablePayload>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageTimetable,)?;
    crate::commands::timetable_studio_cmd::assign_proxy_slot_lan_core(&state, timetable_id, entry_id, proxy_teacher_id, proxy_date)
}

pub(crate) fn clear_proxy_slot_lan_core(state: &AppState, timetable_id: String, entry_id: String) -> Result<JsonDocument<TimetablePayload>, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<TimetablePayload> =
            get_json(pool, Table::Timetables, &timetable_id)?
                .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        for e in &mut doc.payload.entries {
            if e.id == entry_id {
                e.proxy_teacher_id = None;
                e.proxy_date = None;
            }
        }
        for e in &mut doc.payload.published_entries {
            if e.id == entry_id {
                e.proxy_teacher_id = None;
                e.proxy_date = None;
            }
        }
        upsert_json(pool, Table::Timetables, &timetable_id, 1, &doc.payload)?;
        get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))
    })
}

#[tauri::command]
pub fn clear_proxy_slot(
    state: State<'_, AppState>,
    timetable_id: String,
    entry_id: String,
) -> Result<JsonDocument<TimetablePayload>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageTimetable,)?;
    crate::commands::timetable_studio_cmd::clear_proxy_slot_lan_core(&state, timetable_id, entry_id)
}

#[tauri::command]
pub fn list_timetable_rooms(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<RoomPayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::Rooms))
}

#[tauri::command]
pub fn save_timetable_room(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: RoomPayload,
) -> Result<JsonDocument<RoomPayload>, AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::ManageRooms,
    )?;
    let rid = id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("rm_{}", Uuid::new_v4().simple()));
    state.with_pool(|pool| {
        upsert_json(pool, Table::Rooms, &rid, 1, &payload)?;
        get_json(pool, Table::Rooms, &rid)?
            .ok_or_else(|| AppError::Database("Failed to reload room".into()))
    })
}

pub(crate) fn delete_timetable_room_lan_core(state: &AppState, id: String) -> Result<bool, AppError> {
    state.with_pool(|pool| delete_by_id(pool, Table::Rooms, &id))
}

#[tauri::command]
pub fn delete_timetable_room(state: State<'_, AppState>, id: String) -> Result<bool, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageRooms,)?;
    crate::commands::timetable_studio_cmd::delete_timetable_room_lan_core(&state, id)
}

pub(crate) fn auto_assign_free_room_lan_core(state: &AppState, timetable_id: String, entry_id: String) -> Result<JsonDocument<TimetablePayload>, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<TimetablePayload> =
            get_json(pool, Table::Timetables, &timetable_id)?
                .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        let rooms: Vec<JsonDocument<RoomPayload>> = list_json(pool, Table::Rooms)?;
        let (day, period_index) = doc
            .payload
            .entries
            .iter()
            .find(|e| e.id == entry_id)
            .map(|e| (e.day.clone(), e.period_index))
            .ok_or_else(|| AppError::NotFound("Entry not found".into()))?;
        let free = find_free_rooms_for_slot(&doc.payload.entries, &rooms, &day, period_index);
        let chosen = free
            .first()
            .ok_or_else(|| AppError::Validation("No free rooms available for this slot.".into()))?;
        for e in &mut doc.payload.entries {
            if e.id == entry_id {
                e.room_id = chosen.payload.room_code.clone();
            }
        }
        upsert_json(pool, Table::Timetables, &timetable_id, 1, &doc.payload)?;
        get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))
    })
}

#[tauri::command]
pub fn auto_assign_free_room(
    state: State<'_, AppState>,
    timetable_id: String,
    entry_id: String,
) -> Result<JsonDocument<TimetablePayload>, AppError> {
    crate::commands::timetable_studio_cmd::auto_assign_free_room_lan_core(&state, timetable_id, entry_id)
}

pub(crate) fn get_timetable_reports_lan_core(state: &AppState, timetable_id: String, status: String) -> Result<TimetableAnalyticsBundle, AppError> {
    state.with_pool(|pool| {
        let doc: JsonDocument<TimetablePayload> =
            get_json(pool, Table::Timetables, &timetable_id)?
                .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        let classes: Vec<JsonDocument<CourseClassPayload>> =
            list_json(pool, Table::CoursesClasses)?;
        let (teachers, teacher_map) = load_teachers_map(pool)?;
        let rooms: Vec<JsonDocument<RoomPayload>> = list_json(pool, Table::Rooms)?;

        let entries = if status == "published" {
            &doc.payload.published_entries
        } else {
            &doc.payload.entries
        };
        let class_periods = doc
            .payload
            .periods
            .iter()
            .filter(|p| p.kind == "class")
            .count();
        let total_weekly_slots = doc.payload.working_days.len().max(1) * class_periods.max(1);

        let conflicts = detect_timetable_conflicts(entries, &teacher_map);
        let conflict_summary = summarize_conflicts(&conflicts);

        Ok(TimetableAnalyticsBundle {
            status,
            total_entries: entries.len(),
            total_weekly_slots,
            teacher_workload: build_teacher_workload_report(entries, &teachers),
            room_utilization: build_room_utilization_report(entries, &rooms, total_weekly_slots),
            subject_allocation: build_subject_allocation_report(entries, &classes),
            conflict_summary,
            conflicts,
        })
    })
}

#[tauri::command]
pub fn get_timetable_reports(
    state: State<'_, AppState>,
    timetable_id: String,
    status: String,
) -> Result<TimetableAnalyticsBundle, AppError> {
    crate::commands::timetable_studio_cmd::get_timetable_reports_lan_core(&state, timetable_id, status)
}

#[tauri::command]
pub fn export_timetable_report_csv(
    state: State<'_, AppState>,
    timetable_id: String,
    report_kind: String,
    status: String,
    class_id: Option<String>,
) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let doc: JsonDocument<TimetablePayload> =
            get_json(pool, Table::Timetables, &timetable_id)?
                .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        let classes: Vec<JsonDocument<CourseClassPayload>> =
            list_json(pool, Table::CoursesClasses)?;
        let (teachers, _) = load_teachers_map(pool)?;
        let rooms: Vec<JsonDocument<RoomPayload>> = list_json(pool, Table::Rooms)?;

        let entries = if status == "published" {
            &doc.payload.published_entries
        } else {
            &doc.payload.entries
        };
        Ok(export_report_csv(
            &report_kind,
            &doc.payload,
            entries,
            &classes,
            &teachers,
            &rooms,
            class_id.as_deref(),
        ))
    })
}
