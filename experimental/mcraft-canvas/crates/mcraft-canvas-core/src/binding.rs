use crate::geometry::{dist, nearest_point_on_rect, nearest_rect_anchors};
use crate::schema::{CanvasElement, ElementType, PointBinding};
use std::collections::HashMap;

/// Finds the nearest bindable shape whose perimeter is within `threshold` scene units of `pt`.
pub fn find_bind_target(
    elements: &[CanvasElement],
    pt: [f64; 2],
    threshold: f64,
    exclude_id: &str,
) -> Option<(String, [f64; 2])> {
    let mut best: Option<(f64, String, [f64; 2])> = None;
    for el in elements.iter().rev() {
        if el.is_deleted || el.id == exclude_id || !el.is_bindable() {
            continue;
        }
        let snapped = nearest_point_on_rect(pt, el.x, el.y, el.width, el.height);
        let d = dist(pt, snapped);
        if d <= threshold {
            if best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, el.id.clone(), snapped));
            }
        }
    }
    best.map(|(_, id, p)| (id, p))
}

/// Ensures every arrow with `start_binding` / `end_binding` is referenced in target shapes' `bound_elements`.
pub fn repair_bindings(elements: &mut [CanvasElement]) {
    let mut idx_map: HashMap<String, usize> = HashMap::new();
    for (i, el) in elements.iter().enumerate() {
        if !el.is_deleted {
            idx_map.insert(el.id.clone(), i);
        }
    }

    let links: Vec<(String, Option<String>, Option<String>)> = elements
        .iter()
        .filter(|e| !e.is_deleted && e.is_linear())
        .map(|e| {
            (
                e.id.clone(),
                e.start_binding.as_ref().map(|b| b.element_id.clone()),
                e.end_binding.as_ref().map(|b| b.element_id.clone()),
            )
        })
        .collect();

    for (arrow_id, start_id, end_id) in links {
        if let Some(sid) = start_id {
            if let Some(&idx) = idx_map.get(&sid) {
                elements[idx].ensure_bound_ref(&arrow_id, "arrow");
            }
        }
        if let Some(eid) = end_id {
            if let Some(&idx) = idx_map.get(&eid) {
                elements[idx].ensure_bound_ref(&arrow_id, "arrow");
            }
        }
    }
}

/// Recomputes endpoints for all arrows bound to `moved_id`, and recenters any bound text label.
pub fn update_bound_dependents(elements: &mut [CanvasElement], moved_id: &str) {
    let mut boxes: HashMap<String, (f64, f64, f64, f64)> = HashMap::new();
    for el in elements.iter() {
        if !el.is_deleted {
            boxes.insert(el.id.clone(), (el.x, el.y, el.width, el.height));
        }
    }
    let Some(&moved_box) = boxes.get(moved_id) else {
        return;
    };

    for el in elements.iter_mut() {
        if el.is_deleted {
            continue;
        }
        if el.kind == ElementType::Text && el.container_id.as_deref() == Some(moved_id) {
            el.x = moved_box.0 + (moved_box.2 - el.width) * 0.5;
            el.y = moved_box.1 + (moved_box.3 - el.height) * 0.5;
            el.bump_version();
            continue;
        }
        if !el.is_linear() {
            continue;
        }
        let s_id = el.start_binding.as_ref().map(|b| b.element_id.as_str());
        let e_id = el.end_binding.as_ref().map(|b| b.element_id.as_str());
        if s_id != Some(moved_id) && e_id != Some(moved_id) {
            continue;
        }
        let (p0, p1) = match (
            s_id.and_then(|id| boxes.get(id)).copied(),
            e_id.and_then(|id| boxes.get(id)).copied(),
        ) {
            (Some(sb), Some(eb)) => nearest_rect_anchors(sb, eb),
            (Some(sb), None) => {
                let pts = el.points.as_deref().unwrap_or(&[[0.0, 0.0], [0.0, 0.0]]);
                let end_abs = [
                    el.x + pts.last().map_or(0.0, |p| p[0]),
                    el.y + pts.last().map_or(0.0, |p| p[1]),
                ];
                let start_abs = nearest_point_on_rect(end_abs, sb.0, sb.1, sb.2, sb.3);
                (start_abs, end_abs)
            }
            (None, Some(eb)) => {
                let start_abs = [el.x, el.y];
                let end_abs = nearest_point_on_rect(start_abs, eb.0, eb.1, eb.2, eb.3);
                (start_abs, end_abs)
            }
            (None, None) => continue,
        };
        let dx = p1[0] - p0[0];
        let dy = p1[1] - p0[1];
        el.x = p0[0];
        el.y = p0[1];
        el.width = dx.abs().max(1.0);
        el.height = dy.abs().max(1.0);
        el.points = Some(vec![[0.0, 0.0], [dx, dy]]);
        el.bump_version();
    }
}

pub fn make_binding(element_id: String) -> PointBinding {
    PointBinding {
        element_id,
        focus: 0.0,
        gap: 4.0,
        extra: HashMap::new(),
    }
}
