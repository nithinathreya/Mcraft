use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudyPlanPayload {
    pub title: String,
    pub class_id: String,
    pub subject_code: String,
    pub teacher_id: String,
    pub board_code: String,
    pub language_code: String,
    pub status: String, // 'draft' | 'active' | 'completed'
    pub term_start: String,
    pub term_end: String,
    pub content_json: serde_json::Value,
    pub plain_text: String,
    #[serde(default)]
    pub weekly_blocks: Vec<WeeklyPacingBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeeklyPacingBlock {
    pub week_number: u32,
    pub title: String,
    pub ncert_chapter_ids: Vec<String>,
    pub learning_outcomes: String,
    pub classroom_activities: String,
    pub homework: String,
    pub assessment_checkpoint: String,
    pub completion_pct: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrammarDiagnostic {
    pub start_char: usize,
    pub end_char: usize,
    pub severity: String, // 'error' | 'warning' | 'style'
    pub rule_id: String,
    pub message: String,
    pub suggestions: Vec<String>,
    #[serde(default)]
    pub engine: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WritingAnalysisReport {
    pub diagnostics: Vec<GrammarDiagnostic>,
    pub flesch_reading_ease: f64,
    pub flesch_kincaid_grade: f64,
    pub style_score: f64,
    pub passive_voice_count: usize,
    pub sticky_sentence_count: usize,
    pub word_count: usize,
    pub sentence_count: usize,
}
