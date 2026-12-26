use crate::domain::lms::{CourseClassPayload, RoomPayload, TeacherPayload};
use crate::domain::timetable::{
    ConflictSummary, RoomUtilizationRow, SubjectAllocationRow, TeacherWorkloadRow,
    TimetableConflict, TimetableEntry, TimetablePayload,
};
use crate::engines::timetable_solver::detect_timetable_conflicts;
use crate::storage::repo::JsonDocument;
use std::collections::{BTreeSet, HashMap};

pub fn summarize_conflicts(conflicts: &[TimetableConflict]) -> ConflictSummary {
    let mut s = ConflictSummary {
        total: conflicts.len(),
        ..Default::default()
    };
    for c in conflicts {
        match c.conflict_type.as_str() {
            "TEACHER" => s.teacher_conflicts += 1,
            "ROOM" => s.room_conflicts += 1,
            "CLASS" => s.class_conflicts += 1,
            "UNAVAILABLE" => s.unavailable_conflicts += 1,
            "WORKLOAD" => s.workload_conflicts += 1,
            _ => {}
        }
    }
    s
}

pub fn build_teacher_workload_report(
    entries: &[TimetableEntry],
    teachers: &[JsonDocument<TeacherPayload>],
) -> Vec<TeacherWorkloadRow> {
    let mut rows = Vec::with_capacity(teachers.len());
    for t in teachers {
        let t_entries: Vec<&TimetableEntry> = entries
            .iter()
            .filter(|e| e.teacher_id == t.id || e.teacher_id.eq_ignore_ascii_case(&t.payload.full_name))
            .collect();
        let total = t_entries.len();
        let mut per_day: HashMap<&str, usize> = HashMap::new();
        let mut classes = BTreeSet::new();
        let mut subjects = BTreeSet::new();
        for e in &t_entries {
            *per_day.entry(e.day.as_str()).or_insert(0) += 1;
            classes.insert(e.class_id.clone());
            subjects.insert(e.subject_code.clone());
        }
        let peak_day = per_day.values().copied().max().unwrap_or(0);
        let cap = t.payload.max_periods_per_week.max(1) as f64;
        let util = ((total as f64 / cap) * 1000.0).round() / 10.0;
        rows.push(TeacherWorkloadRow {
            teacher_id: t.id.clone(),
            teacher_name: t.payload.full_name.clone(),
            total_periods: total,
            max_periods_per_day: t.payload.max_periods_per_day,
            max_periods_per_week: t.payload.max_periods_per_week,
            peak_day_periods: peak_day,
            utilization_pct: util,
            classes_taught: classes.into_iter().collect(),
            subjects_taught: subjects.into_iter().collect(),
        });
    }
    rows.sort_by(|a, b| b.total_periods.cmp(&a.total_periods).then_with(|| a.teacher_name.cmp(&b.teacher_name)));
    rows
}

pub fn build_room_utilization_report(
    entries: &[TimetableEntry],
    rooms: &[JsonDocument<RoomPayload>],
    total_weekly_slots: usize,
) -> Vec<RoomUtilizationRow> {
    let denom = total_weekly_slots.max(1) as f64;
    let mut rows = Vec::with_capacity(rooms.len());
    for r in rooms {
        let used = entries
            .iter()
            .filter(|e| e.room_id == r.id || e.room_id.eq_ignore_ascii_case(&r.payload.room_code))
            .count();
        let util = ((used as f64 / denom) * 1000.0).round() / 10.0;
        rows.push(RoomUtilizationRow {
            room_id: r.id.clone(),
            room_code: r.payload.room_code.clone(),
            room_name: r.payload.name.clone(),
            room_type: r.payload.room_type.clone(),
            capacity: r.payload.capacity,
            periods_used: used,
            total_slots: total_weekly_slots,
            utilization_pct: util,
        });
    }
    rows.sort_by(|a, b| b.periods_used.cmp(&a.periods_used).then_with(|| a.room_code.cmp(&b.room_code)));
    rows
}

pub fn build_subject_allocation_report(
    entries: &[TimetableEntry],
    classes: &[JsonDocument<CourseClassPayload>],
) -> Vec<SubjectAllocationRow> {
    let mut rows = Vec::new();
    for c in classes {
        if c.payload.is_archived != 0 {
            continue;
        }
        for s in &c.payload.subjects {
            let scheduled = entries
                .iter()
                .filter(|e| {
                    (e.class_id == c.id || e.class_id.eq_ignore_ascii_case(&c.payload.name))
                        && e.subject_code.eq_ignore_ascii_case(&s.subject_code)
                })
                .count();
            rows.push(SubjectAllocationRow {
                class_id: c.id.clone(),
                class_name: c.payload.name.clone(),
                subject_code: s.subject_code.clone(),
                subject_name: s.subject_name.clone(),
                planned_periods: s.periods_per_week,
                scheduled_periods: scheduled,
                delta: scheduled as i32 - s.periods_per_week as i32,
            });
        }
    }
    rows
}

fn csv_escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

pub fn export_report_csv(
    report_kind: &str,
    timetable: &TimetablePayload,
    entries: &[TimetableEntry],
    classes: &[JsonDocument<CourseClassPayload>],
    teachers: &[JsonDocument<TeacherPayload>],
    rooms: &[JsonDocument<RoomPayload>],
    filter_class_id: Option<&str>,
) -> String {
    let teacher_map: HashMap<String, TeacherPayload> = teachers
        .iter()
        .map(|d| (d.id.clone(), d.payload.clone()))
        .collect();
    let teacher_name = |tid: &str| -> String {
        teacher_map
            .get(tid)
            .map(|t| t.full_name.clone())
            .unwrap_or_else(|| tid.to_string())
    };
    let period_time = |p_idx: u32| {
        timetable
            .periods
            .iter()
            .find(|p| p.index == p_idx)
            .map(|p| format!("{}-{}", p.start, p.end))
            .unwrap_or_default()
    };

    match report_kind {
        "selected_class" => {
            let mut out = String::from("Day,Period,Time,Subject,Teacher,Room\n");
            let cid = filter_class_id.unwrap_or("");
            let mut sorted: Vec<&TimetableEntry> = entries
                .iter()
                .filter(|e| cid.is_empty() || e.class_id == cid)
                .collect();
            sorted.sort_by_key(|e| (e.day.clone(), e.period_index));
            for e in sorted {
                let row = [
                    csv_escape(&e.day),
                    e.period_index.to_string(),
                    csv_escape(&period_time(e.period_index)),
                    csv_escape(&e.subject_code),
                    csv_escape(&teacher_name(&e.teacher_id)),
                    csv_escape(&e.room_id),
                ];
                out.push_str(&row.join(","));
                out.push('\n');
            }
            out
        }
        "all_teachers" => {
            let mut out = String::from(
                "Teacher,Total Periods,Daily Max,Weekly Cap,Utilization %,Classes Taught,Subjects\n",
            );
            for r in build_teacher_workload_report(entries, teachers) {
                let row = [
                    csv_escape(&r.teacher_name),
                    r.total_periods.to_string(),
                    r.max_periods_per_day.to_string(),
                    r.max_periods_per_week.to_string(),
                    format!("{:.1}", r.utilization_pct),
                    csv_escape(&r.classes_taught.join(" / ")),
                    csv_escape(&r.subjects_taught.join(" / ")),
                ];
                out.push_str(&row.join(","));
                out.push('\n');
            }
            out
        }
        "room_utilization" => {
            let class_periods = timetable
                .periods
                .iter()
                .filter(|p| p.kind == "class")
                .count();
            let total_slots = timetable.working_days.len().max(1) * class_periods.max(1);
            let mut out = String::from(
                "Room Code,Name,Type,Capacity,Periods Used,Total Available Slots,Utilization %\n",
            );
            for r in build_room_utilization_report(entries, rooms, total_slots) {
                let row = [
                    csv_escape(&r.room_code),
                    csv_escape(&r.room_name),
                    csv_escape(&r.room_type),
                    r.capacity.to_string(),
                    r.periods_used.to_string(),
                    r.total_slots.to_string(),
                    format!("{:.1}", r.utilization_pct),
                ];
                out.push_str(&row.join(","));
                out.push('\n');
            }
            out
        }
        "subject_allocation" => {
            let mut out = String::from(
                "Class,Subject Code,Subject Name,Planned Periods,Scheduled Periods,Delta\n",
            );
            for r in build_subject_allocation_report(entries, classes) {
                let row = [
                    csv_escape(&r.class_name),
                    csv_escape(&r.subject_code),
                    csv_escape(&r.subject_name),
                    r.planned_periods.to_string(),
                    r.scheduled_periods.to_string(),
                    r.delta.to_string(),
                ];
                out.push_str(&row.join(","));
                out.push('\n');
            }
            out
        }
        "conflicts" => {
            let mut out = String::from("Type,Severity,Day,Period,Entity,Details\n");
            for c in detect_timetable_conflicts(entries, &teacher_map) {
                let row = [
                    csv_escape(&c.conflict_type),
                    csv_escape(&c.severity),
                    csv_escape(&c.day),
                    c.period_index.to_string(),
                    csv_escape(&c.entity_id),
                    csv_escape(&c.details),
                ];
                out.push_str(&row.join(","));
                out.push('\n');
            }
            out
        }
        _ => {
            // "all_classes"
            let mut out = String::from("Class,Day,Period,Time,Subject,Teacher,Room,Status\n");
            let mut sorted: Vec<&TimetableEntry> = entries.iter().collect();
            sorted.sort_by_key(|e| (e.class_id.clone(), e.day.clone(), e.period_index));
            for e in sorted {
                let status = format!("{:?}", e.status).to_lowercase();
                let row = [
                    csv_escape(&e.class_id),
                    csv_escape(&e.day),
                    e.period_index.to_string(),
                    csv_escape(&period_time(e.period_index)),
                    csv_escape(&e.subject_code),
                    csv_escape(&teacher_name(&e.teacher_id)),
                    csv_escape(&e.room_id),
                    status,
                ];
                out.push_str(&row.join(","));
                out.push('\n');
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::lms::SubjectAllocation;
    use crate::domain::timetable::{ConstraintsSummary, PeriodSlotDef, TimetableStatus};

    #[test]
    fn test_reports_and_csv_escaping() {
        let teachers = vec![JsonDocument {
            id: "t1".into(),
            schema_version: 1,
            payload: TeacherPayload {
                employee_code: Some("E1".into()),
                full_name: "Meera, N.".into(),
                email: None,
                subjects: vec!["MATH".into()],
                max_periods_per_day: 6,
                max_periods_per_week: 20,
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
                room_code: "R101".into(),
                name: "Room 101".into(),
                room_type: "classroom".into(),
                capacity: 40,
            },
            created_at: String::new(),
            updated_at: String::new(),
        }];
        let classes = vec![JsonDocument {
            id: "c1".into(),
            schema_version: 1,
            payload: CourseClassPayload {
                name: "Class 10-A".into(),
                grade_level: 10,
                section: "A".into(),
                board_code: "CBSE".into(),
                academic_year: "2026-27".into(),
                class_teacher_id: None,
                subjects: vec![SubjectAllocation {
                    subject_code: "MATH".into(),
                    subject_name: "Mathematics".into(),
                    teacher_id: Some("t1".into()),
                    periods_per_week: 4,
                    requires_lab: false,
                    language_slot: None,
                }],
                is_archived: 0,
            },
            created_at: String::new(),
            updated_at: String::new(),
        }];
        let entries = vec![TimetableEntry {
            id: "e1".into(),
            day: "Mon".into(),
            period_index: 1,
            class_id: "c1".into(),
            subject_code: "MATH".into(),
            teacher_id: "t1".into(),
            room_id: "r1".into(),
            is_double_period: false,
            notes: None,
            sync_meta: None,
            status: TimetableStatus::Published,
            proxy_teacher_id: None,
            proxy_date: None,
        }];
        let tt = TimetablePayload {
            name: "Master".into(),
            scope_type: "master".into(),
            academic_term: "2026-27".into(),
            is_active: 1,
            working_days: vec!["Mon".into()],
            periods: vec![PeriodSlotDef {
                index: 1,
                start: "08:00".into(),
                end: "08:40".into(),
                kind: "class".into(),
            }],
            entries: entries.clone(),
            constraints_summary: ConstraintsSummary::default(),
            published_at: None,
            published_entries: vec![],
        };

        let wl = build_teacher_workload_report(&entries, &teachers);
        assert_eq!(wl[0].total_periods, 1);
        assert_eq!(wl[0].utilization_pct, 5.0);

        let ru = build_room_utilization_report(&entries, &rooms, 10);
        assert_eq!(ru[0].utilization_pct, 10.0);

        let sa = build_subject_allocation_report(&entries, &classes);
        assert_eq!(sa[0].delta, -3);

        let csv = export_report_csv("all_teachers", &tt, &entries, &classes, &teachers, &rooms, None);
        assert!(csv.contains("\"Meera, N.\""));
    }
}
