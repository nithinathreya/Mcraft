use crate::domain::timetable::TimetablePayload;
use icalendar::{Calendar, Component, Event, EventLike};

fn map_day_to_ical(day: &str) -> &'static str {
    match day.to_lowercase().as_str() {
        "mon" | "monday" => "MO",
        "tue" | "tuesday" => "TU",
        "wed" | "wednesday" => "WE",
        "thu" | "thursday" => "TH",
        "fri" | "friday" => "FR",
        "sat" | "saturday" => "SA",
        "sun" | "sunday" => "SU",
        _ => "MO",
    }
}

/// Generate a standards-compliant RFC 5545 `.ics` calendar string for Apple Calendar / Google Calendar import.
pub fn generate_timetable_ics(
    timetable: &TimetablePayload,
    filter_teacher_id: Option<&str>,
    term_start_yyyymmdd: &str,
) -> String {
    generate_timetable_ics_filtered(timetable, filter_teacher_id, None, None, term_start_yyyymmdd)
}

pub fn generate_timetable_ics_filtered(
    timetable: &TimetablePayload,
    filter_teacher_id: Option<&str>,
    filter_class_id: Option<&str>,
    status: Option<&str>,
    term_start_yyyymmdd: &str,
) -> String {
    let mut cal = Calendar::new();
    cal.name(&timetable.name);

    let source_entries = match status {
        Some("published") if !timetable.published_entries.is_empty() => &timetable.published_entries,
        _ => &timetable.entries,
    };

    for entry in source_entries {
        if let Some(tid) = filter_teacher_id {
            if entry.teacher_id != tid {
                continue;
            }
        }
        if let Some(cid) = filter_class_id {
            if !cid.is_empty() && cid != "All" && entry.class_id != cid {
                continue;
            }
        }
        let period = timetable
            .periods
            .iter()
            .find(|p| p.index == entry.period_index);
        let (start_hhmm, end_hhmm) = period
            .map(|p| (p.start.replace(':', ""), p.end.replace(':', "")))
            .unwrap_or_else(|| ("0900".to_string(), "0945".to_string()));

        let dtstart = format!("{term_start_yyyymmdd}T{start_hhmm}00");
        let dtend = format!("{term_start_yyyymmdd}T{end_hhmm}00");
        let byday = map_day_to_ical(&entry.day);

        let mut ev = Event::new();
        ev.uid(&entry.id);
        ev.summary(&format!("{} — {} ({})", entry.subject_code, entry.class_id, entry.room_id));
        ev.description(&format!(
            "MCraft Timetable: {} | Teacher: {} | Room: {}",
            timetable.name, entry.teacher_id, entry.room_id
        ));
        ev.location(&entry.room_id);
        ev.add_property("DTSTART;TZID=Asia/Kolkata", &dtstart);
        ev.add_property("DTEND;TZID=Asia/Kolkata", &dtend);
        ev.add_property("RRULE", format!("FREQ=WEEKLY;BYDAY={byday}"));

        cal.push(ev);
    }

    cal.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::timetable::{ConstraintsSummary, PeriodSlotDef, TimetableEntry};

    #[test]
    fn test_ics_rfc5545_output() {
        let tt = TimetablePayload {
            name: "Term 1".into(),
            scope_type: "master".into(),
            academic_term: "2026-27".into(),
            is_active: 1,
            working_days: vec!["Mon".into()],
            periods: vec![PeriodSlotDef {
                index: 1,
                start: "08:30".into(),
                end: "09:15".into(),
                kind: "class".into(),
            }],
            entries: vec![TimetableEntry {
                id: "ev_1".into(),
                day: "Mon".into(),
                period_index: 1,
                class_id: "cls_10_a".into(),
                subject_code: "MATH".into(),
                teacher_id: "tch_001".into(),
                room_id: "room_204".into(),
                is_double_period: false,
                notes: None,
                sync_meta: None,
                status: Default::default(),
                proxy_teacher_id: None,
                proxy_date: None,
            }],
            constraints_summary: ConstraintsSummary::default(),
            published_at: None,
            published_entries: vec![],
        };
        let ics = generate_timetable_ics(&tt, Some("tch_001"), "20261216");
        assert!(ics.contains("BEGIN:VCALENDAR"));
        assert!(ics.contains("BEGIN:VEVENT"));
        assert!(ics.contains("RRULE:FREQ=WEEKLY;BYDAY=MO"));
        assert!(ics.contains("DTSTART;TZID=Asia/Kolkata:20261216T083000"));
        assert!(ics.contains("END:VCALENDAR"));
    }
}
