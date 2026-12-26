use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// NEP 2020 5+3+3+4 Stage Helper
pub fn infer_nep_stage(grade_level: i32) -> &'static str {
    match grade_level {
        ..=2 => "foundational",
        3..=5 => "preparatory",
        6..=8 => "middle",
        _ => "secondary",
    }
}

/// CBSE 9-Point Grade Scale Helper (A1..E)
pub fn compute_cbse_9pt_grade(percentage: f64) -> &'static str {
    if percentage >= 91.0 {
        "A1"
    } else if percentage >= 81.0 {
        "A2"
    } else if percentage >= 71.0 {
        "B1"
    } else if percentage >= 61.0 {
        "B2"
    } else if percentage >= 51.0 {
        "C1"
    } else if percentage >= 41.0 {
        "C2"
    } else if percentage >= 33.0 {
        "D"
    } else {
        "E"
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IndianStudentMeta {
    pub apaar_id: Option<String>,
    pub udise_pen: Option<String>,
    pub board_loc_reg_no: Option<String>,
    pub mother_tongue: Option<String>,
    pub house_name: Option<String>,
    pub cwsn: Option<CwsnAccommodationMeta>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CwsnAccommodationMeta {
    pub enabled: bool,
    pub compensatory_time_min_per_hr: u32,
    pub scribe_allowed: bool,
    pub alternate_visual_questions: bool,
    pub dyslexia_friendly_mode: bool,
    pub third_language_exemption: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseModulePayload {
    pub class_id: String,
    pub subject_code: String,
    pub nep_stage: String,
    pub parent_section_id: Option<String>,
    pub module_kind: String, // "section" | "subsection" | "activity" | "bagless_day"
    pub purpose_category: String, // "assessment" | "resources" | "experiential" | "collaboration"
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub ncf_curricular_goal: Option<String>,
    #[serde(default)]
    pub ncf_competency_codes: Vec<String>,
    #[serde(default)]
    pub diksha_qr_code: Option<String>,
    #[serde(default)]
    pub linked_entity_type: Option<String>,
    #[serde(default)]
    pub linked_entity_id: Option<String>,
    #[serde(default)]
    pub is_gradable: bool,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default = "default_true")]
    pub is_visible: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HolisticProgressCardPayload {
    pub class_id: String,
    pub student_id: String,
    pub academic_year: String,
    pub term_code: String,
    pub grading_scale: String,
    pub attendance_pct: f64,
    pub scholastic_subjects: Vec<ScholasticSubjectResult>,
    pub co_scholastic: Vec<CoScholasticRating>,
    pub reflections_360: Reflections360,
    pub overall_grade: String,
    pub promotion_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScholasticSubjectResult {
    pub subject_code: String,
    pub subject_name: String,
    pub theory_score: f64,
    pub theory_max: f64,
    pub practical_ia_score: f64,
    pub practical_ia_max: f64,
    pub total_pct: f64,
    pub letter_grade: String,
    pub passed_separate_criteria: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoScholasticRating {
    pub area: String,
    pub grade: String,
    pub remark: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Reflections360 {
    pub teacher_observation: String,
    pub student_self_reflection: String,
    pub peer_feedback_summary: String,
    pub parent_guardian_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExamBlueprintValidationReport {
    pub total_marks: f64,
    pub competency_based_pct: f64,
    pub constructed_response_pct: f64,
    pub meets_board_norms: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceCondonationPayload {
    pub class_id: String,
    pub student_id: String,
    pub academic_year: String,
    pub recorded_attendance_pct: f64,
    pub reason_category: String,
    pub certificate_vault_relpath: Option<String>,
    pub approval_status: String,
    pub principal_remarks: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkingWorkflowMeta {
    pub stage: String,
    pub blind_grading_enabled: bool,
    pub anonymous_code: Option<String>,
    pub moderator_id: Option<String>,
    pub attempt_number: u32,
    pub max_attempts: u32,
    pub released_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionItemAnalytics {
    pub question_id: String,
    pub attempts_count: usize,
    pub facility_index_pct: f64,
    pub discrimination_index: f64,
    pub average_score: f64,
    pub max_marks: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtRiskStudentReport {
    pub student_id: String,
    pub roll_no: String,
    pub full_name: String,
    pub attendance_pct: f64,
    pub condonation_eligible: bool,
    pub recent_test_avg_pct: Option<f64>,
    pub missed_assignments_count: u32,
    pub risk_level: String,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentGroupPayload {
    pub class_id: String,
    pub name: String,
    pub group_kind: String, // "lab_batch" | "house" | "remedial" | "project_team" | "custom"
    pub student_ids: Vec<String>,
    #[serde(default)]
    pub room_id: Option<String>,
    #[serde(default)]
    pub mentor_teacher: Option<String>,
    #[serde(default)]
    pub captain_student_id: Option<String>,
    #[serde(default)]
    pub house_points: i32,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub schedule_slot: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompetencyFrameworkPayload {
    pub board_code: String,
    pub nep_stage: String,
    pub grade_level: i32,
    pub subject_code: String,
    pub curricular_goals: Vec<CurricularGoalDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurricularGoalDef {
    pub goal_code: String,
    pub title: String,
    pub competencies: Vec<CompetencyDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompetencyDef {
    pub code: String,
    pub description: String,
    pub learning_outcomes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentCompetencyPayload {
    pub student_id: String,
    pub competency_code: String,
    pub mastery_level: String, // "beginner" | "progressing" | "proficient" | "advanced"
    #[serde(default)]
    pub evidence_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BadgePayload {
    pub class_id: String,
    pub badge_type: String, // "definition" | "award"
    pub name: String,
    pub criteria: String,
    #[serde(default)]
    pub student_id: Option<String>,
    #[serde(default)]
    pub awarded_at: Option<String>,
    #[serde(default)]
    pub open_badges_jsonld: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlossaryEntryPayload {
    pub grade_level: i32,
    pub subject_code: String,
    pub term: String,
    pub definition: String,
    #[serde(default)]
    pub translations: HashMap<String, String>,
    #[serde(default)]
    pub formula_latex: Option<String>,
    #[serde(default)]
    pub ncert_chapter_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassroomActivityPayload {
    pub class_id: String,
    pub activity_kind: String, // "poll" | "peer_workshop" | "bagless_project"
    pub title: String,
    pub prompt: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub responses: Vec<serde_json::Value>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportTemplatePayload {
    pub name: String,
    pub data_source: String, // "marks" | "attendance" | "condonation" | "udise_summary"
    pub columns: Vec<String>,
    #[serde(default)]
    pub filters: serde_json::Value,
}
