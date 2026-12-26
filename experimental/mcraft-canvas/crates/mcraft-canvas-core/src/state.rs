use crate::binding::{find_bind_target, make_binding, repair_bindings, update_bound_dependents};
use crate::geometry::{estimate_text_height, estimate_text_width, rdp_simplify, Aabb};
use crate::history::HistoryStack;
use crate::render_list::{build_render_batch, CameraInfo, DrawOp, RenderBatch};
use crate::schema::{CanvasAppState, CanvasElement, CanvasFile, ElementType};
use crate::spatial::{element_aabb, hit_test_handle, pick_top_element, ResizeHandle};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanvasTool {
    Select,
    Hand,
    Rectangle,
    Ellipse,
    Diamond,
    Arrow,
    Line,
    Freedraw,
    Text,
    Frame,
    Eraser,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextEditorRect {
    pub element_id: String,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub font_size: f64,
    pub color: String,
    pub angle: f64,
}

#[derive(Debug, Clone)]
enum DragMode {
    None,
    Pan {
        start_screen: [f64; 2],
        start_scroll: [f64; 2],
    },
    Move {
        start_scene: [f64; 2],
        origins: HashMap<String, (f64, f64)>,
        snapshot_pushed: bool,
    },
    Resize {
        element_id: String,
        handle: ResizeHandle,
        orig: CanvasElement,
    },
    Marquee {
        start_scene: [f64; 2],
        current_scene: [f64; 2],
    },
    CreateShape {
        element_id: String,
        start_scene: [f64; 2],
    },
    CreateLinear {
        element_id: String,
        start_scene: [f64; 2],
    },
    Freedraw {
        element_id: String,
    },
    Erase,
}

pub struct CanvasSession {
    pub elements: Vec<CanvasElement>,
    pub app_state: CanvasAppState,
    pub files: HashMap<String, CanvasFile>,
    pub tool: CanvasTool,
    pub selected_ids: Vec<String>,
    pub editing_text_id: Option<String>,
    pub stroke_color: String,
    pub background_color: String,
    pub stroke_width: f64,
    pub stroke_style: String,
    pub roughness: f64,
    pub history: HistoryStack,
    render_cache: HashMap<(String, u32, u32), Vec<DrawOp>>,
    drag: DragMode,
    next_seq: u32,
    scene_version: u64,
}

impl Default for CanvasSession {
    fn default() -> Self {
        Self::new()
    }
}

impl CanvasSession {
    pub fn new() -> Self {
        Self {
            elements: Vec::new(),
            app_state: CanvasAppState::default(),
            files: HashMap::new(),
            tool: CanvasTool::Select,
            selected_ids: Vec::new(),
            editing_text_id: None,
            stroke_color: "#1e293b".to_string(),
            background_color: "transparent".to_string(),
            stroke_width: 2.0,
            stroke_style: "solid".to_string(),
            roughness: 1.0,
            history: HistoryStack::new(),
            render_cache: HashMap::new(),
            drag: DragMode::None,
            next_seq: 1,
            scene_version: 1,
        }
    }

    fn alloc_id(&mut self, prefix: &str) -> String {
        let id = format!("{prefix}_{}", self.next_seq);
        self.next_seq = self.next_seq.wrapping_add(1);
        id
    }

    fn alloc_seed(&self) -> u32 {
        self.next_seq.wrapping_mul(2654435761)
    }

    fn touch(&mut self) {
        self.scene_version = self.scene_version.wrapping_add(1);
    }

    pub fn scene_version(&self) -> u64 {
        self.scene_version
    }

    pub fn screen_to_scene(&self, sx: f64, sy: f64) -> [f64; 2] {
        let z = self.app_state.zoom.value.max(0.1);
        [
            (sx - self.app_state.scroll_x) / z,
            (sy - self.app_state.scroll_y) / z,
        ]
    }

    pub fn load_scene(&mut self, elements: Vec<CanvasElement>, app_state: Option<CanvasAppState>) {
        self.elements = elements;
        repair_bindings(&mut self.elements);
        if let Some(st) = app_state {
            self.app_state = st;
        }
        self.selected_ids.clear();
        self.editing_text_id = None;
        self.render_cache.clear();
        self.history.clear();
        self.touch();
    }

    pub fn append_elements(&mut self, mut new_els: Vec<CanvasElement>) {
        if new_els.is_empty() {
            return;
        }
        self.history.push(&self.elements);
        self.elements.append(&mut new_els);
        repair_bindings(&mut self.elements);
        self.render_cache.clear();
        self.touch();
    }

    pub fn set_tool(&mut self, tool: CanvasTool) {
        self.tool = tool;
        if tool != CanvasTool::Text {
            self.editing_text_id = None;
        }
    }

    pub fn pointer_down(&mut self, sx: f64, sy: f64, shift: bool) {
        let pt = self.screen_to_scene(sx, sy);
        let z = self.app_state.zoom.value.max(0.1);

        if self.tool == CanvasTool::Hand || self.app_state.view_mode_enabled {
            self.drag = DragMode::Pan {
                start_screen: [sx, sy],
                start_scroll: [self.app_state.scroll_x, self.app_state.scroll_y],
            };
            return;
        }

        match self.tool {
            CanvasTool::Select => {
                if let Some(sel_union) = self.selection_union() {
                    if let Some(handle) = hit_test_handle(sel_union, pt, z) {
                        if self.selected_ids.len() == 1 {
                            let id = self.selected_ids[0].clone();
                            if let Some(orig) = self.elements.iter().find(|e| e.id == id).cloned() {
                                self.history.push(&self.elements);
                                self.drag = DragMode::Resize {
                                    element_id: id,
                                    handle,
                                    orig,
                                };
                                return;
                            }
                        }
                    }
                }
                if let Some(hit_id) = pick_top_element(&self.elements, pt, z) {
                    if shift {
                        if let Some(pos) = self.selected_ids.iter().position(|id| id == &hit_id) {
                            self.selected_ids.remove(pos);
                        } else {
                            self.selected_ids.push(hit_id.clone());
                        }
                    } else if !self.selected_ids.contains(&hit_id) {
                        self.selected_ids = vec![hit_id];
                    }
                    let mut origins = HashMap::new();
                    for id in &self.selected_ids {
                        if let Some(el) = self.elements.iter().find(|e| &e.id == id) {
                            origins.insert(id.clone(), (el.x, el.y));
                        }
                    }
                    self.drag = DragMode::Move {
                        start_scene: pt,
                        origins,
                        snapshot_pushed: false,
                    };
                } else {
                    if !shift {
                        self.selected_ids.clear();
                    }
                    self.drag = DragMode::Marquee {
                        start_scene: pt,
                        current_scene: pt,
                    };
                }
            }
            CanvasTool::Rectangle | CanvasTool::Ellipse | CanvasTool::Diamond | CanvasTool::Frame => {
                self.history.push(&self.elements);
                let kind = match self.tool {
                    CanvasTool::Ellipse => ElementType::Ellipse,
                    CanvasTool::Diamond => ElementType::Diamond,
                    CanvasTool::Frame => ElementType::Frame,
                    _ => ElementType::Rectangle,
                };
                let id = self.alloc_id("sh");
                let mut el = self.new_element(id.clone(), kind, pt[0], pt[1], 1.0, 1.0);
                if kind == ElementType::Rectangle {
                    el.extra.insert("roundness".to_string(), json!({ "type": 3 }));
                }
                if kind == ElementType::Frame {
                    el.name = Some(format!("Frame {}", self.next_seq));
                    el.background_color = "transparent".to_string();
                }
                self.elements.push(el);
                self.selected_ids = vec![id.clone()];
                self.drag = DragMode::CreateShape {
                    element_id: id,
                    start_scene: pt,
                };
                self.touch();
            }
            CanvasTool::Arrow | CanvasTool::Line => {
                self.history.push(&self.elements);
                let kind = if self.tool == CanvasTool::Arrow {
                    ElementType::Arrow
                } else {
                    ElementType::Line
                };
                let id = self.alloc_id("ln");
                let bind = find_bind_target(&self.elements, pt, 12.0 / z, &id);
                let start_pt = bind.as_ref().map_or(pt, |b| b.1);
                let mut el = self.new_element(id.clone(), kind, start_pt[0], start_pt[1], 1.0, 1.0);
                el.points = Some(vec![[0.0, 0.0], [0.0, 0.0]]);
                if kind == ElementType::Arrow {
                    el.end_arrowhead = Some("arrow".to_string());
                    el.elbowed = Some(false);
                }
                if let Some((target_id, _)) = bind {
                    el.start_binding = Some(make_binding(target_id.clone()));
                    if let Some(target) = self.elements.iter_mut().find(|e| e.id == target_id) {
                        target.ensure_bound_ref(&id, "arrow");
                    }
                }
                self.elements.push(el);
                self.selected_ids = vec![id.clone()];
                self.drag = DragMode::CreateLinear {
                    element_id: id,
                    start_scene: start_pt,
                };
                self.touch();
            }
            CanvasTool::Freedraw => {
                self.history.push(&self.elements);
                let id = self.alloc_id("fd");
                let mut el = self.new_element(id.clone(), ElementType::Freedraw, pt[0], pt[1], 1.0, 1.0);
                el.points = Some(vec![[0.0, 0.0]]);
                self.elements.push(el);
                self.drag = DragMode::Freedraw { element_id: id };
                self.touch();
            }
            CanvasTool::Text => {
                self.start_text_at(pt[0], pt[1]);
            }
            CanvasTool::Eraser => {
                self.history.push(&self.elements);
                self.erase_at(pt, z);
                self.drag = DragMode::Erase;
            }
            CanvasTool::Hand => {}
        }
    }

    pub fn pointer_move(&mut self, sx: f64, sy: f64) {
        let pt = self.screen_to_scene(sx, sy);
        let z = self.app_state.zoom.value.max(0.1);
        match self.drag.clone() {
            DragMode::None => {}
            DragMode::Pan {
                start_screen,
                start_scroll,
            } => {
                self.app_state.scroll_x = start_scroll[0] + (sx - start_screen[0]);
                self.app_state.scroll_y = start_scroll[1] + (sy - start_screen[1]);
            }
            DragMode::Move {
                start_scene,
                origins,
                mut snapshot_pushed,
            } => {
                let dx = pt[0] - start_scene[0];
                let dy = pt[1] - start_scene[1];
                if dx.abs() < 0.1 && dy.abs() < 0.1 {
                    return;
                }
                if !snapshot_pushed {
                    self.history.push(&self.elements);
                    snapshot_pushed = true;
                    self.drag = DragMode::Move {
                        start_scene,
                        origins: origins.clone(),
                        snapshot_pushed,
                    };
                }
                let moved_ids: Vec<String> = origins.keys().cloned().collect();
                for (id, (ox, oy)) in origins {
                    if let Some(el) = self.elements.iter_mut().find(|e| e.id == id) {
                        el.x = ox + dx;
                        el.y = oy + dy;
                        el.bump_version();
                    }
                }
                for id in moved_ids {
                    update_bound_dependents(&mut self.elements, &id);
                }
                self.touch();
            }
            DragMode::Resize {
                element_id,
                handle,
                orig,
            } => {
                if let Some(el) = self.elements.iter_mut().find(|e| e.id == element_id) {
                    match handle {
                        ResizeHandle::Rotate => {
                            let c = element_aabb(&orig).center();
                            el.angle = (pt[1] - c[1]).atan2(pt[0] - c[0]) + std::f64::consts::FRAC_PI_2;
                        }
                        ResizeHandle::Se => {
                            el.width = (pt[0] - orig.x).max(12.0);
                            el.height = (pt[1] - orig.y).max(12.0);
                        }
                        ResizeHandle::E => {
                            el.width = (pt[0] - orig.x).max(12.0);
                        }
                        ResizeHandle::S => {
                            el.height = (pt[1] - orig.y).max(12.0);
                        }
                        ResizeHandle::Nw => {
                            let nx = pt[0].min(orig.x + orig.width - 12.0);
                            let ny = pt[1].min(orig.y + orig.height - 12.0);
                            el.width = (orig.x + orig.width) - nx;
                            el.height = (orig.y + orig.height) - ny;
                            el.x = nx;
                            el.y = ny;
                        }
                        ResizeHandle::Ne => {
                            let ny = pt[1].min(orig.y + orig.height - 12.0);
                            el.width = (pt[0] - orig.x).max(12.0);
                            el.height = (orig.y + orig.height) - ny;
                            el.y = ny;
                        }
                        ResizeHandle::Sw => {
                            let nx = pt[0].min(orig.x + orig.width - 12.0);
                            el.width = (orig.x + orig.width) - nx;
                            el.height = (pt[1] - orig.y).max(12.0);
                            el.x = nx;
                        }
                        ResizeHandle::N => {
                            let ny = pt[1].min(orig.y + orig.height - 12.0);
                            el.height = (orig.y + orig.height) - ny;
                            el.y = ny;
                        }
                        ResizeHandle::W => {
                            let nx = pt[0].min(orig.x + orig.width - 12.0);
                            el.width = (orig.x + orig.width) - nx;
                            el.x = nx;
                        }
                    }
                    el.bump_version();
                }
                update_bound_dependents(&mut self.elements, &element_id);
                self.touch();
            }
            DragMode::Marquee { start_scene, .. } => {
                self.drag = DragMode::Marquee {
                    start_scene,
                    current_scene: pt,
                };
            }
            DragMode::CreateShape {
                element_id,
                start_scene,
            } => {
                if let Some(el) = self.elements.iter_mut().find(|e| e.id == element_id) {
                    el.x = start_scene[0].min(pt[0]);
                    el.y = start_scene[1].min(pt[1]);
                    el.width = (pt[0] - start_scene[0]).abs().max(1.0);
                    el.height = (pt[1] - start_scene[1]).abs().max(1.0);
                    el.bump_version();
                }
                self.touch();
            }
            DragMode::CreateLinear {
                element_id,
                start_scene,
            } => {
                let end_snap = find_bind_target(&self.elements, pt, 12.0 / z, &element_id);
                let end_pt = end_snap.as_ref().map_or(pt, |b| b.1);
                let dx = end_pt[0] - start_scene[0];
                let dy = end_pt[1] - start_scene[1];
                if let Some(el) = self.elements.iter_mut().find(|e| e.id == element_id) {
                    el.points = Some(vec![[0.0, 0.0], [dx, dy]]);
                    el.width = dx.abs().max(1.0);
                    el.height = dy.abs().max(1.0);
                    el.end_binding = end_snap.as_ref().map(|(tid, _)| make_binding(tid.clone()));
                    el.bump_version();
                }
                self.touch();
            }
            DragMode::Freedraw { element_id } => {
                if let Some(el) = self.elements.iter_mut().find(|e| e.id == element_id) {
                    let rx = pt[0] - el.x;
                    let ry = pt[1] - el.y;
                    if let Some(pts) = el.points.as_mut() {
                        pts.push([rx, ry]);
                    }
                    let aabb = element_aabb(el);
                    el.width = aabb.width().max(1.0);
                    el.height = aabb.height().max(1.0);
                    el.bump_version();
                }
                self.touch();
            }
            DragMode::Erase => {
                self.erase_at(pt, z);
            }
        }
    }

    pub fn pointer_up(&mut self) {
        let mode = std::mem::replace(&mut self.drag, DragMode::None);
        match mode {
            DragMode::Marquee {
                start_scene,
                current_scene,
            } => {
                let m = Aabb::from_rect(
                    start_scene[0],
                    start_scene[1],
                    current_scene[0] - start_scene[0],
                    current_scene[1] - start_scene[1],
                );
                if m.width() > 2.0 || m.height() > 2.0 {
                    self.selected_ids = self
                        .elements
                        .iter()
                        .filter(|e| !e.is_deleted && element_aabb(e).intersects(&m))
                        .map(|e| e.id.clone())
                        .collect();
                }
            }
            DragMode::CreateLinear { element_id, .. } => {
                let end_id = self
                    .elements
                    .iter()
                    .find(|e| e.id == element_id)
                    .and_then(|e| e.end_binding.as_ref().map(|b| b.element_id.clone()));
                if let Some(tid) = end_id {
                    if let Some(target) = self.elements.iter_mut().find(|e| e.id == tid) {
                        target.ensure_bound_ref(&element_id, "arrow");
                    }
                }
                self.tool = CanvasTool::Select;
            }
            DragMode::CreateShape { .. } => {
                self.tool = CanvasTool::Select;
            }
            DragMode::Freedraw { element_id } => {
                let eps = 1.2 / self.app_state.zoom.value.max(0.1);
                if let Some(el) = self.elements.iter_mut().find(|e| e.id == element_id) {
                    if let Some(pts) = &el.points {
                        el.points = Some(rdp_simplify(pts, eps));
                        el.bump_version();
                    }
                }
                self.touch();
            }
            _ => {}
        }
    }

    pub fn double_click(&mut self, sx: f64, sy: f64) {
        let pt = self.screen_to_scene(sx, sy);
        let z = self.app_state.zoom.value.max(0.1);
        if let Some(hit_id) = pick_top_element(&self.elements, pt, z) {
            let hit_info = self
                .elements
                .iter()
                .find(|e| e.id == hit_id)
                .map(|el| (el.kind, el.is_bindable(), el.x, el.y, el.width, el.height));
            if let Some((kind, bindable, cx, cy, cw, ch)) = hit_info {
                if kind == ElementType::Text {
                    self.editing_text_id = Some(hit_id);
                    return;
                }
                if bindable {
                    // Reuse existing bound text or create a new centered bound label
                    if let Some(existing) = self
                        .elements
                        .iter()
                        .find(|e| !e.is_deleted && e.container_id.as_deref() == Some(&hit_id))
                    {
                        self.editing_text_id = Some(existing.id.clone());
                        return;
                    }
                    self.history.push(&self.elements);
                    let txt_id = self.alloc_id("txt");
                    let mut txt = self.new_element(
                        txt_id.clone(),
                        ElementType::Text,
                        cx + 10.0,
                        cy + ch * 0.5 - 10.0,
                        (cw - 20.0).max(60.0),
                        24.0,
                    );
                    txt.text = Some(String::new());
                    txt.original_text = Some(String::new());
                    txt.font_size = Some(15.0);
                    txt.font_family = Some(1);
                    txt.text_align = Some("center".to_string());
                    txt.vertical_align = Some("middle".to_string());
                    txt.container_id = Some(hit_id.clone());
                    txt.line_height = Some(1.25);
                    if let Some(parent) = self.elements.iter_mut().find(|e| e.id == hit_id) {
                        parent.ensure_bound_ref(&txt_id, "text");
                    }
                    self.elements.push(txt);
                    self.editing_text_id = Some(txt_id);
                    self.touch();
                    return;
                }
            }
        }
        self.start_text_at(pt[0], pt[1]);
    }

    fn start_text_at(&mut self, x: f64, y: f64) {
        self.history.push(&self.elements);
        let id = self.alloc_id("txt");
        let mut txt = self.new_element(id.clone(), ElementType::Text, x, y, 160.0, 26.0);
        txt.text = Some(String::new());
        txt.original_text = Some(String::new());
        txt.font_size = Some(16.0);
        txt.font_family = Some(1);
        txt.text_align = Some("left".to_string());
        txt.vertical_align = Some("top".to_string());
        txt.line_height = Some(1.25);
        self.elements.push(txt);
        self.selected_ids = vec![id.clone()];
        self.editing_text_id = Some(id);
        self.touch();
    }

    pub fn get_active_text_editor_rect(&self) -> Option<TextEditorRect> {
        let id = self.editing_text_id.as_deref()?;
        let el = self.elements.iter().find(|e| !e.is_deleted && e.id == id)?;
        let z = self.app_state.zoom.value.max(0.1);
        Some(TextEditorRect {
            element_id: el.id.clone(),
            text: el.text.clone().unwrap_or_default(),
            x: el.x * z + self.app_state.scroll_x,
            y: el.y * z + self.app_state.scroll_y,
            width: (el.width * z).max(120.0),
            height: (el.height * z).max(32.0),
            font_size: el.font_size.unwrap_or(16.0) * z,
            color: el.stroke_color.clone(),
            angle: el.angle,
        })
    }

    pub fn commit_text_edit(&mut self, element_id: &str, text: String, measured_w: f64, measured_h: f64) {
        let trimmed = text.trim().to_string();
        let mut container_to_fit: Option<String> = None;
        if let Some(el) = self.elements.iter_mut().find(|e| e.id == element_id) {
            if trimmed.is_empty() {
                el.is_deleted = true;
                el.bump_version();
            } else {
                let fs = el.font_size.unwrap_or(16.0);
                let lh = el.line_height.unwrap_or(1.25);
                el.text = Some(text.clone());
                el.original_text = Some(text.clone());
                el.width = if measured_w > 1.0 {
                    measured_w
                } else {
                    estimate_text_width(&text, fs)
                };
                el.height = if measured_h > 1.0 {
                    measured_h
                } else {
                    estimate_text_height(&text, fs, lh)
                };
                container_to_fit = el.container_id.clone();
                el.bump_version();
            }
        }
        if let Some(cid) = container_to_fit {
            if let Some(txt) = self.elements.iter().find(|e| e.id == element_id).cloned() {
                if let Some(parent) = self.elements.iter_mut().find(|e| e.id == cid) {
                    if parent.width < txt.width + 24.0 {
                        parent.width = txt.width + 24.0;
                    }
                    if parent.height < txt.height + 16.0 {
                        parent.height = txt.height + 16.0;
                    }
                    parent.bump_version();
                }
                update_bound_dependents(&mut self.elements, &cid);
            }
        }
        self.editing_text_id = None;
        self.tool = CanvasTool::Select;
        self.touch();
    }

    pub fn wheel_zoom(&mut self, sx: f64, sy: f64, delta_y: f64, ctrl_or_meta: bool, delta_x: f64) {
        if ctrl_or_meta {
            let old_z = self.app_state.zoom.value.max(0.1);
            let factor = (-delta_y * 0.002).exp();
            let new_z = (old_z * factor).clamp(0.15, 5.0);
            let world_x = (sx - self.app_state.scroll_x) / old_z;
            let world_y = (sy - self.app_state.scroll_y) / old_z;
            self.app_state.zoom.value = new_z;
            self.app_state.scroll_x = sx - world_x * new_z;
            self.app_state.scroll_y = sy - world_y * new_z;
        } else {
            self.app_state.scroll_x -= delta_x;
            self.app_state.scroll_y -= delta_y;
        }
    }

    pub fn delete_selected(&mut self) {
        if self.selected_ids.is_empty() {
            return;
        }
        self.history.push(&self.elements);
        let removed = self.selected_ids.clone();
        for el in &mut self.elements {
            if removed.contains(&el.id) {
                el.is_deleted = true;
                el.bump_version();
            } else {
                for r in &removed {
                    el.remove_bound_ref(r);
                }
            }
        }
        self.selected_ids.clear();
        self.touch();
    }

    fn erase_at(&mut self, pt: [f64; 2], zoom: f64) {
        if let Some(id) = pick_top_element(&self.elements, pt, zoom) {
            if let Some(el) = self.elements.iter_mut().find(|e| e.id == id) {
                el.is_deleted = true;
                el.bump_version();
            }
            self.touch();
        }
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.history.undo(&self.elements) {
            self.elements = prev;
            self.render_cache.clear();
            self.selected_ids.clear();
            self.touch();
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.history.redo(&self.elements) {
            self.elements = next;
            self.render_cache.clear();
            self.selected_ids.clear();
            self.touch();
            true
        } else {
            false
        }
    }

    pub fn fit_to_viewport(&mut self, width: f64, height: f64, padding: f64) {
        let mut union: Option<Aabb> = None;
        for el in &self.elements {
            if el.is_deleted {
                continue;
            }
            let b = element_aabb(el);
            union = Some(match union {
                Some(u) => u.union(&b),
                None => b,
            });
        }
        if let Some(u) = union {
            let bw = u.width().max(1.0);
            let bh = u.height().max(1.0);
            let z = ((width - padding * 2.0) / bw)
                .min((height - padding * 2.0) / bh)
                .clamp(0.15, 2.0);
            self.app_state.zoom.value = z;
            let [cx, cy] = u.center();
            self.app_state.scroll_x = width * 0.5 - cx * z;
            self.app_state.scroll_y = height * 0.5 - cy * z;
        }
    }

    pub fn render_frame(&mut self, width: f64, height: f64) -> RenderBatch {
        let z = self.app_state.zoom.value.max(0.1);
        let vp = Aabb::from_rect(
            -self.app_state.scroll_x / z,
            -self.app_state.scroll_y / z,
            width / z,
            height / z,
        );
        let marquee = match &self.drag {
            DragMode::Marquee {
                start_scene,
                current_scene,
            } => Some(Aabb::from_rect(
                start_scene[0],
                start_scene[1],
                current_scene[0] - start_scene[0],
                current_scene[1] - start_scene[1],
            )),
            _ => None,
        };
        build_render_batch(
            &self.elements,
            &mut self.render_cache,
            vp,
            &self.app_state.view_background_color,
            CameraInfo {
                scroll_x: self.app_state.scroll_x,
                scroll_y: self.app_state.scroll_y,
                zoom: z,
            },
            self.app_state.grid_size,
            &self.selected_ids,
            marquee,
            self.editing_text_id.as_deref(),
        )
    }

    fn selection_union(&self) -> Option<Aabb> {
        let mut union: Option<Aabb> = None;
        for id in &self.selected_ids {
            if let Some(el) = self.elements.iter().find(|e| !e.is_deleted && &e.id == id) {
                let b = element_aabb(el).expanded(4.0);
                union = Some(match union {
                    Some(u) => u.union(&b),
                    None => b,
                });
            }
        }
        union
    }

    fn new_element(&mut self, id: String, kind: ElementType, x: f64, y: f64, w: f64, h: f64) -> CanvasElement {
        let seed = self.alloc_seed();
        CanvasElement {
            id,
            kind,
            x,
            y,
            width: w,
            height: h,
            angle: 0.0,
            stroke_color: self.stroke_color.clone(),
            background_color: self.background_color.clone(),
            fill_style: "solid".to_string(),
            stroke_width: self.stroke_width,
            stroke_style: self.stroke_style.clone(),
            roughness: self.roughness,
            opacity: 100.0,
            seed,
            version: 1,
            version_nonce: seed.wrapping_add(17),
            is_deleted: false,
            group_ids: Vec::new(),
            frame_id: None,
            bound_elements: None,
            custom_data: None,
            points: None,
            start_binding: None,
            end_binding: None,
            start_arrowhead: None,
            end_arrowhead: None,
            elbowed: None,
            text: None,
            original_text: None,
            font_size: None,
            font_family: None,
            text_align: None,
            vertical_align: None,
            container_id: None,
            line_height: None,
            file_id: None,
            name: None,
            extra: HashMap::new(),
        }
    }
}
