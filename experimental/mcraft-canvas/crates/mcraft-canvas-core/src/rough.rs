use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Deterministic seeded PRNG (Mulberry32) so hand-drawn wobble never shimmers.
#[derive(Debug, Clone)]
pub struct Mulberry32 {
    state: u32,
}

impl Mulberry32 {
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    pub fn next_f64(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6D2B_79F5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        let val = t ^ (t >> 14);
        (val as f64) / (u32::MAX as f64 + 1.0)
    }

    pub fn signed(&mut self, max_abs: f64) -> f64 {
        (self.next_f64() * 2.0 - 1.0) * max_abs
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum PathSeg {
    M { x: f64, y: f64 },
    L { x: f64, y: f64 },
    Q { cx: f64, cy: f64, x: f64, y: f64 },
    C {
        cx1: f64,
        cy1: f64,
        cx2: f64,
        cy2: f64,
        x: f64,
        y: f64,
    },
    Z,
}

fn push_rough_segment(
    out: &mut Vec<PathSeg>,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    roughness: f64,
    rng: &mut Mulberry32,
    bow_factor: f64,
) {
    if roughness <= 0.01 {
        out.push(PathSeg::M { x: x1, y: y1 });
        out.push(PathSeg::L { x: x2, y: y2 });
        return;
    }
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len = (dx * dx + dy * dy).sqrt();
    let max_offset = (roughness * len.min(200.0) * 0.015).min(6.0);
    let nx = if len > 1e-6 { -dy / len } else { 0.0 };
    let ny = if len > 1e-6 { dx / len } else { 0.0 };

    let sx = x1 + rng.signed(max_offset * 0.5);
    let sy = y1 + rng.signed(max_offset * 0.5);
    let ex = x2 + rng.signed(max_offset * 0.5);
    let ey = y2 + rng.signed(max_offset * 0.5);
    let bow = rng.signed(max_offset * bow_factor);

    let cx1 = sx + dx * 0.33 + nx * bow + rng.signed(max_offset * 0.45);
    let cy1 = sy + dy * 0.33 + ny * bow + rng.signed(max_offset * 0.45);
    let cx2 = sx + dx * 0.66 + nx * bow + rng.signed(max_offset * 0.45);
    let cy2 = sy + dy * 0.66 + ny * bow + rng.signed(max_offset * 0.45);

    out.push(PathSeg::M { x: sx, y: sy });
    out.push(PathSeg::C {
        cx1,
        cy1,
        cx2,
        cy2,
        x: ex,
        y: ey,
    });
}

pub fn rough_line(x1: f64, y1: f64, x2: f64, y2: f64, roughness: f64, seed: u32) -> Vec<PathSeg> {
    let mut rng = Mulberry32::new(seed);
    let mut out = Vec::with_capacity(4);
    push_rough_segment(&mut out, x1, y1, x2, y2, roughness, &mut rng, 0.9);
    if roughness > 0.01 {
        push_rough_segment(&mut out, x1, y1, x2, y2, roughness * 0.85, &mut rng, 0.6);
    }
    out
}

pub fn solid_rect_path(x: f64, y: f64, w: f64, h: f64, r: f64) -> Vec<PathSeg> {
    let r = r.max(0.0).min(w.abs() * 0.5).min(h.abs() * 0.5);
    if r <= 0.1 {
        return vec![
            PathSeg::M { x, y },
            PathSeg::L { x: x + w, y },
            PathSeg::L { x: x + w, y: y + h },
            PathSeg::L { x, y: y + h },
            PathSeg::Z,
        ];
    }
    vec![
        PathSeg::M { x: x + r, y },
        PathSeg::L { x: x + w - r, y },
        PathSeg::Q { cx: x + w, cy: y, x: x + w, y: y + r },
        PathSeg::L { x: x + w, y: y + h - r },
        PathSeg::Q { cx: x + w, cy: y + h, x: x + w - r, y: y + h },
        PathSeg::L { x: x + r, y: y + h },
        PathSeg::Q { cx: x, cy: y + h, x, y: y + h - r },
        PathSeg::L { x, y: y + r },
        PathSeg::Q { cx: x, cy: y, x: x + r, y },
        PathSeg::Z,
    ]
}

pub fn rough_rectangle(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    roundness: f64,
    roughness: f64,
    seed: u32,
) -> Vec<PathSeg> {
    if roughness <= 0.01 || roundness > 0.1 {
        if roughness <= 0.01 {
            return solid_rect_path(x, y, w, h, roundness);
        }
        let mut rng = Mulberry32::new(seed);
        let r = roundness.max(0.0).min(w.abs() * 0.5).min(h.abs() * 0.5);
        let mut out = solid_rect_path(x, y, w, h, r);
        // Add subtle hand-drawn straight segments along edges for organic feel
        let pad = r * 0.6;
        push_rough_segment(&mut out, x + pad, y, x + w - pad, y, roughness * 0.5, &mut rng, 0.5);
        push_rough_segment(&mut out, x + pad, y + h, x + w - pad, y + h, roughness * 0.5, &mut rng, 0.5);
        return out;
    }
    let mut out = Vec::with_capacity(16);
    let mut rng = Mulberry32::new(seed);
    let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    let passes = 2;
    for p in 0..passes {
        let factor = if p == 0 { 1.0 } else { 0.8 };
        for i in 0..4 {
            let a = corners[i];
            let b = corners[(i + 1) % 4];
            push_rough_segment(
                &mut out,
                a[0],
                a[1],
                b[0],
                b[1],
                roughness * factor,
                &mut rng,
                0.7,
            );
        }
    }
    out
}

pub fn solid_ellipse_path(cx: f64, cy: f64, rx: f64, ry: f64) -> Vec<PathSeg> {
    let k = 0.552_284_749_8;
    let kx = rx * k;
    let ky = ry * k;
    vec![
        PathSeg::M { x: cx, y: cy - ry },
        PathSeg::C { cx1: cx + kx, cy1: cy - ry, cx2: cx + rx, cy2: cy - ky, x: cx + rx, y: cy },
        PathSeg::C { cx1: cx + rx, cy1: cy + ky, cx2: cx + kx, cy2: cy + ry, x: cx, y: cy + ry },
        PathSeg::C { cx1: cx - kx, cy1: cy + ry, cx2: cx - rx, cy2: cy + ky, x: cx - rx, y: cy },
        PathSeg::C { cx1: cx - rx, cy1: cy - ky, cx2: cx - kx, cy2: cy - ry, x: cx, y: cy - ry },
        PathSeg::Z,
    ]
}

pub fn rough_ellipse(cx: f64, cy: f64, rx: f64, ry: f64, roughness: f64, seed: u32) -> Vec<PathSeg> {
    if roughness <= 0.01 {
        return solid_ellipse_path(cx, cy, rx, ry);
    }
    let mut rng = Mulberry32::new(seed);
    let mut out = Vec::new();
    let segs = 16;
    let max_jitter = (roughness * rx.max(ry).min(200.0) * 0.025).min(5.0);
    for _pass in 0..2 {
        let mut pts = Vec::with_capacity(segs + 1);
        for i in 0..=segs {
            let theta = (i as f64 / segs as f64) * 2.0 * PI;
            let px = cx + rx * theta.cos() + rng.signed(max_jitter);
            let py = cy + ry * theta.sin() + rng.signed(max_jitter);
            pts.push([px, py]);
        }
        out.push(PathSeg::M { x: pts[0][0], y: pts[0][1] });
        for i in 1..pts.len() {
            let prev = pts[i - 1];
            let cur = pts[i];
            let mx = (prev[0] + cur[0]) * 0.5;
            let my = (prev[1] + cur[1]) * 0.5;
            out.push(PathSeg::Q { cx: prev[0], cy: prev[1], x: mx, y: my });
        }
        if let Some(last) = pts.last() {
            out.push(PathSeg::L { x: last[0], y: last[1] });
        }
    }
    out
}

pub fn rough_polygon(points: &[[f64; 2]], roughness: f64, seed: u32) -> Vec<PathSeg> {
    if points.len() < 2 {
        return Vec::new();
    }
    if roughness <= 0.01 {
        let mut out = Vec::with_capacity(points.len() + 2);
        out.push(PathSeg::M { x: points[0][0], y: points[0][1] });
        for p in &points[1..] {
            out.push(PathSeg::L { x: p[0], y: p[1] });
        }
        out.push(PathSeg::Z);
        return out;
    }
    let mut rng = Mulberry32::new(seed);
    let mut out = Vec::new();
    for pass in 0..2 {
        let r = if pass == 0 { roughness } else { roughness * 0.8 };
        for i in 0..points.len() {
            let a = points[i];
            let b = points[(i + 1) % points.len()];
            push_rough_segment(&mut out, a[0], a[1], b[0], b[1], r, &mut rng, 0.7);
        }
    }
    out
}

/// Scanline polygon clipper generating diagonal hachure or cross-hatch fill strokes.
pub fn rough_hachure_fill(
    polygon: &[[f64; 2]],
    angle_deg: f64,
    gap: f64,
    roughness: f64,
    seed: u32,
) -> Vec<PathSeg> {
    if polygon.len() < 3 || gap <= 1.0 {
        return Vec::new();
    }
    let rad = angle_deg.to_radians();
    let (s, c) = rad.sin_cos();
    let rot: Vec<[f64; 2]> = polygon
        .iter()
        .map(|p| [p[0] * c + p[1] * s, -p[0] * s + p[1] * c])
        .collect();
    let min_y = rot.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
    let max_y = rot.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max);

    let mut rng = Mulberry32::new(seed);
    let mut out = Vec::new();
    let mut y = min_y + gap * 0.5;
    while y < max_y {
        let mut xs = Vec::new();
        for i in 0..rot.len() {
            let a = rot[i];
            let b = rot[(i + 1) % rot.len()];
            if (a[1] <= y && b[1] > y) || (b[1] <= y && a[1] > y) {
                let t = (y - a[1]) / (b[1] - a[1]);
                xs.push(a[0] + t * (b[0] - a[0]));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in xs.chunks_exact(2) {
            let ax = pair[0] * c - y * s;
            let ay = pair[0] * s + y * c;
            let bx = pair[1] * c - y * s;
            let by = pair[1] * s + y * c;
            push_rough_segment(&mut out, ax, ay, bx, by, roughness * 0.7, &mut rng, 0.4);
        }
        y += gap;
    }
    out
}

pub fn build_polyline_smooth(origin_x: f64, origin_y: f64, pts: &[[f64; 2]]) -> Vec<PathSeg> {
    if pts.is_empty() {
        return Vec::new();
    }
    if pts.len() == 1 {
        let x = origin_x + pts[0][0];
        let y = origin_y + pts[0][1];
        return vec![PathSeg::M { x, y }, PathSeg::L { x: x + 0.5, y: y + 0.5 }];
    }
    let mut out = Vec::with_capacity(pts.len() + 2);
    out.push(PathSeg::M {
        x: origin_x + pts[0][0],
        y: origin_y + pts[0][1],
    });
    if pts.len() == 2 {
        out.push(PathSeg::L {
            x: origin_x + pts[1][0],
            y: origin_y + pts[1][1],
        });
        return out;
    }
    for i in 1..pts.len() - 1 {
        let cx = origin_x + pts[i][0];
        let cy = origin_y + pts[i][1];
        let nx = origin_x + (pts[i][0] + pts[i + 1][0]) * 0.5;
        let ny = origin_y + (pts[i][1] + pts[i + 1][1]) * 0.5;
        out.push(PathSeg::Q { cx, cy, x: nx, y: ny });
    }
    let last = pts[pts.len() - 1];
    out.push(PathSeg::L {
        x: origin_x + last[0],
        y: origin_y + last[1],
    });
    out
}

pub fn build_arrowhead(
    tip: [f64; 2],
    from: [f64; 2],
    kind: &str,
    size: f64,
) -> Vec<PathSeg> {
    let dx = tip[0] - from[0];
    let dy = tip[1] - from[1];
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-6 {
        return Vec::new();
    }
    let angle = dy.atan2(dx);
    let spread = 0.45_f64;
    let p1 = [
        tip[0] - size * (angle - spread).cos(),
        tip[1] - size * (angle - spread).sin(),
    ];
    let p2 = [
        tip[0] - size * (angle + spread).cos(),
        tip[1] - size * (angle + spread).sin(),
    ];
    match kind {
        "triangle" | "triangle_outline" => vec![
            PathSeg::M { x: tip[0], y: tip[1] },
            PathSeg::L { x: p1[0], y: p1[1] },
            PathSeg::L { x: p2[0], y: p2[1] },
            PathSeg::Z,
        ],
        "bar" => {
            let perp = angle + PI * 0.5;
            let h = size * 0.6;
            vec![
                PathSeg::M { x: tip[0] + h * perp.cos(), y: tip[1] + h * perp.sin() },
                PathSeg::L { x: tip[0] - h * perp.cos(), y: tip[1] - h * perp.sin() },
            ]
        }
        "dot" | "circle" | "circle_outline" => solid_ellipse_path(tip[0], tip[1], size * 0.35, size * 0.35),
        _ => vec![
            PathSeg::M { x: p1[0], y: p1[1] },
            PathSeg::L { x: tip[0], y: tip[1] },
            PathSeg::L { x: p2[0], y: p2[1] },
        ],
    }
}
