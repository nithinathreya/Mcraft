use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ElementType {
    Rectangle,
    Ellipse,
    Diamond,
    Line,
    Arrow,
    Freedraw,
    Text,
    Image,
    Frame,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PointBinding {
    pub element_id: String,
    #[serde(default)]
    pub focus: f64,
    #[serde(default)]
    pub gap: f64,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BoundElementRef {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String, // "arrow" | "text"
}

fn default_stroke() -> String {
    "#1e293b".to_string()
}

fn default_bg() -> String {
    "transparent".to_string()
}

fn default_fill_style() -> String {
    "solid".to_string()
}

fn default_stroke_width() -> f64 {
    2.0
}

fn default_stroke_style() -> String {
    "solid".to_string()
}

fn default_roughness() -> f64 {
    1.0
}

fn default_opacity() -> f64 {
    100.0
}

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasElement {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: ElementType,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
    #[serde(default)]
    pub angle: f64,
    #[serde(default = "default_stroke")]
    pub stroke_color: String,
    #[serde(default = "default_bg")]
    pub background_color: String,
    #[serde(default = "default_fill_style")]
    pub fill_style: String,
    #[serde(default = "default_stroke_width")]
    pub stroke_width: f64,
    #[serde(default = "default_stroke_style")]
    pub stroke_style: String,
    #[serde(default = "default_roughness")]
    pub roughness: f64,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub seed: u32,
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub version_nonce: u32,
    #[serde(default)]
    pub is_deleted: bool,
    #[serde(default)]
    pub group_ids: Vec<String>,
    #[serde(default)]
    pub frame_id: Option<String>,
    #[serde(default)]
    pub bound_elements: Option<Vec<BoundElementRef>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_data: Option<Value>,

    // Linear / Freedraw fields
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<[f64; 2]>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_binding: Option<PointBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_binding: Option<PointBinding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_arrowhead: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_arrowhead: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elbowed: Option<bool>,

    // Text fields
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_align: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_align: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_height: Option<f64>,

    // Image & Frame fields
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,

    // Lossless round-trip preservation of any extra Excalidraw v2 properties
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl CanvasElement {
    pub fn bump_version(&mut self) {
        self.version = self.version.saturating_add(1);
        self.version_nonce = self.version_nonce.wrapping_mul(1664525).wrapping_add(1013904223);
    }

    pub fn is_linear(&self) -> bool {
        matches!(self.kind, ElementType::Arrow | ElementType::Line)
    }

    pub fn is_bindable(&self) -> bool {
        matches!(
            self.kind,
            ElementType::Rectangle | ElementType::Ellipse | ElementType::Diamond | ElementType::Text
        )
    }

    pub fn ensure_bound_ref(&mut self, id: &str, kind: &str) {
        let list = self.bound_elements.get_or_insert_with(Vec::new);
        if !list.iter().any(|b| b.id == id && b.kind == kind) {
            list.push(BoundElementRef {
                id: id.to_string(),
                kind: kind.to_string(),
            });
        }
    }

    pub fn remove_bound_ref(&mut self, id: &str) {
        if let Some(list) = self.bound_elements.as_mut() {
            list.retain(|b| b.id != id);
            if list.is_empty() {
                self.bound_elements = None;
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoomState {
    #[serde(default = "default_zoom")]
    pub value: f64,
}

fn default_zoom() -> f64 {
    1.0
}

impl Default for ZoomState {
    fn default() -> Self {
        Self { value: 1.0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasAppState {
    #[serde(default = "default_view_bg")]
    pub view_background_color: String,
    #[serde(default)]
    pub grid_size: Option<f64>,
    #[serde(default)]
    pub scroll_x: f64,
    #[serde(default)]
    pub scroll_y: f64,
    #[serde(default)]
    pub zoom: ZoomState,
    #[serde(default)]
    pub view_mode_enabled: bool,
    #[serde(default)]
    pub zen_mode_enabled: bool,
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

fn default_view_bg() -> String {
    "#ffffff".to_string()
}

impl Default for CanvasAppState {
    fn default() -> Self {
        Self {
            view_background_color: default_view_bg(),
            grid_size: None,
            scroll_x: 0.0,
            scroll_y: 0.0,
            zoom: ZoomState::default(),
            view_mode_enabled: false,
            zen_mode_enabled: false,
            extra: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasFile {
    pub id: String,
    pub mime_type: String,
    #[serde(rename = "dataURL")]
    pub data_url: String,
    #[serde(default)]
    pub created: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CanvasScene {
    #[serde(default = "default_scene_type")]
    pub r#type: String,
    #[serde(default = "default_scene_version")]
    pub version: u32,
    #[serde(default)]
    pub elements: Vec<CanvasElement>,
    #[serde(default)]
    pub app_state: CanvasAppState,
    #[serde(default)]
    pub files: HashMap<String, CanvasFile>,
}

fn default_scene_type() -> String {
    "excalidraw".to_string()
}

fn default_scene_version() -> u32 {
    2
}
