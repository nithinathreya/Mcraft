use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NcertBookPayload {
    pub grade_level: i32,
    pub subject_category: String,
    pub language_code: String,
    pub book_title: String,
    pub ncert_portal_url: String,
    #[serde(default)]
    pub local_pdf_relpath: Option<String>,
    pub chapters: Vec<NcertChapter>,
    #[serde(default)]
    pub annotations: Vec<NcertAnnotation>,
    #[serde(default)]
    pub highlights: Vec<NcertHighlight>,
    #[serde(default)]
    pub markups: Vec<NcertMarkup>,
    #[serde(default)]
    pub edition: Option<String>, // "ncf_2023" | "legacy"
    #[serde(default)]
    pub replaced_titles: Vec<String>,
    #[serde(default)]
    pub qa_source_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NcertChapter {
    pub chapter_id: String,
    pub number: u32,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NcertAnnotation {
    pub id: String,
    pub chapter_id: String,
    pub page: u32,
    pub note_text: String,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub color: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighlightRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NcertHighlight {
    pub id: String,
    pub chapter_id: String,
    pub page: u32,
    pub color: String,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default)]
    pub rects: Vec<HighlightRect>,
    pub created_at: String,
}

fn default_stroke_width() -> f64 {
    2.0
}

fn default_opacity() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NcertMarkup {
    pub id: String,
    pub chapter_id: String,
    pub page: u32,
    /// "pen" | "highlighter_stroke" | "box" | "circle" | "arrow" | "underline" | "strikethrough" | "text" | "stamp" | "signature" | "equation"
    pub kind: String,
    pub color: String,
    #[serde(default)]
    pub points: Vec<[f64; 2]>,
    /// Normalized [x, y, w, h] in 0..100 page percentage for draggable/resizable items
    #[serde(default)]
    pub bbox: Option<[f64; 4]>,
    #[serde(default = "default_stroke_width")]
    pub stroke_width: f64,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub rotation_deg: f64,
    #[serde(default)]
    pub text_content: Option<String>,
    /// Optional transparent PNG data URL for placed signatures or rendered equation stamps
    #[serde(default)]
    pub asset_data_url: Option<String>,
    /// Optional stamp preset id (e.g. "tick", "cross", "half_mark", "board_imp", "checked")
    #[serde(default)]
    pub stamp_kind: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfTextItem {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default)]
    pub font_size: f64,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfPageLine {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub font_size: f64,
    pub bold: bool,
    pub italic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfPageContent {
    pub page: u32,
    pub width: f64,
    pub height: f64,
    pub items: Vec<PdfTextItem>,
    #[serde(default)]
    pub lines: Vec<PdfPageLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PdfReadResult {
    pub source_path: String,
    pub parser: String,
    #[serde(default)]
    pub detected_script: String,
    #[serde(default)]
    pub detected_encoding: String,
    #[serde(default)]
    pub quality_score: f64,
    #[serde(default)]
    pub is_rtl: bool,
    pub pages: Vec<PdfPageContent>,
}
