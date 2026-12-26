use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MindMapPayload {
    pub title: String,
    pub class_id: String,
    pub subject_code: String,
    #[serde(default)]
    pub linked_study_plan_id: Option<String>,
    #[serde(default)]
    pub linked_ncert_chapter_id: Option<String>,
    #[serde(default)]
    pub linked_question_ids: Vec<String>,
    /// "whiteboard" (default) | "legacy_flow"
    #[serde(default = "default_engine_mode")]
    pub engine_mode: String,
    /// Full infinite-canvas JSON elements array
    #[serde(default)]
    pub scene_elements: Vec<serde_json::Value>,
    /// Canvas UI/viewport preferences (background, gridSize, zoom, scrollX/Y)
    #[serde(default)]
    pub app_state: serde_json::Value,
    /// Maps embedded image fileId -> relative path inside vault/mindmap_assets/<map_id>/
    #[serde(default)]
    pub files_manifest: HashMap<String, String>,
    /// Optional Mermaid source used to generate or regenerate the mind map
    #[serde(default)]
    pub mermaid_source: Option<String>,
    /// Legacy React Flow fields retained with #[serde(default)] for lossless auto-migration
    #[serde(default)]
    pub nodes: Vec<serde_json::Value>,
    #[serde(default)]
    pub edges: Vec<serde_json::Value>,
    #[serde(default)]
    pub viewport: serde_json::Value,
}

fn default_engine_mode() -> String {
    "whiteboard".to_string()
}
