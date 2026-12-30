use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionPayload {
    pub grade_level: i32,
    pub subject_code: String,
    pub question_type: String,
    pub difficulty: String, // 'easy' | 'medium' | 'hard'
    pub blooms_level: String,
    pub language_code: String,
    #[serde(default)]
    pub ncert_chapter_id: Option<String>,
    pub marks: f64,
    pub stem: String,
    #[serde(default)]
    pub options: Vec<String>,
    pub answer_key: String,
    #[serde(default)]
    pub rubric_keywords: Vec<String>,
    #[serde(default = "default_q_version")]
    pub version: u32,
    #[serde(default = "default_q_status")]
    pub status: String, // 'draft' | 'ready' | 'archived'
    #[serde(default)]
    pub parent_question_id: Option<String>,
    #[serde(default)]
    pub correct_option_indices: Vec<usize>, // 1 index = mcq_single; 2+ indices = mcq_multi
    #[serde(default)]
    pub code_block: Option<String>, // Extracted from ```...``` fenced blocks
    #[serde(default)]
    pub code_language: Option<String>, // Optional language hint (e.g., "python", "c", "js")
    #[serde(default)]
    pub explanation: Option<String>, // Shown in Instant Feedback / Review Mistakes mode
    #[serde(default)]
    pub image_relpath: Option<String>, // Optional diagram image stored in encrypted vault
    // Moodle 5.0 shared bank, bilingual, numerical & matching extensions (all #[serde(default)])
    #[serde(default)]
    pub bank_id: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub ncert_lo_code: Option<String>,
    #[serde(default)]
    pub secondary_language_code: Option<String>,
    #[serde(default)]
    pub secondary_stem: Option<String>,
    #[serde(default)]
    pub secondary_options: Vec<String>,
    #[serde(default)]
    pub numerical_answer: Option<f64>,
    #[serde(default)]
    pub numerical_tolerance: Option<f64>,
    #[serde(default)]
    pub matching_pairs: Vec<(String, String)>,
}

impl QuestionPayload {
    /// Returns the effective sorted, deduplicated 0-based correct option indices.
    /// Falls back to parsing `answer_key` (e.g. "A", "B", "A,C") for legacy records.
    pub fn effective_correct_indices(&self) -> Vec<usize> {
        if !self.correct_option_indices.is_empty() {
            let mut idxs = self.correct_option_indices.clone();
            idxs.sort_unstable();
            idxs.dedup();
            return idxs;
        }
        let mut derived = Vec::new();
        for tok in self
            .answer_key
            .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        {
            let upper = tok.trim().trim_matches(|c| c == '(' || c == ')' || c == '.').to_uppercase();
            if upper.len() == 1 {
                let ch = upper.chars().next().unwrap();
                if ('A'..='Z').contains(&ch) {
                    let idx = (ch as u8 - b'A') as usize;
                    if self.options.is_empty() || idx < self.options.len() {
                        derived.push(idx);
                    }
                }
            } else if let Ok(num) = upper.parse::<usize>() {
                if num >= 1 && (self.options.is_empty() || num - 1 < self.options.len()) {
                    derived.push(num - 1);
                }
            }
        }
        derived.sort_unstable();
        derived.dedup();
        derived
    }

    /// Formats 0-based option indices back into a canonical answer key string (e.g. "A", "A,C").
    pub fn format_answer_key(indices: &[usize]) -> String {
        indices
            .iter()
            .filter_map(|&i| {
                if i < 26 {
                    Some(((b'A' + i as u8) as char).to_string())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

fn default_q_version() -> u32 {
    1
}
fn default_q_status() -> String {
    "ready".to_string()
}

fn default_true() -> bool {
    true
}
fn default_pass_percentage() -> f64 {
    33.0
}
fn default_quiz_mode() -> String {
    "practice".to_string()
}
fn default_show_solutions() -> String {
    "after_submit".to_string()
}
fn default_navigation() -> String {
    "free".to_string()
}

/// Runtime configuration for interactive quizzes, random pools, and multi-set PDF exports.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizRuntimeConfig {
    #[serde(default)]
    pub total_time_seconds: u32, // e.g., 1800 (30 min); 0 = untimed
    #[serde(default)]
    pub questions_to_pick: Option<usize>, // None = all questions; Some(N) = random subset
    #[serde(default)]
    pub shuffle_questions: bool,
    #[serde(default)]
    pub shuffle_options: bool,
    #[serde(default = "default_true")]
    pub instant_feedback: bool, // Practice mode vs. strict Exam mode
    #[serde(default = "default_true")]
    pub allow_partial_credit: bool, // Refloow multi-choice proportional credit
    #[serde(default = "default_true")]
    pub zero_on_wrong_multi: bool, // Refloow default: true (any wrong pick => 0%)
    #[serde(default)]
    pub negative_mark_ratio: f64, // 0.0 default; 0.25 for JEE/NEET style
    #[serde(default = "default_pass_percentage")]
    pub pass_percentage: f64, // default: 33.0 (CBSE pass floor)
    // QuML / Sunbird ED Question Set Player extensions
    #[serde(default = "default_quiz_mode")]
    pub mode: String, // "practice" | "assessment" | "quiz" | "worksheet" | "survey" | "observation"
    #[serde(default)]
    pub max_attempts: Option<u32>,
    #[serde(default = "default_true")]
    pub show_hints: bool,
    #[serde(default = "default_show_solutions")]
    pub show_solutions: String, // "immediate" | "after_submit" | "never"
    #[serde(default = "default_true")]
    pub show_feedback: bool,
    #[serde(default = "default_true")]
    pub allow_skip: bool,
    #[serde(default = "default_navigation")]
    pub navigation: String, // "free" | "sequential"
}

impl Default for QuizRuntimeConfig {
    fn default() -> Self {
        Self {
            total_time_seconds: 0,
            questions_to_pick: None,
            shuffle_questions: false,
            shuffle_options: false,
            instant_feedback: true,
            allow_partial_credit: true,
            zero_on_wrong_multi: true,
            negative_mark_ratio: 0.0,
            pass_percentage: 33.0,
            mode: "practice".to_string(),
            max_attempts: None,
            show_hints: true,
            show_solutions: "after_submit".to_string(),
            show_feedback: true,
            allow_skip: true,
            navigation: "free".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestExamPayload {
    pub title: String,
    pub class_id: String,
    pub subject_code: String,
    pub exam_date: String,
    pub duration_minutes: u32,
    pub max_marks: f64,
    pub status: String, // 'draft' | 'published' | 'graded'
    pub instructions: Vec<String>,
    pub sections: Vec<TestSection>,
    #[serde(default)]
    pub quiz_config: QuizRuntimeConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestSection {
    pub name: String,
    pub description: String,
    pub question_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestSubmissionPayload {
    pub test_id: String,
    pub student_id: String,
    pub source_pdf_path: String,
    pub ocr_languages: Vec<String>,
    pub review_status: String, // 'ocr_pending' | 'needs_review' | 'graded'
    pub answers: Vec<SubmissionAnswer>,
    pub total_score: f64,
    pub max_score: f64,
    pub graded_by: String,
    pub graded_at: Option<String>,
    #[serde(default)]
    pub workflow: Option<crate::domain::lms_v2::MarkingWorkflowMeta>,
    #[serde(default)]
    pub page_markups: Vec<crate::domain::ncert::NcertMarkup>,
    #[serde(default)]
    pub ocr_engine_used: Option<String>,
    #[serde(default)]
    pub detected_scripts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionAnswer {
    pub question_id: String,
    pub page_number: u32,
    pub extracted_text: String,
    pub ocr_confidence: f64,
    pub proposed_marks: f64,
    pub awarded_marks: f64,
    pub max_marks: f64,
    pub teacher_comment: String,
}
