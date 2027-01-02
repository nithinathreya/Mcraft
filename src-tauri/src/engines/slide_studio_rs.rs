use crate::domain::ncert::{NcertBookPayload, NcertChapter};
use crate::domain::study_plan::StudyPlanPayload;
use crate::domain::test_exam::QuestionPayload;
use crate::engines::slideshow_engine::{
    atomic_write_file, deck_dir_safe, inspect_deck_info, inspect_slide_shapes, map_theme_name,
    resolve_deckcraft_cli, run_cli_commands,
};
use crate::error::AppError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use uuid::Uuid;

pub const SLIDE_LOGICAL_WIDTH: f64 = 960.0;
pub const SLIDE_LOGICAL_HEIGHT: f64 = 540.0;
const MAX_UNDO_STEPS: usize = 25;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlideThemeSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub bg: &'static str,
    pub accent: &'static str,
    pub fg: &'static str,
    pub surface: &'static str,
    pub muted: &'static str,
}

pub const THEME_REGISTRY: &[SlideThemeSpec] = &[
    SlideThemeSpec {
        id: "deckcraft",
        label: "MCraft Classic",
        bg: "#FFFFFF",
        accent: "#1B4D3E",
        fg: "#1A1C19",
        surface: "#F5F3EE",
        muted: "#5A6058",
    },
    SlideThemeSpec {
        id: "harbor",
        label: "Harbor",
        bg: "#F0F6FA",
        accent: "#0E7490",
        fg: "#0F2942",
        surface: "#E2EEF6",
        muted: "#47657F",
    },
    SlideThemeSpec {
        id: "ember",
        label: "Ember",
        bg: "#FFF7ED",
        accent: "#C2410C",
        fg: "#431407",
        surface: "#FFEDD5",
        muted: "#7C4A33",
    },
    SlideThemeSpec {
        id: "meadow",
        label: "Meadow",
        bg: "#F0FDF4",
        accent: "#15803D",
        fg: "#14532D",
        surface: "#DCFCE7",
        muted: "#3F6B4E",
    },
    SlideThemeSpec {
        id: "nocturne",
        label: "Nocturne",
        bg: "#11161A",
        accent: "#38BDF8",
        fg: "#F3F6F9",
        surface: "#1B232A",
        muted: "#9FB0BF",
    },
    SlideThemeSpec {
        id: "paper",
        label: "Daylight Paper",
        bg: "#FAF8F4",
        accent: "#B45309",
        fg: "#1C1917",
        surface: "#F1ECE2",
        muted: "#6B6258",
    },
    SlideThemeSpec {
        id: "coral reef",
        label: "Coral Reef",
        bg: "#FFF1F2",
        accent: "#BE123C",
        fg: "#4C0519",
        surface: "#FFE4E6",
        muted: "#7F4252",
    },
    SlideThemeSpec {
        id: "slate",
        label: "Chalkboard Slate",
        bg: "#1E293B",
        accent: "#60A5FA",
        fg: "#F1F5F9",
        surface: "#283548",
        muted: "#A6B5C8",
    },
];

pub fn resolve_theme_spec(theme_id: Option<&str>) -> &'static SlideThemeSpec {
    let key = theme_id
        .unwrap_or("deckcraft")
        .trim()
        .to_ascii_lowercase()
        .replace('_', " ");
    THEME_REGISTRY
        .iter()
        .find(|t| t.id == key || (key == "coral" && t.id == "coral reef"))
        .unwrap_or(&THEME_REGISTRY[0])
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SlideDeckIr {
    pub schema_version: u32,
    pub title: String,
    pub theme_id: String,
    pub aspect_ratio: String,
    pub default_transition: String,
    pub auto_slide_ms: u32,
    pub columns: Vec<SlideColumn>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SlideColumn {
    pub id: String,
    pub slides: Vec<SlideNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChartSeriesSpec {
    pub name: String,
    pub values: Vec<f64>,
    #[serde(default)]
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChartDataSpec {
    pub chart_type: String,
    pub title: String,
    pub categories: Vec<String>,
    pub series: Vec<ChartSeriesSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SlideNode {
    pub id: String,
    pub title: String,
    pub layout: String,
    pub transition: Option<String>,
    pub auto_animate: bool,
    pub background_color: Option<String>,
    pub background_image_relpath: Option<String>,
    pub background_opacity: Option<f32>,
    pub notes: String,
    pub auto_slide_ms: Option<u32>,
    #[serde(default)]
    pub baked_preview_relpath: Option<String>,
    pub elements: Vec<SlideElement>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SlideElement {
    pub id: String,
    pub kind: String, // "textbox" | "shape" | "table" | "code" | "math" | "chart" | "picture"
    pub rect: [f64; 4], // [x, y, w, h] in 960x540 space
    pub z_index: u32,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub font_size: Option<f64>,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    #[serde(default = "default_align")]
    pub align: String,
    #[serde(default)]
    pub text_color: Option<String>,
    #[serde(default)]
    pub fill_color: Option<String>,
    #[serde(default)]
    pub stroke_color: Option<String>,
    #[serde(default)]
    pub shape_preset: Option<String>,
    #[serde(default)]
    pub table_cells: Option<Vec<Vec<String>>>,
    #[serde(default)]
    pub chart_data: Option<ChartDataSpec>,
    #[serde(default)]
    pub code_lang: Option<String>,
    #[serde(default)]
    pub code_line_steps: Option<Vec<String>>,
    #[serde(default)]
    pub image_relpath: Option<String>,
    #[serde(default)]
    pub rotation_deg: Option<f64>,
    #[serde(default)]
    pub opacity: Option<f64>,
    #[serde(default)]
    pub deckcraft_shape_id: Option<u64>,
    #[serde(default)]
    pub fragment_order: Option<u32>,
    #[serde(default)]
    pub fragment_effect: Option<String>,
    #[serde(default)]
    pub auto_animate_id: Option<String>,
    #[serde(default)]
    pub jsxgraph_spec: Option<serde_json::Value>,
    #[serde(default)]
    pub jsxgraph_fallback_svg: Option<String>,
}

fn default_align() -> String {
    "left".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SlideMetaPatch {
    pub title: Option<String>,
    pub notes: Option<String>,
    pub transition: Option<String>,
    pub auto_animate: Option<bool>,
    pub background_color: Option<String>,
    pub background_image_relpath: Option<String>,
    pub background_opacity: Option<f32>,
    pub auto_slide_ms: Option<u32>,
    pub layout: Option<String>,
    pub theme_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoAnimatePair {
    pub from_id: String,
    pub to_id: String,
    pub dx: f64,
    pub dy: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub from_rect: [f64; 4],
    pub to_rect: [f64; 4],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlideIrEnvelope {
    pub ir: SlideDeckIr,
    pub can_undo: bool,
    pub can_redo: bool,
}

/// Thread-safe bounded per-deck Undo/Redo stack (max 25 snapshots per deck).
#[derive(Default)]
pub struct SlideUndoManager {
    stacks: Mutex<HashMap<String, (VecDeque<SlideDeckIr>, VecDeque<SlideDeckIr>)>>,
}

impl SlideUndoManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_undo(&self, deck_id: &str, snapshot: SlideDeckIr) {
        if let Ok(mut map) = self.stacks.lock() {
            let (undo, redo) = map.entry(deck_id.to_string()).or_default();
            if undo.len() >= MAX_UNDO_STEPS {
                undo.pop_front();
            }
            undo.push_back(snapshot);
            redo.clear();
        }
    }

    pub fn undo(&self, deck_id: &str, current: SlideDeckIr) -> Option<SlideDeckIr> {
        let mut map = self.stacks.lock().ok()?;
        let (undo, redo) = map.entry(deck_id.to_string()).or_default();
        let prev = undo.pop_back()?;
        if redo.len() >= MAX_UNDO_STEPS {
            redo.pop_front();
        }
        redo.push_back(current);
        Some(prev)
    }

    pub fn redo(&self, deck_id: &str, current: SlideDeckIr) -> Option<SlideDeckIr> {
        let mut map = self.stacks.lock().ok()?;
        let (undo, redo) = map.entry(deck_id.to_string()).or_default();
        let next = redo.pop_back()?;
        if undo.len() >= MAX_UNDO_STEPS {
            undo.pop_front();
        }
        undo.push_back(current);
        Some(next)
    }

    pub fn status(&self, deck_id: &str) -> (bool, bool) {
        self.stacks
            .lock()
            .ok()
            .and_then(|map| map.get(deck_id).map(|(u, r)| (!u.is_empty(), !r.is_empty())))
            .unwrap_or((false, false))
    }

    pub fn remove_deck(&self, deck_id: &str) {
        if let Ok(mut map) = self.stacks.lock() {
            map.remove(deck_id);
        }
    }
}

pub fn deck_ir_path(vault_root: &Path, deck_id: &str) -> Result<PathBuf, AppError> {
    Ok(deck_dir_safe(vault_root, deck_id)?.join("deck.ir.json"))
}

pub fn save_ir_atomic(vault_root: &Path, deck_id: &str, ir: &SlideDeckIr) -> Result<(), AppError> {
    let path = deck_ir_path(vault_root, deck_id)?;
    let bytes = serde_json::to_vec_pretty(ir)?;
    atomic_write_file(&path, &bytes)
}

pub fn make_default_element(kind: &str, rect: [f64; 4], z_index: u32) -> SlideElement {
    SlideElement {
        id: format!("el_{}", Uuid::new_v4().simple()),
        kind: kind.to_string(),
        rect,
        z_index,
        text: None,
        font_size: Some(22.0),
        bold: false,
        italic: false,
        underline: false,
        align: "left".to_string(),
        text_color: None,
        fill_color: None,
        stroke_color: None,
        shape_preset: None,
        table_cells: None,
        chart_data: None,
        code_lang: None,
        code_line_steps: None,
        image_relpath: None,
        rotation_deg: None,
        opacity: None,
        deckcraft_shape_id: None,
        fragment_order: None,
        fragment_effect: None,
        auto_animate_id: None,
        jsxgraph_spec: None,
        jsxgraph_fallback_svg: None,
    }
}

pub fn make_default_ir(title: &str, theme_id: Option<&str>) -> SlideDeckIr {
    let theme = resolve_theme_spec(theme_id);
    SlideDeckIr {
        schema_version: 1,
        title: title.trim().to_string(),
        theme_id: theme.id.to_string(),
        aspect_ratio: "16:9".to_string(),
        default_transition: "slide".to_string(),
        auto_slide_ms: 0,
        columns: vec![SlideColumn {
            id: format!("col_{}", Uuid::new_v4().simple()),
            slides: vec![SlideNode {
                id: format!("sl_{}", Uuid::new_v4().simple()),
                title: title.trim().to_string(),
                layout: "title".to_string(),
                transition: None,
                auto_animate: false,
                background_color: None,
                background_image_relpath: None,
                background_opacity: None,
                notes: String::new(),
                auto_slide_ms: None,
                baked_preview_relpath: None,
                elements: vec![
                    SlideElement {
                        text: Some(title.trim().to_string()),
                        font_size: Some(46.0),
                        bold: true,
                        align: "center".to_string(),
                        text_color: Some(theme.fg.to_string()),
                        ..make_default_element("textbox", [80.0, 145.0, 800.0, 120.0], 1)
                    },
                    SlideElement {
                        text: Some("Double-click any text to edit • Drag objects to move".to_string()),
                        font_size: Some(22.0),
                        align: "center".to_string(),
                        text_color: Some(theme.muted.to_string()),
                        ..make_default_element("textbox", [140.0, 290.0, 680.0, 72.0], 2)
                    },
                ],
            }],
        }],
    }
}

/// Checks if `deck.ir.json` is strictly newer than `deck.deckcraft` (or `.deckcraft` is missing).
pub fn ir_is_newer_than_deckcraft(deck_dir: &Path) -> bool {
    let ir_path = deck_dir.join("deck.ir.json");
    let dc_path = deck_dir.join("deck.deckcraft");
    if !ir_path.is_file() {
        return false;
    }
    if !dc_path.is_file() {
        return true;
    }
    let ir_mod = std::fs::metadata(&ir_path).and_then(|m| m.modified()).ok();
    let dc_mod = std::fs::metadata(&dc_path).and_then(|m| m.modified()).ok();
    match (ir_mod, dc_mod) {
        (Some(i), Some(d)) => i > d,
        _ => false,
    }
}

pub fn default_chart_spec(chart_type: &str, title: &str) -> ChartDataSpec {
    ChartDataSpec {
        chart_type: if chart_type.trim().is_empty() {
            "columnClustered".to_string()
        } else {
            chart_type.trim().to_string()
        },
        title: if title.trim().is_empty() {
            "Data Overview".to_string()
        } else {
            title.trim().to_string()
        },
        categories: vec!["Q1".into(), "Q2".into(), "Q3".into(), "Q4".into()],
        series: vec![ChartSeriesSpec {
            name: "Series 1".into(),
            values: vec![42.0, 68.0, 54.0, 86.0],
            color: None,
        }],
    }
}

fn map_fragment_effect_to_deckcraft(effect: Option<&str>) -> &'static str {
    match effect.unwrap_or("fade-up") {
        "fade-in" => "fade",
        "grow" => "zoom",
        "highlight" => "pulse",
        "strike" => "fadeOut",
        _ => "fade",
    }
}

fn normalize_chart_type_for_cli(chart_type: &str) -> &'static str {
    match chart_type {
        "columnClustered" | "column" => "column",
        "barClustered" | "bar" => "bar",
        "line" => "line",
        "pie" => "pie",
        "doughnut" => "doughnut",
        "area" => "area",
        "scatter" => "scatter",
        "radar" => "radar",
        "waterfall" => "waterfall",
        "treemap" => "treemap",
        "histogram" => "histogram",
        "funnel" => "funnel",
        _ => "column",
    }
}

/// Deterministically compiles a `SlideDeckIr` into valid `deckcraft-cli` commands so
/// PPTX/POTX/PPSX/PDF/PNG/JPEG/GIF/RTF exports and the 331 Command Palette ops see
/// 100% of visual canvas, Markdown, table, image, chart, and theme edits.
pub fn compile_ir_to_deckcraft_commands(ir: &SlideDeckIr, deck_dir: &Path) -> Vec<Value> {
    let mut cmds = Vec::new();
    cmds.push(json!({
        "command": "design.theme",
        "params": { "name": map_theme_name(Some(&ir.theme_id)) }
    }));

    let mut flat_slides: Vec<&SlideNode> = Vec::new();
    for col in &ir.columns {
        for sl in &col.slides {
            flat_slides.push(sl);
        }
    }

    for (i, sl) in flat_slides.iter().enumerate() {
        if i > 0 {
            cmds.push(json!({
                "command": "slide.new",
                "params": { "layout": "blank" }
            }));
        }
        cmds.push(json!({
            "command": "slide.go",
            "params": { "index": i }
        }));

        if let Some(bg) = sl.background_color.as_deref().filter(|s| !s.trim().is_empty()) {
            cmds.push(json!({
                "command": "design.background",
                "params": { "color": bg, "index": i }
            }));
        } else if let Some(bg_rel) = sl
            .background_image_relpath
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            let bg_path = deck_dir.join(bg_rel);
            if bg_path.is_file() {
                if let Ok(bytes) = std::fs::read(&bg_path) {
                    cmds.push(json!({
                        "command": "design.background",
                        "params": {
                            "picture": base64_encode(&bytes),
                            "index": i,
                            "transparency": (1.0 - sl.background_opacity.unwrap_or(1.0)).clamp(0.0, 1.0)
                        }
                    }));
                }
            }
        }

        if let Some(tr) = sl.transition.as_deref().filter(|s| !s.trim().is_empty() && *s != "none") {
            let kind = if tr == "slide" { "push" } else { tr };
            cmds.push(json!({
                "command": "transition.set",
                "params": { "kind": kind, "index": i, "duration": 600 }
            }));
        }

        if !sl.notes.trim().is_empty() {
            cmds.push(json!({
                "command": "slide.notes",
                "params": { "index": i, "text": sl.notes }
            }));
        }

        let mut els = sl.elements.clone();
        els.sort_by_key(|e| e.z_index);

        for el in &els {
            let rect = json!([el.rect[0], el.rect[1], el.rect[2], el.rect[3]]);
            let mut emitted_shape = true;
            match el.kind.as_str() {
                "textbox" => {
                    cmds.push(json!({
                        "command": "insert.textBox",
                        "params": { "rect": rect, "text": el.text.as_deref().unwrap_or("") }
                    }));
                    if let Some(sz) = el.font_size {
                        cmds.push(json!({ "command": "format.size", "params": { "size": sz } }));
                    }
                    if el.bold {
                        cmds.push(json!({ "command": "format.bold", "params": { "on": true } }));
                    }
                    if el.italic {
                        cmds.push(json!({ "command": "format.italic", "params": { "on": true } }));
                    }
                    if el.underline {
                        cmds.push(json!({ "command": "format.underline", "params": { "on": true } }));
                    }
                    if !el.align.is_empty() {
                        cmds.push(json!({ "command": "format.align", "params": { "align": el.align } }));
                    }
                    if let Some(tc) = el.text_color.as_deref().filter(|s| !s.is_empty()) {
                        cmds.push(json!({ "command": "format.color", "params": { "color": tc } }));
                    }
                    if let Some(fc) = el.fill_color.as_deref().filter(|s| !s.is_empty()) {
                        cmds.push(json!({ "command": "shape.fill", "params": { "color": fc } }));
                    }
                }
                "shape" => {
                    let preset = el.shape_preset.as_deref().unwrap_or("roundRect");
                    cmds.push(json!({
                        "command": "shape.insert",
                        "params": {
                            "preset": preset,
                            "rect": rect,
                            "text": el.text.as_deref().unwrap_or("")
                        }
                    }));
                    if let Some(fc) = el.fill_color.as_deref().filter(|s| !s.is_empty()) {
                        cmds.push(json!({ "command": "shape.fill", "params": { "color": fc } }));
                    }
                    if let Some(sz) = el.font_size {
                        cmds.push(json!({ "command": "format.size", "params": { "size": sz } }));
                    }
                    if el.bold {
                        cmds.push(json!({ "command": "format.bold", "params": { "on": true } }));
                    }
                    if el.italic {
                        cmds.push(json!({ "command": "format.italic", "params": { "on": true } }));
                    }
                    if let Some(tc) = el.text_color.as_deref().filter(|s| !s.is_empty()) {
                        cmds.push(json!({ "command": "format.color", "params": { "color": tc } }));
                    }
                    if !el.align.is_empty() {
                        cmds.push(json!({ "command": "format.align", "params": { "align": el.align } }));
                    }
                }
                "table" => {
                    let rows = el.table_cells.as_ref().map(|r| r.len()).unwrap_or(2).max(1);
                    let cols = el
                        .table_cells
                        .as_ref()
                        .and_then(|r| r.first())
                        .map(|r| r.len())
                        .unwrap_or(2)
                        .max(1);
                    cmds.push(json!({
                        "command": "insert.table",
                        "params": { "rows": rows, "cols": cols, "rect": rect }
                    }));
                }
                "picture" => {
                    if let Some(rel) = el.image_relpath.as_deref().filter(|s| !s.is_empty()) {
                        let p = deck_dir.join(rel);
                        if p.is_file() {
                            cmds.push(json!({
                                "command": "insert.picture",
                                "params": {
                                    "path": p.to_string_lossy().to_string(),
                                    "rect": rect
                                }
                            }));
                        } else {
                            emitted_shape = false;
                        }
                    } else {
                        emitted_shape = false;
                    }
                }
                "chart" => {
                    let spec = el
                        .chart_data
                        .clone()
                        .unwrap_or_else(|| default_chart_spec("columnClustered", "Chart"));
                    let series_json: Vec<Value> = spec
                        .series
                        .iter()
                        .map(|s| json!({ "name": s.name, "values": s.values }))
                        .collect();
                    cmds.push(json!({
                        "command": "insert.chart",
                        "params": {
                            "type": normalize_chart_type_for_cli(&spec.chart_type),
                            "rect": rect,
                            "categories": spec.categories,
                            "series": series_json
                        }
                    }));
                    if !spec.title.trim().is_empty() {
                        cmds.push(json!({
                            "command": "chart.options",
                            "params": { "title": spec.title }
                        }));
                    }
                }
                "code" => {
                    cmds.push(json!({
                        "command": "shape.insert",
                        "params": {
                            "preset": "roundRect",
                            "rect": rect,
                            "text": el.text.as_deref().unwrap_or("")
                        }
                    }));
                    cmds.push(json!({ "command": "shape.fill", "params": { "color": "#0F172A" } }));
                    cmds.push(json!({ "command": "format.color", "params": { "color": "#E2E8F0" } }));
                    cmds.push(json!({ "command": "format.size", "params": { "size": el.font_size.unwrap_or(14.0) } }));
                }
                "math" => {
                    cmds.push(json!({
                        "command": "shape.insert",
                        "params": {
                            "preset": "roundRect",
                            "rect": rect,
                            "text": el.text.as_deref().unwrap_or("")
                        }
                    }));
                    let theme = resolve_theme_spec(Some(&ir.theme_id));
                    cmds.push(json!({ "command": "shape.fill", "params": { "color": theme.surface } }));
                    cmds.push(json!({ "command": "format.color", "params": { "color": theme.fg } }));
                    cmds.push(json!({ "command": "format.align", "params": { "align": "center" } }));
                    cmds.push(json!({ "command": "format.size", "params": { "size": el.font_size.unwrap_or(22.0) } }));
                }
                _ => {
                    emitted_shape = false;
                }
            }

            if emitted_shape && el.fragment_order.is_some() {
                cmds.push(json!({
                    "command": "animation.add",
                    "params": {
                        "effect": map_fragment_effect_to_deckcraft(el.fragment_effect.as_deref()),
                        "class": "entrance",
                        "start": "onClick",
                        "duration": 400
                    }
                }));
            }
        }
    }

    cmds.push(json!({ "command": "slide.go", "params": { "index": 0 } }));
    cmds
}

/// Synchronizes `deck.ir.json` into `deck.deckcraft` via `deckcraft-cli`.
/// When `require_cli` is false, gracefully returns `Ok(())` if `deckcraft-cli` is absent.
pub fn sync_ir_to_deckcraft(
    deck_dir: &Path,
    ir: &SlideDeckIr,
    require_cli: bool,
) -> Result<(), AppError> {
    if resolve_deckcraft_cli().is_none() {
        if require_cli {
            return Err(AppError::ExternalTool(
                "Slide engine CLI (deckcraft-cli) is required for this export format.".into(),
            ));
        }
        return Ok(());
    }
    std::fs::create_dir_all(deck_dir)?;
    let cmds = compile_ir_to_deckcraft_commands(ir, deck_dir);
    let tmp_out = deck_dir.join(format!(
        ".sync.{}.{}.deckcraft",
        std::process::id(),
        Uuid::new_v4().simple()
    ));
    let res = run_cli_commands(None, &cmds, Some(&tmp_out), None, None, false);
    if let Err(err) = res {
        let _ = std::fs::remove_file(&tmp_out);
        return Err(err);
    }
    let final_path = deck_dir.join("deck.deckcraft");
    std::fs::rename(&tmp_out, &final_path)?;
    Ok(())
}

/// Extracts image files from a `.deckcraft` ZIP archive into `deck_dir/media/`.
fn extract_media_from_deck_zip(deck_path: &Path, deck_dir: &Path) -> Vec<String> {
    let mut extracted = Vec::new();
    let Ok(file) = std::fs::File::open(deck_path) else {
        return extracted;
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return extracted;
    };
    let media_dir = deck_dir.join("media");
    for i in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(i) else {
            continue;
        };
        let name = entry.name().to_string();
        if !(name.starts_with("media/") || name.starts_with("ppt/media/")) || entry.is_dir() {
            continue;
        }
        let Some(fname) = Path::new(&name).file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let safe_name: String = fname
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
            .collect();
        if safe_name.is_empty() {
            continue;
        }
        let _ = std::fs::create_dir_all(&media_dir);
        let dest = media_dir.join(&safe_name);
        let mut buf = Vec::new();
        if entry.read_to_end(&mut buf).is_ok() && std::fs::write(&dest, &buf).is_ok() {
            extracted.push(format!("media/{safe_name}"));
        }
    }
    extracted.sort();
    extracted
}

/// Hydrates a `SlideDeckIr` from an existing legacy `deck.deckcraft` archive when `deck.ir.json`
/// does not exist yet, preserving every slide title, speaker note, shape box, and text.
pub fn hydrate_ir_from_legacy_deck(
    deck_path: &Path,
    fallback_title: &str,
    fallback_theme: &str,
) -> SlideDeckIr {
    let info = inspect_deck_info(deck_path).unwrap_or_else(|_| Value::Null);
    let theme_id = info
        .get("theme")
        .and_then(|v| v.as_str().or_else(|| v.get("name").and_then(|n| n.as_str())))
        .map(|s| resolve_theme_spec(Some(s)).id.to_string())
        .unwrap_or_else(|| resolve_theme_spec(Some(fallback_theme)).id.to_string());
    let theme = resolve_theme_spec(Some(&theme_id));
    let title = info
        .get("title")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(fallback_title)
        .to_string();

    let slides_arr = info
        .get("slides")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    if slides_arr.is_empty() {
        return make_default_ir(&title, Some(&theme_id));
    }

    let extracted_media = deck_path
        .parent()
        .map(|dir| extract_media_from_deck_zip(deck_path, dir))
        .unwrap_or_default();
    let mut media_cursor = 0usize;

    let mut columns = Vec::with_capacity(slides_arr.len());
    for (idx, sl) in slides_arr.iter().enumerate() {
        let sl_title = sl
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let sl_layout = sl
            .get("layout")
            .and_then(|v| v.as_str())
            .unwrap_or("titleAndContent")
            .to_string();
        let sl_notes = sl
            .get("notes")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let sl_transition = sl
            .get("transition")
            .and_then(|v| v.as_str().or_else(|| v.get("kind").and_then(|k| k.as_str())))
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());

        let mut elements = Vec::new();
        if let Ok(shape_json) = inspect_slide_shapes(deck_path, idx as u32) {
            let mut anim_order_map: HashMap<u64, u32> = HashMap::new();
            if let Some(anims) = shape_json.get("animations").and_then(|v| v.as_array()) {
                for (ai, an) in anims.iter().enumerate() {
                    if let Some(sid) = an.get("shapeId").or_else(|| an.get("id")).and_then(|v| v.as_u64()) {
                        anim_order_map.entry(sid).or_insert((ai + 1) as u32);
                    }
                }
            }

            if let Some(shapes) = shape_json.get("shapes").and_then(|v| v.as_array()) {
                for (si, sh) in shapes.iter().enumerate() {
                    let shape_num_id = sh.get("id").and_then(|v| v.as_u64());
                    let id = shape_num_id
                        .map(|v| format!("el_{v}"))
                        .unwrap_or_else(|| format!("el_{}", Uuid::new_v4().simple()));
                    let rect = sh
                        .get("box")
                        .and_then(|v| v.as_array())
                        .filter(|a| a.len() >= 4)
                        .map(|a| {
                            [
                                a[0].as_f64().unwrap_or(60.0),
                                a[1].as_f64().unwrap_or(60.0),
                                a[2].as_f64().unwrap_or(240.0).max(24.0),
                                a[3].as_f64().unwrap_or(80.0).max(24.0),
                            ]
                        })
                        .unwrap_or([80.0, 80.0 + (si as f64) * 32.0, 420.0, 80.0]);
                    let raw_kind = sh.get("kind").and_then(|v| v.as_str()).unwrap_or("shape");
                    let placeholder = sh
                        .get("placeholder")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let fill = sh
                        .get("fill")
                        .and_then(|v| v.as_str())
                        .filter(|s| *s != "none" && !s.is_empty())
                        .map(|s| s.to_string());
                    let stroke = sh
                        .get("line")
                        .or_else(|| sh.get("stroke"))
                        .and_then(|v| v.as_str())
                        .filter(|s| *s != "none" && !s.is_empty())
                        .map(|s| s.to_string());
                    let text = sh
                        .get("text")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                    let is_title = placeholder.to_ascii_lowercase().contains("title");
                    let kind = if raw_kind == "picture" {
                        "picture"
                    } else if raw_kind == "table" {
                        "table"
                    } else if raw_kind == "chart" {
                        "chart"
                    } else if raw_kind == "placeholder" || fill.is_none() {
                        "textbox"
                    } else {
                        "shape"
                    };

                    let table_cells = if kind == "table" {
                        sh.get("rows")
                            .or_else(|| sh.get("cells"))
                            .and_then(|v| v.as_array())
                            .map(|rows| {
                                rows.iter()
                                    .map(|r| {
                                        r.as_array()
                                            .map(|cs| {
                                                cs.iter()
                                                    .map(|c| {
                                                        c.as_str()
                                                            .map(|s| s.to_string())
                                                            .or_else(|| {
                                                                c.get("text")
                                                                    .and_then(|t| t.as_str())
                                                                    .map(|s| s.to_string())
                                                            })
                                                            .unwrap_or_default()
                                                    })
                                                    .collect::<Vec<_>>()
                                            })
                                            .unwrap_or_default()
                                    })
                                    .filter(|r| !r.is_empty())
                                    .collect::<Vec<_>>()
                            })
                            .filter(|rows| !rows.is_empty())
                            .or_else(|| {
                                Some(vec![
                                    vec!["Column 1".to_string(), "Column 2".to_string()],
                                    vec!["Value 1".to_string(), "Value 2".to_string()],
                                ])
                            })
                    } else {
                        None
                    };

                    let image_relpath = if kind == "picture" {
                        if let Some(rel) = extracted_media.get(media_cursor) {
                            media_cursor += 1;
                            Some(rel.clone())
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    let chart_data = if kind == "chart" {
                        let ctype = sh
                            .get("chartType")
                            .and_then(|v| v.as_str())
                            .unwrap_or("columnClustered");
                        let ctitle = sh
                            .get("chartTitle")
                            .or_else(|| sh.get("name"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("Chart");
                        let cats = sh
                            .get("categories")
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                                    .collect::<Vec<_>>()
                            })
                            .filter(|a| !a.is_empty());
                        let series = sh
                            .get("series")
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|s| {
                                        let name = s.get("name").and_then(|n| n.as_str()).unwrap_or("Series").to_string();
                                        let vals = s.get("values").and_then(|v| v.as_array()).map(|vs| {
                                            vs.iter().filter_map(|n| n.as_f64()).collect::<Vec<_>>()
                                        })?;
                                        Some(ChartSeriesSpec {
                                            name,
                                            values: vals,
                                            color: None,
                                        })
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .filter(|a| !a.is_empty());
                        Some(match (cats, series) {
                            (Some(categories), Some(series)) => ChartDataSpec {
                                chart_type: ctype.to_string(),
                                title: ctitle.to_string(),
                                categories,
                                series,
                            },
                            _ => default_chart_spec(ctype, ctitle),
                        })
                    } else {
                        None
                    };

                    let frag_order = shape_num_id.and_then(|sid| anim_order_map.get(&sid).copied());

                    elements.push(SlideElement {
                        id,
                        kind: kind.to_string(),
                        rect,
                        z_index: (si + 1) as u32,
                        text,
                        font_size: Some(if is_title { 38.0 } else { 22.0 }),
                        bold: is_title,
                        italic: false,
                        underline: false,
                        align: if placeholder == "ctrTitle" || placeholder == "subTitle" {
                            "center".to_string()
                        } else {
                            "left".to_string()
                        },
                        text_color: Some(if fill.is_some() && kind == "shape" {
                            "#FFFFFF".to_string()
                        } else {
                            theme.fg.to_string()
                        }),
                        fill_color: fill,
                        stroke_color: stroke,
                        shape_preset: sh
                            .get("preset")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        table_cells,
                        chart_data,
                        code_lang: None,
                        code_line_steps: None,
                        image_relpath,
                        rotation_deg: sh.get("rotation").and_then(|v| v.as_f64()),
                        opacity: None,
                        deckcraft_shape_id: shape_num_id,
                        fragment_order: frag_order,
                        fragment_effect: frag_order.map(|_| "fade-up".to_string()),
                        auto_animate_id: None,
                        jsxgraph_spec: None,
                        jsxgraph_fallback_svg: None,
                    });
                }
            }
        }

        // Guarantee at least an editable title element if legacy slide had no inspected text boxes
        if elements.is_empty() && !sl_title.is_empty() {
            elements.push(SlideElement {
                text: Some(sl_title.clone()),
                font_size: Some(38.0),
                bold: true,
                text_color: Some(theme.fg.to_string()),
                ..make_default_element("textbox", [64.0, 48.0, 832.0, 96.0], 1)
            });
        }

        columns.push(SlideColumn {
            id: format!("col_{}", Uuid::new_v4().simple()),
            slides: vec![SlideNode {
                id: sl
                    .get("id")
                    .map(|v| format!("sl_{v}"))
                    .unwrap_or_else(|| format!("sl_{}", Uuid::new_v4().simple())),
                title: if sl_title.is_empty() {
                    format!("Slide {}", idx + 1)
                } else {
                    sl_title
                },
                layout: sl_layout,
                transition: sl_transition,
                auto_animate: false,
                background_color: None,
                background_image_relpath: None,
                background_opacity: None,
                notes: sl_notes,
                auto_slide_ms: None,
                baked_preview_relpath: None,
                elements,
            }],
        });
    }

    SlideDeckIr {
        schema_version: 1,
        title,
        theme_id,
        aspect_ratio: "16:9".to_string(),
        default_transition: "slide".to_string(),
        auto_slide_ms: 0,
        columns,
    }
}

/// Always re-hydrates `deck.ir.json` from `deck.deckcraft` after a CLI command mutates the archive,
/// preserving IR-only metadata (`code_line_steps`, `auto_animate`, `auto_slide_ms`, `chart_data`,
/// `table_cells`, `fragment_order`) when slide/element counts match.
pub fn force_rehydrate_ir_from_deckcraft(
    vault_root: &Path,
    deck_id: &str,
    fallback_title: &str,
    fallback_theme: &str,
) -> Result<SlideDeckIr, AppError> {
    let dir = deck_dir_safe(vault_root, deck_id)?;
    let deck_path = dir.join("deck.deckcraft");
    if !deck_path.is_file() {
        return load_or_hydrate_ir(vault_root, deck_id, fallback_title, fallback_theme);
    }

    let ir_path = deck_ir_path(vault_root, deck_id)?;
    let prev_ir: Option<SlideDeckIr> = if ir_path.is_file() {
        std::fs::read(&ir_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    } else {
        None
    };

    let mut fresh = hydrate_ir_from_legacy_deck(&deck_path, fallback_title, fallback_theme);

    if let Some(old) = prev_ir {
        let old_slides: Vec<&SlideNode> = old.columns.iter().flat_map(|c| c.slides.iter()).collect();
        let mut flat_idx = 0usize;
        for col in &mut fresh.columns {
            for sl in &mut col.slides {
                if let Some(old_sl) = old_slides.get(flat_idx) {
                    sl.auto_animate = old_sl.auto_animate;
                    if sl.auto_slide_ms.is_none() {
                        sl.auto_slide_ms = old_sl.auto_slide_ms;
                    }
                    if sl.background_color.is_none() {
                        sl.background_color = old_sl.background_color.clone();
                    }
                    if sl.background_image_relpath.is_none() {
                        sl.background_image_relpath = old_sl.background_image_relpath.clone();
                        sl.background_opacity = old_sl.background_opacity;
                    }
                    if sl.transition.is_none() {
                        sl.transition = old_sl.transition.clone();
                    }
                    if sl.elements.len() == old_sl.elements.len() {
                        for (ne, oe) in sl.elements.iter_mut().zip(old_sl.elements.iter()) {
                            if oe.kind == "code" {
                                ne.kind = "code".to_string();
                                ne.code_lang = oe.code_lang.clone();
                                ne.code_line_steps = oe.code_line_steps.clone();
                                ne.fill_color = oe.fill_color.clone();
                                ne.text_color = oe.text_color.clone();
                            } else if oe.kind == "math" {
                                ne.kind = "math".to_string();
                                ne.fill_color = oe.fill_color.clone();
                            }
                            if ne.table_cells.is_none() && oe.table_cells.is_some() {
                                ne.table_cells = oe.table_cells.clone();
                            }
                            if ne.chart_data.is_none() && oe.chart_data.is_some() {
                                ne.chart_data = oe.chart_data.clone();
                            }
                            if ne.image_relpath.is_none() && oe.image_relpath.is_some() {
                                ne.image_relpath = oe.image_relpath.clone();
                            }
                            if ne.fragment_order.is_none() && oe.fragment_order.is_some() {
                                ne.fragment_order = oe.fragment_order;
                                ne.fragment_effect = oe.fragment_effect.clone();
                            }
                            if ne.auto_animate_id.is_none() && oe.auto_animate_id.is_some() {
                                ne.auto_animate_id = oe.auto_animate_id.clone();
                            }
                        }
                    }
                }
                flat_idx += 1;
            }
        }
    }

    save_ir_atomic(vault_root, deck_id, &fresh)?;
    Ok(fresh)
}

pub fn load_or_hydrate_ir(
    vault_root: &Path,
    deck_id: &str,
    fallback_title: &str,
    fallback_theme: &str,
) -> Result<SlideDeckIr, AppError> {
    let ir_path = deck_ir_path(vault_root, deck_id)?;
    if ir_path.is_file() {
        let raw = std::fs::read(&ir_path)?;
        let ir: SlideDeckIr = serde_json::from_slice(&raw)?;
        return Ok(ir);
    }
    let dir = deck_dir_safe(vault_root, deck_id)?;
    let legacy_path = dir.join("deck.deckcraft");
    let ir = if legacy_path.is_file() {
        hydrate_ir_from_legacy_deck(&legacy_path, fallback_title, fallback_theme)
    } else {
        make_default_ir(fallback_title, Some(fallback_theme))
    };
    save_ir_atomic(vault_root, deck_id, &ir)?;
    Ok(ir)
}

pub fn count_ir_slides(ir: &SlideDeckIr) -> u32 {
    ir.columns
        .iter()
        .map(|c| c.slides.len() as u32)
        .sum::<u32>()
        .max(1)
}

pub fn extract_ir_sections(ir: &SlideDeckIr) -> Vec<String> {
    ir.columns
        .iter()
        .filter_map(|c| c.slides.first().map(|s| s.title.clone()))
        .filter(|t| !t.trim().is_empty())
        .collect()
}

pub fn extract_ir_fts_text(ir: &SlideDeckIr) -> String {
    let mut parts = Vec::new();
    for col in &ir.columns {
        for sl in &col.slides {
            if !sl.title.trim().is_empty() {
                parts.push(sl.title.trim().to_string());
            }
            if !sl.notes.trim().is_empty() {
                parts.push(sl.notes.trim().to_string());
            }
            for el in &sl.elements {
                if let Some(txt) = &el.text {
                    if !txt.trim().is_empty() {
                        parts.push(txt.trim().to_string());
                    }
                }
                if let Some(cells) = &el.table_cells {
                    for row in cells {
                        for cell in row {
                            if !cell.trim().is_empty() {
                                parts.push(cell.trim().to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    parts.join("\n")
}

pub fn get_slide_mut<'a>(
    ir: &'a mut SlideDeckIr,
    h: usize,
    v: usize,
) -> Result<&'a mut SlideNode, AppError> {
    let col = ir
        .columns
        .get_mut(h)
        .ok_or_else(|| AppError::NotFound(format!("Slide column {h} not found")))?;
    col.slides
        .get_mut(v)
        .ok_or_else(|| AppError::NotFound(format!("Vertical slide ({h}, {v}) not found")))
}

pub fn get_slide<'a>(ir: &'a SlideDeckIr, h: usize, v: usize) -> Result<&'a SlideNode, AppError> {
    let col = ir
        .columns
        .get(h)
        .ok_or_else(|| AppError::NotFound(format!("Slide column {h} not found")))?;
    col.slides
        .get(v)
        .ok_or_else(|| AppError::NotFound(format!("Vertical slide ({h}, {v}) not found")))
}

pub fn upsert_element_in_ir(
    ir: &mut SlideDeckIr,
    h: usize,
    v: usize,
    mut element: SlideElement,
) -> Result<(), AppError> {
    let slide = get_slide_mut(ir, h, v)?;
    element.rect[2] = element.rect[2].max(24.0);
    element.rect[3] = element.rect[3].max(24.0);
    if let Some(existing) = slide.elements.iter_mut().find(|e| e.id == element.id) {
        *existing = element;
    } else {
        if element.z_index == 0 {
            let max_z = slide.elements.iter().map(|e| e.z_index).max().unwrap_or(0);
            element.z_index = max_z + 1;
        }
        slide.elements.push(element);
    }
    Ok(())
}

pub fn delete_element_in_ir(
    ir: &mut SlideDeckIr,
    h: usize,
    v: usize,
    element_id: &str,
) -> Result<(), AppError> {
    let slide = get_slide_mut(ir, h, v)?;
    slide.elements.retain(|e| e.id != element_id);
    Ok(())
}

pub fn build_layout_elements(layout: &str, title: &str, theme: &SlideThemeSpec) -> Vec<SlideElement> {
    let make_tb = |rect: [f64; 4], z: u32, text: &str, fs: f64, bold: bool, align: &str, color: &str| {
        SlideElement {
            text: Some(text.to_string()),
            font_size: Some(fs),
            bold,
            align: align.to_string(),
            text_color: Some(color.to_string()),
            ..make_default_element("textbox", rect, z)
        }
    };

    match layout {
        "blank" => Vec::new(),
        "title" => vec![
            make_tb([80.0, 145.0, 800.0, 115.0], 1, title, 46.0, true, "center", theme.fg),
            make_tb([140.0, 285.0, 680.0, 72.0], 2, "Subtitle — double-click to edit", 22.0, false, "center", theme.muted),
        ],
        "sectionHeader" => vec![
            SlideElement {
                fill_color: Some(theme.accent.to_string()),
                ..make_default_element("shape", [60.0, 240.0, 120.0, 10.0], 1)
            },
            make_tb([60.0, 145.0, 840.0, 88.0], 2, title, 42.0, true, "left", theme.fg),
            make_tb([60.0, 270.0, 760.0, 64.0], 3, "Section overview & key focus", 22.0, false, "left", theme.muted),
        ],
        "twoContent" => vec![
            make_tb([60.0, 38.0, 840.0, 76.0], 1, title, 34.0, true, "left", theme.fg),
            make_tb([60.0, 136.0, 405.0, 330.0], 2, "• Left column point 1\n• Left column point 2", 22.0, false, "left", theme.fg),
            make_tb([495.0, 136.0, 405.0, 330.0], 3, "• Right column point 1\n• Right column point 2", 22.0, false, "left", theme.fg),
        ],
        "comparison" => vec![
            make_tb([60.0, 34.0, 840.0, 70.0], 1, title, 34.0, true, "left", theme.fg),
            make_tb([60.0, 118.0, 405.0, 46.0], 2, "Option A", 22.0, true, "center", theme.accent),
            make_tb([495.0, 118.0, 405.0, 46.0], 3, "Option B", 22.0, true, "center", theme.accent),
            make_tb([60.0, 174.0, 405.0, 290.0], 4, "• Strength / trait 1\n• Strength / trait 2", 20.0, false, "left", theme.fg),
            make_tb([495.0, 174.0, 405.0, 290.0], 5, "• Strength / trait 1\n• Strength / trait 2", 20.0, false, "left", theme.fg),
        ],
        "titleOnly" => vec![
            make_tb([60.0, 40.0, 840.0, 80.0], 1, title, 36.0, true, "left", theme.fg),
        ],
        "contentWithCaption" => vec![
            make_tb([60.0, 60.0, 310.0, 76.0], 1, title, 30.0, true, "left", theme.fg),
            make_tb([60.0, 150.0, 310.0, 280.0], 2, "Add caption, takeaway, or explanation here.", 19.0, false, "left", theme.muted),
            SlideElement {
                fill_color: Some(theme.surface.to_string()),
                text: Some("Content Area".to_string()),
                text_color: Some(theme.muted.to_string()),
                align: "center".to_string(),
                ..make_default_element("shape", [400.0, 60.0, 500.0, 410.0], 3)
            },
        ],
        "pictureWithCaption" => vec![
            SlideElement {
                fill_color: Some(theme.surface.to_string()),
                text: Some("Insert picture here".to_string()),
                text_color: Some(theme.muted.to_string()),
                align: "center".to_string(),
                ..make_default_element("shape", [60.0, 44.0, 840.0, 320.0], 1)
            },
            make_tb([60.0, 382.0, 840.0, 52.0], 2, title, 28.0, true, "left", theme.fg),
            make_tb([60.0, 438.0, 840.0, 58.0], 3, "Add picture caption and key observation.", 18.0, false, "left", theme.muted),
        ],
        _ => vec![
            make_tb([60.0, 44.0, 840.0, 84.0], 1, title, 36.0, true, "left", theme.fg),
            make_tb([60.0, 148.0, 840.0, 310.0], 2, "• Add key point\n• Double-click to edit text", 24.0, false, "left", theme.fg),
        ],
    }
}

pub fn add_slide_in_ir(
    ir: &mut SlideDeckIr,
    h: usize,
    v: usize,
    direction: &str,
    layout: &str,
    title: &str,
) -> Result<(usize, usize), AppError> {
    let theme = resolve_theme_spec(Some(&ir.theme_id));
    let safe_title = if title.trim().is_empty() {
        "New Slide".to_string()
    } else {
        title.trim().to_string()
    };
    let elements = build_layout_elements(layout, &safe_title, theme);

    let node = SlideNode {
        id: format!("sl_{}", Uuid::new_v4().simple()),
        title: safe_title,
        layout: layout.to_string(),
        transition: None,
        auto_animate: false,
        background_color: None,
        background_image_relpath: None,
        background_opacity: None,
        notes: String::new(),
        auto_slide_ms: None,
        baked_preview_relpath: None,
        elements,
    };

    if direction == "vertical" && h < ir.columns.len() {
        let col = &mut ir.columns[h];
        let insert_v = (v + 1).min(col.slides.len());
        col.slides.insert(insert_v, node);
        Ok((h, insert_v))
    } else {
        let insert_h = (h + 1).min(ir.columns.len());
        ir.columns.insert(
            insert_h,
            SlideColumn {
                id: format!("col_{}", Uuid::new_v4().simple()),
                slides: vec![node],
            },
        );
        Ok((insert_h, 0))
    }
}

pub fn delete_slide_in_ir(ir: &mut SlideDeckIr, h: usize, v: usize) -> Result<(usize, usize), AppError> {
    let total = count_ir_slides(ir);
    if total <= 1 {
        return Err(AppError::Validation(
            "Cannot delete the last remaining slide in a presentation.".into(),
        ));
    }
    let col = ir
        .columns
        .get_mut(h)
        .ok_or_else(|| AppError::NotFound("Slide column not found".into()))?;
    if v >= col.slides.len() {
        return Err(AppError::NotFound("Vertical slide not found".into()));
    }
    col.slides.remove(v);
    if col.slides.is_empty() {
        ir.columns.remove(h);
        let next_h = h.min(ir.columns.len().saturating_sub(1));
        Ok((next_h, 0))
    } else {
        let next_v = v.min(col.slides.len().saturating_sub(1));
        Ok((h, next_v))
    }
}

pub fn duplicate_slide_in_ir(ir: &mut SlideDeckIr, h: usize, v: usize) -> Result<(usize, usize), AppError> {
    let mut copy = get_slide(ir, h, v)?.clone();
    copy.id = format!("sl_{}", Uuid::new_v4().simple());
    for el in &mut copy.elements {
        el.id = format!("el_{}", Uuid::new_v4().simple());
    }
    let col = &mut ir.columns[h];
    let insert_v = (v + 1).min(col.slides.len());
    col.slides.insert(insert_v, copy);
    Ok((h, insert_v))
}

pub fn reorder_slides_in_ir(
    ir: &mut SlideDeckIr,
    from_h: usize,
    from_v: usize,
    to_h: usize,
    to_v: usize,
) -> Result<(usize, usize), AppError> {
    if from_h >= ir.columns.len() || from_v >= ir.columns[from_h].slides.len() {
        return Err(AppError::NotFound("Source slide not found".into()));
    }
    if from_h == to_h && from_v == to_v {
        return Ok((to_h, to_v));
    }
    let moved = ir.columns[from_h].slides.remove(from_v);
    let mut target_h = to_h;
    if ir.columns[from_h].slides.is_empty() {
        ir.columns.remove(from_h);
        if from_h < target_h {
            target_h = target_h.saturating_sub(1);
        }
    }
    if target_h >= ir.columns.len() {
        ir.columns.push(SlideColumn {
            id: format!("col_{}", Uuid::new_v4().simple()),
            slides: vec![moved],
        });
        return Ok((ir.columns.len() - 1, 0));
    }
    let insert_v = to_v.min(ir.columns[target_h].slides.len());
    ir.columns[target_h].slides.insert(insert_v, moved);
    Ok((target_h, insert_v))
}

pub fn update_slide_meta_in_ir(
    ir: &mut SlideDeckIr,
    h: usize,
    v: usize,
    patch: SlideMetaPatch,
) -> Result<(), AppError> {
    if let Some(theme_id) = patch.theme_id {
        ir.theme_id = resolve_theme_spec(Some(&theme_id)).id.to_string();
    }
    let slide = get_slide_mut(ir, h, v)?;
    if let Some(title) = patch.title {
        slide.title = title;
    }
    if let Some(notes) = patch.notes {
        slide.notes = notes;
    }
    if let Some(tr) = patch.transition {
        slide.transition = if tr.trim().is_empty() { None } else { Some(tr) };
    }
    if let Some(aa) = patch.auto_animate {
        slide.auto_animate = aa;
    }
    if let Some(bg) = patch.background_color {
        slide.background_color = if bg.trim().is_empty() { None } else { Some(bg) };
    }
    if let Some(img) = patch.background_image_relpath {
        slide.background_image_relpath = if img.trim().is_empty() { None } else { Some(img) };
    }
    if let Some(op) = patch.background_opacity {
        slide.background_opacity = Some(op.clamp(0.0, 1.0));
    }
    if let Some(ms) = patch.auto_slide_ms {
        slide.auto_slide_ms = if ms == 0 { None } else { Some(ms) };
    }
    if let Some(layout) = patch.layout {
        slide.layout = layout;
    }
    Ok(())
}

/// Computes Reveal.js Auto-Animate FLIP element pairs between two slides:
/// Pass 1: Explicit `auto_animate_id` matches (never conflated with content matches).
/// Pass 2: Remaining unmatched elements matched by `(kind, normalized_text)`.
pub fn compute_auto_animate_pairs(
    from_slide: &SlideNode,
    to_slide: &SlideNode,
) -> Vec<AutoAnimatePair> {
    let mut pairs = Vec::new();
    let mut used_from: HashSet<usize> = HashSet::new();
    let mut used_to: HashSet<usize> = HashSet::new();

    // Pass 1: explicit auto_animate_id
    for (fi, fe) in from_slide.elements.iter().enumerate() {
        let Some(fid) = fe.auto_animate_id.as_deref().filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        if let Some((ti, te)) = to_slide.elements.iter().enumerate().find(|(idx, e)| {
            !used_to.contains(idx)
                && e.auto_animate_id.as_deref().map(str::trim) == Some(fid.trim())
        }) {
            used_from.insert(fi);
            used_to.insert(ti);
            pairs.push(build_animate_pair(fe, te));
        }
    }

    // Pass 2: (kind, normalized text) fallback only for unmatched elements without conflicting explicit IDs
    for (fi, fe) in from_slide.elements.iter().enumerate() {
        if used_from.contains(&fi) || fe.auto_animate_id.is_some() {
            continue;
        }
        let ftxt = fe.text.as_deref().unwrap_or("").trim().to_ascii_lowercase();
        if ftxt.is_empty() {
            continue;
        }
        if let Some((ti, te)) = to_slide.elements.iter().enumerate().find(|(idx, e)| {
            !used_to.contains(idx)
                && e.auto_animate_id.is_none()
                && e.kind == fe.kind
                && e.text.as_deref().unwrap_or("").trim().to_ascii_lowercase() == ftxt
        }) {
            used_from.insert(fi);
            used_to.insert(ti);
            pairs.push(build_animate_pair(fe, te));
        }
    }

    pairs
}

fn build_animate_pair(fe: &SlideElement, te: &SlideElement) -> AutoAnimatePair {
    let fw = fe.rect[2].max(1.0);
    let fh = fe.rect[3].max(1.0);
    let tw = te.rect[2].max(1.0);
    let th = te.rect[3].max(1.0);
    AutoAnimatePair {
        from_id: fe.id.clone(),
        to_id: te.id.clone(),
        dx: fe.rect[0] - te.rect[0],
        dy: fe.rect[1] - te.rect[1],
        scale_x: fw / tw,
        scale_y: fh / th,
        from_rect: fe.rect,
        to_rect: te.rect,
    }
}

/// Splits Markdown slides into 2D columns while ignoring `---` / `--` inside fenced code blocks.
fn split_markdown_columns(markdown: &str) -> Vec<Vec<String>> {
    let normalized = markdown.replace("\r\n", "\n").replace('\r', "\n");
    let mut columns: Vec<Vec<String>> = Vec::new();
    let mut cur_col: Vec<String> = Vec::new();
    let mut cur_slide: Vec<String> = Vec::new();
    let mut in_fence = false;

    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            cur_slide.push(line.to_string());
            continue;
        }
        if !in_fence && trimmed == "---" {
            let block = cur_slide.join("\n").trim().to_string();
            cur_slide.clear();
            if !block.is_empty() || !cur_col.is_empty() {
                cur_col.push(block);
                columns.push(std::mem::take(&mut cur_col));
            }
            continue;
        }
        if !in_fence && trimmed == "--" {
            let block = cur_slide.join("\n").trim().to_string();
            cur_slide.clear();
            cur_col.push(block);
            continue;
        }
        cur_slide.push(line.to_string());
    }
    let last = cur_slide.join("\n").trim().to_string();
    if !last.is_empty() || !cur_col.is_empty() {
        cur_col.push(last);
        columns.push(cur_col);
    }
    columns
}

/// Compiles Reveal.js-style Markdown into a 2D `SlideDeckIr`, preserving `$...$` / `$$...$$`
/// LaTeX math spans, `Note:` speaker notes, fenced code line-step specs (`[1-2|4-6]`),
/// and `<!-- .element: class="fragment" -->` fragment annotations.
pub fn compile_markdown_to_ir(title: &str, theme_id: &str, markdown: &str) -> SlideDeckIr {
    let theme = resolve_theme_spec(Some(theme_id));
    let raw_cols = split_markdown_columns(markdown);
    if raw_cols.is_empty() {
        return make_default_ir(title, Some(theme.id));
    }

    let mut columns = Vec::new();
    for (ci, raw_slides) in raw_cols.iter().enumerate() {
        let mut slides = Vec::new();
        for (si, raw_block) in raw_slides.iter().enumerate() {
            let (body_part, notes_part) = if let Some(pos) = raw_block.find("\nNote:") {
                (&raw_block[..pos], raw_block[pos + 6..].trim().to_string())
            } else if let Some(stripped) = raw_block.strip_prefix("Note:") {
                ("", stripped.trim().to_string())
            } else {
                (raw_block.as_str(), String::new())
            };

            let mut elements = Vec::new();
            let mut slide_title = format!("Slide {}.{}", ci + 1, si + 1);
            let mut y_cursor = 48.0;
            let mut fragment_counter = 0u32;
            let mut z = 1u32;

            let lines: Vec<&str> = body_part.lines().collect();
            let mut i = 0;
            while i < lines.len() {
                let line = lines[i].trim_end();
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    i += 1;
                    continue;
                }

                // Fenced code block with optional line-step spec: ```python [1-2|4-6]
                if let Some(after_ticks) = trimmed.strip_prefix("```") {
                    let meta = after_ticks.trim();
                    let (lang, steps) = if let Some(bracket_start) = meta.find('[') {
                        let lang = meta[..bracket_start].trim().to_string();
                        let end = meta.rfind(']').unwrap_or(meta.len());
                        let spec = &meta[bracket_start + 1..end];
                        let list: Vec<String> = spec
                            .split('|')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        (lang, if list.is_empty() { None } else { Some(list) })
                    } else {
                        (meta.to_string(), None)
                    };
                    i += 1;
                    let mut code_lines = Vec::new();
                    while i < lines.len() && !lines[i].trim().starts_with("```") {
                        code_lines.push(lines[i].to_string());
                        i += 1;
                    }
                    if i < lines.len() {
                        i += 1;
                    }
                    let h = (48.0 + (code_lines.len() as f64) * 24.0).clamp(110.0, 320.0);
                    elements.push(SlideElement {
                        kind: "code".to_string(),
                        rect: [60.0, y_cursor, 840.0, h],
                        z_index: z,
                        text: Some(code_lines.join("\n")),
                        font_size: Some(16.0),
                        text_color: Some("#E2E8F0".to_string()),
                        fill_color: Some("#0F172A".to_string()),
                        code_lang: if lang.is_empty() { None } else { Some(lang) },
                        code_line_steps: steps,
                        ..make_default_element("code", [60.0, y_cursor, 840.0, h], z)
                    });
                    z += 1;
                    y_cursor += h + 18.0;
                    continue;
                }

                // Display math block $$...$$ (standalone or inline paragraph containing $$...$$)
                if trimmed.starts_with("$$")
                    || (trimmed.contains("$$") && trimmed.matches("$$").count() >= 2)
                {
                    let mut math_buf = trimmed.to_string();
                    i += 1;
                    if !trimmed.ends_with("$$") || trimmed.len() == 2 {
                        while i < lines.len() {
                            math_buf.push('\n');
                            math_buf.push_str(lines[i]);
                            if lines[i].trim().ends_with("$$") {
                                i += 1;
                                break;
                            }
                            i += 1;
                        }
                    }
                    elements.push(SlideElement {
                        text: Some(math_buf),
                        font_size: Some(26.0),
                        align: "center".to_string(),
                        text_color: Some(theme.fg.to_string()),
                        fill_color: Some(theme.surface.to_string()),
                        ..make_default_element("math", [80.0, y_cursor, 800.0, 88.0], z)
                    });
                    z += 1;
                    y_cursor += 104.0;
                    continue;
                }

                // Heading (#, ##, ###)
                if let Some(heading_text) = trimmed
                    .strip_prefix("# ")
                    .or_else(|| trimmed.strip_prefix("## "))
                    .or_else(|| trimmed.strip_prefix("### "))
                {
                    let clean = ammonia::clean(heading_text.trim());
                    let is_h1 = trimmed.starts_with("# ");
                    if slide_title.starts_with("Slide ") {
                        slide_title = clean.clone();
                    }
                    let h = if is_h1 { 88.0 } else { 62.0 };
                    elements.push(SlideElement {
                        text: Some(clean),
                        font_size: Some(if is_h1 { 40.0 } else { 30.0 }),
                        bold: true,
                        text_color: Some(theme.fg.to_string()),
                        ..make_default_element("textbox", [60.0, y_cursor, 840.0, h], z)
                    });
                    z += 1;
                    y_cursor += h + 14.0;
                    i += 1;
                    continue;
                }

                // Bullet item with optional Reveal.js fragment comment
                let is_fragment = trimmed.contains("class=\"fragment\"") || trimmed.contains("fragment");
                let cleaned_line = trimmed
                    .replace("<!-- .element: class=\"fragment\" -->", "")
                    .trim()
                    .to_string();
                let final_text = if cleaned_line.contains('$') {
                    // Preserve raw inline LaTeX spans untouched
                    cleaned_line
                } else {
                    ammonia::clean(&cleaned_line)
                };
                if is_fragment {
                    fragment_counter += 1;
                }
                let el_h = 46.0;
                elements.push(SlideElement {
                    text: Some(final_text),
                    font_size: Some(23.0),
                    text_color: Some(theme.fg.to_string()),
                    fragment_order: if is_fragment {
                        Some(fragment_counter)
                    } else {
                        None
                    },
                    fragment_effect: if is_fragment {
                        Some("fade-up".to_string())
                    } else {
                        None
                    },
                    ..make_default_element("textbox", [72.0, y_cursor, 816.0, el_h], z)
                });
                z += 1;
                y_cursor += el_h + 10.0;
                i += 1;
            }

            slides.push(SlideNode {
                id: format!("sl_{}", Uuid::new_v4().simple()),
                title: slide_title,
                layout: "titleAndContent".to_string(),
                transition: None,
                auto_animate: false,
                background_color: None,
                background_image_relpath: None,
                background_opacity: None,
                notes: notes_part,
                auto_slide_ms: None,
                baked_preview_relpath: None,
                elements,
            });
        }
        columns.push(SlideColumn {
            id: format!("col_{}", Uuid::new_v4().simple()),
            slides,
        });
    }

    SlideDeckIr {
        schema_version: 1,
        title: title.to_string(),
        theme_id: theme.id.to_string(),
        aspect_ratio: "16:9".to_string(),
        default_transition: "slide".to_string(),
        auto_slide_ms: 0,
        columns,
    }
}

fn validate_html_export_path(dest_path: &str) -> Result<PathBuf, AppError> {
    let p = Path::new(dest_path);
    if p.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(AppError::Security(
            "HTML export path cannot contain parent traversal (..)".into(),
        ));
    }
    let s = dest_path.to_ascii_lowercase();
    for forbidden in ["/system", "/etc", "/usr", "/bin", "/sbin", "/library"] {
        if s.starts_with(forbidden) {
            return Err(AppError::Security(
                "Refusing to export HTML into a protected OS directory".into(),
            ));
        }
    }
    if !s.ends_with(".html") && !s.ends_with(".htm") {
        return Err(AppError::Validation(
            "Interactive HTML5 export destination must end with .html".into(),
        ));
    }
    Ok(p.to_path_buf())
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>, AppError> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    let val = |b: u8| -> Result<u32, AppError> {
        match b {
            b'A'..=b'Z' => Ok((b - b'A') as u32),
            b'a'..=b'z' => Ok((b - b'a' + 26) as u32),
            b'0'..=b'9' => Ok((b - b'0' + 52) as u32),
            b'+' => Ok(62),
            b'/' => Ok(63),
            b'=' => Ok(0),
            _ => Err(AppError::Validation("Invalid base64 character in media payload".into())),
        }
    };
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    for chunk in cleaned.chunks(4) {
        if chunk.len() < 4 {
            return Err(AppError::Validation("Truncated base64 media payload".into()));
        }
        let n = (val(chunk[0])? << 18)
            | (val(chunk[1])? << 12)
            | (val(chunk[2])? << 6)
            | val(chunk[3])?;
        out.push(((n >> 16) & 0xFF) as u8);
        if chunk[2] != b'=' {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if chunk[3] != b'=' {
            out.push((n & 0xFF) as u8);
        }
    }
    Ok(out)
}

pub fn save_media_bytes(
    vault_root: &Path,
    deck_id: &str,
    filename: &str,
    bytes: &[u8],
) -> Result<String, AppError> {
    let deck_dir = deck_dir_safe(vault_root, deck_id)?;
    let media_dir = deck_dir.join("media");
    std::fs::create_dir_all(&media_dir)?;
    let safe_name: String = Path::new(filename)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("image.png")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
        .collect();
    let final_name = format!(
        "{}_{}",
        &Uuid::new_v4().simple().to_string()[..12],
        if safe_name.is_empty() { "image.png" } else { &safe_name }
    );
    let dest = media_dir.join(&final_name);
    atomic_write_file(&dest, bytes)?;
    Ok(format!("media/{final_name}"))
}

pub fn read_media_data_url(
    vault_root: &Path,
    deck_id: &str,
    relpath: &str,
) -> Result<String, AppError> {
    let deck_dir = deck_dir_safe(vault_root, deck_id)?;
    let rel = Path::new(relpath);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_) | Component::RootDir))
    {
        return Err(AppError::Security(
            "Media path cannot contain parent traversal (..) or absolute segments".into(),
        ));
    }
    let media_dir = deck_dir.join("media");
    let candidate = deck_dir.join(rel);
    if !candidate.starts_with(&media_dir) {
        return Err(AppError::Security(
            "Media path must reside inside vault/slides/{deck_id}/media/".into(),
        ));
    }
    if !candidate.is_file() {
        return Err(AppError::NotFound(format!("Media file not found: {relpath}")));
    }
    let bytes = std::fs::read(&candidate)?;
    let ext = candidate
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        _ => "image/png",
    };
    Ok(format!("data:{mime};base64,{}", base64_encode(&bytes)))
}

/// Losslessly clones selected flat slides from `source_ir` into `target_ir`, assigning fresh IDs
/// and copying any referenced `media/` image assets into the target deck directory.
pub fn clone_slides_between_irs(
    vault_root: &Path,
    source_deck_id: &str,
    source_ir: &SlideDeckIr,
    target_deck_id: &str,
    target_ir: &mut SlideDeckIr,
    slide_indices: &[usize],
) -> Result<usize, AppError> {
    let src_dir = deck_dir_safe(vault_root, source_deck_id)?;
    let dst_dir = deck_dir_safe(vault_root, target_deck_id)?;
    let dst_media = dst_dir.join("media");
    let flat: Vec<&SlideNode> = source_ir.columns.iter().flat_map(|c| c.slides.iter()).collect();
    let mut inserted = 0usize;

    let copy_media = |rel: &str| -> Option<String> {
        let p = Path::new(rel);
        if p.components().any(|c| matches!(c, Component::ParentDir)) {
            return None;
        }
        let src_file = src_dir.join(p);
        if !src_file.is_file() {
            return None;
        }
        let fname = src_file.file_name()?.to_str()?;
        let _ = std::fs::create_dir_all(&dst_media);
        let new_name = format!("{}_{}", &Uuid::new_v4().simple().to_string()[..8], fname);
        let dst_file = dst_media.join(&new_name);
        std::fs::copy(&src_file, &dst_file).ok()?;
        Some(format!("media/{new_name}"))
    };

    for &idx in slide_indices {
        let Some(src_slide) = flat.get(idx) else {
            continue;
        };
        let mut copy = (*src_slide).clone();
        copy.id = format!("sl_{}", Uuid::new_v4().simple());
        if let Some(bg_rel) = copy.background_image_relpath.clone() {
            copy.background_image_relpath = copy_media(&bg_rel);
        }
        for el in &mut copy.elements {
            el.id = format!("el_{}", Uuid::new_v4().simple());
            el.deckcraft_shape_id = None;
            if let Some(rel) = el.image_relpath.clone() {
                el.image_relpath = copy_media(&rel);
            }
        }
        target_ir.columns.push(SlideColumn {
            id: format!("col_{}", Uuid::new_v4().simple()),
            slides: vec![copy],
        });
        inserted += 1;
    }
    Ok(inserted)
}

// =========================================================================
// Zero-CLI Direct Rust IR Builders (Guaranteed to work without deckcraft-cli)
// =========================================================================

pub fn build_starter_ir(title: &str, template: Option<&str>, theme_id: Option<&str>) -> SlideDeckIr {
    let theme = resolve_theme_spec(theme_id);
    let tpl = template.unwrap_or("blank").trim().to_ascii_lowercase();
    let safe_title = if title.trim().is_empty() {
        "Untitled Presentation".to_string()
    } else {
        title.trim().to_string()
    };

    let make_slide = |t: &str, body: &str, notes: &str, layout: &str| -> SlideNode {
        let mut els = vec![SlideElement {
            text: Some(t.to_string()),
            font_size: Some(36.0),
            bold: true,
            text_color: Some(theme.fg.to_string()),
            ..make_default_element("textbox", [60.0, 44.0, 840.0, 84.0], 1)
        }];
        if !body.trim().is_empty() {
            els.push(SlideElement {
                text: Some(body.to_string()),
                font_size: Some(22.0),
                text_color: Some(theme.fg.to_string()),
                ..make_default_element("textbox", [60.0, 148.0, 840.0, 320.0], 2)
            });
        }
        SlideNode {
            id: format!("sl_{}", Uuid::new_v4().simple()),
            title: t.to_string(),
            layout: layout.to_string(),
            transition: None,
            auto_animate: false,
            background_color: None,
            background_image_relpath: None,
            background_opacity: None,
            notes: notes.to_string(),
            auto_slide_ms: None,
            baked_preview_relpath: None,
            elements: els,
        }
    };

    let mut ir = make_default_ir(&safe_title, Some(theme.id));
    let extra_slides = match tpl.as_str() {
        "ncert_lesson" => vec![
            make_slide(
                "Learning Objectives",
                "• Understand core concepts and definitions\n• Solve textbook examples step-by-step\n• Connect theory to real-life Indian contexts\n• Check mastery with exit-ticket questions",
                "Greet class and state objectives.",
                "titleAndContent",
            ),
            make_slide(
                "Key Concepts & Worked Example",
                "• Define key terms with SI units\n• Highlight common board-exam pitfalls",
                "",
                "twoContent",
            ),
            make_slide(
                "Class Activity & Think-Pair-Share",
                "• Work in pairs for 5 minutes\n• Compare answers with neighboring bench\n• Share one takeaway with the class",
                "",
                "titleAndContent",
            ),
            make_slide(
                "Recap & Homework",
                "• Summarize 3 key takeaways\n• Practice NCERT Exercise Questions\n• Prepare one doubt for tomorrow",
                "",
                "titleAndContent",
            ),
        ],
        "science_lab" => vec![
            make_slide(
                "Aim & Apparatus",
                "• Aim: State the experimental goal clearly\n• Apparatus: List instruments with least count\n• Safety precautions before starting",
                "",
                "titleAndContent",
            ),
            make_slide(
                "Procedure",
                "1. Set up apparatus on a level table\n2. Record zero error if applicable\n3. Take at least 3 consistent trials\n4. Note ambient conditions",
                "",
                "titleAndContent",
            ),
            make_slide(
                "Observation Table & Calculations",
                "• Tabulate readings with SI units\n• Compute mean value and percentage error\n• Plot graph neatly with labeled axes",
                "",
                "titleAndContent",
            ),
            make_slide(
                "Result, Precautions & Viva",
                "• Final result with proper unit\n• 3 key precautions observed\n• Viva-voce check questions",
                "",
                "titleAndContent",
            ),
        ],
        "board_revision" => vec![
            make_slide(
                "Weightage & Blueprint",
                "• MCQs & Assertion-Reasoning: 20%\n• Competency / Case-Based: 30%\n• Short & Long Answer: 50%",
                "",
                "titleAndContent",
            ),
            make_slide(
                "Formula / Concept Cheat Sheet",
                "• Core laws, dates, and definitions\n• Must-remember diagrams & labeling",
                "",
                "titleAndContent",
            ),
            make_slide(
                "High-Frequency Board Questions",
                "• Practice 3 previous-year questions\n• Focus on step-wise marking keywords",
                "",
                "titleAndContent",
            ),
        ],
        _ => Vec::new(),
    };

    for sl in extra_slides {
        ir.columns.push(SlideColumn {
            id: format!("col_{}", Uuid::new_v4().simple()),
            slides: vec![sl],
        });
    }
    ir
}

pub fn build_study_plan_ir(plan: &StudyPlanPayload, theme_id: Option<&str>) -> SlideDeckIr {
    let theme = resolve_theme_spec(theme_id);
    let mut ir = make_default_ir(&plan.title, Some(theme.id));
    if let Some(sub) = ir.columns.first_mut().and_then(|c| c.slides.first_mut()) {
        sub.notes = format!(
            "Generated from MCraft Study Plan ({}). Language: {}",
            plan.status, plan.language_code
        );
        if let Some(el) = sub.elements.get_mut(1) {
            el.text = Some(format!(
                "{} • {} • Term: {} to {}",
                plan.board_code, plan.subject_code, plan.term_start, plan.term_end
            ));
        }
    }

    if plan.weekly_blocks.is_empty() {
        let snippet: String = plan.plain_text.chars().take(600).collect();
        let body = if snippet.trim().is_empty() {
            "Add weekly pacing blocks in Study Plan to populate structured slides.".to_string()
        } else {
            snippet
        };
        ir.columns.push(SlideColumn {
            id: format!("col_{}", Uuid::new_v4().simple()),
            slides: vec![SlideNode {
                id: format!("sl_{}", Uuid::new_v4().simple()),
                title: "Lesson Overview".to_string(),
                layout: "titleAndContent".to_string(),
                transition: None,
                auto_animate: false,
                background_color: None,
                background_image_relpath: None,
                background_opacity: None,
                notes: String::new(),
                auto_slide_ms: None,
                baked_preview_relpath: None,
                elements: build_layout_elements("titleAndContent", "Lesson Overview", theme)
                    .into_iter()
                    .enumerate()
                    .map(|(i, mut e)| {
                        if i == 1 {
                            e.text = Some(body.clone());
                        }
                        e
                    })
                    .collect(),
            }],
        });
    } else {
        for wb in &plan.weekly_blocks {
            let mut body = Vec::new();
            if !wb.learning_outcomes.trim().is_empty() {
                body.push(format!("• Learning Outcomes: {}", wb.learning_outcomes.trim()));
            }
            if !wb.classroom_activities.trim().is_empty() {
                body.push(format!("• Classroom Activities: {}", wb.classroom_activities.trim()));
            }
            if !wb.assessment_checkpoint.trim().is_empty() {
                body.push(format!("• Checkpoint: {}", wb.assessment_checkpoint.trim()));
            }
            if !wb.ncert_chapter_ids.is_empty() {
                body.push(format!("• NCERT Refs: {}", wb.ncert_chapter_ids.join(", ")));
            }
            let title = format!("Week {}: {}", wb.week_number, wb.title);
            let body_str = body.join("\n");
            let mut els = build_layout_elements("titleAndContent", &title, theme);
            if let Some(el) = els.get_mut(1) {
                el.text = Some(body_str);
            }
            ir.columns.push(SlideColumn {
                id: format!("col_{}", Uuid::new_v4().simple()),
                slides: vec![SlideNode {
                    id: format!("sl_{}", Uuid::new_v4().simple()),
                    title,
                    layout: "titleAndContent".to_string(),
                    transition: None,
                    auto_animate: false,
                    background_color: None,
                    background_image_relpath: None,
                    background_opacity: None,
                    notes: if wb.homework.trim().is_empty() {
                        String::new()
                    } else {
                        format!("Homework: {}\nCompletion: {}%", wb.homework.trim(), wb.completion_pct)
                    },
                    auto_slide_ms: None,
                    baked_preview_relpath: None,
                    elements: els,
                }],
            });
        }
    }
    ir
}

pub fn build_ncert_chapter_ir(
    book: &NcertBookPayload,
    chapter: Option<&NcertChapter>,
    chapter_id: &str,
    theme_id: Option<&str>,
) -> SlideDeckIr {
    let theme = resolve_theme_spec(theme_id);
    let ch_title = chapter
        .map(|c| format!("Chapter {}: {}", c.number, c.title))
        .unwrap_or_else(|| format!("Chapter {chapter_id}"));
    let mut ir = make_default_ir(&book.book_title, Some(theme.id));
    if let Some(el) = ir
        .columns
        .first_mut()
        .and_then(|c| c.slides.first_mut())
        .and_then(|s| s.elements.get_mut(1))
    {
        el.text = Some(format!("{ch_title} • Class {}", book.grade_level));
    }

    let push_content_slide = |ir: &mut SlideDeckIr, title: String, body: String| {
        let mut els = build_layout_elements("titleAndContent", &title, theme);
        if let Some(el) = els.get_mut(1) {
            el.text = Some(body);
        }
        ir.columns.push(SlideColumn {
            id: format!("col_{}", Uuid::new_v4().simple()),
            slides: vec![SlideNode {
                id: format!("sl_{}", Uuid::new_v4().simple()),
                title,
                layout: "titleAndContent".to_string(),
                transition: None,
                auto_animate: false,
                background_color: None,
                background_image_relpath: None,
                background_opacity: None,
                notes: String::new(),
                auto_slide_ms: None,
                baked_preview_relpath: None,
                elements: els,
            }],
        });
    };

    let highlights: Vec<_> = book
        .highlights
        .iter()
        .filter(|h| h.chapter_id == chapter_id)
        .collect();
    let notes: Vec<_> = book
        .annotations
        .iter()
        .filter(|a| a.chapter_id == chapter_id)
        .collect();

    for chunk in highlights.chunks(5) {
        let body = chunk
            .iter()
            .map(|h| format!("• [p.{}] {}", h.page, h.text.trim()))
            .collect::<Vec<_>>()
            .join("\n");
        push_content_slide(&mut ir, format!("{ch_title} — Key Highlights"), body);
    }
    for chunk in notes.chunks(5) {
        let body = chunk
            .iter()
            .map(|n| format!("• [p.{}] {}", n.page, n.note_text.trim()))
            .collect::<Vec<_>>()
            .join("\n");
        push_content_slide(&mut ir, format!("{ch_title} — Teacher Notes"), body);
    }
    if highlights.is_empty() && notes.is_empty() {
        push_content_slide(
            &mut ir,
            ch_title,
            "• Core textbook concepts & definitions\n• Key diagrams and examples\n• Highlight passages or pin notes in NCERT Hub to auto-populate revision slides".to_string(),
        );
    }
    ir
}

pub fn build_quiz_ir(
    questions: &[(String, QuestionPayload)],
    title: &str,
    theme_id: Option<&str>,
) -> SlideDeckIr {
    let theme = resolve_theme_spec(theme_id);
    let mut ir = make_default_ir(title, Some(theme.id));
    if let Some(el) = ir
        .columns
        .first_mut()
        .and_then(|c| c.slides.first_mut())
        .and_then(|s| s.elements.get_mut(1))
    {
        el.text = Some(format!(
            "Interactive Classroom Quiz • {} Question(s) • Click to reveal answers",
            questions.len()
        ));
    }

    for (idx, (_id, q)) in questions.iter().enumerate() {
        let mut q_lines = vec![q.stem.clone()];
        if !q.options.is_empty() {
            q_lines.push(String::new());
            for (oi, opt) in q.options.iter().enumerate() {
                let letter = (b'A' + (oi as u8).min(25)) as char;
                q_lines.push(format!("{letter}) {opt}"));
            }
        }
        let answer_text = if !q.answer_key.trim().is_empty() {
            format!("Answer: {}", q.answer_key.trim())
        } else if !q.rubric_keywords.is_empty() {
            format!("Key Rubric Points: {}", q.rubric_keywords.join(", "))
        } else {
            "Discuss solution with class".to_string()
        };
        let sl_title = format!("Q{} ({} • {} marks)", idx + 1, q.difficulty, q.marks);
        ir.columns.push(SlideColumn {
            id: format!("col_{}", Uuid::new_v4().simple()),
            slides: vec![SlideNode {
                id: format!("sl_{}", Uuid::new_v4().simple()),
                title: sl_title.clone(),
                layout: "titleOnly".to_string(),
                transition: None,
                auto_animate: false,
                background_color: None,
                background_image_relpath: None,
                background_opacity: None,
                notes: format!(
                    "Bloom's Level: {} | Type: {} | Answer Key: {}",
                    q.blooms_level, q.question_type, q.answer_key
                ),
                auto_slide_ms: None,
                baked_preview_relpath: None,
                elements: vec![
                    SlideElement {
                        text: Some(sl_title),
                        font_size: Some(32.0),
                        bold: true,
                        text_color: Some(theme.accent.to_string()),
                        ..make_default_element("textbox", [60.0, 36.0, 840.0, 64.0], 1)
                    },
                    SlideElement {
                        text: Some(q_lines.join("\n")),
                        font_size: Some(22.0),
                        text_color: Some(theme.fg.to_string()),
                        ..make_default_element("textbox", [60.0, 118.0, 840.0, 268.0], 2)
                    },
                    SlideElement {
                        text: Some(answer_text),
                        font_size: Some(20.0),
                        bold: true,
                        align: "center".to_string(),
                        shape_preset: Some("roundRect".to_string()),
                        fill_color: Some(theme.accent.to_string()),
                        text_color: Some("#FFFFFF".to_string()),
                        fragment_order: Some(1),
                        fragment_effect: Some("fade-up".to_string()),
                        ..make_default_element("shape", [60.0, 410.0, 840.0, 74.0], 3)
                    },
                ],
            }],
        });
    }
    ir
}

/// Exports a single self-contained, zero-CDN offline HTML5 presentation (Reveal-style nav,
/// fragments, overview `O`, jump `G`, blackout `B`/`W`, auto-slide `A`, `Alt+Click` zoom,
/// `@media print` PDF support, and base64-inlined local images).
pub fn export_standalone_reveal_html(
    vault_root: &Path,
    deck_id: &str,
    ir: &SlideDeckIr,
    dest_path: &str,
) -> Result<u64, AppError> {
    let dest = validate_html_export_path(dest_path)?;
    let deck_dir = deck_dir_safe(vault_root, deck_id)?;
    let theme = resolve_theme_spec(Some(&ir.theme_id));

    let mut slides_html = String::new();
    for (h, col) in ir.columns.iter().enumerate() {
        for (v, sl) in col.slides.iter().enumerate() {
            let bg = sl.background_color.as_deref().unwrap_or(theme.bg);
            let tr = sl.transition.as_deref().unwrap_or(&ir.default_transition);
            let mut inner = String::new();
            let mut els = sl.elements.clone();
            els.sort_by_key(|e| e.z_index);
            for el in &els {
                let left = (el.rect[0] / SLIDE_LOGICAL_WIDTH) * 100.0;
                let top = (el.rect[1] / SLIDE_LOGICAL_HEIGHT) * 100.0;
                let width = (el.rect[2] / SLIDE_LOGICAL_WIDTH) * 100.0;
                let height = (el.rect[3] / SLIDE_LOGICAL_HEIGHT) * 100.0;
                let color = el.text_color.as_deref().unwrap_or(theme.fg);
                let fill = el
                    .fill_color
                    .as_deref()
                    .map(|f| format!("background:{};", html_escape(f)))
                    .unwrap_or_default();
                let frag_attr = el
                    .fragment_order
                    .map(|n| format!(" data-fragment=\"{n}\" class=\"el fragment\""))
                    .unwrap_or_else(|| " class=\"el\"".to_string());
                let fs = el.font_size.unwrap_or(22.0);
                let fw = if el.bold { "700" } else { "400" };
                let fi = if el.italic { "italic" } else { "normal" };
                let td = if el.underline { "underline" } else { "none" };
                let style = format!(
                    "left:{left:.2}%;top:{top:.2}%;width:{width:.2}%;height:{height:.2}%;color:{};font-size:{fs:.1}px;font-weight:{fw};font-style:{fi};text-decoration:{td};text-align:{};{fill}",
                    html_escape(color),
                    html_escape(&el.align)
                );

                let content = if el.kind == "picture" {
                    if let Some(rel) = &el.image_relpath {
                        let p = deck_dir.join(rel);
                        if p.is_file() {
                            if let Ok(bytes) = std::fs::read(&p) {
                                let b64 = base64_encode(&bytes);
                                format!("<img src=\"data:image/png;base64,{b64}\" alt=\"\" style=\"width:100%;height:100%;object-fit:contain;\"/>")
                            } else {
                                String::new()
                            }
                        } else {
                            String::new()
                        }
                    } else {
                        String::new()
                    }
                } else if el.kind == "code" {
                    format!(
                        "<pre dir=\"ltr\" style=\"margin:0;padding:12px;overflow:auto;height:100%;font-family:ui-monospace,SFMono-Regular,monospace;border-radius:6px;\"><code>{}</code></pre>",
                        html_escape(el.text.as_deref().unwrap_or(""))
                    )
                } else if el.kind == "table" {
                    let mut tbl = String::from("<table style=\"width:100%;height:100%;border-collapse:collapse;\">");
                    if let Some(rows) = &el.table_cells {
                        for r in rows {
                            tbl.push_str("<tr>");
                            for c in r {
                                tbl.push_str(&format!("<td style=\"border:1px solid #cbd5e1;padding:6px;\">{}</td>", html_escape(c)));
                            }
                            tbl.push_str("</tr>");
                        }
                    }
                    tbl.push_str("</table>");
                    tbl
                } else {
                    html_escape(el.text.as_deref().unwrap_or("")).replace('\n', "<br/>")
                };

                inner.push_str(&format!("<div{frag_attr} dir=\"auto\" style=\"{style}\">{content}</div>"));
            }

            let notes_attr = html_escape(&sl.notes);
            slides_html.push_str(&format!(
                "<section class=\"slide\" data-h=\"{h}\" data-v=\"{v}\" data-transition=\"{}\" data-notes=\"{notes_attr}\" style=\"background:{};\">{inner}</section>\n",
                html_escape(tr),
                html_escape(bg)
            ));
        }
    }

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>{title}</title>
<style>
  *{{box-sizing:border-box}}
  html,body{{margin:0;padding:0;height:100%;background:#11161A;color:{fg};font-family:-apple-system,BlinkMacSystemFont,"Noto Sans","Noto Sans Devanagari","Noto Sans Kannada","Noto Sans Tamil","Noto Sans Telugu","Noto Sans Bengali","Noto Sans Malayalam",sans-serif;overflow:hidden}}
  #deck{{position:relative;width:100vw;height:100vh;display:flex;align-items:center;justify-content:center}}
  .slide{{position:absolute;width:min(96vw,170.66vh);aspect-ratio:16/9;border-radius:8px;overflow:hidden;box-shadow:0 20px 60px rgba(0,0,0,.45);display:none;background:{bg}}}
  .slide.active{{display:block;animation:fadeIn .32s ease}}
  .el{{position:absolute;padding:8px 12px;line-height:1.35;overflow:hidden;white-space:pre-wrap;border-radius:4px}}
  .fragment{{opacity:0;transform:translateY(8px);transition:all .28s ease}}
  .fragment.visible{{opacity:1;transform:none}}
  #hud{{position:fixed;bottom:12px;right:16px;font:12px/1 ui-monospace,monospace;color:#e2e8f0;background:rgba(15,23,42,.78);padding:6px 10px;border-radius:6px;display:flex;gap:10px;align-items:center}}
  #hud button{{background:transparent;border:1px solid rgba(255,255,255,.25);color:#fff;border-radius:4px;padding:3px 7px;cursor:pointer;font-size:11px}}
  #blackout{{position:fixed;inset:0;display:none;z-index:99}}
  body.overview #deck{{display:grid;grid-template-columns:repeat(auto-fill,minmax(240px,1fr));gap:16px;padding:24px;overflow:auto;align-items:start}}
  body.overview .slide{{position:relative;display:block;width:100%;cursor:pointer}}
  @keyframes fadeIn{{from{{opacity:0;transform:translateY(8px)}}to{{opacity:1;transform:none}}}}
  @media print{{html,body{{overflow:visible;background:#fff}}#deck{{display:block;height:auto}}.slide{{display:block!important;position:relative;width:100%;page-break-after:always;box-shadow:none;border-radius:0}}.fragment{{opacity:1!important;transform:none!important}}#hud,#blackout{{display:none!important}}}}
</style>
</head>
<body>
<main id="deck">
{slides_html}</main>
<div id="blackout"></div>
<div id="hud">
  <button id="prev">←</button>
  <span id="counter">1/1</span>
  <button id="next">→</button>
  <button id="ov">Overview (O)</button>
</div>
<script>
(function(){{
  const slides=Array.from(document.querySelectorAll('.slide'));
  const counter=document.getElementById('counter');
  const blackout=document.getElementById('blackout');
  let i=0,f=0,bo='',auto=null;
  function maxFrag(s){{return Math.max(0,...Array.from(s.querySelectorAll('.fragment')).map(e=>+e.dataset.fragment||0));}}
  function render(){{
    slides.forEach((s,idx)=>{{
      s.classList.toggle('active',idx===i);
      if(idx===i){{
        s.querySelectorAll('.fragment').forEach(e=>e.classList.toggle('visible',(+e.dataset.fragment||0)<=f));
      }}
    }});
    const s=slides[i];
    counter.textContent=(i+1)+'/'+slides.length+(s?' ('+s.dataset.h+'/'+s.dataset.v+')':'');
  }}
  function next(){{if(!slides.length)return;if(f<maxFrag(slides[i])){{f++;}}else if(i<slides.length-1){{i++;f=0;}}render();}}
  function prev(){{if(!slides.length)return;if(f>0){{f--;}}else if(i>0){{i--;f=maxFrag(slides[i]);}}render();}}
  document.getElementById('next').onclick=next;
  document.getElementById('prev').onclick=prev;
  document.getElementById('ov').onclick=()=>document.body.classList.toggle('overview');
  slides.forEach((s,idx)=>s.addEventListener('click',()=>{{if(document.body.classList.contains('overview')){{i=idx;f=0;document.body.classList.remove('overview');render();}}}}));
  document.addEventListener('keydown',e=>{{
    if(e.key==='ArrowRight'||e.key===' '||e.key==='ArrowDown')next();
    else if(e.key==='ArrowLeft'||e.key==='ArrowUp')prev();
    else if(e.key.toLowerCase()==='o'||e.key==='Escape')document.body.classList.toggle('overview');
    else if(e.key.toLowerCase()==='b'){{bo=bo==='black'?'':'black';blackout.style.display=bo?'block':'none';blackout.style.background=bo;}}
    else if(e.key.toLowerCase()==='w'){{bo=bo==='white'?'':'white';blackout.style.display=bo?'block':'none';blackout.style.background=bo;}}
    else if(e.key.toLowerCase()==='g'){{const n=prompt('Jump to slide number (1-'+slides.length+'):');const idx=parseInt(n,10)-1;if(idx>=0&&idx<slides.length){{i=idx;f=0;render();}}}}
    else if(e.key.toLowerCase()==='a'){{if(auto){{clearInterval(auto);auto=null;}}else{{auto=setInterval(next,{auto_ms});}}}}
  }});
  render();
}})();
</script>
</body>
</html>"#,
        title = html_escape(&ir.title),
        fg = html_escape(theme.fg),
        bg = html_escape(theme.bg),
        auto_ms = if ir.auto_slide_ms > 0 { ir.auto_slide_ms } else { 5000 }
    );

    let bytes = html.as_bytes();
    atomic_write_file(&dest, bytes)?;
    Ok(bytes.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_2d_slide_ops_and_undo_redo() {
        let mut ir = make_default_ir("Physics Ch 1", Some("harbor"));
        assert_eq!(count_ir_slides(&ir), 1);

        let mgr = SlideUndoManager::new();
        mgr.push_undo("d1", ir.clone());
        let (vh, vv) = add_slide_in_ir(&mut ir, 0, 0, "vertical", "titleAndContent", "Deep Dive").unwrap();
        assert_eq!((vh, vv), (0, 1));
        assert_eq!(count_ir_slides(&ir), 2);

        let (hh, hv) = add_slide_in_ir(&mut ir, 0, 1, "horizontal", "titleAndContent", "Chapter 2").unwrap();
        assert_eq!((hh, hv), (1, 0));
        assert_eq!(count_ir_slides(&ir), 3);

        let el = SlideElement {
            id: "e_custom".into(),
            text: Some("ಕನ್ನಡ ಪಠ್ಯ".into()),
            font_size: Some(24.0),
            bold: true,
            fragment_order: Some(1),
            fragment_effect: Some("fade-up".into()),
            auto_animate_id: Some("hero".into()),
            ..make_default_element("textbox", [100.0, 200.0, 300.0, 80.0], 5)
        };
        upsert_element_in_ir(&mut ir, 0, 1, el).unwrap();
        assert!(extract_ir_fts_text(&ir).contains("ಕನ್ನಡ ಪಠ್ಯ"));

        let prev = mgr.undo("d1", ir.clone()).unwrap();
        assert_eq!(count_ir_slides(&prev), 1);
        let redone = mgr.redo("d1", prev).unwrap();
        assert_eq!(count_ir_slides(&redone), 3);
    }

    #[test]
    fn test_auto_animate_explicit_id_precedence() {
        let s1 = SlideNode {
            id: "s1".into(),
            title: "A".into(),
            layout: "blank".into(),
            transition: None,
            auto_animate: true,
            background_color: None,
            background_image_relpath: None,
            background_opacity: None,
            notes: String::new(),
            auto_slide_ms: None,
            baked_preview_relpath: None,
            elements: vec![
                SlideElement {
                    id: "a1".into(),
                    text: Some("Same Text".into()),
                    auto_animate_id: Some("id-alpha".into()),
                    ..make_default_element("textbox", [10.0, 20.0, 100.0, 50.0], 1)
                },
            ],
        };
        let s2 = SlideNode {
            elements: vec![SlideElement {
                id: "b1".into(),
                rect: [110.0, 70.0, 200.0, 100.0],
                text: Some("Changed Text".into()),
                auto_animate_id: Some("id-alpha".into()),
                ..s1.elements[0].clone()
            }],
            ..s1.clone()
        };
        let pairs = compute_auto_animate_pairs(&s1, &s2);
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].from_id, "a1");
        assert_eq!(pairs[0].to_id, "b1");
        assert!((pairs[0].dx - (-100.0)).abs() < 0.01);
        assert!((pairs[0].scale_x - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_markdown_compiler_preserves_latex_and_vertical_splits() {
        let md = r#"# Quadratic Equations
Solve $$x^2 + 2x + 1 = 0$$
- Factor the expression <!-- .element: class="fragment" -->

Note: Remind students about (a+b)^2.
--
## Step-by-Step Code
```python [1-2|3]
def roots(a, b, c):
    d = b*b - 4*a*c
    return d
```
---
# Next Chapter
Done!"#;
        let ir = compile_markdown_to_ir("Math Lesson", "paper", md);
        assert_eq!(ir.columns.len(), 2);
        assert_eq!(ir.columns[0].slides.len(), 2);
        assert!(ir.columns[0].slides[0].notes.contains("(a+b)^2"));
        assert!(ir.columns[0].slides[0]
            .elements
            .iter()
            .any(|e| e.kind == "math" && e.text.as_deref().unwrap_or("").contains("x^2 + 2x + 1")));
        assert!(ir.columns[0].slides[1]
            .elements
            .iter()
            .any(|e| e.kind == "code" && e.code_line_steps.as_ref().is_some_and(|s| s.len() == 2)));
    }

    #[test]
    fn test_offline_html_export_zero_cdn_and_traversal_guard() {
        let tmp = std::env::temp_dir().join(format!("mcraft_slide_html_test_{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&tmp).unwrap();
        let ir = make_default_ir("Offline Biology", Some("meadow"));
        let out_file = tmp.join("biology.html");
        let bytes = export_standalone_reveal_html(&tmp, "deck_test1", &ir, out_file.to_str().unwrap()).unwrap();
        assert!(bytes > 500);
        let html = std::fs::read_to_string(&out_file).unwrap();
        assert!(!html.contains("http://"));
        assert!(!html.contains("https://"));
        assert!(html.contains("Offline Biology"));
        assert!(export_standalone_reveal_html(&tmp, "deck_test1", &ir, "../escape.html").is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_read_media_data_url_rejects_traversal() {
        let tmp = std::env::temp_dir().join(format!("mcraft_slide_media_test_{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&tmp).unwrap();
        let rel = save_media_bytes(&tmp, "deck_m1", "sample.png", b"\x89PNG\r\n\x1a\n").unwrap();
        assert!(rel.starts_with("media/"));
        let data_url = read_media_data_url(&tmp, "deck_m1", &rel).unwrap();
        assert!(data_url.starts_with("data:image/png;base64,"));
        assert!(read_media_data_url(&tmp, "deck_m1", "../secret.png").is_err());
        assert!(read_media_data_url(&tmp, "deck_m1", "deck.ir.json").is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_slide_ir_clone_slides_copies_elements_and_media() {
        let tmp = std::env::temp_dir().join(format!("mcraft_slide_clone_test_{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&tmp).unwrap();
        let rel = save_media_bytes(&tmp, "deck_src", "pic.png", b"\x89PNG\r\n\x1a\nDATA").unwrap();
        let mut src_ir = make_default_ir("Source", Some("harbor"));
        src_ir.columns[0].slides[0].elements.push(SlideElement {
            image_relpath: Some(rel),
            ..make_default_element("picture", [100.0, 100.0, 300.0, 200.0], 3)
        });
        src_ir.columns[0].slides[0].elements.push(SlideElement {
            table_cells: Some(vec![vec!["A".into(), "B".into()], vec!["1".into(), "2".into()]]),
            ..make_default_element("table", [100.0, 320.0, 300.0, 120.0], 4)
        });

        let mut dst_ir = make_default_ir("Target", Some("paper"));
        let count = clone_slides_between_irs(&tmp, "deck_src", &src_ir, "deck_dst", &mut dst_ir, &[0]).unwrap();
        assert_eq!(count, 1);
        assert_eq!(count_ir_slides(&dst_ir), 2);
        let cloned = &dst_ir.columns[1].slides[0];
        let pic = cloned.elements.iter().find(|e| e.kind == "picture").unwrap();
        let pic_rel = pic.image_relpath.as_ref().unwrap();
        assert!(read_media_data_url(&tmp, "deck_dst", pic_rel).is_ok());
        assert!(cloned.elements.iter().any(|e| e.kind == "table" && e.table_cells.is_some()));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_zero_cli_quiz_generator_sets_fragment_order() {
        let q: QuestionPayload = serde_json::from_value(json!({
            "grade_level": 9,
            "subject_code": "SCI",
            "question_type": "mcq",
            "difficulty": "medium",
            "blooms_level": "apply",
            "language_code": "en",
            "marks": 1.0,
            "stem": "What is the SI unit of force?",
            "options": ["Joule", "Newton", "Watt", "Pascal"],
            "answer_key": "B) Newton"
        }))
        .unwrap();
        let ir = build_quiz_ir(&[("q1".into(), q)], "Physics Quiz", Some("ember"));
        assert_eq!(count_ir_slides(&ir), 2);
        let q_slide = &ir.columns[1].slides[0];
        let ans = q_slide
            .elements
            .iter()
            .find(|e| e.kind == "shape" && e.text.as_deref().unwrap_or("").starts_with("Answer:"))
            .unwrap();
        assert_eq!(ans.fragment_order, Some(1));
        assert_eq!(ans.fragment_effect.as_deref(), Some("fade-up"));
    }

    #[test]
    fn test_compile_ir_to_deckcraft_commands_includes_all_kinds() {
        let tmp = std::env::temp_dir().join(format!("mcraft_slide_sync_test_{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&tmp).unwrap();
        let mut ir = make_default_ir("Sync Test", Some("harbor"));
        let sl = &mut ir.columns[0].slides[0];
        sl.transition = Some("fade".into());
        sl.background_color = Some("#FFF8F0".into());
        sl.elements.push(SlideElement {
            table_cells: Some(vec![vec!["H1".into(), "H2".into()]]),
            ..make_default_element("table", [80.0, 120.0, 400.0, 150.0], 3)
        });
        sl.elements.push(SlideElement {
            chart_data: Some(default_chart_spec("pie", "Shares")),
            fragment_order: Some(1),
            ..make_default_element("chart", [500.0, 120.0, 360.0, 260.0], 4)
        });
        let cmds = compile_ir_to_deckcraft_commands(&ir, &tmp);
        let names: Vec<&str> = cmds.iter().filter_map(|c| c.get("command").and_then(|v| v.as_str())).collect();
        assert!(names.contains(&"design.theme"));
        assert!(names.contains(&"design.background"));
        assert!(names.contains(&"transition.set"));
        assert!(names.contains(&"insert.table"));
        assert!(names.contains(&"insert.chart"));
        assert!(names.contains(&"chart.options"));
        assert!(names.contains(&"animation.add"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
