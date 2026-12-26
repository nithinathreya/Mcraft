use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PyqPaperPayload {
    pub board_code: String,
    #[serde(default)]
    pub state_code: Option<String>,
    pub grade_or_exam: String, // "10" | "11" | "12" | "JEE_MAIN" | "JEE_ADV" | "NEET_UG"
    pub subject_code: String,  // "PHY" | "CHEM" | "MATH" | "BIO" | "SCI" | "SST" | "ENG" | "PCM" | "PCB"
    pub year: u32,
    pub session_or_set: String,
    #[serde(default = "default_lang")]
    pub language_code: String,
    #[serde(default)]
    pub question_paper_pdf_relpath: Option<String>,
    #[serde(default)]
    pub answer_key_pdf_relpath: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub answer_key_url: Option<String>,
    #[serde(default)]
    pub parsed_question_ids: Vec<String>,
    pub total_marks: f64,
    pub duration_minutes: u32,
    #[serde(default)]
    pub verified_official: bool,
    pub ingested_at: String,
}

fn default_lang() -> String {
    "en".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyllabusChapterPayload {
    pub board_code: String,
    pub grade: String, // "10" | "11" | "12"
    pub subject_code: String,
    pub unit_number: u32,
    pub chapter_number: u32,
    pub title: String,
    #[serde(default)]
    pub ncert_canonical_id: Option<String>,
    /// "ncert_core" | "state_addition" | "rationalized_deleted"
    pub syllabus_status: String,
    pub weightage_marks: f64,
    #[serde(default)]
    pub pyq_frequency_count: u32,
    #[serde(default)]
    pub topics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegativeMarkingRule {
    pub correct_marks: f64,
    pub wrong_penalty: f64, // positive magnitude, e.g. 1.0 means -1
    #[serde(default)]
    pub unattempted_penalty: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedPaperQuestion {
    pub question_number: u32,
    pub question_id: String,
    pub subject_code: String,
    pub chapter_title: String,
    pub question_type: String, // "mcq_single" | "mcq_multi" | "numerical" | "assertion_reason" | "short_answer" | "long_answer" | "case_study"
    pub marks: f64,
    pub difficulty: String,
    pub blooms_level: String,
    pub stem: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub has_or_choice: bool,
    #[serde(default)]
    pub or_stem: Option<String>,
    pub source_tag: String, // "CBSE 2024 Set 2" | "NCERT Template" | "Numerical Variant"
    #[serde(default)]
    pub is_variant: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedPaperSection {
    pub label: String,       // "Section A"
    pub title: String,       // "Multiple Choice & Assertion-Reasoning"
    pub instruction: String, // "All questions are compulsory."
    pub marks_per_question: f64,
    pub question_count: usize,
    pub questions: Vec<GeneratedPaperQuestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnswerKeyItem {
    pub question_number: u32,
    pub section_label: String,
    pub question_id: String,
    pub correct_answer: String,
    #[serde(default)]
    pub marking_steps: Vec<String>,
    #[serde(default)]
    pub explanation: String,
    pub marks: f64,
    pub source_tag: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedPaperRecord {
    pub paper_code: String,
    pub title: String,
    pub board_code: String,
    pub grade_or_exam: String,
    pub subject_codes: Vec<String>,
    pub language_code: String,
    pub blueprint_id: String,
    pub sections: Vec<GeneratedPaperSection>,
    pub total_marks: f64,
    pub duration_minutes: u32,
    #[serde(default)]
    pub negative_marking: Option<NegativeMarkingRule>,
    pub question_ids: Vec<String>,
    pub answer_key_entries: Vec<AnswerKeyItem>,
    #[serde(default)]
    pub linked_test_exam_id: Option<String>,
    #[serde(default)]
    pub syllabus_coverage_pct: f64,
    #[serde(default)]
    pub pyq_share_pct: f64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateExamPaperRequest {
    pub board_code: String,
    pub grade_or_exam: String, // "10" | "11" | "12" | "JEE_MAIN" | "JEE_ADV" | "NEET_UG"
    #[serde(default)]
    pub subject_codes: Vec<String>,
    #[serde(default = "default_lang")]
    pub language_code: String,
    #[serde(default)]
    pub selected_chapter_ids: Vec<String>,
    /// "mixed" | "pyq_only" | "template_only"
    #[serde(default = "default_source_mode")]
    pub source_mode: String,
    /// "full" | "rapid_30min"
    #[serde(default = "default_pattern_mode")]
    pub pattern_mode: String,
    #[serde(default = "default_true")]
    pub strict_rationalized_syllabus: bool,
    #[serde(default)]
    pub use_local_ai: bool,
    #[serde(default)]
    pub seed: Option<u64>,
    #[serde(default)]
    pub focus_weak_chapters: Vec<String>,
}

fn default_source_mode() -> String {
    "mixed".to_string()
}
fn default_pattern_mode() -> String {
    "full".to_string()
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportedPaperPdfs {
    pub paper_code: String,
    pub question_paper_pdf: String,
    #[serde(default)]
    pub answer_key_pdf: Option<String>,
    #[serde(default)]
    pub omr_sheet_pdf: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PyqSyncResult {
    pub board_code: String,
    pub grade_or_exam: String,
    pub discovered_count: usize,
    pub saved_count: usize,
    pub adapter_mode: String,
    pub portal_url: String,
    #[serde(default)]
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PyqImportMeta {
    pub board_code: String,
    #[serde(default)]
    pub state_code: Option<String>,
    pub grade_or_exam: String,
    pub subject_code: String,
    pub year: u32,
    pub session_or_set: String,
    #[serde(default = "default_lang")]
    pub language_code: String,
    #[serde(default = "default_total_marks")]
    pub total_marks: f64,
    #[serde(default = "default_duration")]
    pub duration_minutes: u32,
}

fn default_total_marks() -> f64 {
    80.0
}
fn default_duration() -> u32 {
    180
}
