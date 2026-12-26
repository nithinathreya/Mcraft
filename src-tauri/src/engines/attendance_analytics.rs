use crate::domain::attendance::{
    AttendanceHolidayPayload, AttendancePolicy, AttendanceRecordPayload, CalendarDayStatus,
    ClassAttendanceSummary, ClassAttendanceSummaryRow, ConsecutiveAbsentAlert,
    FacultyAttendancePayload, FacultyAttendanceSummaryRow, StudentAttendanceReport,
    SubjectAttendanceBreakdown,
};
use crate::domain::lms::StudentPayload;
use crate::domain::lms_v2::AttendanceCondonationPayload;
use crate::error::AppError;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use std::collections::{BTreeMap, HashMap, HashSet};

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Computes effective attended count under the configured late & excused policy.
pub fn compute_effective_attended(
    present: usize,
    late: usize,
    excused: usize,
    policy: &AttendancePolicy,
) -> f64 {
    let excused_bonus = if policy.excused_counts_as_present {
        excused as f64
    } else {
        0.0
    };
    let late_credit = match policy.late_policy.as_str() {
        "half_day" => late as f64 * 0.5,
        "n_lates_one_absent" => {
            let n = policy.lates_per_absent.max(1) as usize;
            let penalty = late / n;
            (late as f64 - penalty as f64).max(0.0)
        }
        _ => late as f64, // "count_present"
    };
    present as f64 + late_credit + excused_bonus
}

/// Solves exact consecutive Present sessions needed to reach `target_pct`.
pub fn sessions_needed_for_target(attended: f64, total: usize, target_pct: f64) -> usize {
    if total == 0 || target_pct >= 100.0 {
        return 0;
    }
    let current = 100.0 * attended / (total as f64);
    if current >= target_pct {
        return 0;
    }
    let numer = target_pct * (total as f64) - 100.0 * attended;
    let denom = 100.0 - target_pct;
    (numer / denom).ceil().max(0.0) as usize
}

/// Solves how many upcoming sessions can be missed while staying >= `target_pct`.
pub fn safe_absences_remaining(attended: f64, total: usize, target_pct: f64) -> usize {
    if total == 0 || target_pct <= 0.0 {
        return 0;
    }
    let current = 100.0 * attended / (total as f64);
    if current < target_pct {
        return 0;
    }
    let max_total = (100.0 * attended / target_pct).floor();
    (max_total - total as f64).max(0.0) as usize
}

pub fn eligibility_for_pct(pct: f64, policy: &AttendancePolicy) -> &'static str {
    if pct + 1e-9 >= policy.min_required_pct {
        "eligible"
    } else if pct + 1e-9 >= policy.condonation_floor_pct {
        "condonation_needed"
    } else {
        "detained_risk"
    }
}

/// Returns `(current_trailing_absent_streak, last_absent_date)`.
pub fn trailing_absent_streak(chronological: &[(String, String)]) -> (usize, Option<String>) {
    let mut streak = 0usize;
    let mut last_absent: Option<String> = None;
    for (date, status) in chronological.iter().rev() {
        if status == "absent" {
            if last_absent.is_none() {
                last_absent = Some(date.clone());
            }
            streak += 1;
        } else {
            break;
        }
    }
    (streak, last_absent)
}

/// Approximates approved condonation uplift in sessions from approved condonation records.
pub fn approved_condonation_sessions(
    condonations: &[AttendanceCondonationPayload],
    student_id: &str,
    academic_year: &str,
) -> usize {
    let approved_count = condonations
        .iter()
        .filter(|c| {
            c.student_id == student_id
                && c.academic_year == academic_year
                && c.approval_status.eq_ignore_ascii_case("approved")
        })
        .count();
    // Each approved condonation certificate grants up to 15% uplift cap (computed cleanly at caller or 5 sessions default)
    approved_count * 5
}

#[allow(clippy::too_many_arguments)]
pub fn build_class_summary(
    class_id: &str,
    from_date: &str,
    to_date: &str,
    subject_code: Option<&str>,
    records: &[AttendanceRecordPayload],
    roster: &[(String, StudentPayload)],
    holidays: &[AttendanceHolidayPayload],
    condonations: &[AttendanceCondonationPayload],
    policy: &AttendancePolicy,
) -> ClassAttendanceSummary {
    let holiday_dates: HashSet<&str> = holidays.iter().map(|h| h.date.as_str()).collect();
    let holiday_count = holidays
        .iter()
        .filter(|h| h.date.as_str() >= from_date && h.date.as_str() <= to_date)
        .count();

    let mut filtered: Vec<&AttendanceRecordPayload> = records
        .iter()
        .filter(|r| {
            r.class_id == class_id
                && r.date.as_str() >= from_date
                && r.date.as_str() <= to_date
                && !holiday_dates.contains(r.date.as_str())
                && match subject_code {
                    Some(sc) if !sc.is_empty() => r.subject_code.as_deref() == Some(sc),
                    _ => true,
                }
        })
        .collect();
    filtered.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.session_slot.cmp(&b.session_slot)));

    let mut rows = Vec::with_capacity(roster.len());
    let mut sum_pct = 0.0_f64;

    for (sid, stu) in roster {
        let mut present = 0usize;
        let mut absent = 0usize;
        let mut late = 0usize;
        let mut excused = 0usize;
        let mut chrono: Vec<(String, String)> = Vec::new();

        for rec in &filtered {
            if let Some(entry) = rec.entries.iter().find(|e| e.student_id == *sid) {
                match entry.status.as_str() {
                    "present" => present += 1,
                    "absent" => absent += 1,
                    "late" => late += 1,
                    "excused" => excused += 1,
                    _ => {}
                }
                chrono.push((rec.date.clone(), entry.status.clone()));
            }
        }
        let total = present + absent + late + excused;
        let raw_attended = (present + late + excused) as f64;
        let raw_pct = if total > 0 {
            round2(100.0 * raw_attended / total as f64)
        } else {
            100.0
        };
        let eff_attended = compute_effective_attended(present, late, excused, policy)
            + approved_condonation_sessions(condonations, sid, &policy.academic_year) as f64;
        let effective_pct = if total > 0 {
            round2((100.0 * eff_attended / total as f64).min(100.0))
        } else {
            100.0
        };
        let (streak, _) = trailing_absent_streak(&chrono);
        let eligibility = eligibility_for_pct(effective_pct, policy).to_string();
        sum_pct += effective_pct;

        rows.push(ClassAttendanceSummaryRow {
            student_id: sid.clone(),
            roll_no: stu.roll_no.clone(),
            full_name: stu.full_name.clone(),
            total_sessions: total,
            present,
            absent,
            late,
            excused,
            raw_pct,
            effective_pct,
            eligibility_status: eligibility,
            current_absent_streak: streak,
        });
    }

    let avg = if rows.is_empty() {
        0.0
    } else {
        round2(sum_pct / rows.len() as f64)
    };

    ClassAttendanceSummary {
        class_id: class_id.to_string(),
        from_date: from_date.to_string(),
        to_date: to_date.to_string(),
        subject_code: subject_code.map(|s| s.to_string()),
        total_sessions: filtered.len(),
        average_attendance_pct: avg,
        holiday_count,
        rows,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_student_report(
    class_id: &str,
    student_id: &str,
    student: &StudentPayload,
    from_date: Option<&str>,
    to_date: Option<&str>,
    records: &[AttendanceRecordPayload],
    holidays: &[AttendanceHolidayPayload],
    condonations: &[AttendanceCondonationPayload],
    policy: &AttendancePolicy,
) -> StudentAttendanceReport {
    let holiday_map: HashMap<&str, &AttendanceHolidayPayload> =
        holidays.iter().map(|h| (h.date.as_str(), h)).collect();

    let mut filtered: Vec<&AttendanceRecordPayload> = records
        .iter()
        .filter(|r| {
            r.class_id == class_id
                && from_date.is_none_or(|f| r.date.as_str() >= f)
                && to_date.is_none_or(|t| r.date.as_str() <= t)
                && !holiday_map.contains_key(r.date.as_str())
        })
        .collect();
    filtered.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.session_slot.cmp(&b.session_slot)));

    let mut present = 0usize;
    let mut absent = 0usize;
    let mut late = 0usize;
    let mut excused = 0usize;
    let mut chrono: Vec<(String, String)> = Vec::new();
    let mut subj_map: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut day_statuses: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for rec in &filtered {
        if let Some(entry) = rec.entries.iter().find(|e| e.student_id == student_id) {
            let attended_this = matches!(entry.status.as_str(), "present" | "late")
                || (entry.status == "excused" && policy.excused_counts_as_present);
            match entry.status.as_str() {
                "present" => present += 1,
                "absent" => absent += 1,
                "late" => late += 1,
                "excused" => excused += 1,
                _ => {}
            }
            chrono.push((rec.date.clone(), entry.status.clone()));
            let sc = rec
                .subject_code
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "GENERAL".to_string());
            let pair = subj_map.entry(sc).or_insert((0, 0));
            pair.0 += 1;
            if attended_this {
                pair.1 += 1;
            }
            day_statuses
                .entry(rec.date.clone())
                .or_default()
                .push(entry.status.clone());
        }
    }

    let total = present + absent + late + excused;
    let raw_pct = if total > 0 {
        round2(100.0 * (present + late + excused) as f64 / total as f64)
    } else {
        100.0
    };
    let cond_days = approved_condonation_sessions(condonations, student_id, &policy.academic_year);
    let eff_attended = (compute_effective_attended(present, late, excused, policy) + cond_days as f64)
        .min(total as f64);
    let effective_pct = if total > 0 {
        round2(100.0 * eff_attended / total as f64)
    } else {
        100.0
    };
    let (streak, _) = trailing_absent_streak(&chrono);

    let subject_breakdown = subj_map
        .into_iter()
        .map(|(sc, (t, a))| SubjectAttendanceBreakdown {
            subject_code: sc,
            total_sessions: t,
            attended_sessions: a,
            attendance_pct: if t > 0 { round2(100.0 * a as f64 / t as f64) } else { 0.0 },
        })
        .collect();

    let mut calendar_days: Vec<CalendarDayStatus> = day_statuses
        .into_iter()
        .map(|(date, statuses)| {
            let first = statuses.first().cloned().unwrap_or_default();
            let uniform = statuses.iter().all(|s| s == &first);
            CalendarDayStatus {
                date,
                status: if uniform { first } else { "mixed".to_string() },
                sessions_count: statuses.len(),
            }
        })
        .collect();
    for h in holidays {
        if from_date.is_none_or(|f| h.date.as_str() >= f)
            && to_date.is_none_or(|t| h.date.as_str() <= t)
            && !calendar_days.iter().any(|d| d.date == h.date)
        {
            calendar_days.push(CalendarDayStatus {
                date: h.date.clone(),
                status: "holiday".to_string(),
                sessions_count: 0,
            });
        }
    }
    calendar_days.sort_by(|a, b| a.date.cmp(&b.date));

    StudentAttendanceReport {
        student_id: student_id.to_string(),
        roll_no: student.roll_no.clone(),
        full_name: student.full_name.clone(),
        class_id: class_id.to_string(),
        total_sessions: total,
        present,
        absent,
        late,
        excused,
        raw_pct,
        effective_pct,
        approved_condonation_days: cond_days,
        eligibility_status: eligibility_for_pct(effective_pct, policy).to_string(),
        sessions_needed_for_target: sessions_needed_for_target(
            eff_attended,
            total,
            policy.min_required_pct,
        ),
        safe_absences_remaining: safe_absences_remaining(
            eff_attended,
            total,
            policy.min_required_pct,
        ),
        current_absent_streak: streak,
        subject_breakdown,
        calendar_days,
    }
}

pub fn detect_consecutive_absent_alerts(
    records: &[AttendanceRecordPayload],
    students: &[(String, StudentPayload)],
    min_streak_days: usize,
) -> Vec<ConsecutiveAbsentAlert> {
    let mut by_class: HashMap<&str, Vec<&AttendanceRecordPayload>> = HashMap::new();
    for r in records {
        by_class.entry(r.class_id.as_str()).or_default().push(r);
    }
    for list in by_class.values_mut() {
        list.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.session_slot.cmp(&b.session_slot)));
    }
    let mut alerts = Vec::new();
    for (sid, stu) in students {
        let Some(recs) = by_class.get(stu.class_id.as_str()) else {
            continue;
        };
        let mut chrono = Vec::new();
        for r in recs {
            if let Some(e) = r.entries.iter().find(|x| x.student_id == *sid) {
                chrono.push((r.date.clone(), e.status.clone()));
            }
        }
        let (streak, last) = trailing_absent_streak(&chrono);
        if streak >= min_streak_days {
            alerts.push(ConsecutiveAbsentAlert {
                student_id: sid.clone(),
                roll_no: stu.roll_no.clone(),
                full_name: stu.full_name.clone(),
                class_id: stu.class_id.clone(),
                streak_days: streak,
                last_absent_date: last.unwrap_or_default(),
            });
        }
    }
    alerts.sort_by_key(|a| std::cmp::Reverse(a.streak_days));
    alerts
}

pub fn build_faculty_summary(
    from_date: &str,
    to_date: &str,
    records: &[FacultyAttendancePayload],
) -> Vec<FacultyAttendanceSummaryRow> {
    let mut map: BTreeMap<String, FacultyAttendanceSummaryRow> = BTreeMap::new();
    for rec in records {
        if rec.date.as_str() < from_date || rec.date.as_str() > to_date {
            continue;
        }
        for e in &rec.entries {
            let row = map
                .entry(e.teacher_id.clone())
                .or_insert_with(|| FacultyAttendanceSummaryRow {
                    teacher_id: e.teacher_id.clone(),
                    teacher_name: e.teacher_name.clone(),
                    department: e.department.clone(),
                    total_days: 0,
                    present: 0,
                    absent: 0,
                    casual_leave: 0,
                    medical_leave: 0,
                    on_duty: 0,
                    half_day: 0,
                    attendance_pct: 100.0,
                });
            row.total_days += 1;
            match e.status.as_str() {
                "present" => row.present += 1,
                "absent" => row.absent += 1,
                "casual_leave" => row.casual_leave += 1,
                "medical_leave" => row.medical_leave += 1,
                "on_duty" => row.on_duty += 1,
                "half_day" => row.half_day += 1,
                _ => {}
            }
        }
    }
    for row in map.values_mut() {
        let eff = row.present as f64 + row.on_duty as f64 + row.half_day as f64 * 0.5;
        row.attendance_pct = if row.total_days > 0 {
            round2(100.0 * eff / row.total_days as f64)
        } else {
            100.0
        };
    }
    map.into_values().collect()
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Generates a monthly muster-roll CSV matrix (rows = students, columns = dates).
pub fn export_attendance_register_csv(
    month_yyyy_mm: &str,
    records: &[AttendanceRecordPayload],
    roster: &[(String, StudentPayload)],
    policy: &AttendancePolicy,
) -> String {
    let mut dates: Vec<String> = records
        .iter()
        .filter(|r| r.date.starts_with(month_yyyy_mm))
        .map(|r| r.date.clone())
        .collect();
    dates.sort();
    dates.dedup();

    let mut out = String::from("Roll No,Student Name");
    for d in &dates {
        out.push(',');
        out.push_str(d);
    }
    out.push_str(",Present,Absent,Late,Excused,Total,Effective %,Status\n");

    for (sid, stu) in roster {
        out.push_str(&csv_escape(&stu.roll_no));
        out.push(',');
        out.push_str(&csv_escape(&stu.full_name));

        let mut p = 0usize;
        let mut a = 0usize;
        let mut l = 0usize;
        let mut ex = 0usize;

        for d in &dates {
            let status_code = records
                .iter()
                .find(|r| &r.date == d)
                .and_then(|r| r.entries.iter().find(|e| e.student_id == *sid))
                .map(|e| match e.status.as_str() {
                    "present" => {
                        p += 1;
                        "P"
                    }
                    "absent" => {
                        a += 1;
                        "A"
                    }
                    "late" => {
                        l += 1;
                        "L"
                    }
                    "excused" => {
                        ex += 1;
                        "E"
                    }
                    _ => "-",
                })
                .unwrap_or("-");
            out.push(',');
            out.push_str(status_code);
        }
        let total = p + a + l + ex;
        let eff = if total > 0 {
            round2(100.0 * compute_effective_attended(p, l, ex, policy) / total as f64)
        } else {
            100.0
        };
        let status = eligibility_for_pct(eff, policy);
        out.push_str(&format!(",{p},{a},{l},{ex},{total},{eff:.2},{status}\n"));
    }
    out
}

/// Generates a formal printable Parent Low-Attendance Notice PDF via `lopdf`.
pub fn export_attendance_notice_pdf(
    school_title: &str,
    class_name: &str,
    report: &StudentAttendanceReport,
    policy: &AttendancePolicy,
) -> Result<Vec<u8>, AppError> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });

    let lines = vec![
        school_title.to_string(),
        "OFFICIAL LOW-ATTENDANCE NOTICE".to_string(),
        "------------------------------------------------------------".to_string(),
        format!("Academic Year: {}", policy.academic_year),
        format!("Class: {}", class_name),
        format!("Student Name: {} (Roll No: {})", report.full_name, report.roll_no),
        "".to_string(),
        format!("Total Sessions Recorded: {}", report.total_sessions),
        format!(
            "Present: {}   Absent: {}   Late: {}   Excused: {}",
            report.present, report.absent, report.late, report.excused
        ),
        format!("Raw Attendance: {:.2}%", report.raw_pct),
        format!("Effective Attendance (with Policy/Condonation): {:.2}%", report.effective_pct),
        format!("Minimum Required (Board Policy): {:.1}%", policy.min_required_pct),
        format!("Eligibility Status: {}", report.eligibility_status.to_uppercase()),
        "".to_string(),
        if report.sessions_needed_for_target > 0 {
            format!(
                "Action Required: Attend next {} consecutive sessions to reach {:.1}%.",
                report.sessions_needed_for_target, policy.min_required_pct
            )
        } else {
            format!(
                "Status: Currently meets requirement (Buffer: {} sessions).",
                report.safe_absences_remaining
            )
        },
        "".to_string(),
        "Class Teacher Signature: __________________    Principal Signature: __________________".to_string(),
    ];

    let mut ops = vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec!["F1".into(), 12.into()]),
        Operation::new("Td", vec![50.into(), 780.into()]),
    ];
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            ops.push(Operation::new("Td", vec![0.into(), (-22).into()]));
        }
        ops.push(Operation::new(
            "Tj",
            vec![Object::string_literal(line.as_bytes().to_vec())],
        ));
    }
    ops.push(Operation::new("ET", vec![]));

    let content_bytes = Content { operations: ops }
        .encode()
        .map_err(|e| AppError::ExternalTool(format!("PDF encode error: {e}")))?;
    let content_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        "Contents" => content_id,
        "Resources" => dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        },
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)
        .map_err(|e| AppError::ExternalTool(format!("PDF save error: {e}")))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_late_policies_and_boundaries() {
        let mut policy = AttendancePolicy::default();
        assert_eq!(eligibility_for_pct(74.99, &policy), "condonation_needed");
        assert_eq!(eligibility_for_pct(75.0, &policy), "eligible");
        assert_eq!(eligibility_for_pct(59.9, &policy), "detained_risk");

        policy.late_policy = "n_lates_one_absent".to_string();
        policy.lates_per_absent = 3;
        // 7 present + 3 late -> 1 absent penalty => 9.0 attended
        assert_eq!(compute_effective_attended(7, 3, 0, &policy), 9.0);

        policy.late_policy = "half_day".to_string();
        assert_eq!(compute_effective_attended(8, 2, 0, &policy), 9.0);
    }

    #[test]
    fn test_recovery_and_safe_absences_predictor() {
        // 7 attended out of 10 (70%) -> need 2 consecutive presents to reach 75% (9/12)
        assert_eq!(sessions_needed_for_target(7.0, 10, 75.0), 2);
        // 8 attended out of 10 (80%) -> already eligible, can miss 0 to keep >= 75% (8/11 = 72.7%)
        assert_eq!(safe_absences_remaining(8.0, 10, 75.0), 0);
        // 9 attended out of 10 (90%) -> can miss 2 sessions (9/12 = 75%)
        assert_eq!(safe_absences_remaining(9.0, 10, 75.0), 2);
    }

    #[test]
    fn test_consecutive_absent_streak_and_pdf_export() {
        let chrono = vec![
            ("2026-12-01".into(), "present".into()),
            ("2026-12-02".into(), "absent".into()),
            ("2026-12-03".into(), "absent".into()),
            ("2026-12-04".into(), "absent".into()),
        ];
        let (streak, last) = trailing_absent_streak(&chrono);
        assert_eq!(streak, 3);
        assert_eq!(last.as_deref(), Some("2026-12-04"));

        let report = StudentAttendanceReport {
            student_id: "s1".into(),
            roll_no: "01".into(),
            full_name: "Aarav Sharma".into(),
            class_id: "cls_10_a".into(),
            total_sessions: 10,
            present: 7,
            absent: 3,
            late: 0,
            excused: 0,
            raw_pct: 70.0,
            effective_pct: 70.0,
            approved_condonation_days: 0,
            eligibility_status: "condonation_needed".into(),
            sessions_needed_for_target: 2,
            safe_absences_remaining: 0,
            current_absent_streak: 3,
            subject_breakdown: vec![],
            calendar_days: vec![],
        };
        let pdf = export_attendance_notice_pdf("MCraft Demo School", "Class 10-A", &report, &AttendancePolicy::default())
            .expect("pdf generated");
        assert!(pdf.starts_with(b"%PDF-"));
    }
}
