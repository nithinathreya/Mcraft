use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceRecordPayload {
    pub class_id: String,
    pub date: String,
    pub session_slot: String,
    pub source_type: String, // 'photo_ocr' | 'manual'
    #[serde(default)]
    pub source_photo_relpath: Option<String>,
    pub taken_by_teacher_id: String,
    #[serde(default)]
    pub subject_code: Option<String>,
    #[serde(default)]
    pub period_no: Option<u8>,
    #[serde(default)]
    pub remarks: Option<String>,
    pub summary: AttendanceSummary,
    pub entries: Vec<AttendanceEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceSummary {
    pub total_students: usize,
    pub present: usize,
    pub absent: usize,
    pub late: usize,
    pub excused: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceEntry {
    pub student_id: String,
    pub roll_no: String,
    pub student_name: String,
    pub status: String, // 'present' | 'absent' | 'late' | 'excused'
    #[serde(default)]
    pub raw_ocr_token: String,
    #[serde(default = "default_confidence")]
    pub confidence: f64,
    #[serde(default)]
    pub manually_overridden: bool,
    #[serde(default)]
    pub remarks: Option<String>,
}

fn default_confidence() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LowAttendanceAlert {
    pub student_id: String,
    pub roll_no: String,
    pub full_name: String,
    pub total_sessions: usize,
    pub attended_sessions: usize,
    pub attendance_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendancePolicy {
    #[serde(default = "default_min_pct")]
    pub min_required_pct: f64,
    #[serde(default = "default_condonation_floor")]
    pub condonation_floor_pct: f64,
    #[serde(default = "default_late_policy")]
    pub late_policy: String, // "count_present" | "half_day" | "n_lates_one_absent"
    #[serde(default = "default_lates_per_absent")]
    pub lates_per_absent: u32,
    #[serde(default = "default_true")]
    pub excused_counts_as_present: bool,
    #[serde(default = "default_streak_days")]
    pub consecutive_absent_alert_days: u32,
    #[serde(default = "default_academic_year")]
    pub academic_year: String,
}

fn default_min_pct() -> f64 {
    75.0
}
fn default_condonation_floor() -> f64 {
    60.0
}
fn default_late_policy() -> String {
    "count_present".to_string()
}
fn default_lates_per_absent() -> u32 {
    3
}
fn default_true() -> bool {
    true
}
fn default_streak_days() -> u32 {
    3
}
fn default_academic_year() -> String {
    "2026-2027".to_string()
}

impl Default for AttendancePolicy {
    fn default() -> Self {
        Self {
            min_required_pct: default_min_pct(),
            condonation_floor_pct: default_condonation_floor(),
            late_policy: default_late_policy(),
            lates_per_absent: default_lates_per_absent(),
            excused_counts_as_present: default_true(),
            consecutive_absent_alert_days: default_streak_days(),
            academic_year: default_academic_year(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceHolidayPayload {
    pub date: String, // YYYY-MM-DD
    pub name: String,
    #[serde(default = "default_holiday_kind")]
    pub kind: String, // "gazetted_holiday" | "restricted_holiday" | "public_holiday" | "school_event" | "exam_prep" | "vacation"
    #[serde(default = "default_academic_year")]
    pub academic_year: String,
    #[serde(default)]
    pub region_code: Option<String>, // e.g. "KA", "MH", "DL", "CENTRAL"
    #[serde(default)]
    pub holiday_scope: Option<String>, // "central" | "state" | "school"
    #[serde(default)]
    pub source: Option<String>, // "india_calendar_api" | "manual" | "offline_fallback"
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub is_optional: bool, // true for restricted_holiday
    #[serde(default)]
    pub end_date: Option<String>, // optional inclusive end date for multi-day vacations
}

fn default_holiday_kind() -> String {
    "public_holiday".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FacultyAttendanceEntry {
    pub teacher_id: String,
    pub teacher_name: String,
    #[serde(default)]
    pub department: String,
    pub status: String, // "present" | "absent" | "casual_leave" | "medical_leave" | "on_duty" | "half_day"
    #[serde(default)]
    pub check_in_time: Option<String>,
    #[serde(default)]
    pub check_out_time: Option<String>,
    #[serde(default)]
    pub remarks: Option<String>,
    #[serde(default)]
    pub proxy_assigned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FacultyAttendancePayload {
    pub date: String,
    pub recorded_by: String,
    pub entries: Vec<FacultyAttendanceEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FacultyAttendanceSummaryRow {
    pub teacher_id: String,
    pub teacher_name: String,
    pub department: String,
    pub total_days: usize,
    pub present: usize,
    pub absent: usize,
    pub casual_leave: usize,
    pub medical_leave: usize,
    pub on_duty: usize,
    pub half_day: usize,
    pub attendance_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectAttendanceBreakdown {
    pub subject_code: String,
    pub total_sessions: usize,
    pub attended_sessions: usize,
    pub attendance_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarDayStatus {
    pub date: String,
    pub status: String, // "present" | "absent" | "late" | "excused" | "holiday" | "mixed"
    pub sessions_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentAttendanceReport {
    pub student_id: String,
    pub roll_no: String,
    pub full_name: String,
    pub class_id: String,
    pub total_sessions: usize,
    pub present: usize,
    pub absent: usize,
    pub late: usize,
    pub excused: usize,
    pub raw_pct: f64,
    pub effective_pct: f64,
    pub approved_condonation_days: usize,
    pub eligibility_status: String, // "eligible" | "condonation_needed" | "detained_risk"
    pub sessions_needed_for_target: usize,
    pub safe_absences_remaining: usize,
    pub current_absent_streak: usize,
    pub subject_breakdown: Vec<SubjectAttendanceBreakdown>,
    pub calendar_days: Vec<CalendarDayStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassAttendanceSummaryRow {
    pub student_id: String,
    pub roll_no: String,
    pub full_name: String,
    pub total_sessions: usize,
    pub present: usize,
    pub absent: usize,
    pub late: usize,
    pub excused: usize,
    pub raw_pct: f64,
    pub effective_pct: f64,
    pub eligibility_status: String,
    pub current_absent_streak: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassAttendanceSummary {
    pub class_id: String,
    pub from_date: String,
    pub to_date: String,
    pub subject_code: Option<String>,
    pub total_sessions: usize,
    pub average_attendance_pct: f64,
    pub holiday_count: usize,
    pub rows: Vec<ClassAttendanceSummaryRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsecutiveAbsentAlert {
    pub student_id: String,
    pub roll_no: String,
    pub full_name: String,
    pub class_id: String,
    pub streak_days: usize,
    pub last_absent_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminAttendanceOverview {
    pub date: String,
    pub total_classes: usize,
    pub classes_marked_today: usize,
    pub total_students: usize,
    pub students_present_today: usize,
    pub student_attendance_pct_today: f64,
    pub total_faculty: usize,
    pub faculty_present_today: usize,
    pub faculty_absent_ids: Vec<String>,
    pub low_attendance_student_count: usize,
    pub consecutive_absent_alerts: Vec<ConsecutiveAbsentAlert>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkRosterImportResult {
    pub imported: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}
