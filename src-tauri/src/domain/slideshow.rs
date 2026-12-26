use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlideDeckPayload {
    pub title: String,
    pub class_id: String,
    pub subject_code: String,
    #[serde(default = "default_theme")]
    pub theme_id: String,
    #[serde(default = "default_aspect_ratio")]
    pub aspect_ratio: String, // "16:9" | "4:3" | "custom"
    #[serde(default)]
    pub slide_count: u32,
    #[serde(default)]
    pub sections: Vec<String>,
    #[serde(default)]
    pub custom_shows: Vec<String>,
    #[serde(default)]
    pub linked_study_plan_id: Option<String>,
    #[serde(default)]
    pub linked_ncert_book_id: Option<String>,
    #[serde(default)]
    pub linked_ncert_chapter_id: Option<String>,
    #[serde(default)]
    pub linked_mindmap_id: Option<String>,
    #[serde(default)]
    pub linked_question_ids: Vec<String>,
    /// Relative path inside $APPDATA/mcraft/vault/slides/<id>/deck.deckcraft
    #[serde(default)]
    pub deck_rel_path: String,
    /// Relative path to cached slide-01.png thumbnail in vault/slides/<id>/thumb.png
    #[serde(default)]
    pub thumbnail_rel_path: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlideDeckRecord {
    pub id: String,
    pub payload: SlideDeckPayload,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlideExportRequest {
    pub deck_id: String,
    /// "pptx" | "potx" | "ppsx" | "deckcraft" | "pdf" | "png" | "jpeg" | "gif" | "md" | "txt" | "rtf"
    pub format: String,
    pub dest_path: String,
    #[serde(default)]
    pub pdf_layout: Option<String>, // "slides" | "notes" | "handouts"
    #[serde(default)]
    pub handouts_per_page: Option<u8>, // 1 | 2 | 3 | 4 | 6 | 9
    #[serde(default)]
    pub paper_size: Option<String>, // "A4" | "Letter" | "Legal" | "A3"
    #[serde(default)]
    pub orientation: Option<String>, // "landscape" | "portrait"
    #[serde(default)]
    pub slide_range: Option<String>, // e.g. "1-3,5"
    #[serde(default)]
    pub include_hidden: bool,
    #[serde(default)]
    pub transparent_background: bool,
    #[serde(default)]
    pub scale: Option<f32>, // PNG/JPEG DPI = scale * 72
    #[serde(default)]
    pub gif_width: Option<u32>, // 16..=3840
    #[serde(default)]
    pub gif_seconds_per_slide: Option<f32>,
    #[serde(default)]
    pub gif_loop: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlideEngineStatus {
    pub available: bool,
    pub cli_path: Option<String>,
    pub version: Option<String>,
    pub command_count: usize,
    pub web_host_available: bool,
    pub mcp_read_root: String,
    pub mcp_write_root: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlideImportResult {
    pub deck: SlideDeckRecord,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub lost_slides: Vec<serde_json::Value>,
}

fn default_theme() -> String {
    "deckcraft".to_string()
}

fn default_aspect_ratio() -> String {
    "16:9".to_string()
}
