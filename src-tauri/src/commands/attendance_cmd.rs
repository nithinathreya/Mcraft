use crate::domain::attendance::{
    AdminAttendanceOverview, AttendanceEntry, AttendanceHolidayPayload, AttendancePolicy,
    AttendanceRecordPayload, AttendanceSummary, BulkRosterImportResult, ClassAttendanceSummary,
    FacultyAttendanceEntry, FacultyAttendancePayload, FacultyAttendanceSummaryRow,
    LowAttendanceAlert, StudentAttendanceReport,
};
use crate::domain::lms::{CourseClassPayload, StudentPayload, TeacherPayload};
use crate::domain::lms_v2::AttendanceCondonationPayload;
use crate::engines::attendance_analytics::{
    build_class_summary, build_faculty_summary, build_student_report,
    detect_consecutive_absent_alerts, export_attendance_notice_pdf as build_notice_pdf,
    export_attendance_register_csv,
};
use crate::engines::attendance_ocr::parse_attendance_words;
use crate::engines::ocr_pipeline::{preprocess_image_for_ocr, run_tesseract_tsv};
use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::security::sanitize::{safe_vault_join, validate_image_bytes};
use crate::state::AppState;
use crate::storage::repo::{delete_by_id, get_json, list_json, upsert_json, JsonDocument, Table};
use chrono::Utc;
use serde_json::json;
use tauri::State;
use uuid::Uuid;

const POLICY_KEY: &str = "attendance_policy_v1";

fn load_policy_inner(pool: &crate::storage::db::DbPool) -> AttendancePolicy {
    let Ok(conn) = pool.get() else {
        return AttendancePolicy::default();
    };
    let raw: Result<String, _> = conn.query_row(
        "SELECT payload FROM app_settings WHERE key = ?1",
        rusqlite::params![POLICY_KEY],
        |r| r.get(0),
    );
    raw.ok()
        .and_then(|s| serde_json::from_str::<AttendancePolicy>(&s).ok())
        .unwrap_or_default()
}

pub(crate) fn scan_attendance_photo_lan_core(state: &AppState, class_id: String, image_bytes: Vec<u8>, languages: Vec<String>) -> Result<Vec<AttendanceEntry>, AppError> {
    let ext = validate_image_bytes(&image_bytes)?;
    let tmp_dir = std::env::temp_dir().join(format!("mcraft_att_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&tmp_dir)?;
    let raw_path = tmp_dir.join(format!("raw.{ext}"));
    let prep_path = tmp_dir.join("prep.png");
    std::fs::write(&raw_path, &image_bytes)?;

    preprocess_image_for_ocr(&raw_path, &prep_path)?;
    let words = run_tesseract_tsv(&prep_path, &languages)?;
    let _ = std::fs::remove_dir_all(&tmp_dir);

    state.with_pool(|pool| {
        let all_students: Vec<JsonDocument<StudentPayload>> = list_json(pool, Table::Students)?;
        let roster: Vec<(String, StudentPayload)> = all_students
            .into_iter()
            .filter(|s| s.payload.class_id == class_id)
            .map(|s| (s.id, s.payload))
            .collect();
        Ok(parse_attendance_words(&words, &roster))
    })
}

#[tauri::command]
pub fn scan_attendance_photo(
    state: State<'_, AppState>,
    class_id: String,
    image_bytes: Vec<u8>,
    languages: Vec<String>,
) -> Result<Vec<AttendanceEntry>, AppError> {
    crate::commands::attendance_cmd::scan_attendance_photo_lan_core(&state, class_id, image_bytes, languages)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn commit_attendance_record(
    state: State<'_, AppState>,
    class_id: String,
    date: String,
    session_slot: String,
    source_type: String,
    taken_by_teacher_id: String,
    entries: Vec<AttendanceEntry>,
    photo_bytes: Option<Vec<u8>>,
    subject_code: Option<String>,
    period_no: Option<u8>,
    remarks: Option<String>,
) -> Result<JsonDocument<AttendanceRecordPayload>, AppError> {
    let source_photo_relpath = if let Some(bytes) = photo_bytes {
        let ext = validate_image_bytes(&bytes)?;
        let rel = format!("vault/attendance/{}/{}_{}.{}", class_id, date, session_slot, ext);
        let dest = safe_vault_join(&state.vault_root, &rel)?;
        std::fs::write(dest, bytes)?;
        Some(rel)
    } else {
        None
    };

    let summary = AttendanceSummary {
        total_students: entries.len(),
        present: entries.iter().filter(|e| e.status == "present").count(),
        absent: entries.iter().filter(|e| e.status == "absent").count(),
        late: entries.iter().filter(|e| e.status == "late").count(),
        excused: entries.iter().filter(|e| e.status == "excused").count(),
    };

    let payload = AttendanceRecordPayload {
        class_id: class_id.clone(),
        date: date.clone(),
        session_slot: session_slot.clone(),
        source_type,
        source_photo_relpath,
        taken_by_teacher_id: taken_by_teacher_id.clone(),
        subject_code,
        period_no,
        remarks,
        summary,
        entries,
    };

    let doc_id = format!("att_{}_{}_{}", class_id, date, session_slot);
    state.with_pool(|pool| {
        upsert_json(pool, Table::AttendanceRecords, &doc_id, 1, &payload)?;
        record_audit_event(
            pool,
            "attendance_committed",
            &taken_by_teacher_id,
            &doc_id,
            json!({"class_id": class_id, "date": date}),
        )?;
        get_json(pool, Table::AttendanceRecords, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Attendance record not found".into()))
    })
}

#[tauri::command]
pub fn get_class_attendance_ledger(
    state: State<'_, AppState>,
    class_id: String,
) -> Result<Vec<JsonDocument<AttendanceRecordPayload>>, AppError> {
    state.with_pool(|pool| {
        let all: Vec<JsonDocument<AttendanceRecordPayload>> =
            list_json(pool, Table::AttendanceRecords)?;
        Ok(all
            .into_iter()
            .filter(|r| r.payload.class_id == class_id)
            .collect())
    })
}

#[tauri::command]
pub fn get_low_attendance_alerts(
    state: State<'_, AppState>,
    class_id: String,
    threshold_pct: Option<f64>,
) -> Result<Vec<LowAttendanceAlert>, AppError> {
    state.with_pool(|pool| {
        let policy = load_policy_inner(pool);
        let threshold = threshold_pct.unwrap_or(policy.min_required_pct);
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT
                json_extract(e.value, '$.student_id') AS student_id,
                COALESCE(s.roll_no, ''),
                COALESCE(s.full_name, 'Unknown'),
                COUNT(*) AS total_sessions,
                SUM(CASE WHEN json_extract(e.value, '$.status') IN ('present', 'late') THEN 1 ELSE 0 END) AS attended_sessions,
                ROUND(100.0 * SUM(CASE WHEN json_extract(e.value, '$.status') IN ('present', 'late') THEN 1 ELSE 0 END) / COUNT(*), 2) AS attendance_pct
             FROM attendance_records ar,
                  json_each(ar.payload, '$.entries') AS e
             LEFT JOIN students s ON s.id = json_extract(e.value, '$.student_id')
             WHERE ar.class_id = ?1
             GROUP BY student_id
             HAVING attendance_pct < ?2
             ORDER BY attendance_pct ASC",
        )?;
        let rows = stmt.query_map(rusqlite::params![class_id, threshold], |r| {
            Ok(LowAttendanceAlert {
                student_id: r.get(0)?,
                roll_no: r.get(1)?,
                full_name: r.get(2)?,
                total_sessions: r.get::<_, i64>(3)? as usize,
                attended_sessions: r.get::<_, i64>(4)? as usize,
                attendance_pct: r.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

#[tauri::command]
pub fn get_attendance_policy(state: State<'_, AppState>) -> Result<AttendancePolicy, AppError> {
    state.with_pool(|pool| Ok(load_policy_inner(pool)))
}

pub(crate) fn save_attendance_policy_lan_core(state: &AppState, policy: AttendancePolicy) -> Result<AttendancePolicy, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let json_str = serde_json::to_string(&policy)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO app_settings (key, schema_version, payload, updated_at)
             VALUES (?1, 1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
            rusqlite::params![POLICY_KEY, json_str, now],
        )?;
        Ok(policy)
    })
}

#[tauri::command]
pub fn save_attendance_policy(
    state: State<'_, AppState>,
    policy: AttendancePolicy,
) -> Result<AttendancePolicy, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageAttendancePolicy,)?;
    crate::commands::attendance_cmd::save_attendance_policy_lan_core(&state, policy)
}

#[tauri::command]
pub fn list_attendance_holidays(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<AttendanceHolidayPayload>>, AppError> {
    state.with_pool(|pool| {
        let mut items: Vec<JsonDocument<AttendanceHolidayPayload>> =
            list_json(pool, Table::AttendanceHolidays)?;
        items.sort_by(|a, b| a.payload.date.cmp(&b.payload.date));
        Ok(items)
    })
}

pub(crate) fn upsert_attendance_holiday_lan_core(state: &AppState, id: Option<String>, payload: AttendanceHolidayPayload) -> Result<JsonDocument<AttendanceHolidayPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| format!("hol_{}", payload.date));
    state.with_pool(|pool| {
        upsert_json(pool, Table::AttendanceHolidays, &doc_id, 1, &payload)?;
        get_json(pool, Table::AttendanceHolidays, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Holiday not found".into()))
    })
}

#[tauri::command]
pub fn upsert_attendance_holiday(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: AttendanceHolidayPayload,
) -> Result<JsonDocument<AttendanceHolidayPayload>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageCalendarEvents,)?;
    crate::commands::attendance_cmd::upsert_attendance_holiday_lan_core(&state, id, payload)
}

pub(crate) fn delete_attendance_holiday_lan_core(state: &AppState, id: String) -> Result<(), AppError> {
    state.with_pool(|pool| {
        let _ = delete_by_id(pool, Table::AttendanceHolidays, &id)?;
        Ok(())
    })
}

#[tauri::command]
pub fn delete_attendance_holiday(state: State<'_, AppState>, id: String) -> Result<(), AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageCalendarEvents,)?;
    crate::commands::attendance_cmd::delete_attendance_holiday_lan_core(&state, id)
}

pub(crate) fn get_admin_attendance_overview_lan_core(state: &AppState, date: String) -> Result<AdminAttendanceOverview, AppError> {
    state.with_pool(|pool| {
        let policy = load_policy_inner(pool);
        let classes: Vec<JsonDocument<CourseClassPayload>> =
            list_json(pool, Table::CoursesClasses)?;
        let students: Vec<JsonDocument<StudentPayload>> = list_json(pool, Table::Students)?;
        let teachers: Vec<JsonDocument<TeacherPayload>> = list_json(pool, Table::Teachers)?;
        let records: Vec<JsonDocument<AttendanceRecordPayload>> =
            list_json(pool, Table::AttendanceRecords)?;
        let faculty_docs: Vec<JsonDocument<FacultyAttendancePayload>> =
            list_json(pool, Table::FacultyAttendance)?;

        let rec_payloads: Vec<AttendanceRecordPayload> =
            records.into_iter().map(|d| d.payload).collect();
        let today_recs: Vec<&AttendanceRecordPayload> =
            rec_payloads.iter().filter(|r| r.date == date).collect();
        let mut marked_classes: std::collections::HashSet<&str> = std::collections::HashSet::new();
        let mut students_present_today = 0usize;
        let mut students_marked_today = 0usize;
        for r in today_recs {
            marked_classes.insert(r.class_id.as_str());
            students_present_today += r.summary.present + r.summary.late;
            students_marked_today += r.summary.total_students;
        }
        let student_pct_today = if students_marked_today > 0 {
            ((students_present_today as f64 / students_marked_today as f64) * 10000.0).round() / 100.0
        } else {
            0.0
        };

        let faculty_today = faculty_docs.into_iter().find(|f| f.payload.date == date);
        let (faculty_present_today, faculty_absent_ids) = if let Some(fd) = faculty_today {
            let p = fd
                .payload
                .entries
                .iter()
                .filter(|e| matches!(e.status.as_str(), "present" | "on_duty" | "half_day"))
                .count();
            let absent: Vec<String> = fd
                .payload
                .entries
                .iter()
                .filter(|e| matches!(e.status.as_str(), "absent" | "casual_leave" | "medical_leave"))
                .map(|e| e.teacher_id.clone())
                .collect();
            (p, absent)
        } else {
            (0, Vec::new())
        };

        let stu_pairs: Vec<(String, StudentPayload)> =
            students.into_iter().map(|s| (s.id, s.payload)).collect();
        let streak_alerts = detect_consecutive_absent_alerts(
            &rec_payloads,
            &stu_pairs,
            policy.consecutive_absent_alert_days.max(1) as usize,
        );

        let low_count = {
            let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
            let mut stmt = conn.prepare(
                "SELECT COUNT(*) FROM (
                    SELECT json_extract(e.value, '$.student_id') AS sid,
                           100.0 * SUM(CASE WHEN json_extract(e.value, '$.status') IN ('present', 'late') THEN 1 ELSE 0 END) / COUNT(*) AS pct
                    FROM attendance_records ar, json_each(ar.payload, '$.entries') AS e
                    GROUP BY sid
                    HAVING pct < ?1
                )",
            )?;
            stmt.query_row(rusqlite::params![policy.min_required_pct], |r| r.get::<_, i64>(0))
                .unwrap_or(0) as usize
        };

        Ok(AdminAttendanceOverview {
            date,
            total_classes: classes.len(),
            classes_marked_today: marked_classes.len(),
            total_students: stu_pairs.len(),
            students_present_today,
            student_attendance_pct_today: student_pct_today,
            total_faculty: teachers.len(),
            faculty_present_today,
            faculty_absent_ids,
            low_attendance_student_count: low_count,
            consecutive_absent_alerts: streak_alerts,
        })
    })
}

#[tauri::command]
pub fn get_admin_attendance_overview(
    state: State<'_, AppState>,
    date: String,
) -> Result<AdminAttendanceOverview, AppError> {
    crate::commands::attendance_cmd::get_admin_attendance_overview_lan_core(&state, date)
}

#[tauri::command]
pub fn get_class_attendance_summary(
    state: State<'_, AppState>,
    class_id: String,
    from_date: String,
    to_date: String,
    subject_code: Option<String>,
) -> Result<ClassAttendanceSummary, AppError> {
    state.with_pool(|pool| {
        let policy = load_policy_inner(pool);
        let records: Vec<AttendanceRecordPayload> =
            list_json::<AttendanceRecordPayload>(pool, Table::AttendanceRecords)?
                .into_iter()
                .map(|d| d.payload)
                .collect();
        let roster: Vec<(String, StudentPayload)> =
            list_json::<StudentPayload>(pool, Table::Students)?
                .into_iter()
                .filter(|s| s.payload.class_id == class_id)
                .map(|s| (s.id, s.payload))
                .collect();
        let holidays: Vec<AttendanceHolidayPayload> =
            list_json::<AttendanceHolidayPayload>(pool, Table::AttendanceHolidays)?
                .into_iter()
                .map(|d| d.payload)
                .collect();
        let condonations: Vec<AttendanceCondonationPayload> =
            list_json::<AttendanceCondonationPayload>(pool, Table::AttendanceCondonations)?
                .into_iter()
                .filter(|c| c.payload.class_id == class_id)
                .map(|d| d.payload)
                .collect();

        Ok(build_class_summary(
            &class_id,
            &from_date,
            &to_date,
            subject_code.as_deref(),
            &records,
            &roster,
            &holidays,
            &condonations,
            &policy,
        ))
    })
}

pub(crate) fn get_student_attendance_report_lan_core(state: &AppState, class_id: String, student_id: String, from_date: Option<String>, to_date: Option<String>) -> Result<StudentAttendanceReport, AppError> {
    state.with_pool(|pool| {
        let policy = load_policy_inner(pool);
        let student: JsonDocument<StudentPayload> =
            get_json(pool, Table::Students, &student_id)?
                .ok_or_else(|| AppError::NotFound("Student not found".into()))?;
        let records: Vec<AttendanceRecordPayload> =
            list_json::<AttendanceRecordPayload>(pool, Table::AttendanceRecords)?
                .into_iter()
                .map(|d| d.payload)
                .collect();
        let holidays: Vec<AttendanceHolidayPayload> =
            list_json::<AttendanceHolidayPayload>(pool, Table::AttendanceHolidays)?
                .into_iter()
                .map(|d| d.payload)
                .collect();
        let condonations: Vec<AttendanceCondonationPayload> =
            list_json::<AttendanceCondonationPayload>(pool, Table::AttendanceCondonations)?
                .into_iter()
                .filter(|c| c.payload.class_id == class_id && c.payload.student_id == student_id)
                .map(|d| d.payload)
                .collect();

        Ok(build_student_report(
            &class_id,
            &student_id,
            &student.payload,
            from_date.as_deref(),
            to_date.as_deref(),
            &records,
            &holidays,
            &condonations,
            &policy,
        ))
    })
}

#[tauri::command]
pub fn get_student_attendance_report(
    state: State<'_, AppState>,
    class_id: String,
    student_id: String,
    from_date: Option<String>,
    to_date: Option<String>,
) -> Result<StudentAttendanceReport, AppError> {
    crate::commands::attendance_cmd::get_student_attendance_report_lan_core(&state, class_id, student_id, from_date, to_date)
}

#[tauri::command]
pub fn commit_faculty_attendance(
    state: State<'_, AppState>,
    date: String,
    recorded_by: String,
    entries: Vec<FacultyAttendanceEntry>,
) -> Result<JsonDocument<FacultyAttendancePayload>, AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::ManageFacultyAttendance,
    )?;
    let doc_id = format!("f_att_{date}");
    let payload = FacultyAttendancePayload {
        date: date.clone(),
        recorded_by: recorded_by.clone(),
        entries,
    };
    state.with_pool(|pool| {
        upsert_json(pool, Table::FacultyAttendance, &doc_id, 1, &payload)?;
        record_audit_event(
            pool,
            "faculty_attendance_committed",
            &recorded_by,
            &doc_id,
            json!({ "date": date }),
        )?;
        get_json(pool, Table::FacultyAttendance, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Faculty attendance not found".into()))
    })
}

#[tauri::command]
pub fn get_faculty_attendance_by_date(
    state: State<'_, AppState>,
    date: String,
) -> Result<FacultyAttendancePayload, AppError> {
    crate::security::rbac::require_permission(
        &state,
        crate::security::rbac::Permission::ManageFacultyAttendance,
    )?;
    let doc_id = format!("f_att_{date}");
    state.with_pool(|pool| {
        if let Some(doc) = get_json::<FacultyAttendancePayload>(pool, Table::FacultyAttendance, &doc_id)? {
            return Ok(doc.payload);
        }
        let teachers: Vec<JsonDocument<TeacherPayload>> = list_json(pool, Table::Teachers)?;
        let entries = teachers
            .into_iter()
            .filter(|t| t.payload.is_active != 0)
            .map(|t| FacultyAttendanceEntry {
                teacher_id: t.id,
                teacher_name: t.payload.full_name,
                department: t.payload.subjects.first().cloned().unwrap_or_else(|| "General".into()),
                status: "present".into(),
                check_in_time: Some("08:45".into()),
                check_out_time: None,
                remarks: None,
                proxy_assigned: false,
            })
            .collect();
        Ok(FacultyAttendancePayload {
            date,
            recorded_by: "admin".into(),
            entries,
        })
    })
}

pub(crate) fn get_faculty_attendance_summary_lan_core(state: &AppState, from_date: String, to_date: String) -> Result<Vec<FacultyAttendanceSummaryRow>, AppError> {
    state.with_pool(|pool| {
        let records: Vec<FacultyAttendancePayload> =
            list_json::<FacultyAttendancePayload>(pool, Table::FacultyAttendance)?
                .into_iter()
                .map(|d| d.payload)
                .collect();
        Ok(build_faculty_summary(&from_date, &to_date, &records))
    })
}

#[tauri::command]
pub fn get_faculty_attendance_summary(
    state: State<'_, AppState>,
    from_date: String,
    to_date: String,
) -> Result<Vec<FacultyAttendanceSummaryRow>, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageFacultyAttendance,)?;
    crate::commands::attendance_cmd::get_faculty_attendance_summary_lan_core(&state, from_date, to_date)
}

pub(crate) fn bulk_import_class_roster_csv_lan_core(state: &AppState, class_id: String, csv_text: String) -> Result<BulkRosterImportResult, AppError> {
    let mut imported = 0usize;
    let mut skipped = 0usize;
    let mut errors = Vec::new();

    state.with_pool(|pool| {
        for (idx, raw_line) in csv_text.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let cols: Vec<&str> = line.split(',').map(|s| s.trim().trim_matches('"')).collect();
            if idx == 0 && cols.first().is_some_and(|h| h.to_lowercase().contains("roll")) {
                continue;
            }
            if cols.len() < 2 || cols[0].is_empty() || cols[1].is_empty() {
                skipped += 1;
                errors.push(format!("Line {}: expected roll_no, full_name", idx + 1));
                continue;
            }
            let doc_id = format!("stu_{}_{}", class_id, cols[0].replace(' ', "_"));
            let payload = StudentPayload {
                class_id: class_id.clone(),
                roll_no: cols[0].to_string(),
                full_name: cols[1].to_string(),
                admission_no: None,
                guardian_name: cols.get(2).filter(|s| !s.is_empty()).map(|s| s.to_string()),
                guardian_contact: cols.get(3).filter(|s| !s.is_empty()).map(|s| s.to_string()),
                indian_meta: None,
            };
            upsert_json(pool, Table::Students, &doc_id, 1, &payload)?;
            imported += 1;
        }
        Ok(BulkRosterImportResult {
            imported,
            skipped,
            errors,
        })
    })
}

#[tauri::command]
pub fn bulk_import_class_roster_csv(
    state: State<'_, AppState>,
    class_id: String,
    csv_text: String,
) -> Result<BulkRosterImportResult, AppError> {
    crate::security::rbac::require_permission(&state, crate::security::rbac::Permission::ManageAttendancePolicy,)?;
    crate::commands::attendance_cmd::bulk_import_class_roster_csv_lan_core(&state, class_id, csv_text)
}

#[tauri::command]
pub fn export_attendance_muster_csv(
    state: State<'_, AppState>,
    class_id: String,
    month_yyyy_mm: String,
) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let policy = load_policy_inner(pool);
        let records: Vec<AttendanceRecordPayload> =
            list_json::<AttendanceRecordPayload>(pool, Table::AttendanceRecords)?
                .into_iter()
                .filter(|r| r.payload.class_id == class_id)
                .map(|d| d.payload)
                .collect();
        let roster: Vec<(String, StudentPayload)> =
            list_json::<StudentPayload>(pool, Table::Students)?
                .into_iter()
                .filter(|s| s.payload.class_id == class_id)
                .map(|s| (s.id, s.payload))
                .collect();
        Ok(export_attendance_register_csv(&month_yyyy_mm, &records, &roster, &policy))
    })
}

#[tauri::command]
pub fn export_attendance_notice_pdf(
    state: State<'_, AppState>,
    class_id: String,
    student_id: String,
    school_title: Option<String>,
) -> Result<Vec<u8>, AppError> {
    state.with_pool(|pool| {
        let policy = load_policy_inner(pool);
        let student: JsonDocument<StudentPayload> =
            get_json(pool, Table::Students, &student_id)?
                .ok_or_else(|| AppError::NotFound("Student not found".into()))?;
        let class_name = get_json::<CourseClassPayload>(pool, Table::CoursesClasses, &class_id)?
            .map(|c| c.payload.name)
            .unwrap_or_else(|| class_id.clone());
        let records: Vec<AttendanceRecordPayload> =
            list_json::<AttendanceRecordPayload>(pool, Table::AttendanceRecords)?
                .into_iter()
                .map(|d| d.payload)
                .collect();
        let holidays: Vec<AttendanceHolidayPayload> =
            list_json::<AttendanceHolidayPayload>(pool, Table::AttendanceHolidays)?
                .into_iter()
                .map(|d| d.payload)
                .collect();
        let condonations: Vec<AttendanceCondonationPayload> =
            list_json::<AttendanceCondonationPayload>(pool, Table::AttendanceCondonations)?
                .into_iter()
                .filter(|c| c.payload.class_id == class_id && c.payload.student_id == student_id)
                .map(|d| d.payload)
                .collect();

        let report = build_student_report(
            &class_id,
            &student_id,
            &student.payload,
            None,
            None,
            &records,
            &holidays,
            &condonations,
            &policy,
        );
        build_notice_pdf(
            school_title.as_deref().unwrap_or("MCraft School"),
            &class_name,
            &report,
            &policy,
        )
    })
}
