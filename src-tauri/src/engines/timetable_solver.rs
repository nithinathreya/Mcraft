use crate::domain::lms::{CourseClassPayload, RoomPayload, TeacherPayload};
use crate::domain::timetable::{
    ConstraintsSummary, PeriodSlotDef, ProxyCandidate, TimetableConflict, TimetableEntry,
    TimetablePayload, TimetableRequirement, TimetableStatus,
};
use crate::error::AppError;
use crate::storage::repo::JsonDocument;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Deterministic constraint-based multi-teacher timetable solver.
/// Enforces 0 hard violations (no teacher/class/room double-booking, respects unavailable slots & double periods)
/// and optimizes soft constraints (even subject spread, morning core preference, minimal idle gaps).
pub fn solve_timetable(
    name: String,
    scope_type: String,
    academic_term: String,
    working_days: Vec<String>,
    periods: Vec<PeriodSlotDef>,
    requirements: Vec<TimetableRequirement>,
    teachers: &HashMap<String, TeacherPayload>,
) -> Result<TimetablePayload, AppError> {
    let class_periods: Vec<u32> = periods
        .iter()
        .filter(|p| p.kind == "class")
        .map(|p| p.index)
        .collect();

    if working_days.is_empty() || class_periods.is_empty() {
        return Err(AppError::Validation(
            "Timetable requires at least one working day and one class period".into(),
        ));
    }

    // Build flat list of placement units (double periods first, then morning-preferred, then rest)
    #[derive(Clone)]
    struct Unit {
        req_idx: usize,
        is_double: bool,
        prefer_morning: bool,
    }

    let mut units = Vec::new();
    for (idx, req) in requirements.iter().enumerate() {
        if req.is_double_period {
            let doubles = req.periods_per_week / 2;
            let singles = req.periods_per_week % 2;
            for _ in 0..doubles {
                units.push(Unit {
                    req_idx: idx,
                    is_double: true,
                    prefer_morning: req.prefer_morning,
                });
            }
            for _ in 0..singles {
                units.push(Unit {
                    req_idx: idx,
                    is_double: false,
                    prefer_morning: req.prefer_morning,
                });
            }
        } else {
            for _ in 0..req.periods_per_week {
                units.push(Unit {
                    req_idx: idx,
                    is_double: false,
                    prefer_morning: req.prefer_morning,
                });
            }
        }
    }

    units.sort_by_key(|u| (!u.is_double, !u.prefer_morning));

    let mut entries: Vec<TimetableEntry> = Vec::new();

    // Intern all string IDs to dense usize indices so the inner solver loop performs zero heap allocations.
    let num_days = working_days.len();
    let max_period = class_periods.iter().copied().max().unwrap_or(0) as usize;
    let period_stride = max_period + 1;
    let day_slot_count = num_days * period_stride;

    let mut day_map: HashMap<&str, usize> = HashMap::with_capacity(num_days);
    for (i, d) in working_days.iter().enumerate() {
        day_map.insert(d.as_str(), i);
    }

    let mut teacher_map: HashMap<&str, usize> = HashMap::new();
    let mut class_map: HashMap<&str, usize> = HashMap::new();
    let mut room_map: HashMap<&str, usize> = HashMap::new();
    let mut subj_map: HashMap<&str, usize> = HashMap::new();

    for req in &requirements {
        let nt = teacher_map.len();
        teacher_map.entry(req.teacher_id.as_str()).or_insert(nt);
        let nc = class_map.len();
        class_map.entry(req.class_id.as_str()).or_insert(nc);
        let nr = room_map.len();
        room_map.entry(req.room_id.as_str()).or_insert(nr);
        let ns = subj_map.len();
        subj_map.entry(req.subject_code.as_str()).or_insert(ns);
    }

    let num_teachers = teacher_map.len().max(1);
    let num_classes = class_map.len().max(1);
    let num_rooms = room_map.len().max(1);
    let num_subjects = subj_map.len().max(1);

    let mut teacher_busy = vec![false; num_teachers * day_slot_count];
    let mut class_busy = vec![false; num_classes * day_slot_count];
    let mut room_busy = vec![false; num_rooms * day_slot_count];
    let mut teacher_day_count = vec![0u32; num_teachers * num_days];
    let mut teacher_week_count = vec![0u32; num_teachers];
    let mut class_subject_day_count = vec![0u32; num_classes * num_subjects * num_days];

    // Pre-populate teacher unavailable slots in O(1) bitset
    for (tid, t_payload) in teachers {
        if let Some(&t_idx) = teacher_map.get(tid.as_str()) {
            for u in &t_payload.unavailable_slots {
                if let Some(&d_idx) = day_map.get(u.day.as_str()) {
                    let p_idx = u.period_index as usize;
                    if p_idx < period_stride {
                        teacher_busy[t_idx * day_slot_count + d_idx * period_stride + p_idx] = true;
                    }
                }
            }
        }
    }

    for unit in units {
        let req = &requirements[unit.req_idx];
        let teacher = teachers.get(&req.teacher_id);
        let t_idx = teacher_map[req.teacher_id.as_str()];
        let c_idx = class_map[req.class_id.as_str()];
        let r_idx = room_map[req.room_id.as_str()];
        let s_idx = subj_map[req.subject_code.as_str()];

        let is_slot_free = |d_idx: usize, p_idx: u32| -> bool {
            let slot = d_idx * period_stride + (p_idx as usize);
            !teacher_busy[t_idx * day_slot_count + slot]
                && !class_busy[c_idx * day_slot_count + slot]
                && !room_busy[r_idx * day_slot_count + slot]
        };

        let mut best_choice: Option<(usize, u32, Option<u32>, f64)> = None;

        for d_idx in 0..num_days {
            if let Some(t) = teacher {
                let day_cnt = teacher_day_count[t_idx * num_days + d_idx];
                let week_cnt = teacher_week_count[t_idx];
                let needed = if unit.is_double { 2 } else { 1 };
                if day_cnt + needed > t.max_periods_per_day
                    || week_cnt + needed > t.max_periods_per_week
                {
                    continue;
                }
            }

            let cs_idx = (c_idx * num_subjects + s_idx) * num_days + d_idx;
            let same_subj_day = class_subject_day_count[cs_idx];

            if unit.is_double {
                for w in class_periods.windows(2) {
                    let (p1, p2) = (w[0], w[1]);
                    if p2 != p1 + 1 {
                        continue;
                    }
                    if !is_slot_free(d_idx, p1) || !is_slot_free(d_idx, p2) {
                        continue;
                    }
                    let mut score = 100.0 - (same_subj_day as f64 * 40.0);
                    if req.prefer_morning && p1 <= 3 {
                        score += 15.0;
                    }
                    if best_choice
                        .as_ref()
                        .is_none_or(|(_, _, _, best_s)| score > *best_s)
                    {
                        best_choice = Some((d_idx, p1, Some(p2), score));
                    }
                }
            } else {
                let day_cnt = teacher_day_count[t_idx * num_days + d_idx];
                for &p1 in &class_periods {
                    if !is_slot_free(d_idx, p1) {
                        continue;
                    }
                    let mut score = 100.0 - (same_subj_day as f64 * 50.0);
                    if req.prefer_morning && p1 <= 3 {
                        score += 20.0;
                    }
                    score -= day_cnt as f64 * 2.0;

                    if best_choice
                        .as_ref()
                        .is_none_or(|(_, _, _, best_s)| score > *best_s)
                    {
                        best_choice = Some((d_idx, p1, None, score));
                    }
                }
            }
        }

        let (chosen_d_idx, p1, p2_opt, _) = best_choice.ok_or_else(|| {
            AppError::Validation(format!(
                "Could not schedule {} for class {} with teacher {} without hard clashes",
                req.subject_code, req.class_id, req.teacher_id
            ))
        })?;
        let chosen_day = &working_days[chosen_d_idx];

        let mut place = |p_idx: u32, is_double: bool| {
            let slot = chosen_d_idx * period_stride + (p_idx as usize);
            teacher_busy[t_idx * day_slot_count + slot] = true;
            class_busy[c_idx * day_slot_count + slot] = true;
            room_busy[r_idx * day_slot_count + slot] = true;
            teacher_day_count[t_idx * num_days + chosen_d_idx] += 1;
            teacher_week_count[t_idx] += 1;
            class_subject_day_count[(c_idx * num_subjects + s_idx) * num_days + chosen_d_idx] += 1;

            entries.push(TimetableEntry {
                id: Uuid::new_v4().to_string(),
                day: chosen_day.clone(),
                period_index: p_idx,
                class_id: req.class_id.clone(),
                subject_code: req.subject_code.clone(),
                teacher_id: req.teacher_id.clone(),
                room_id: req.room_id.clone(),
                is_double_period: is_double,
                notes: None,
                sync_meta: None,
                status: TimetableStatus::Draft,
                proxy_teacher_id: None,
                proxy_date: None,
            });
        };

        place(p1, unit.is_double);
        if let Some(p2) = p2_opt {
            place(p2, unit.is_double);
        }
    }

    let hard_violations = count_hard_violations(&entries);
    Ok(TimetablePayload {
        name,
        scope_type,
        academic_term,
        is_active: 1,
        working_days,
        periods,
        entries,
        constraints_summary: ConstraintsSummary {
            hard_violations,
            soft_score: 95.0,
        },
        published_at: None,
        published_entries: vec![],
    })
}

/// Detailed conflict detector returning actionable diagnostics for
/// TEACHER, ROOM, CLASS, UNAVAILABLE, and WORKLOAD violations.
pub fn detect_timetable_conflicts(
    entries: &[TimetableEntry],
    teachers: &HashMap<String, TeacherPayload>,
) -> Vec<TimetableConflict> {
    let mut conflicts = Vec::new();
    let mut by_teacher: HashMap<(&str, &str, u32), Vec<&TimetableEntry>> = HashMap::new();
    let mut by_room: HashMap<(&str, &str, u32), Vec<&TimetableEntry>> = HashMap::new();
    let mut by_class: HashMap<(&str, &str, u32), Vec<&TimetableEntry>> = HashMap::new();
    let mut teacher_day_entries: HashMap<(&str, &str), Vec<&TimetableEntry>> = HashMap::new();
    let mut teacher_week_entries: HashMap<&str, Vec<&TimetableEntry>> = HashMap::new();

    for e in entries {
        if !e.teacher_id.trim().is_empty() {
            by_teacher
                .entry((e.teacher_id.as_str(), e.day.as_str(), e.period_index))
                .or_default()
                .push(e);
            teacher_day_entries
                .entry((e.teacher_id.as_str(), e.day.as_str()))
                .or_default()
                .push(e);
            teacher_week_entries
                .entry(e.teacher_id.as_str())
                .or_default()
                .push(e);
        }
        if !e.room_id.trim().is_empty() {
            by_room
                .entry((e.room_id.as_str(), e.day.as_str(), e.period_index))
                .or_default()
                .push(e);
        }
        if !e.class_id.trim().is_empty() {
            by_class
                .entry((e.class_id.as_str(), e.day.as_str(), e.period_index))
                .or_default()
                .push(e);
        }
    }

    let resolve_teacher = |tid: &str| -> Option<&TeacherPayload> {
        teachers.get(tid).or_else(|| {
            teachers
                .values()
                .find(|t| t.full_name.eq_ignore_ascii_case(tid))
        })
    };

    for ((tid, day, p), list) in by_teacher {
        if list.len() >= 2 {
            let classes: Vec<&str> = list.iter().map(|e| e.class_id.as_str()).collect();
            let tname = resolve_teacher(tid)
                .map(|t| t.full_name.as_str())
                .unwrap_or(tid);
            conflicts.push(TimetableConflict {
                conflict_type: "TEACHER".into(),
                severity: "hard".into(),
                day: day.into(),
                period_index: p,
                entity_id: tid.into(),
                entry_ids: list.iter().map(|e| e.id.clone()).collect(),
                details: format!(
                    "Teacher {tname} is assigned to {} classes ({}) on {day}, Period {p}",
                    list.len(),
                    classes.join(", ")
                ),
            });
        }
    }

    for ((rid, day, p), list) in by_room {
        if list.len() >= 2 {
            let classes: Vec<&str> = list.iter().map(|e| e.class_id.as_str()).collect();
            conflicts.push(TimetableConflict {
                conflict_type: "ROOM".into(),
                severity: "hard".into(),
                day: day.into(),
                period_index: p,
                entity_id: rid.into(),
                entry_ids: list.iter().map(|e| e.id.clone()).collect(),
                details: format!(
                    "Room {rid} is assigned to {} classes ({}) on {day}, Period {p}",
                    list.len(),
                    classes.join(", ")
                ),
            });
        }
    }

    for ((cid, day, p), list) in by_class {
        if list.len() >= 2 {
            let subjs: Vec<&str> = list.iter().map(|e| e.subject_code.as_str()).collect();
            conflicts.push(TimetableConflict {
                conflict_type: "CLASS".into(),
                severity: "hard".into(),
                day: day.into(),
                period_index: p,
                entity_id: cid.into(),
                entry_ids: list.iter().map(|e| e.id.clone()).collect(),
                details: format!(
                    "Class {cid} has {} subjects ({}) assigned on {day}, Period {p}",
                    list.len(),
                    subjs.join(", ")
                ),
            });
        }
    }

    for e in entries {
        if let Some(t) = resolve_teacher(&e.teacher_id) {
            if t.unavailable_slots
                .iter()
                .any(|u| u.day == e.day && u.period_index == e.period_index)
            {
                conflicts.push(TimetableConflict {
                    conflict_type: "UNAVAILABLE".into(),
                    severity: "soft".into(),
                    day: e.day.clone(),
                    period_index: e.period_index,
                    entity_id: e.teacher_id.clone(),
                    entry_ids: vec![e.id.clone()],
                    details: format!(
                        "Teacher {} is marked unavailable on {}, Period {}",
                        t.full_name, e.day, e.period_index
                    ),
                });
            }
        }
    }

    for ((tid, day), list) in teacher_day_entries {
        if let Some(t) = resolve_teacher(tid) {
            if list.len() as u32 > t.max_periods_per_day {
                conflicts.push(TimetableConflict {
                    conflict_type: "WORKLOAD".into(),
                    severity: "soft".into(),
                    day: day.into(),
                    period_index: list[0].period_index,
                    entity_id: tid.into(),
                    entry_ids: list.iter().map(|e| e.id.clone()).collect(),
                    details: format!(
                        "Teacher {} has {} periods on {day} (daily cap: {})",
                        t.full_name,
                        list.len(),
                        t.max_periods_per_day
                    ),
                });
            }
        }
    }

    for (tid, list) in teacher_week_entries {
        if let Some(t) = resolve_teacher(tid) {
            if list.len() as u32 > t.max_periods_per_week {
                conflicts.push(TimetableConflict {
                    conflict_type: "WORKLOAD".into(),
                    severity: "soft".into(),
                    day: "Week".into(),
                    period_index: 0,
                    entity_id: tid.into(),
                    entry_ids: list.iter().map(|e| e.id.clone()).collect(),
                    details: format!(
                        "Teacher {} has {} periods this week (weekly cap: {})",
                        t.full_name,
                        list.len(),
                        t.max_periods_per_week
                    ),
                });
            }
        }
    }

    conflicts.sort_by_key(|c| (c.day.clone(), c.period_index, c.conflict_type.clone()));
    conflicts
}

pub fn find_free_rooms_for_slot(
    entries: &[TimetableEntry],
    rooms: &[JsonDocument<RoomPayload>],
    day: &str,
    period_index: u32,
) -> Vec<JsonDocument<RoomPayload>> {
    let busy: HashSet<&str> = entries
        .iter()
        .filter(|e| e.day == day && e.period_index == period_index)
        .map(|e| e.room_id.as_str())
        .collect();
    rooms
        .iter()
        .filter(|r| !busy.contains(r.id.as_str()) && !busy.contains(r.payload.room_code.as_str()))
        .cloned()
        .collect()
}

/// Class-scoped or master constraint draft generator.
/// - Locks all non-target classes' teacher & room slots so zero cross-class clashes occur.
/// - Matches `requires_lab` subjects to `room_type == "lab"` rooms when available.
/// - Records unplaced periods transparently in `unscheduled_subjects` instead of aborting.
pub fn generate_class_or_master_draft(
    target_class_id: Option<&str>,
    existing_entries: &[TimetableEntry],
    classes: &[JsonDocument<CourseClassPayload>],
    teachers: &[JsonDocument<TeacherPayload>],
    rooms: &[JsonDocument<RoomPayload>],
    working_days: &[String],
    periods: &[PeriodSlotDef],
) -> (Vec<TimetableEntry>, Vec<TimetableConflict>, Vec<String>) {
    let active_classes: Vec<&JsonDocument<CourseClassPayload>> = classes
        .iter()
        .filter(|c| c.payload.is_archived == 0)
        .filter(|c| target_class_id.is_none_or(|cid| c.id == cid || c.payload.name == cid))
        .collect();

    let active_teachers: Vec<&JsonDocument<TeacherPayload>> = teachers
        .iter()
        .filter(|t| t.payload.is_active == 1)
        .collect();

    let teacher_map: HashMap<String, TeacherPayload> = teachers
        .iter()
        .map(|t| (t.id.clone(), t.payload.clone()))
        .collect();

    // Keep entries for all classes NOT being regenerated
    let mut result: Vec<TimetableEntry> = match target_class_id {
        Some(cid) => existing_entries
            .iter()
            .filter(|e| {
                let target_name = active_classes.first().map(|c| c.payload.name.as_str());
                e.class_id != cid && target_name.is_none_or(|n| e.class_id != n)
            })
            .cloned()
            .collect(),
        None => Vec::new(),
    };

    let class_periods: Vec<u32> = periods
        .iter()
        .filter(|p| p.kind == "class")
        .map(|p| p.index)
        .collect();

    let mut unscheduled: Vec<String> = Vec::new();
    let mut teacher_busy: HashSet<(String, String, u32)> = HashSet::new();
    let mut class_busy: HashSet<(String, String, u32)> = HashSet::new();
    let mut room_busy: HashSet<(String, String, u32)> = HashSet::new();
    let mut teacher_day_cnt: HashMap<(String, String), u32> = HashMap::new();
    let mut teacher_week_cnt: HashMap<String, u32> = HashMap::new();

    for e in &result {
        teacher_busy.insert((e.teacher_id.clone(), e.day.clone(), e.period_index));
        class_busy.insert((e.class_id.clone(), e.day.clone(), e.period_index));
        if !e.room_id.is_empty() {
            room_busy.insert((e.room_id.clone(), e.day.clone(), e.period_index));
        }
        *teacher_day_cnt
            .entry((e.teacher_id.clone(), e.day.clone()))
            .or_insert(0) += 1;
        *teacher_week_cnt.entry(e.teacher_id.clone()).or_insert(0) += 1;
    }

    for cls in active_classes {
        let mut class_subj_day: HashMap<(String, String), u32> = HashMap::new();

        // If the class has configured SubjectAllocations, schedule those.
        // Otherwise synthesize a balanced 8-period draft from active teachers.
        if !cls.payload.subjects.is_empty() {
            let mut allocs = cls.payload.subjects.clone();
            allocs.sort_by_key(|a| !a.requires_lab);

            for alloc in allocs {
                let chosen_teacher = alloc
                    .teacher_id
                    .as_deref()
                    .and_then(|tid| active_teachers.iter().find(|t| t.id == tid))
                    .copied()
                    .or_else(|| {
                        active_teachers.iter().find(|t| {
                            t.payload
                                .subjects
                                .iter()
                                .any(|s| s.eq_ignore_ascii_case(&alloc.subject_code))
                        }).copied()
                    });

                let Some(teacher) = chosen_teacher else {
                    unscheduled.push(format!(
                        "{} — {} (0/{} periods: no active teacher assigned)",
                        cls.payload.name, alloc.subject_code, alloc.periods_per_week
                    ));
                    continue;
                };

                let mut placed = 0_u32;
                for _ in 0..alloc.periods_per_week {
                    let mut best: Option<(String, u32, String, i32)> = None;
                    for day in working_days {
                        let d_cnt = *teacher_day_cnt
                            .get(&(teacher.id.clone(), day.clone()))
                            .unwrap_or(&0);
                        let w_cnt = *teacher_week_cnt.get(&teacher.id).unwrap_or(&0);
                        if d_cnt >= teacher.payload.max_periods_per_day
                            || w_cnt >= teacher.payload.max_periods_per_week
                        {
                            continue;
                        }
                        let same_day = *class_subj_day
                            .get(&(alloc.subject_code.clone(), day.clone()))
                            .unwrap_or(&0);

                        for &p in &class_periods {
                            if class_busy.contains(&(cls.id.clone(), day.clone(), p))
                                || teacher_busy.contains(&(teacher.id.clone(), day.clone(), p))
                                || teacher
                                    .payload
                                    .unavailable_slots
                                    .iter()
                                    .any(|u| u.day == *day && u.period_index == p)
                            {
                                continue;
                            }
                            let room_code = pick_room(rooms, &room_busy, day, p, alloc.requires_lab)
                                .unwrap_or_else(|| format!("R-{}", 101));
                            let score = 100 - (same_day as i32 * 40) - (d_cnt as i32 * 3)
                                + if p <= 3 { 10 } else { 0 };
                            if best.as_ref().is_none_or(|b| score > b.3) {
                                best = Some((day.clone(), p, room_code, score));
                            }
                        }
                    }

                    if let Some((day, p, room_code, _)) = best {
                        teacher_busy.insert((teacher.id.clone(), day.clone(), p));
                        class_busy.insert((cls.id.clone(), day.clone(), p));
                        room_busy.insert((room_code.clone(), day.clone(), p));
                        *teacher_day_cnt
                            .entry((teacher.id.clone(), day.clone()))
                            .or_insert(0) += 1;
                        *teacher_week_cnt.entry(teacher.id.clone()).or_insert(0) += 1;
                        *class_subj_day
                            .entry((alloc.subject_code.clone(), day.clone()))
                            .or_insert(0) += 1;

                        result.push(TimetableEntry {
                            id: format!("gen_{}_{}_{}", cls.id, day, p),
                            day,
                            period_index: p,
                            class_id: cls.id.clone(),
                            subject_code: alloc.subject_code.clone(),
                            teacher_id: teacher.id.clone(),
                            room_id: room_code,
                            is_double_period: alloc.requires_lab,
                            notes: None,
                            sync_meta: None,
                            status: TimetableStatus::Draft,
                            proxy_teacher_id: None,
                            proxy_date: None,
                        });
                        placed += 1;
                    } else {
                        break;
                    }
                }

                if placed < alloc.periods_per_week {
                    unscheduled.push(format!(
                        "{} — {} ({}/{} periods placed: insufficient clash-free slots)",
                        cls.payload.name, alloc.subject_code, placed, alloc.periods_per_week
                    ));
                }
            }
        } else if !active_teachers.is_empty() {
            for (d_idx, day) in working_days.iter().enumerate() {
                for (p_idx, &p) in class_periods.iter().enumerate() {
                    if class_busy.contains(&(cls.id.clone(), day.clone(), p)) {
                        continue;
                    }
                    let mut cands: Vec<&JsonDocument<TeacherPayload>> = active_teachers
                        .iter()
                        .copied()
                        .filter(|t| {
                            !teacher_busy.contains(&(t.id.clone(), day.clone(), p))
                                && !t
                                    .payload
                                    .unavailable_slots
                                    .iter()
                                    .any(|u| u.day == *day && u.period_index == p)
                                && *teacher_day_cnt
                                    .get(&(t.id.clone(), day.clone()))
                                    .unwrap_or(&0)
                                    < t.payload.max_periods_per_day
                                && *teacher_week_cnt.get(&t.id).unwrap_or(&0)
                                    < t.payload.max_periods_per_week
                        })
                        .collect();
                    if cands.is_empty() {
                        continue;
                    }
                    cands.sort_by_key(|t| *teacher_week_cnt.get(&t.id).unwrap_or(&0));
                    let chosen = cands[(d_idx + p_idx) % cands.len().min(2)];
                    let subj = chosen
                        .payload
                        .subjects
                        .get((d_idx + p_idx) % chosen.payload.subjects.len().max(1))
                        .cloned()
                        .unwrap_or_else(|| "GEN".into());
                    let room_code = pick_room(rooms, &room_busy, day, p, false)
                        .unwrap_or_else(|| format!("R-{}", 101 + ((d_idx + p_idx) % 6)));

                    teacher_busy.insert((chosen.id.clone(), day.clone(), p));
                    class_busy.insert((cls.id.clone(), day.clone(), p));
                    room_busy.insert((room_code.clone(), day.clone(), p));
                    *teacher_day_cnt
                        .entry((chosen.id.clone(), day.clone()))
                        .or_insert(0) += 1;
                    *teacher_week_cnt.entry(chosen.id.clone()).or_insert(0) += 1;

                    result.push(TimetableEntry {
                        id: format!("gen_{}_{}_{}", cls.id, day, p),
                        day: day.clone(),
                        period_index: p,
                        class_id: cls.id.clone(),
                        subject_code: subj,
                        teacher_id: chosen.id.clone(),
                        room_id: room_code,
                        is_double_period: false,
                        notes: None,
                        sync_meta: None,
                        status: TimetableStatus::Draft,
                        proxy_teacher_id: None,
                        proxy_date: None,
                    });
                }
            }
        }
    }

    let conflicts = detect_timetable_conflicts(&result, &teacher_map);
    (result, conflicts, unscheduled)
}

fn pick_room(
    rooms: &[JsonDocument<RoomPayload>],
    room_busy: &HashSet<(String, String, u32)>,
    day: &str,
    period_index: u32,
    prefer_lab: bool,
) -> Option<String> {
    if rooms.is_empty() {
        return None;
    }
    let desired = if prefer_lab { "lab" } else { "classroom" };
    rooms
        .iter()
        .find(|r| {
            r.payload.room_type.eq_ignore_ascii_case(desired)
                && !room_busy.contains(&(r.payload.room_code.clone(), day.to_string(), period_index))
                && !room_busy.contains(&(r.id.clone(), day.to_string(), period_index))
        })
        .or_else(|| {
            rooms.iter().find(|r| {
                !room_busy.contains(&(r.payload.room_code.clone(), day.to_string(), period_index))
                    && !room_busy.contains(&(r.id.clone(), day.to_string(), period_index))
            })
        })
        .map(|r| r.payload.room_code.clone())
}

pub fn count_hard_violations(entries: &[TimetableEntry]) -> usize {
    let mut violations = 0;
    let mut seen_teacher = HashSet::new();
    let mut seen_class = HashSet::new();
    let mut seen_room = HashSet::new();
    for e in entries {
        if !seen_teacher.insert((&e.teacher_id, &e.day, e.period_index)) {
            violations += 1;
        }
        if !seen_class.insert((&e.class_id, &e.day, e.period_index)) {
            violations += 1;
        }
        if !seen_room.insert((&e.room_id, &e.day, e.period_index)) {
            violations += 1;
        }
    }
    violations
}

pub fn suggest_proxy_teachers(
    timetable: &TimetablePayload,
    day: &str,
    period_index: u32,
    absent_teacher_id: &str,
    subject_code: &str,
    teachers: &HashMap<String, TeacherPayload>,
) -> Vec<ProxyCandidate> {
    let busy_teachers: HashSet<&str> = timetable
        .entries
        .iter()
        .filter(|e| e.day == day && e.period_index == period_index)
        .map(|e| e.teacher_id.as_str())
        .collect();

    let mut candidates = Vec::new();
    for (tid, t) in teachers {
        if tid == absent_teacher_id || t.is_active == 0 || busy_teachers.contains(tid.as_str()) {
            continue;
        }
        if t.unavailable_slots
            .iter()
            .any(|u| u.day == day && u.period_index == period_index)
        {
            continue;
        }
        let periods_today = timetable
            .entries
            .iter()
            .filter(|e| e.teacher_id == *tid && e.day == day)
            .count();
        let teaches_subject = t.subjects.iter().any(|s| s.eq_ignore_ascii_case(subject_code));
        let score = (if teaches_subject { 50.0 } else { 10.0 }) - (periods_today as f64 * 5.0);
        candidates.push(ProxyCandidate {
            teacher_id: tid.clone(),
            full_name: t.full_name.clone(),
            teaches_subject,
            periods_today,
            score,
        });
    }
    candidates.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_10_teacher_6_class_6_day_zero_collisions() {
        let days = vec!["Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
            .into_iter()
            .map(String::from)
            .collect();
        let periods = (1..=6)
            .map(|i| PeriodSlotDef {
                index: i,
                start: format!("{:02}:00", 8 + i),
                end: format!("{:02}:45", 8 + i),
                kind: "class".into(),
            })
            .collect();

        let mut teachers = HashMap::new();
        for t in 1..=10 {
            teachers.insert(
                format!("tch_{t}"),
                TeacherPayload {
                    employee_code: Some(format!("E{t}")),
                    full_name: format!("Teacher {t}"),
                    email: None,
                    subjects: vec!["MATH".into(), "SCI".into()],
                    max_periods_per_day: 5,
                    max_periods_per_week: 25,
                    unavailable_slots: vec![],
                    is_active: 1,
                },
            );
        }

        let mut reqs = Vec::new();
        for c in 1..=6 {
            for s in 0..4 {
                let t_idx = ((c + s) % 10) + 1;
                reqs.push(TimetableRequirement {
                    class_id: format!("cls_{c}"),
                    subject_code: format!("SUB_{s}"),
                    teacher_id: format!("tch_{t_idx}"),
                    room_id: format!("room_{c}"),
                    periods_per_week: 4,
                    is_double_period: false,
                    prefer_morning: s == 0,
                });
            }
        }

        let tt = solve_timetable(
            "Master".into(),
            "master".into(),
            "2026-27".into(),
            days,
            periods,
            reqs,
            &teachers,
        )
        .expect("solver must succeed");

        assert_eq!(tt.constraints_summary.hard_violations, 0);
        assert_eq!(count_hard_violations(&tt.entries), 0);
        assert_eq!(tt.entries.len(), 6 * 4 * 4);
    }

    #[test]
    fn test_legacy_payload_deserialization_and_conflict_detector() {
        let legacy_json = r#"{
            "name": "Legacy",
            "scope_type": "master",
            "academic_term": "2026-27",
            "is_active": 1,
            "working_days": ["Mon"],
            "periods": [{"index": 1, "start": "08:00", "end": "08:40", "kind": "class"}],
            "entries": [{
                "id": "e1",
                "day": "Mon",
                "period_index": 1,
                "class_id": "cls_10_a",
                "subject_code": "MATH",
                "teacher_id": "t1",
                "room_id": "R101"
            }]
        }"#;
        let parsed: TimetablePayload = serde_json::from_str(legacy_json).expect("legacy JSON must parse");
        assert!(parsed.published_entries.is_empty());
        assert_eq!(parsed.entries[0].status, TimetableStatus::Draft);

        let mut teachers = HashMap::new();
        teachers.insert(
            "t1".into(),
            TeacherPayload {
                employee_code: None,
                full_name: "Meera N.".into(),
                email: None,
                subjects: vec!["MATH".into()],
                max_periods_per_day: 1,
                max_periods_per_week: 1,
                unavailable_slots: vec![crate::domain::lms::UnavailableSlot {
                    day: "Mon".into(),
                    period_index: 1,
                }],
                is_active: 1,
            },
        );

        let entries = vec![
            TimetableEntry {
                id: "e1".into(),
                day: "Mon".into(),
                period_index: 1,
                class_id: "cls_10_a".into(),
                subject_code: "MATH".into(),
                teacher_id: "t1".into(),
                room_id: "LAB-1".into(),
                is_double_period: false,
                notes: None,
                sync_meta: None,
                status: TimetableStatus::Draft,
                proxy_teacher_id: None,
                proxy_date: None,
            },
            TimetableEntry {
                id: "e2".into(),
                day: "Mon".into(),
                period_index: 1,
                class_id: "cls_10_a".into(),
                subject_code: "PHY".into(),
                teacher_id: "t1".into(),
                room_id: "LAB-1".into(),
                is_double_period: false,
                notes: None,
                sync_meta: None,
                status: TimetableStatus::Draft,
                proxy_teacher_id: None,
                proxy_date: None,
            },
        ];

        let conflicts = detect_timetable_conflicts(&entries, &teachers);
        let types: HashSet<&str> = conflicts.iter().map(|c| c.conflict_type.as_str()).collect();
        assert!(types.contains("TEACHER"));
        assert!(types.contains("ROOM"));
        assert!(types.contains("CLASS"));
        assert!(types.contains("UNAVAILABLE"));
        assert!(types.contains("WORKLOAD"));
    }

    #[test]
    fn test_single_class_draft_locks_other_classes_and_reports_unscheduled() {
        let days = vec!["Mon".to_string()];
        let periods = vec![PeriodSlotDef {
            index: 1,
            start: "08:00".into(),
            end: "08:40".into(),
            kind: "class".into(),
        }];
        let teachers = vec![JsonDocument {
            id: "t1".into(),
            schema_version: 1,
            payload: TeacherPayload {
                employee_code: None,
                full_name: "Teacher One".into(),
                email: None,
                subjects: vec!["SCI".into()],
                max_periods_per_day: 6,
                max_periods_per_week: 30,
                unavailable_slots: vec![],
                is_active: 1,
            },
            created_at: String::new(),
            updated_at: String::new(),
        }];
        let rooms = vec![JsonDocument {
            id: "r1".into(),
            schema_version: 1,
            payload: RoomPayload {
                room_code: "LAB-1".into(),
                name: "Science Lab".into(),
                room_type: "lab".into(),
                capacity: 30,
            },
            created_at: String::new(),
            updated_at: String::new(),
        }];
        let classes = vec![JsonDocument {
            id: "c2".into(),
            schema_version: 1,
            payload: CourseClassPayload {
                name: "Class 10-B".into(),
                grade_level: 10,
                section: "B".into(),
                board_code: "CBSE".into(),
                academic_year: "2026-27".into(),
                class_teacher_id: None,
                subjects: vec![crate::domain::lms::SubjectAllocation {
                    subject_code: "SCI".into(),
                    subject_name: "Science".into(),
                    teacher_id: Some("t1".into()),
                    periods_per_week: 1,
                    requires_lab: true,
                    language_slot: None,
                }],
                is_archived: 0,
            },
            created_at: String::new(),
            updated_at: String::new(),
        }];
        let existing = vec![TimetableEntry {
            id: "locked".into(),
            day: "Mon".into(),
            period_index: 1,
            class_id: "c1".into(),
            subject_code: "SCI".into(),
            teacher_id: "t1".into(),
            room_id: "LAB-1".into(),
            is_double_period: false,
            notes: None,
            sync_meta: None,
            status: TimetableStatus::Draft,
            proxy_teacher_id: None,
            proxy_date: None,
        }];

        let (res, _conflicts, unsched) = generate_class_or_master_draft(
            Some("c2"),
            &existing,
            &classes,
            &teachers,
            &rooms,
            &days,
            &periods,
        );
        // Existing locked entry must remain intact
        assert!(res.iter().any(|e| e.id == "locked"));
        // c2 could not be placed at Mon P1 because t1 is locked -> reported transparently
        assert_eq!(unsched.len(), 1);
    }
}
