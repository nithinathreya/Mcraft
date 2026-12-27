use crate::domain::lms::TeacherPayload;
use crate::domain::timetable::{
    PeriodSlotDef, ProxyCandidate, TimetableEntry, TimetablePayload, TimetableRequirement,
};
use crate::engines::calendar_sync::generate_timetable_ics_filtered;
use crate::engines::timetable_solver::{solve_timetable, suggest_proxy_teachers};
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{get_json, list_json, upsert_json, JsonDocument, Table};
use std::collections::HashMap;
use tauri::State;
use uuid::Uuid;

pub(crate) fn generate_timetable_lan_core(state: &AppState, name: String, scope_type: String, academic_term: String, working_days: Vec<String>, periods: Vec<PeriodSlotDef>, requirements: Vec<TimetableRequirement>) -> Result<JsonDocument<TimetablePayload>, AppError> {
    state.with_pool(|pool| {
        let teacher_docs: Vec<JsonDocument<TeacherPayload>> = list_json(pool, Table::Teachers)?;
        let teachers: HashMap<String, TeacherPayload> = teacher_docs
            .into_iter()
            .map(|d| (d.id, d.payload))
            .collect();

        let payload = solve_timetable(
            name,
            scope_type,
            academic_term,
            working_days,
            periods,
            requirements,
            &teachers,
        )?;
        let id = Uuid::new_v4().to_string();
        upsert_json(pool, Table::Timetables, &id, 1, &payload)?;
        get_json(pool, Table::Timetables, &id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))
    })
}

#[tauri::command]
pub fn generate_timetable(
    state: State<'_, AppState>,
    name: String,
    scope_type: String,
    academic_term: String,
    working_days: Vec<String>,
    periods: Vec<PeriodSlotDef>,
    requirements: Vec<TimetableRequirement>,
) -> Result<JsonDocument<TimetablePayload>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageTimetable,)?;
    crate::commands::timetable_cmd::generate_timetable_lan_core(&state, name, scope_type, academic_term, working_days, periods, requirements)
}

#[tauri::command]
pub fn save_timetable(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: TimetablePayload,
) -> Result<JsonDocument<TimetablePayload>, AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::ManageTimetable,
    )?;
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::Timetables, &doc_id, 1, &payload)?;
        get_json(pool, Table::Timetables, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))
    })
}

#[tauri::command]
pub fn list_timetables(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<TimetablePayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::Timetables))
}

pub(crate) fn get_teacher_timetable_lan_core(state: &AppState, timetable_id: String, teacher_id: String) -> Result<Vec<TimetableEntry>, AppError> {
    state.with_pool(|pool| {
        let doc: JsonDocument<TimetablePayload> = get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        Ok(doc
            .payload
            .entries
            .into_iter()
            .filter(|e| e.teacher_id == teacher_id)
            .collect())
    })
}

#[tauri::command]
pub fn get_teacher_timetable(
    state: State<'_, AppState>,
    timetable_id: String,
    teacher_id: String,
) -> Result<Vec<TimetableEntry>, AppError> {
    crate::commands::timetable_cmd::get_teacher_timetable_lan_core(&state, timetable_id, teacher_id)
}

pub(crate) fn get_class_timetable_lan_core(state: &AppState, timetable_id: String, class_id: String) -> Result<Vec<TimetableEntry>, AppError> {
    state.with_pool(|pool| {
        let doc: JsonDocument<TimetablePayload> = get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        Ok(doc
            .payload
            .entries
            .into_iter()
            .filter(|e| e.class_id == class_id)
            .collect())
    })
}

#[tauri::command]
pub fn get_class_timetable(
    state: State<'_, AppState>,
    timetable_id: String,
    class_id: String,
) -> Result<Vec<TimetableEntry>, AppError> {
    crate::commands::timetable_cmd::get_class_timetable_lan_core(&state, timetable_id, class_id)
}

pub(crate) fn suggest_proxy_teacher_lan_core(state: &AppState, timetable_id: String, day: String, period_index: u32, absent_teacher_id: String, subject_code: String) -> Result<Vec<ProxyCandidate>, AppError> {
    state.with_pool(|pool| {
        let doc: JsonDocument<TimetablePayload> = get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        let teacher_docs: Vec<JsonDocument<TeacherPayload>> = list_json(pool, Table::Teachers)?;
        let teachers: HashMap<String, TeacherPayload> = teacher_docs
            .into_iter()
            .map(|d| (d.id, d.payload))
            .collect();

        Ok(suggest_proxy_teachers(
            &doc.payload,
            &day,
            period_index,
            &absent_teacher_id,
            &subject_code,
            &teachers,
        ))
    })
}

#[tauri::command]
pub fn suggest_proxy_teacher(
    state: State<'_, AppState>,
    timetable_id: String,
    day: String,
    period_index: u32,
    absent_teacher_id: String,
    subject_code: String,
) -> Result<Vec<ProxyCandidate>, AppError> {
    crate::commands::timetable_cmd::suggest_proxy_teacher_lan_core(&state, timetable_id, day, period_index, absent_teacher_id, subject_code)
}

fn parse_hhmm(hhmm: &str) -> i32 {
    let mut parts = hhmm.split(':');
    let h = parts.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(7);
    let m = parts.next().and_then(|s| s.parse::<i32>().ok()).unwrap_or(30);
    h * 60 + m
}

fn format_hhmm(total: i32) -> String {
    let clamped = total.rem_euclid(1440);
    format!("{:02}:{:02}", clamped / 60, clamped % 60)
}

pub fn compute_eight_period_slots(
    start_time: &str,
    period_minutes: u32,
    assembly_minutes: u32,
    tiffin_minutes: u32,
    lunch_minutes: u32,
) -> Vec<PeriodSlotDef> {
    let dur = period_minutes.clamp(15, 120) as i32;
    let mut cursor = parse_hhmm(start_time);
    let mut slots = Vec::with_capacity(11);

    if assembly_minutes > 0 {
        let end = cursor + assembly_minutes as i32;
        slots.push(PeriodSlotDef {
            index: 0,
            start: format_hhmm(cursor),
            end: format_hhmm(end),
            kind: "assembly".into(),
        });
        cursor = end;
    }

    for p in 1..=8u32 {
        let end = cursor + dur;
        slots.push(PeriodSlotDef {
            index: p,
            start: format_hhmm(cursor),
            end: format_hhmm(end),
            kind: "class".into(),
        });
        cursor = end;

        if p == 2 && tiffin_minutes > 0 {
            let b_end = cursor + tiffin_minutes as i32;
            slots.push(PeriodSlotDef {
                index: 91,
                start: format_hhmm(cursor),
                end: format_hhmm(b_end),
                kind: "break".into(),
            });
            cursor = b_end;
        }
        if p == 4 && lunch_minutes > 0 {
            let l_end = cursor + lunch_minutes as i32;
            slots.push(PeriodSlotDef {
                index: 92,
                start: format_hhmm(cursor),
                end: format_hhmm(l_end),
                kind: "break".into(),
            });
            cursor = l_end;
        }
    }
    slots
}

pub(crate) fn build_eight_period_schedule_lan_core(state: &AppState, timetable_id: String, start_time: String, period_minutes: u32, assembly_minutes: u32, tiffin_minutes: u32, lunch_minutes: u32) -> Result<JsonDocument<TimetablePayload>, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<TimetablePayload> = get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        doc.payload.periods = compute_eight_period_slots(
            &start_time,
            period_minutes,
            assembly_minutes,
            tiffin_minutes,
            lunch_minutes,
        );
        upsert_json(pool, Table::Timetables, &timetable_id, 1, &doc.payload)?;
        get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))
    })
}

#[tauri::command]
pub fn build_eight_period_schedule(
    state: State<'_, AppState>,
    timetable_id: String,
    start_time: String,
    period_minutes: u32,
    assembly_minutes: u32,
    tiffin_minutes: u32,
    lunch_minutes: u32,
) -> Result<JsonDocument<TimetablePayload>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageTimetable,)?;
    crate::commands::timetable_cmd::build_eight_period_schedule_lan_core(&state, timetable_id, start_time, period_minutes, assembly_minutes, tiffin_minutes, lunch_minutes)
}

pub(crate) fn swap_timetable_slots_lan_core(state: &AppState, timetable_id: String, source_day: String, source_period: u32, target_day: String, target_period: u32) -> Result<JsonDocument<TimetablePayload>, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<TimetablePayload> = get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;

        let src_id = doc
            .payload
            .entries
            .iter()
            .find(|e| e.day == source_day && e.period_index == source_period)
            .map(|e| e.id.clone());

        if let Some(sid) = src_id {
            let tgt_id = doc
                .payload
                .entries
                .iter()
                .find(|e| e.day == target_day && e.period_index == target_period)
                .map(|e| e.id.clone());

            for entry in &mut doc.payload.entries {
                if entry.id == sid {
                    entry.day = target_day.clone();
                    entry.period_index = target_period;
                } else if tgt_id.as_deref() == Some(entry.id.as_str()) {
                    entry.day = source_day.clone();
                    entry.period_index = source_period;
                }
            }
            upsert_json(pool, Table::Timetables, &timetable_id, 1, &doc.payload)?;
        }

        get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))
    })
}

#[tauri::command]
pub fn swap_timetable_slots(
    state: State<'_, AppState>,
    timetable_id: String,
    source_day: String,
    source_period: u32,
    target_day: String,
    target_period: u32,
) -> Result<JsonDocument<TimetablePayload>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageTimetable,)?;
    crate::commands::timetable_cmd::swap_timetable_slots_lan_core(&state, timetable_id, source_day, source_period, target_day, target_period)
}

#[tauri::command]
pub fn export_timetable_ics(
    state: State<'_, AppState>,
    timetable_id: String,
    teacher_id: Option<String>,
    class_id: Option<String>,
    status: Option<String>,
    term_start_yyyymmdd: String,
) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let doc: JsonDocument<TimetablePayload> = get_json(pool, Table::Timetables, &timetable_id)?
            .ok_or_else(|| AppError::NotFound("Timetable not found".into()))?;
        Ok(generate_timetable_ics_filtered(
            &doc.payload,
            teacher_id.as_deref(),
            class_id.as_deref(),
            status.as_deref(),
            &term_start_yyyymmdd,
        ))
    })
}
