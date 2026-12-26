#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Aabb {
    pub fn from_rect(x: f64, y: f64, w: f64, h: f64) -> Self {
        let min_x = x.min(x + w);
        let max_x = x.max(x + w);
        let min_y = y.min(y + h);
        let max_y = y.max(y + h);
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    pub fn from_points(origin_x: f64, origin_y: f64, pts: &[[f64; 2]]) -> Self {
        if pts.is_empty() {
            return Self::from_rect(origin_x, origin_y, 0.0, 0.0);
        }
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for p in pts {
            let x = origin_x + p[0];
            let y = origin_y + p[1];
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    pub fn expanded(self, pad: f64) -> Self {
        Self {
            min_x: self.min_x - pad,
            min_y: self.min_y - pad,
            max_x: self.max_x + pad,
            max_y: self.max_y + pad,
        }
    }

    pub fn intersects(&self, other: &Aabb) -> bool {
        self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_y <= other.max_y
            && self.max_y >= other.min_y
    }

    pub fn contains_point(&self, px: f64, py: f64) -> bool {
        px >= self.min_x && px <= self.max_x && py >= self.min_y && py <= self.max_y
    }

    pub fn width(&self) -> f64 {
        (self.max_x - self.min_x).max(0.0)
    }

    pub fn height(&self) -> f64 {
        (self.max_y - self.min_y).max(0.0)
    }

    pub fn center(&self) -> [f64; 2] {
        [
            (self.min_x + self.max_x) * 0.5,
            (self.min_y + self.max_y) * 0.5,
        ]
    }

    pub fn union(&self, other: &Aabb) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }
}

pub fn rotate_point(p: [f64; 2], center: [f64; 2], angle_rad: f64) -> [f64; 2] {
    if angle_rad.abs() < 1e-9 {
        return p;
    }
    let dx = p[0] - center[0];
    let dy = p[1] - center[1];
    let (s, c) = angle_rad.sin_cos();
    [center[0] + dx * c - dy * s, center[1] + dx * s + dy * c]
}

pub fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
}

pub fn point_to_segment_dist(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let len_sq = abx * abx + aby * aby;
    if len_sq < 1e-12 {
        return dist(p, a);
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len_sq).clamp(0.0, 1.0);
    dist(p, [a[0] + t * abx, a[1] + t * aby])
}

/// Ramer-Douglas-Peucker polyline simplification for smooth, compact freedraw strokes.
pub fn rdp_simplify(points: &[[f64; 2]], epsilon: f64) -> Vec<[f64; 2]> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let first = points[0];
    let last = points[points.len() - 1];
    let mut max_d = 0.0;
    let mut idx = 0;
    for (i, &p) in points.iter().enumerate().skip(1).take(points.len() - 2) {
        let d = point_to_segment_dist(p, first, last);
        if d > max_d {
            max_d = d;
            idx = i;
        }
    }
    if max_d > epsilon {
        let mut left = rdp_simplify(&points[..=idx], epsilon);
        let right = rdp_simplify(&points[idx..], epsilon);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![first, last]
    }
}

/// Computes facing anchor points between two axis-aligned rectangles.
pub fn nearest_rect_anchors(
    src: (f64, f64, f64, f64),
    dst: (f64, f64, f64, f64),
) -> ([f64; 2], [f64; 2]) {
    let (sx, sy, sw, sh) = src;
    let (dx, dy, dw, dh) = dst;
    let scx = sx + sw * 0.5;
    let scy = sy + sh * 0.5;
    let dcx = dx + dw * 0.5;
    let dcy = dy + dh * 0.5;
    let vx = dcx - scx;
    let vy = dcy - scy;
    if vx.abs() > vy.abs() {
        if vx >= 0.0 {
            ([sx + sw, scy], [dx, dcy])
        } else {
            ([sx, scy], [dx + dw, dcy])
        }
    } else if vy >= 0.0 {
        ([scx, sy + sh], [dcx, dy])
    } else {
        ([scx, sy], [dcx, dy + dh])
    }
}

/// Projects a point onto the perimeter of a rectangle (clamped to nearest edge).
pub fn nearest_point_on_rect(p: [f64; 2], x: f64, y: f64, w: f64, h: f64) -> [f64; 2] {
    let cx = p[0].clamp(x, x + w);
    let cy = p[1].clamp(y, y + h);
    let dl = (p[0] - x).abs();
    let dr = (p[0] - (x + w)).abs();
    let dt = (p[1] - y).abs();
    let db = (p[1] - (y + h)).abs();
    let m = dl.min(dr).min(dt).min(db);
    if (m - dl).abs() < 1e-9 {
        [x, cy]
    } else if (m - dr).abs() < 1e-9 {
        [x + w, cy]
    } else if (m - dt).abs() < 1e-9 {
        [cx, y]
    } else {
        [cx, y + h]
    }
}

/// Approximate width for multilingual UTF-8 labels (Latin ~0.58em, Indic/CJK ~0.88em).
pub fn estimate_text_width(text: &str, font_size: f64) -> f64 {
    let mut max_line = 0.0_f64;
    for line in text.split('\n') {
        let mut w = 0.0_f64;
        for ch in line.chars() {
            let factor = if ch.is_ascii() {
                if ch == ' ' || ch == 'i' || ch == 'l' || ch == '.' || ch == ',' {
                    0.34
                } else if ch.is_ascii_uppercase() || ch == 'm' || ch == 'w' {
                    0.68
                } else {
                    0.56
                }
            } else {
                0.85
            };
            w += font_size * factor;
        }
        max_line = max_line.max(w);
    }
    max_line.max(font_size * 1.2)
}

pub fn estimate_text_height(text: &str, font_size: f64, line_height: f64) -> f64 {
    let lines = text.split('\n').count().max(1) as f64;
    lines * font_size * line_height
}
