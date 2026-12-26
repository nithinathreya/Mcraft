use mcraft_canvas_core::{
    build_default_indian_curriculum_library, convert_legacy_flow_to_elements, expand_skeletons,
    export_svg, parse_mermaid_to_elements, CanvasAppState, CanvasElement, CanvasFile,
    CanvasSession, CanvasTool, ElementSkeleton,
};
use serde_json::Value;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct CanvasEngine {
    session: CanvasSession,
}

impl Default for CanvasEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl CanvasEngine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            session: CanvasSession::new(),
        }
    }

    pub fn load_scene_json(&mut self, elements_json: &str, app_state_json: &str) -> Result<(), JsValue> {
        let elements: Vec<CanvasElement> = serde_json::from_str(elements_json)
            .map_err(|e| JsValue::from_str(&format!("Invalid elements JSON: {e}")))?;
        let app_state: Option<CanvasAppState> = if app_state_json.trim().is_empty() {
            None
        } else {
            serde_json::from_str(app_state_json).ok()
        };
        self.session.load_scene(elements, app_state);
        Ok(())
    }

    pub fn get_elements_json(&self) -> String {
        serde_json::to_string(&self.session.elements).unwrap_or_else(|_| "[]".to_string())
    }

    pub fn get_app_state_json(&self) -> String {
        serde_json::to_string(&self.session.app_state).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn scene_version(&self) -> u64 {
        self.session.scene_version()
    }

    pub fn set_tool(&mut self, tool: &str) {
        let parsed = match tool {
            "hand" => CanvasTool::Hand,
            "rectangle" => CanvasTool::Rectangle,
            "ellipse" => CanvasTool::Ellipse,
            "diamond" => CanvasTool::Diamond,
            "arrow" => CanvasTool::Arrow,
            "line" => CanvasTool::Line,
            "freedraw" => CanvasTool::Freedraw,
            "text" => CanvasTool::Text,
            "frame" => CanvasTool::Frame,
            "eraser" => CanvasTool::Eraser,
            _ => CanvasTool::Select,
        };
        self.session.set_tool(parsed);
    }

    pub fn set_style(&mut self, stroke_color: &str, bg_color: &str, stroke_width: f64, roughness: f64) {
        self.session.stroke_color = stroke_color.to_string();
        self.session.background_color = bg_color.to_string();
        self.session.stroke_width = stroke_width.max(1.0);
        self.session.roughness = roughness.clamp(0.0, 2.5);
    }

    pub fn pointer_down(&mut self, sx: f64, sy: f64, shift: bool) {
        self.session.pointer_down(sx, sy, shift);
    }

    pub fn pointer_move(&mut self, sx: f64, sy: f64) {
        self.session.pointer_move(sx, sy);
    }

    pub fn pointer_up(&mut self) {
        self.session.pointer_up();
    }

    pub fn double_click(&mut self, sx: f64, sy: f64) {
        self.session.double_click(sx, sy);
    }

    pub fn wheel(&mut self, sx: f64, sy: f64, delta_y: f64, ctrl_or_meta: bool, delta_x: f64) {
        self.session.wheel_zoom(sx, sy, delta_y, ctrl_or_meta, delta_x);
    }

    pub fn get_active_text_editor_json(&self) -> String {
        match self.session.get_active_text_editor_rect() {
            Some(rect) => serde_json::to_string(&rect).unwrap_or_else(|_| "null".to_string()),
            None => "null".to_string(),
        }
    }

    pub fn commit_text_edit(&mut self, element_id: &str, text: &str, measured_w: f64, measured_h: f64) {
        self.session
            .commit_text_edit(element_id, text.to_string(), measured_w, measured_h);
    }

    pub fn delete_selected(&mut self) {
        self.session.delete_selected();
    }

    pub fn undo(&mut self) -> bool {
        self.session.undo()
    }

    pub fn redo(&mut self) -> bool {
        self.session.redo()
    }

    pub fn fit_to_viewport(&mut self, width: f64, height: f64, padding: f64) {
        self.session.fit_to_viewport(width, height, padding);
    }

    pub fn render_frame_json(&mut self, width: f64, height: f64) -> String {
        let batch = self.session.render_frame(width, height);
        serde_json::to_string(&batch).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn import_mermaid(&mut self, source: &str) -> String {
        let els = parse_mermaid_to_elements(source);
        let json = serde_json::to_string(&els).unwrap_or_else(|_| "[]".to_string());
        self.session.append_elements(els);
        json
    }

    pub fn export_svg_string(&self, files_json: &str, padding: f64) -> String {
        let files: HashMap<String, CanvasFile> = serde_json::from_str(files_json).unwrap_or_default();
        export_svg(
            &self.session.elements,
            &files,
            &self.session.app_state.view_background_color,
            padding,
        )
    }
}

#[wasm_bindgen]
pub fn expand_skeletons_json(skeletons_json: &str) -> Result<String, JsValue> {
    let skeletons: Vec<ElementSkeleton> = serde_json::from_str(skeletons_json)
        .map_err(|e| JsValue::from_str(&format!("Invalid skeletons JSON: {e}")))?;
    let elements = expand_skeletons(&skeletons);
    serde_json::to_string(&elements).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn get_default_curriculum_library_json() -> String {
    serde_json::to_string(&build_default_indian_curriculum_library())
        .unwrap_or_else(|_| "[]".to_string())
}

#[wasm_bindgen]
pub fn migrate_legacy_flow_json(nodes_json: &str, edges_json: &str) -> String {
    let nodes: Vec<Value> = serde_json::from_str(nodes_json).unwrap_or_default();
    let edges: Vec<Value> = serde_json::from_str(edges_json).unwrap_or_default();
    serde_json::to_string(&convert_legacy_flow_to_elements(&nodes, &edges))
        .unwrap_or_else(|_| "[]".to_string())
}
