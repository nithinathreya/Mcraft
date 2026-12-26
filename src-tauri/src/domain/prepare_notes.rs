use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NoteStatus {
    #[default]
    Draft,
    Revised,
    Final,
    Reference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GoalUnit {
    #[default]
    Words,
    Characters,
    Pages,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GoalMode {
    #[default]
    AtLeast,
    About,
    AtMost,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteWritingGoal {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_goal_target")]
    pub target: u32,
    #[serde(default)]
    pub unit: GoalUnit,
    #[serde(default)]
    pub mode: GoalMode,
    #[serde(default)]
    pub deadline: String, // "YYYY-MM-DD" or ""
}

impl Default for NoteWritingGoal {
    fn default() -> Self {
        Self {
            enabled: false,
            target: default_goal_target(),
            unit: GoalUnit::Words,
            mode: GoalMode::AtLeast,
            deadline: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteSnapshot {
    pub id: String,
    pub label: String,
    pub created_at: String,
    pub content: String,
    pub word_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteImageAttachment {
    pub id: String,
    pub caption: String,
    pub path_or_url: String,
    #[serde(default)]
    pub size_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparedNotePayload {
    pub title: String,
    pub class_id: String,
    pub subject_code: String,
    /// Primary writing language code (e.g. "en", "hi", "kn", "ml", "ta", "te", "ur")
    #[serde(default = "default_lang")]
    pub language_code: String,
    #[serde(default = "default_theme")]
    pub theme_name: String, // "Craft" | "Studio" | "Gallery" | "Atelier" | "Darkroom" | "Sketchbook"
    #[serde(default)]
    pub word_count: u32,
    #[serde(default = "default_page_count")]
    pub page_count: u32,
    #[serde(default)]
    pub track_changes_enabled: bool,
    #[serde(default)]
    pub linked_study_plan_id: Option<String>,
    #[serde(default)]
    pub linked_ncert_book_id: Option<String>,
    #[serde(default)]
    pub linked_ncert_chapter_id: Option<String>,
    #[serde(default)]
    pub linked_mindmap_id: Option<String>,
    #[serde(default)]
    pub linked_slide_deck_id: Option<String>,
    /// Relative path inside $APPDATA/mcraft/vault/notes/<id>/note.docx
    #[serde(default)]
    pub doc_rel_path: String,
    #[serde(default)]
    pub tags: Vec<String>,

    // Additive Studio Fields (backward compatible via #[serde(default)])
    #[serde(default = "default_workspace_id")]
    pub workspace_id: String,
    #[serde(default)]
    pub folder_id: Option<String>,
    #[serde(default)]
    pub status: NoteStatus,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub is_material: bool,
    #[serde(default)]
    pub trashed: bool,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default)]
    pub sidecar_notes: String,
    #[serde(default)]
    pub goal: NoteWritingGoal,
    #[serde(default)]
    pub snapshots: Vec<NoteSnapshot>,
    #[serde(default)]
    pub images: Vec<NoteImageAttachment>,
    #[serde(default)]
    pub external_file_path: Option<String>,
    #[serde(default)]
    pub custom_created_at: Option<String>,
    #[serde(default)]
    pub preview_snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparedNoteRecord {
    pub id: String,
    pub payload: PreparedNotePayload,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NoteMetaPatch {
    pub title: Option<String>,
    pub folder_id: Option<Option<String>>,
    pub workspace_id: Option<String>,
    pub status: Option<NoteStatus>,
    pub favorite: Option<bool>,
    pub is_material: Option<bool>,
    pub trashed: Option<bool>,
    pub sort_order: Option<i64>,
    pub sidecar_notes: Option<String>,
    pub goal: Option<NoteWritingGoal>,
    pub tags: Option<Vec<String>>,
    pub images: Option<Vec<NoteImageAttachment>>,
    pub custom_created_at: Option<Option<String>>,
    pub language_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteWorkspacePayload {
    pub name: String,
    #[serde(default = "default_workspace_icon")]
    pub icon: String,
    #[serde(default = "default_accent_color")]
    pub color: String,
    #[serde(default)]
    pub goal: NoteWritingGoal,
    #[serde(default)]
    pub template: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteWorkspaceRecord {
    pub id: String,
    pub payload: NoteWorkspacePayload,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteFolderPayload {
    pub workspace_id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub name: String,
    #[serde(default = "default_accent_color")]
    pub color: String,
    #[serde(default)]
    pub goal: NoteWritingGoal,
    #[serde(default = "default_true")]
    pub expanded: bool,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default)]
    pub external_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteFolderRecord {
    pub id: String,
    pub payload: NoteFolderPayload,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteFilterPayload {
    pub workspace_id: String,
    pub name: String,
    #[serde(default = "default_accent_color")]
    pub color: String,
    #[serde(default)]
    pub keyword: String,
    #[serde(default)]
    pub text_contains: String,
    #[serde(default)]
    pub only_with_goal: bool,
    #[serde(default)]
    pub status_filter: Option<NoteStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteFilterRecord {
    pub id: String,
    pub payload: NoteFilterPayload,
    pub created_at: String,
    pub updated_at: String,
}

// ============================================================================
// Visual Curriculum Planners (Board, Grid, Snowflake, Timeline)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardColumn {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardCard {
    pub id: String,
    pub column_id: String,
    pub title: String,
    #[serde(default)]
    pub synopsis: String,
    #[serde(default = "default_accent_color")]
    pub color: String,
    #[serde(default)]
    pub linked_note_id: Option<String>,
    #[serde(default)]
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridPlanner {
    #[serde(default)]
    pub rows: Vec<String>,
    #[serde(default)]
    pub cols: Vec<String>,
    #[serde(default)]
    pub cells: std::collections::HashMap<String, String>,
}

impl Default for GridPlanner {
    fn default() -> Self {
        Self {
            rows: vec!["Unit 1".into(), "Unit 2".into(), "Unit 3".into()],
            cols: vec![
                "Core Concepts".into(),
                "Learning Outcomes".into(),
                "Activities".into(),
                "Assessments".into(),
            ],
            cells: std::collections::HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnowflakeNode {
    pub id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub level: String, // "PREMISE" | "UNIT" | "LESSON" | "BEAT"
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub linked_note_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub id: String,
    pub time_label: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub participants: String,
    #[serde(default = "default_accent_color")]
    pub color: String,
    #[serde(default)]
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotePlannerPayload {
    #[serde(default = "default_board_columns")]
    pub board_columns: Vec<BoardColumn>,
    #[serde(default)]
    pub board_cards: Vec<BoardCard>,
    #[serde(default)]
    pub grid_planner: GridPlanner,
    #[serde(default = "default_snowflake_nodes")]
    pub snowflake_nodes: Vec<SnowflakeNode>,
    #[serde(default)]
    pub timeline_events: Vec<TimelineEvent>,
}

impl Default for NotePlannerPayload {
    fn default() -> Self {
        Self {
            board_columns: default_board_columns(),
            board_cards: Vec::new(),
            grid_planner: GridPlanner::default(),
            snowflake_nodes: default_snowflake_nodes(),
            timeline_events: Vec::new(),
        }
    }
}

// ============================================================================
// Writing History, Stats, Outline, Annotations, Proofing & Backups
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyWritingEntry {
    pub date: String, // YYYY-MM-DD
    #[serde(default)]
    pub words_written: u32,
    #[serde(default)]
    pub total_words: u32,
    #[serde(default)]
    pub sprint_minutes: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrequentWord {
    pub word: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteStats {
    pub words: usize,
    pub chars_with_spaces: usize,
    pub chars_no_spaces: usize,
    pub sentences: usize,
    pub paragraphs: usize,
    pub estimated_pages: f32,
    pub reading_minutes: f32,
    pub frequent_words: Vec<FrequentWord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutlineItem {
    pub level: u8,
    pub title: String,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnotationItem {
    pub kind: String, // "comment" | "annotation" | "footnote"
    pub text: String,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacklinkHit {
    pub note_id: String,
    pub title: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofingIssue {
    pub id: String,
    pub kind: String, // "spelling" | "grammar" | "spacing" | "repetition" | "style" | "passive"
    pub message: String,
    pub line: usize,
    pub original: String,
    #[serde(default)]
    pub suggestion: Option<String>,
    pub engine: String, // "mcraft-rules" | "harper-core" | "Rust_Grammar"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteWritingAnalysis {
    pub stats: NoteStats,
    pub outline: Vec<OutlineItem>,
    pub annotations: Vec<AnnotationItem>,
    pub wiki_links: Vec<String>,
    pub images: Vec<(String, String)>,
    pub issues: Vec<ProofingIssue>,
    pub flesch_reading_ease: Option<f32>,
    pub flesch_kincaid_grade: Option<f32>,
    pub passive_voice_count: usize,
    pub style_score: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupEntry {
    pub filename: String,
    pub path: String,
    pub bytes: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalMdFile {
    pub title: String,
    pub path: String,
    pub modified_at: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MountFolderResult {
    pub folder: NoteFolderRecord,
    pub imported_count: usize,
    pub updated_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotesEngineStatus {
    pub wordcraft_available: bool,
    pub wordcraft_cli_path: Option<String>,
    pub wordcraft_version: Option<String>,
    pub wordcraft_command_count: usize,
    pub web_host_available: bool,
    pub indic_languages_count: usize,
    pub indic_engine: String, // "rust-cleanroom-mit"
    pub notes_root: String,
}

fn default_lang() -> String {
    "en".to_string()
}

fn default_theme() -> String {
    "Craft".to_string()
}

fn default_page_count() -> u32 {
    1
}

fn default_workspace_id() -> String {
    "default".to_string()
}

fn default_goal_target() -> u32 {
    500
}

fn default_workspace_icon() -> String {
    "book".to_string()
}

fn default_accent_color() -> String {
    "neutral".to_string()
}

fn default_true() -> bool {
    true
}

fn default_board_columns() -> Vec<BoardColumn> {
    vec![
        BoardColumn {
            id: "col_foundations".into(),
            title: "Unit 1 — Foundations".into(),
        },
        BoardColumn {
            id: "col_applications".into(),
            title: "Unit 2 — Applications".into(),
        },
        BoardColumn {
            id: "col_revision".into(),
            title: "Revision & Assessment".into(),
        },
    ]
}

fn default_snowflake_nodes() -> Vec<SnowflakeNode> {
    vec![SnowflakeNode {
        id: "sn_root".into(),
        parent_id: None,
        level: "PREMISE".into(),
        title: "Core Learning Objective".into(),
        summary: "Summarize the central theme and competency goals for this unit.".into(),
        linked_note_id: None,
    }]
}
