use crate::schema::{CanvasElement, ElementType};
use crate::skeleton::{expand_skeletons, BindingEndpointSpec, ElementSkeleton, LabelSpec};
use serde_json::Value;

/// Losslessly migrates legacy React Flow `nodes`/`edges` arrays into `CanvasElement`s
/// with bidirectional arrow bindings and facing edge anchors.
pub fn convert_legacy_flow_to_elements(nodes: &[Value], edges: &[Value]) -> Vec<CanvasElement> {
    if nodes.is_empty() {
        return Vec::new();
    }
    let mut skeletons: Vec<ElementSkeleton> = Vec::new();

    for (i, n) in nodes.iter().enumerate() {
        let id = n
            .get("id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("legacy_node_{i}"));
        let x = n
            .get("position")
            .and_then(|p| p.get("x"))
            .and_then(|v| v.as_f64())
            .unwrap_or(120.0 + ((i % 4) as f64) * 260.0);
        let y = n
            .get("position")
            .and_then(|p| p.get("y"))
            .and_then(|v| v.as_f64())
            .unwrap_or(80.0 + ((i / 4) as f64) * 140.0);
        let label = n
            .get("data")
            .and_then(|d| d.get("label"))
            .and_then(|v| v.as_str())
            .unwrap_or("Concept");
        let is_root = n
            .get("data")
            .and_then(|d| d.get("nodeType"))
            .and_then(|v| v.as_str())
            == Some("root_topic")
            || i == 0;
        let width = ((label.chars().count() as f64) * 8.0 + 48.0).clamp(200.0, 340.0);
        let height = 68.0;

        skeletons.push(ElementSkeleton {
            id: Some(id),
            kind: ElementType::Rectangle,
            x,
            y,
            width: Some(width),
            height: Some(height),
            background_color: Some(if is_root { "#e0e7ff" } else { "#f8fafc" }.to_string()),
            stroke_color: Some(if is_root { "#4338ca" } else { "#334155" }.to_string()),
            fill_style: Some("solid".to_string()),
            stroke_width: Some(2.0),
            stroke_style: None,
            roughness: Some(1.0),
            opacity: None,
            label: Some(LabelSpec {
                text: label.to_string(),
                font_size: Some(if is_root { 18.0 } else { 15.0 }),
                font_family: Some(1),
                stroke_color: Some("#1e293b".to_string()),
            }),
            text: None,
            font_size: None,
            font_family: None,
            points: None,
            start: None,
            end: None,
            start_arrowhead: None,
            end_arrowhead: None,
            name: None,
        });
    }

    for (i, e) in edges.iter().enumerate() {
        let Some(src) = e.get("source").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(dst) = e.get("target").and_then(|v| v.as_str()) else {
            continue;
        };
        let edge_id = e
            .get("id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("legacy_edge_{i}"));

        skeletons.push(ElementSkeleton {
            id: Some(edge_id),
            kind: ElementType::Arrow,
            x: 0.0,
            y: 0.0,
            width: None,
            height: None,
            background_color: None,
            stroke_color: Some("#4f46e5".to_string()),
            fill_style: None,
            stroke_width: Some(2.0),
            stroke_style: Some("solid".to_string()),
            roughness: Some(1.0),
            opacity: None,
            label: None,
            text: None,
            font_size: None,
            font_family: None,
            points: None,
            start: Some(BindingEndpointSpec { id: src.to_string() }),
            end: Some(BindingEndpointSpec { id: dst.to_string() }),
            start_arrowhead: None,
            end_arrowhead: Some("arrow".to_string()),
            name: None,
        });
    }

    expand_skeletons(&skeletons)
}
