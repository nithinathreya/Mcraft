use crate::geometry::{dist, point_to_segment_dist, rotate_point, Aabb};
use crate::schema::{CanvasElement, ElementType};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeHandle {
    Nw,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
    Rotate,
}

impl ResizeHandle {
    pub fn as_str(&self) -> &'static str {
        match self {
            ResizeHandle::Nw => "nw",
            ResizeHandle::N => "n",
            ResizeHandle::Ne => "ne",
            ResizeHandle::E => "e",
            ResizeHandle::Se => "se",
            ResizeHandle::S => "s",
            ResizeHandle::Sw => "sw",
            ResizeHandle::W => "w",
            ResizeHandle::Rotate => "rotate",
        }
    }
}

pub fn element_aabb(el: &CanvasElement) -> Aabb {
    if let Some(pts) = &el.points {
        if !pts.is_empty() {
            return Aabb::from_points(el.x, el.y, pts);
        }
    }
    Aabb::from_rect(el.x, el.y, el.width, el.height)
}

pub fn handles_for_aabb(aabb: Aabb, zoom: f64) -> [(ResizeHandle, [f64; 2]); 9] {
    let cx = (aabb.min_x + aabb.max_x) * 0.5;
    let cy = (aabb.min_y + aabb.max_y) * 0.5;
    let rot_offset = 24.0 / zoom.max(0.1);
    [
        (ResizeHandle::Nw, [aabb.min_x, aabb.min_y]),
        (ResizeHandle::N, [cx, aabb.min_y]),
        (ResizeHandle::Ne, [aabb.max_x, aabb.min_y]),
        (ResizeHandle::E, [aabb.max_x, cy]),
        (ResizeHandle::Se, [aabb.max_x, aabb.max_y]),
        (ResizeHandle::S, [cx, aabb.max_y]),
        (ResizeHandle::Sw, [aabb.min_x, aabb.max_y]),
        (ResizeHandle::W, [aabb.min_x, cy]),
        (ResizeHandle::Rotate, [cx, aabb.min_y - rot_offset]),
    ]
}

pub fn hit_test_handle(aabb: Aabb, pt: [f64; 2], zoom: f64) -> Option<ResizeHandle> {
    let radius = 8.0 / zoom.max(0.1);
    for (handle, pos) in handles_for_aabb(aabb, zoom) {
        if dist(pt, pos) <= radius {
            return Some(handle);
        }
    }
    None
}

pub fn hit_test_element(el: &CanvasElement, pt: [f64; 2], zoom: f64) -> bool {
    if el.is_deleted {
        return false;
    }
    let tol = (8.0 / zoom.max(0.1)).max(el.stroke_width * 0.75);
    let aabb = element_aabb(el);
    let center = aabb.center();
    let local = rotate_point(pt, center, -el.angle);

    match el.kind {
        ElementType::Arrow | ElementType::Line | ElementType::Freedraw => {
            let Some(pts) = &el.points else {
                return false;
            };
            if pts.len() == 1 {
                return dist(local, [el.x + pts[0][0], el.y + pts[0][1]]) <= tol;
            }
            for win in pts.windows(2) {
                let a = [el.x + win[0][0], el.y + win[0][1]];
                let b = [el.x + win[1][0], el.y + win[1][1]];
                if point_to_segment_dist(local, a, b) <= tol {
                    return true;
                }
            }
            false
        }
        ElementType::Ellipse => {
            let rx = (el.width * 0.5).max(1.0);
            let ry = (el.height * 0.5).max(1.0);
            let dx = (local[0] - center[0]) / rx;
            let dy = (local[1] - center[1]) / ry;
            let norm = (dx * dx + dy * dy).sqrt();
            if el.background_color != "transparent" && !el.background_color.is_empty() {
                norm <= 1.0 + tol / rx.min(ry)
            } else {
                (norm - 1.0).abs() <= tol / rx.min(ry)
            }
        }
        ElementType::Diamond => {
            let rx = (el.width * 0.5).max(1.0);
            let ry = (el.height * 0.5).max(1.0);
            let norm = (local[0] - center[0]).abs() / rx + (local[1] - center[1]).abs() / ry;
            if el.background_color != "transparent" && !el.background_color.is_empty() {
                norm <= 1.0 + tol / rx.min(ry)
            } else {
                (norm - 1.0).abs() <= tol / rx.min(ry)
            }
        }
        ElementType::Rectangle | ElementType::Text | ElementType::Image | ElementType::Frame => {
            let outer = aabb.expanded(tol * 0.5);
            if !outer.contains_point(local[0], local[1]) {
                return false;
            }
            if el.kind == ElementType::Frame {
                // Allow clicking frame header bar or border without blocking inner elements
                let header_hit = local[1] <= aabb.min_y + 24.0 / zoom.max(0.1);
                let inner = aabb.expanded(-tol);
                return header_hit || !inner.contains_point(local[0], local[1]);
            }
            true
        }
        ElementType::Unknown => false,
    }
}

pub fn pick_top_element(elements: &[CanvasElement], pt: [f64; 2], zoom: f64) -> Option<String> {
    for el in elements.iter().rev() {
        if hit_test_element(el, pt, zoom) {
            return Some(el.id.clone());
        }
    }
    None
}
