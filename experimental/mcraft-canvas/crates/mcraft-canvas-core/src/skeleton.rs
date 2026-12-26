use crate::geometry::{estimate_text_height, estimate_text_width, nearest_rect_anchors};
use crate::schema::{BoundElementRef, CanvasElement, ElementType, PointBinding};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelSpec {
    pub text: String,
    #[serde(default)]
    pub font_size: Option<f64>,
    #[serde(default)]
    pub font_family: Option<u8>,
    #[serde(default)]
    pub stroke_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BindingEndpointSpec {
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementSkeleton {
    pub id: Option<String>,
    #[serde(rename = "type")]
    pub kind: ElementType,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    #[serde(default)]
    pub background_color: Option<String>,
    #[serde(default)]
    pub stroke_color: Option<String>,
    #[serde(default)]
    pub fill_style: Option<String>,
    #[serde(default)]
    pub stroke_width: Option<f64>,
    #[serde(default)]
    pub stroke_style: Option<String>,
    #[serde(default)]
    pub roughness: Option<f64>,
    #[serde(default)]
    pub opacity: Option<f64>,
    #[serde(default)]
    pub label: Option<LabelSpec>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub font_size: Option<f64>,
    #[serde(default)]
    pub font_family: Option<u8>,
    #[serde(default)]
    pub points: Option<Vec<[f64; 2]>>,
    #[serde(default)]
    pub start: Option<BindingEndpointSpec>,
    #[serde(default)]
    pub end: Option<BindingEndpointSpec>,
    #[serde(default)]
    pub start_arrowhead: Option<String>,
    #[serde(default)]
    pub end_arrowhead: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
}

fn make_base(id: String, kind: ElementType, x: f64, y: f64, w: f64, h: f64, seed: u32) -> CanvasElement {
    CanvasElement {
        id,
        kind,
        x,
        y,
        width: w.abs(),
        height: h.abs(),
        angle: 0.0,
        stroke_color: "#1e293b".to_string(),
        background_color: "transparent".to_string(),
        fill_style: "solid".to_string(),
        stroke_width: 2.0,
        stroke_style: "solid".to_string(),
        roughness: 1.0,
        opacity: 100.0,
        seed,
        version: 1,
        version_nonce: seed.wrapping_mul(31).wrapping_add(7),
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

/// Replaces `@excalidraw/excalidraw`'s `convertToExcalidrawElements` in pure Rust.
pub fn expand_skeletons(skeletons: &[ElementSkeleton]) -> Vec<CanvasElement> {
    let mut elements: Vec<CanvasElement> = Vec::new();
    let mut box_map: HashMap<String, (f64, f64, f64, f64)> = HashMap::new();
    let mut idx_map: HashMap<String, usize> = HashMap::new();

    for (i, sk) in skeletons.iter().enumerate() {
        let seed = ((i as u32) + 1).wrapping_mul(2654435761);
        let id = sk
            .id
            .clone()
            .unwrap_or_else(|| format!("mc_{}_{}", i + 1, seed & 0xFFFF));

        if sk.kind == ElementType::Arrow || sk.kind == ElementType::Line {
            continue;
        }

        let (w, h) = if sk.kind == ElementType::Text {
            let txt = sk.text.as_deref().unwrap_or("");
            let fs = sk.font_size.unwrap_or(16.0);
            let ew = sk.width.unwrap_or_else(|| estimate_text_width(txt, fs));
            let eh = sk
                .height
                .unwrap_or_else(|| estimate_text_height(txt, fs, 1.25));
            (ew, eh)
        } else {
            (sk.width.unwrap_or(180.0), sk.height.unwrap_or(64.0))
        };

        let mut el = make_base(id.clone(), sk.kind, sk.x, sk.y, w, h, seed);
        if let Some(c) = &sk.stroke_color {
            el.stroke_color = c.clone();
        }
        if let Some(bg) = &sk.background_color {
            el.background_color = bg.clone();
        }
        if let Some(fs) = &sk.fill_style {
            el.fill_style = fs.clone();
        }
        if let Some(sw) = sk.stroke_width {
            el.stroke_width = sw;
        }
        if let Some(ss) = &sk.stroke_style {
            el.stroke_style = ss.clone();
        }
        if let Some(r) = sk.roughness {
            el.roughness = r;
        }
        if let Some(op) = sk.opacity {
            el.opacity = op;
        }
        if let Some(name) = &sk.name {
            el.name = Some(name.clone());
        }
        if sk.kind == ElementType::Rectangle {
            el.extra.insert("roundness".to_string(), json!({ "type": 3 }));
        }
        if sk.kind == ElementType::Text {
            let txt = sk.text.clone().unwrap_or_default();
            el.text = Some(txt.clone());
            el.original_text = Some(txt);
            el.font_size = Some(sk.font_size.unwrap_or(16.0));
            el.font_family = Some(sk.font_family.unwrap_or(1));
            el.text_align = Some("left".to_string());
            el.vertical_align = Some("top".to_string());
            el.line_height = Some(1.25);
        }

        let elem_idx = elements.len();
        box_map.insert(id.clone(), (el.x, el.y, el.width, el.height));
        idx_map.insert(id.clone(), elem_idx);

        if let Some(lbl) = &sk.label {
            let trimmed = lbl.text.trim();
            if !trimmed.is_empty() {
                let text_id = format!("{id}_txt");
                let fs = lbl.font_size.unwrap_or(15.0);
                let tw = (el.width - 20.0).max(40.0);
                let th = estimate_text_height(trimmed, fs, 1.25);
                el.bound_elements = Some(vec![BoundElementRef {
                    id: text_id.clone(),
                    kind: "text".to_string(),
                }]);
                let mut text_el = make_base(
                    text_id,
                    ElementType::Text,
                    el.x + 10.0,
                    el.y + (el.height - th) * 0.5,
                    tw,
                    th,
                    seed.wrapping_add(13),
                );
                text_el.stroke_color = lbl
                    .stroke_color
                    .clone()
                    .unwrap_or_else(|| "#1e293b".to_string());
                text_el.text = Some(lbl.text.clone());
                text_el.original_text = Some(lbl.text.clone());
                text_el.font_size = Some(fs);
                text_el.font_family = Some(lbl.font_family.unwrap_or(1));
                text_el.text_align = Some("center".to_string());
                text_el.vertical_align = Some("middle".to_string());
                text_el.container_id = Some(id.clone());
                text_el.line_height = Some(1.25);
                elements.push(el);
                elements.push(text_el);
                continue;
            }
        }

        elements.push(el);
    }

    for (i, sk) in skeletons.iter().enumerate() {
        if sk.kind != ElementType::Arrow && sk.kind != ElementType::Line {
            continue;
        }
        let seed = ((i as u32) + 101).wrapping_mul(2654435761);
        let id = sk
            .id
            .clone()
            .unwrap_or_else(|| format!("mc_lin_{}_{}", i + 1, seed & 0xFFFF));

        let (x, y, pts, start_binding, end_binding) =
            if let (Some(s), Some(e)) = (&sk.start, &sk.end) {
                if let (Some(&sb), Some(&eb)) = (box_map.get(&s.id), box_map.get(&e.id)) {
                    let (p0, p1) = nearest_rect_anchors(sb, eb);
                    let dx = p1[0] - p0[0];
                    let dy = p1[1] - p0[1];
                    (
                        p0[0],
                        p0[1],
                        vec![[0.0, 0.0], [dx, dy]],
                        Some(PointBinding {
                            element_id: s.id.clone(),
                            focus: 0.0,
                            gap: 4.0,
                            extra: HashMap::new(),
                        }),
                        Some(PointBinding {
                            element_id: e.id.clone(),
                            focus: 0.0,
                            gap: 4.0,
                            extra: HashMap::new(),
                        }),
                    )
                } else {
                    continue;
                }
            } else {
                let raw_pts = sk.points.clone().unwrap_or_else(|| {
                    vec![
                        [0.0, 0.0],
                        [sk.width.unwrap_or(100.0), sk.height.unwrap_or(0.0)],
                    ]
                });
                (sk.x, sk.y, raw_pts, None, None)
            };

        let mut max_dx = 0.0_f64;
        let mut max_dy = 0.0_f64;
        let mut min_dx = 0.0_f64;
        let mut min_dy = 0.0_f64;
        for p in &pts {
            min_dx = min_dx.min(p[0]);
            max_dx = max_dx.max(p[0]);
            min_dy = min_dy.min(p[1]);
            max_dy = max_dy.max(p[1]);
        }

        let mut el = make_base(
            id.clone(),
            sk.kind,
            x,
            y,
            (max_dx - min_dx).abs().max(1.0),
            (max_dy - min_dy).abs().max(1.0),
            seed,
        );
        el.stroke_color = sk
            .stroke_color
            .clone()
            .unwrap_or_else(|| "#4f46e5".to_string());
        el.stroke_width = sk.stroke_width.unwrap_or(2.0);
        el.stroke_style = sk
            .stroke_style
            .clone()
            .unwrap_or_else(|| "solid".to_string());
        el.roughness = sk.roughness.unwrap_or(1.0);
        el.points = Some(pts);
        el.start_binding = start_binding.clone();
        el.end_binding = end_binding.clone();
        el.start_arrowhead = sk.start_arrowhead.clone();
        el.end_arrowhead = if sk.kind == ElementType::Arrow {
            Some(
                sk.end_arrowhead
                    .clone()
                    .unwrap_or_else(|| "arrow".to_string()),
            )
        } else {
            None
        };
        if sk.kind == ElementType::Arrow {
            el.elbowed = Some(false);
        }

        if let Some(sb) = &start_binding {
            if let Some(&idx) = idx_map.get(&sb.element_id) {
                elements[idx].ensure_bound_ref(&id, "arrow");
            }
        }
        if let Some(eb) = &end_binding {
            if let Some(&idx) = idx_map.get(&eb.element_id) {
                elements[idx].ensure_bound_ref(&id, "arrow");
            }
        }

        elements.push(el);
    }

    elements
}
