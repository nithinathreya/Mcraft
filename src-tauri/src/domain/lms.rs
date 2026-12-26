use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CourseClassPayload {
    pub name: String,
    pub grade_level: i32,
    pub section: String,
    pub board_code: String,
    pub academic_year: String,
    #[serde(default)]
    pub class_teacher_id: Option<String>,
    #[serde(default)]
    pub subjects: Vec<SubjectAllocation>,
    #[serde(default)]
    pub is_archived: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectAllocation {
    pub subject_code: String,
    pub subject_name: String,
    pub teacher_id: Option<String>,
    pub periods_per_week: u32,
    #[serde(default)]
    pub requires_lab: bool,
    #[serde(default)]
    pub language_slot: Option<String>, // 'r1_mother_tongue' | 'r2_second_lang' | 'r3_third_lang'
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeacherPayload {
    pub employee_code: Option<String>,
    pub full_name: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub subjects: Vec<String>,
    #[serde(default = "default_max_day")]
    pub max_periods_per_day: u32,
    #[serde(default = "default_max_week")]
    pub max_periods_per_week: u32,
    #[serde(default)]
    pub unavailable_slots: Vec<UnavailableSlot>,
    #[serde(default = "default_one")]
    pub is_active: i32,
}

fn default_max_day() -> u32 {
    6
}
fn default_max_week() -> u32 {
    30
}
fn default_one() -> i32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnavailableSlot {
    pub day: String,
    pub period_index: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomPayload {
    pub room_code: String,
    pub name: String,
    pub room_type: String, // 'classroom' | 'lab' | 'auditorium' | 'library'
    pub capacity: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentPayload {
    pub class_id: String,
    pub roll_no: String,
    pub full_name: String,
    #[serde(default)]
    pub admission_no: Option<String>,
    #[serde(default)]
    pub guardian_name: Option<String>,
    #[serde(default)]
    pub guardian_contact: Option<String>,
    #[serde(default)]
    pub indian_meta: Option<crate::domain::lms_v2::IndianStudentMeta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssignmentPayload {
    pub class_id: String,
    pub subject_code: String,
    pub title: String,
    pub description: String,
    pub due_date: String,
    pub max_marks: f64,
    #[serde(default)]
    pub rubric: Vec<RubricCriterion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RubricCriterion {
    pub name: String,
    pub max_marks: f64,
    pub levels: Vec<RubricLevel>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RubricLevel {
    pub label: String,
    pub points: f64,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradebookEntryPayload {
    pub class_id: String,
    pub student_id: String,
    pub subject_code: String,
    pub term_code: String,
    pub category: String,
    pub source_id: String,
    pub score: f64,
    pub max_score: f64,
}
