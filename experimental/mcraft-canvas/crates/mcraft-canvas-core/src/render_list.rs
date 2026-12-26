use crate::geometry::Aabb;
use crate::rough::{
    build_arrowhead, build_polyline_smooth, rough_ellipse, rough_hachure_fill, rough_line,
    rough_polygon, rough_rectangle, solid_ellipse_path, solid_rect_path, PathSeg,
};
use crate::schema::{CanvasElement, ElementType};
use crate::spatial::{element_aabb, handles_for_aabb};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraInfo {
    pub scroll_x: f64,
    pub scroll_y: f64,
    pub zoom: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionHandleDraw {
    pub kind: String,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionBoxDraw {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionOverlay {
    pub boxes: Vec<SelectionBoxDraw>,
    pub handles: Vec<SelectionHandleDraw>,
    pub marquee: Option<SelectionBoxDraw>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum DrawOp {
    StrokePath {
        commands: Vec<PathSeg>,
        color: String,
        width: f64,
        dash: Vec<f64>,
        opacity: f64,
        cx: f64,
        cy: f64,
        angle: f64,
    },
    FillPath {
        commands: Vec<PathSeg>,
        color: String,
        opacity: f64,
        cx: f64,
        cy: f64,
        angle: f64,
    },
    TextRun {
        id: String,
        lines: Vec<String>,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        font_size: f64,
        font_family: u8,
        color: String,
        align: String,
        vertical_align: String,
        line_height: f64,
        cx: f64,
        cy: f64,
        angle: f64,
        opacity: f64,
    },
    ImageDraw {
        file_id: String,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        cx: f64,
        cy: f64,
        angle: f64,
        opacity: f64,
    },
    FrameOutline {
        name: String,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        opacity: f64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderBatch {
    pub background_color: String,
    pub camera: CameraInfo,
    pub grid_size: Option<f64>,
    pub ops: Vec<DrawOp>,
    pub selection: SelectionOverlay,
}

fn dash_for_style(style: &str, stroke_width: f64) -> Vec<f64> {
    match style {
        "dashed" => vec![(stroke_width * 4.0).max(8.0), (stroke_width * 2.5).max(5.0)],
        "dotted" => vec![stroke_width.max(2.0), (stroke_width * 2.5).max(4.0)],
        _ => Vec::new(),
    }
}

pub fn build_element_ops(el: &CanvasElement, out: &mut Vec<DrawOp>) {
    if el.is_deleted {
        return;
    }
    let aabb = element_aabb(el);
    let [cx, cy] = aabb.center();
    let opacity = (el.opacity / 100.0).clamp(0.0, 1.0);
    let has_fill = !el.background_color.is_empty() && el.background_color != "transparent";
    let dash = dash_for_style(&el.stroke_style, el.stroke_width);

    match el.kind {
        ElementType::Rectangle => {
            let round = if el.extra.get("roundness").is_some_and(|v| !v.is_null()) {
                (el.width.min(el.height) * 0.12).min(14.0)
            } else {
                0.0
            };
            if has_fill {
                if el.fill_style == "solid" {
                    out.push(DrawOp::FillPath {
                        commands: solid_rect_path(el.x, el.y, el.width, el.height, round),
                        color: el.background_color.clone(),
                        opacity,
                        cx,
                        cy,
                        angle: el.angle,
                    });
                } else {
                    let poly = [
                        [el.x, el.y],
                        [el.x + el.width, el.y],
                        [el.x + el.width, el.y + el.height],
                        [el.x, el.y + el.height],
                    ];
                    let gap = (el.stroke_width * 4.0).max(7.0);
                    let mut hach = rough_hachure_fill(&poly, -41.0, gap, el.roughness, el.seed);
                    if el.fill_style == "cross-hatch" {
                        hach.extend(rough_hachure_fill(
                            &poly,
                            49.0,
                            gap,
                            el.roughness,
                            el.seed.wrapping_add(7),
                        ));
                    }
                    out.push(DrawOp::StrokePath {
                        commands: hach,
                        color: el.background_color.clone(),
                        width: (el.stroke_width * 0.7).max(1.0),
                        dash: Vec::new(),
                        opacity,
                        cx,
                        cy,
                        angle: el.angle,
                    });
                }
            }
            out.push(DrawOp::StrokePath {
                commands: rough_rectangle(el.x, el.y, el.width, el.height, round, el.roughness, el.seed),
                color: el.stroke_color.clone(),
                width: el.stroke_width,
                dash,
                opacity,
                cx,
                cy,
                angle: el.angle,
            });
        }
        ElementType::Ellipse => {
            let rx = (el.width * 0.5).max(0.5);
            let ry = (el.height * 0.5).max(0.5);
            let ecx = el.x + rx;
            let ecy = el.y + ry;
            if has_fill {
                out.push(DrawOp::FillPath {
                    commands: solid_ellipse_path(ecx, ecy, rx, ry),
                    color: el.background_color.clone(),
                    opacity,
                    cx,
                    cy,
                    angle: el.angle,
                });
            }
            out.push(DrawOp::StrokePath {
                commands: rough_ellipse(ecx, ecy, rx, ry, el.roughness, el.seed),
                color: el.stroke_color.clone(),
                width: el.stroke_width,
                dash,
                opacity,
                cx,
                cy,
                angle: el.angle,
            });
        }
        ElementType::Diamond => {
            let poly = [
                [el.x + el.width * 0.5, el.y],
                [el.x + el.width, el.y + el.height * 0.5],
                [el.x + el.width * 0.5, el.y + el.height],
                [el.x, el.y + el.height * 0.5],
            ];
            if has_fill {
                out.push(DrawOp::FillPath {
                    commands: rough_polygon(&poly, 0.0, el.seed),
                    color: el.background_color.clone(),
                    opacity,
                    cx,
                    cy,
                    angle: el.angle,
                });
            }
            out.push(DrawOp::StrokePath {
                commands: rough_polygon(&poly, el.roughness, el.seed),
                color: el.stroke_color.clone(),
                width: el.stroke_width,
                dash,
                opacity,
                cx,
                cy,
                angle: el.angle,
            });
        }
        ElementType::Line | ElementType::Arrow => {
            let Some(pts) = &el.points else { return };
            if pts.is_empty() {
                return;
            }
            let cmds = if pts.len() == 2 && el.roughness > 0.01 {
                rough_line(
                    el.x + pts[0][0],
                    el.y + pts[0][1],
                    el.x + pts[1][0],
                    el.y + pts[1][1],
                    el.roughness,
                    el.seed,
                )
            } else {
                build_polyline_smooth(el.x, el.y, pts)
            };
            out.push(DrawOp::StrokePath {
                commands: cmds,
                color: el.stroke_color.clone(),
                width: el.stroke_width,
                dash,
                opacity,
                cx,
                cy,
                angle: el.angle,
            });
            if el.kind == ElementType::Arrow && pts.len() >= 2 {
                let ah_size = (el.stroke_width * 5.0).max(11.0);
                if let Some(end_kind) = &el.end_arrowhead {
                    if !end_kind.is_empty() {
                        let tip = [el.x + pts[pts.len() - 1][0], el.y + pts[pts.len() - 1][1]];
                        let from = [el.x + pts[pts.len() - 2][0], el.y + pts[pts.len() - 2][1]];
                        out.push(DrawOp::StrokePath {
                            commands: build_arrowhead(tip, from, end_kind, ah_size),
                            color: el.stroke_color.clone(),
                            width: el.stroke_width,
                            dash: Vec::new(),
                            opacity,
                            cx,
                            cy,
                            angle: el.angle,
                        });
                    }
                }
                if let Some(start_kind) = &el.start_arrowhead {
                    if !start_kind.is_empty() {
                        let tip = [el.x + pts[0][0], el.y + pts[0][1]];
                        let from = [el.x + pts[1][0], el.y + pts[1][1]];
                        out.push(DrawOp::StrokePath {
                            commands: build_arrowhead(tip, from, start_kind, ah_size),
                            color: el.stroke_color.clone(),
                            width: el.stroke_width,
                            dash: Vec::new(),
                            opacity,
                            cx,
                            cy,
                            angle: el.angle,
                        });
                    }
                }
            }
        }
        ElementType::Freedraw => {
            if let Some(pts) = &el.points {
                out.push(DrawOp::StrokePath {
                    commands: build_polyline_smooth(el.x, el.y, pts),
                    color: el.stroke_color.clone(),
                    width: el.stroke_width,
                    dash: Vec::new(),
                    opacity,
                    cx,
                    cy,
                    angle: el.angle,
                });
            }
        }
        ElementType::Text => {
            let txt = el.text.as_deref().unwrap_or("");
            if !txt.is_empty() {
                out.push(DrawOp::TextRun {
                    id: el.id.clone(),
                    lines: txt.split('\n').map(|s| s.to_string()).collect(),
                    x: el.x,
                    y: el.y,
                    width: el.width,
                    height: el.height,
                    font_size: el.font_size.unwrap_or(16.0),
                    font_family: el.font_family.unwrap_or(1),
                    color: el.stroke_color.clone(),
                    align: el.text_align.clone().unwrap_or_else(|| "left".to_string()),
                    vertical_align: el.vertical_align.clone().unwrap_or_else(|| "top".to_string()),
                    line_height: el.line_height.unwrap_or(1.25),
                    cx,
                    cy,
                    angle: el.angle,
                    opacity,
                });
            }
        }
        ElementType::Image => {
            if let Some(fid) = &el.file_id {
                out.push(DrawOp::ImageDraw {
                    file_id: fid.clone(),
                    x: el.x,
                    y: el.y,
                    width: el.width,
                    height: el.height,
                    cx,
                    cy,
                    angle: el.angle,
                    opacity,
                });
            }
        }
        ElementType::Frame => {
            out.push(DrawOp::FrameOutline {
                name: el.name.clone().unwrap_or_else(|| "Frame".to_string()),
                x: el.x,
                y: el.y,
                width: el.width,
                height: el.height,
                opacity,
            });
        }
        ElementType::Unknown => {}
    }
}

pub fn build_render_batch(
    elements: &[CanvasElement],
    cache: &mut HashMap<(String, u32, u32), Vec<DrawOp>>,
    viewport_scene: Aabb,
    background_color: &str,
    camera: CameraInfo,
    grid_size: Option<f64>,
    selected_ids: &[String],
    marquee: Option<Aabb>,
    editing_text_id: Option<&str>,
) -> RenderBatch {
    let mut ops = Vec::with_capacity(elements.len().saturating_mul(2));
    for el in elements {
        if el.is_deleted || editing_text_id == Some(el.id.as_str()) {
            continue;
        }
        let aabb = element_aabb(el).expanded(20.0);
        if !aabb.intersects(&viewport_scene) {
            continue;
        }
        let key = (el.id.clone(), el.version, el.version_nonce);
        let cached = cache.entry(key).or_insert_with(|| {
            let mut local = Vec::new();
            build_element_ops(el, &mut local);
            local
        });
        ops.extend(cached.iter().cloned());
    }

    let mut boxes = Vec::new();
    let mut union: Option<Aabb> = None;
    for id in selected_ids {
        if let Some(el) = elements.iter().find(|e| !e.is_deleted && &e.id == id) {
            let b = element_aabb(el).expanded(4.0);
            union = Some(match union {
                Some(u) => u.union(&b),
                None => b,
            });
            boxes.push(SelectionBoxDraw {
                x: b.min_x,
                y: b.min_y,
                width: b.width(),
                height: b.height(),
            });
        }
    }

    let handles = if let Some(u) = union {
        handles_for_aabb(u, camera.zoom)
            .into_iter()
            .map(|(h, pos)| SelectionHandleDraw {
                kind: h.as_str().to_string(),
                x: pos[0],
                y: pos[1],
            })
            .collect()
    } else {
        Vec::new()
    };

    RenderBatch {
        background_color: background_color.to_string(),
        camera,
        grid_size,
        ops,
        selection: SelectionOverlay {
            boxes,
            handles,
            marquee: marquee.map(|m| SelectionBoxDraw {
                x: m.min_x,
                y: m.min_y,
                width: m.width(),
                height: m.height(),
            }),
        },
    }
}
