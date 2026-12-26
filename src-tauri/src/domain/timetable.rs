use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TimetableStatus {
    #[default]
    Draft,
    Published,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimetablePayload {
    pub name: String,
    pub scope_type: String, // 'master' | 'teacher' | 'class' | 'exam' | 'proxy'
    pub academic_term: String,
    pub is_active: i32,
    pub working_days: Vec<String>,
    pub periods: Vec<PeriodSlotDef>,
    /// Working draft entries
    pub entries: Vec<TimetableEntry>,
    #[serde(default)]
    pub constraints_summary: ConstraintsSummary,
    /// Additive Draft -> Validate -> Publish fields
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub published_entries: Vec<TimetableEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeriodSlotDef {
    pub index: u32,
    pub start: String,
    pub end: String,
    pub kind: String, // 'class' | 'break' | 'assembly'
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimetableEntry {
    pub id: String,
    pub day: String,
    pub period_index: u32,
    pub class_id: String,
    pub subject_code: String,
    pub teacher_id: String,
    pub room_id: String,
    #[serde(default)]
    pub is_double_period: bool,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub sync_meta: Option<SyncMeta>,
    #[serde(default)]
    pub status: TimetableStatus,
    #[serde(default)]
    pub proxy_teacher_id: Option<String>,
    #[serde(default)]
    pub proxy_date: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncMeta {
    pub google_event_id: Option<String>,
    pub caldav_uid: Option<String>,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConstraintsSummary {
    pub hard_violations: usize,
    pub soft_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimetableRequirement {
    pub class_id: String,
    pub subject_code: String,
    pub teacher_id: String,
    pub room_id: String,
    pub periods_per_week: u32,
    #[serde(default)]
    pub is_double_period: bool,
    #[serde(default)]
    pub prefer_morning: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyCandidate {
    pub teacher_id: String,
    pub full_name: String,
    pub teaches_subject: bool,
    pub periods_today: usize,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimetableConflict {
    pub conflict_type: String, // "TEACHER" | "ROOM" | "CLASS" | "UNAVAILABLE" | "WORKLOAD"
    pub severity: String,      // "hard" | "soft"
    pub day: String,
    pub period_index: u32,
    pub entity_id: String,
    pub entry_ids: Vec<String>,
    pub details: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct GenerationReport {
    pub timetable: crate::storage::repo::JsonDocument<TimetablePayload>,
    pub scheduled_count: usize,
    pub conflicts: Vec<TimetableConflict>,
    pub unscheduled_subjects: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeacherWorkloadRow {
    pub teacher_id: String,
    pub teacher_name: String,
    pub total_periods: usize,
    pub max_periods_per_day: u32,
    pub max_periods_per_week: u32,
    pub peak_day_periods: usize,
    pub utilization_pct: f64,
    pub classes_taught: Vec<String>,
    pub subjects_taught: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomUtilizationRow {
    pub room_id: String,
    pub room_code: String,
    pub room_name: String,
    pub room_type: String,
    pub capacity: u32,
    pub periods_used: usize,
    pub total_slots: usize,
    pub utilization_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectAllocationRow {
    pub class_id: String,
    pub class_name: String,
    pub subject_code: String,
    pub subject_name: String,
    pub planned_periods: u32,
    pub scheduled_periods: usize,
    pub delta: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ConflictSummary {
    pub total: usize,
    pub teacher_conflicts: usize,
    pub room_conflicts: usize,
    pub class_conflicts: usize,
    pub unavailable_conflicts: usize,
    pub workload_conflicts: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimetableAnalyticsBundle {
    pub status: String,
    pub total_entries: usize,
    pub total_weekly_slots: usize,
    pub teacher_workload: Vec<TeacherWorkloadRow>,
    pub room_utilization: Vec<RoomUtilizationRow>,
    pub subject_allocation: Vec<SubjectAllocationRow>,
    pub conflict_summary: ConflictSummary,
    pub conflicts: Vec<TimetableConflict>,
}
