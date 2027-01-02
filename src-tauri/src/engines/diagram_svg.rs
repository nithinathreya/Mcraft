//! Unified Question Diagram SVG Compiler & Sanitizer (Offline-First, Zero External Calls).
//! Handles:
//! - Sanitizing Excalidraw `question_svg` / `solution_svg` and raw inline SVGs (stripping `<script>`,
//!   `<foreignObject>`, `on*` event handlers, `javascript:` URIs, and external `http(s)://` `<image>` links).
//! - Print-mode monochrome stroke normalization for black-and-white school photocopiers.
//! - Deterministic `GeometryDrawingSpec` SVG compilation (segments, ticks, parallel chevrons,
//!   polygons, circles, right-angle squares, angle arcs, Cartesian axes, curves, `answer_only` gating).
//! - Deterministic `BiologyDiagramSpec` SVG compilation (built-in clean MIT/CC0 vector base templates,
//!   localized `label_i18n` callout pins, leader lines, and exam-mode blank pins).

use crate::domain::test_exam::{
    BiologyDiagramSpec, GeometryDrawingSpec, GeometryPrimitive, QuestionDiagram,
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SanitizedDiagramSvgs {
    pub question_svg: String,
    pub solution_svg: Option<String>,
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn re_script_block() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)<script\b[^>]*>.*?</script\s*>").unwrap())
}

fn re_foreign_object_block() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)<foreignObject\b[^>]*>.*?</foreignObject\s*>").unwrap())
}

fn re_foreign_object_self() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)<foreignObject\b[^>]*/\s*>").unwrap())
}

fn re_iframe_embed_block() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?is)<(iframe|object|embed|audio|video)\b[^>]*>.*?</(iframe|object|embed|audio|video)\s*>").unwrap()
    })
}

fn re_event_handler() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?is)\s+on[a-z]+\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)"#).unwrap()
    })
}

fn re_js_uri() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?is)(xlink:href|href|src)\s*=\s*("(?:\s*javascript:[^"]*)"|'(?:\s*javascript:[^']*)')"#).unwrap()
    })
}

fn re_external_image_href() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?is)<image\b[^>]*(?:xlink:href|href)\s*=\s*(?:"\s*https?://[^"]*"|'\s*https?://[^']*')[^>]*(?:/\s*>|>.*?</image\s*>)"#).unwrap()
    })
}

fn re_external_href_attr() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?is)\s+(?:xlink:href|href)\s*=\s*(?:"\s*https?://[^"]*"|'\s*https?://[^']*')"#).unwrap()
    })
}

fn re_css_url_external() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"(?is)url\(\s*['"]?\s*https?://[^)'"]*['"]?\s*\)"#).unwrap())
}

fn re_hex_stroke() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r##"(?i)(stroke\s*[:=]\s*["']?)#([0-9a-f]{3}|[0-9a-f]{6})"##).unwrap())
}

fn re_hex_fill() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r##"(?i)(fill\s*[:=]\s*["']?)#([0-9a-f]{3}|[0-9a-f]{6})"##).unwrap())
}

/// Strictly sanitizes inline SVG markup (from Excalidraw `exportToSvg` or raw SVG uploads).
/// Keeps valid vector geometry, text, markers, defs, and inline `data:image/` raster underlays
/// while stripping scripts, foreignObject, event handlers, javascript: URIs, and remote URLs.
pub fn sanitize_svg_markup(raw: &str) -> String {
    let mut s = raw.to_string();
    s = re_script_block().replace_all(&s, "").into_owned();
    s = re_foreign_object_block().replace_all(&s, "").into_owned();
    s = re_foreign_object_self().replace_all(&s, "").into_owned();
    s = re_iframe_embed_block().replace_all(&s, "").into_owned();
    s = re_external_image_href().replace_all(&s, "").into_owned();
    s = re_event_handler().replace_all(&s, "").into_owned();
    s = re_js_uri().replace_all(&s, "").into_owned();
    s = re_external_href_attr().replace_all(&s, "").into_owned();
    s = re_css_url_external().replace_all(&s, "none").into_owned();
    // Neutralize any stray unclosed `<script` tag just in case
    if s.to_ascii_lowercase().contains("<script") {
        s = s.replace('<', "&lt;");
    }
    s.trim().to_string()
}

pub fn sanitize_excalidraw_svgs(
    question_svg: &str,
    solution_svg: Option<&str>,
) -> SanitizedDiagramSvgs {
    SanitizedDiagramSvgs {
        question_svg: sanitize_svg_markup(question_svg),
        solution_svg: solution_svg
            .map(sanitize_svg_markup)
            .filter(|s| !s.is_empty()),
    }
}

/// Converts colored strokes to crisp black and saturated fills to soft neutral grays
/// so diagrams photocopy cleanly on monochrome school printers.
pub fn normalize_svg_for_print(svg: &str) -> String {
    let out = re_hex_stroke()
        .replace_all(svg, |caps: &regex::Captures| {
            let prefix = &caps[1];
            let hex = caps[2].to_ascii_lowercase();
            if hex == "fff" || hex == "ffffff" {
                format!("{prefix}#ffffff")
            } else {
                format!("{prefix}#111827")
            }
        })
        .into_owned();
    re_hex_fill()
        .replace_all(&out, |caps: &regex::Captures| {
            let prefix = &caps[1];
            let hex = caps[2].to_ascii_lowercase();
            if hex == "fff" || hex == "ffffff" || hex == "none" {
                format!("{prefix}#{hex}")
            } else if hex == "000" || hex == "000000" || hex == "111827" || hex == "1e293b" || hex == "0f172a" {
                format!("{prefix}#111827")
            } else {
                format!("{prefix}#f1f5f9")
            }
        })
        .into_owned()
}

/// Built-in MIT/CC0 clean vector biology templates (no embedded text so pins localize cleanly).
pub fn biology_template_svg(template_id: &str) -> Option<&'static str> {
    match template_id {
        "bio_stomata_open_closed" => Some(
            r##"<g stroke="#1e293b" stroke-width="2" fill="none">
  <rect x="65" y="26" width="230" height="168" rx="40" fill="#f0fdf4" stroke="#15803d"/>
  <path d="M105,110 C105,58 175,46 178,110 C175,174 105,162 105,110 Z" fill="#86efac" stroke="#166534"/>
  <path d="M255,110 C255,58 185,46 182,110 C185,174 255,162 255,110 Z" fill="#86efac" stroke="#166534"/>
  <ellipse cx="180" cy="110" rx="16" ry="44" fill="#ffffff" stroke="#14532d" stroke-width="2.2"/>
  <circle cx="142" cy="84" r="6" fill="#15803d"/>
  <circle cx="146" cy="134" r="6" fill="#15803d"/>
  <circle cx="130" cy="110" r="6" fill="#15803d"/>
  <circle cx="218" cy="84" r="6" fill="#15803d"/>
  <circle cx="214" cy="134" r="6" fill="#15803d"/>
  <circle cx="230" cy="110" r="6" fill="#15803d"/>
</g>"##,
        ),
        "bio_plant_cell" => Some(
            r##"<g stroke="#166534" stroke-width="2" fill="none">
  <rect x="68" y="28" width="224" height="164" rx="18" fill="#dcfce7" stroke="#166534" stroke-width="4"/>
  <rect x="78" y="38" width="204" height="144" rx="12" fill="#f0fdf4" stroke="#22c55e" stroke-width="1.5"/>
  <path d="M128,62 C160,48 232,56 244,98 C252,136 226,162 174,160 C128,158 106,120 128,62 Z" fill="#bae6fd" stroke="#0284c7" stroke-width="2"/>
  <circle cx="106" cy="112" r="21" fill="#fde68a" stroke="#b45309" stroke-width="2"/>
  <circle cx="106" cy="112" r="7" fill="#b45309"/>
  <ellipse cx="226" cy="60" rx="16" ry="9" fill="#4ade80" stroke="#15803d"/>
  <ellipse cx="256" cy="138" rx="15" ry="9" fill="#4ade80" stroke="#15803d"/>
  <ellipse cx="110" cy="160" rx="14" ry="8" fill="#fca5a5" stroke="#b91c1c"/>
</g>"##,
        ),
        "bio_animal_cell" => Some(
            r##"<g stroke="#1e293b" stroke-width="2" fill="none">
  <path d="M90,110 C82,58 134,26 190,32 C248,38 286,78 272,126 C258,176 198,196 144,184 C100,174 96,150 90,110 Z" fill="#fef9c3" stroke="#ca8a04" stroke-width="2.5"/>
  <circle cx="176" cy="108" r="30" fill="#fde68a" stroke="#b45309"/>
  <circle cx="176" cy="108" r="10" fill="#92400e"/>
  <ellipse cx="128" cy="76" rx="16" ry="8" fill="#fca5a5" stroke="#b91c1c"/>
  <ellipse cx="232" cy="138" rx="17" ry="8" fill="#fca5a5" stroke="#b91c1c"/>
  <path d="M132,148 C146,142 158,158 176,152" stroke="#0369a1" stroke-width="2.5"/>
  <path d="M138,158 C152,152 164,168 182,162" stroke="#0369a1" stroke-width="2.5"/>
</g>"##,
        ),
        "bio_mitochondria" => Some(
            r##"<g stroke="#991b1b" stroke-width="2" fill="none">
  <rect x="64" y="54" width="232" height="112" rx="56" fill="#fee2e2" stroke="#991b1b" stroke-width="3"/>
  <path d="M96,110 C96,76 122,74 128,104 C132,126 144,126 148,100 C152,72 174,72 178,104 C182,128 194,128 198,100 C202,72 224,72 228,104 C232,130 262,132 262,110 C262,144 234,148 220,132 C210,120 202,146 184,144 C166,142 164,120 154,132 C142,146 122,148 112,130 C102,116 96,134 96,110 Z" fill="#fef2f2" stroke="#dc2626" stroke-width="2"/>
  <circle cx="144" cy="96" r="3" fill="#7f1d1d"/>
  <circle cx="206" cy="116" r="3" fill="#7f1d1d"/>
</g>"##,
        ),
        "bio_flower_ls" => Some(
            r##"<g stroke="#1e293b" stroke-width="2" fill="none">
  <path d="M180,196 L180,152" stroke="#15803d" stroke-width="5"/>
  <path d="M180,162 C146,166 124,152 116,136 C138,140 160,144 180,152 Z" fill="#86efac" stroke="#15803d"/>
  <path d="M180,162 C214,166 236,152 244,136 C222,140 200,144 180,152 Z" fill="#86efac" stroke="#15803d"/>
  <path d="M164,148 C118,128 96,80 120,42 C142,56 156,96 168,136 Z" fill="#fbcfe8" stroke="#be185d"/>
  <path d="M196,148 C242,128 264,80 240,42 C218,56 204,96 192,136 Z" fill="#fbcfe8" stroke="#be185d"/>
  <ellipse cx="180" cy="134" rx="22" ry="20" fill="#fef08a" stroke="#ca8a04"/>
  <ellipse cx="180" cy="136" rx="10" ry="12" fill="#fde047" stroke="#a16207"/>
  <path d="M174,115 L174,64 C168,58 172,48 180,48 C188,48 192,58 186,64 L186,115" fill="#fef9c3" stroke="#ca8a04"/>
  <line x1="160" y1="126" x2="146" y2="74" stroke="#92400e" stroke-width="2"/>
  <ellipse cx="144" cy="70" rx="8" ry="5" fill="#f59e0b" stroke="#92400e"/>
  <line x1="200" y1="126" x2="214" y2="74" stroke="#92400e" stroke-width="2"/>
  <ellipse cx="216" cy="70" rx="8" ry="5" fill="#f59e0b" stroke="#92400e"/>
</g>"##,
        ),
        "bio_human_heart" => Some(
            r##"<g stroke="#1e293b" stroke-width="2" fill="none">
  <path d="M180,186 C126,158 102,116 118,74 C132,46 164,46 180,68 C196,46 228,46 242,74 C258,116 234,158 180,186 Z" fill="#fee2e2" stroke="#991b1b" stroke-width="2.5"/>
  <line x1="180" y1="68" x2="180" y2="182" stroke="#7f1d1d" stroke-width="3"/>
  <line x1="115" y1="108" x2="245" y2="108" stroke="#7f1d1d" stroke-width="2"/>
  <path d="M118,86 C128,74 148,74 176,84 L176,106 L118,106 Z" fill="#bfdbfe" stroke="#1d4ed8"/>
  <path d="M118,110 L176,110 L176,176 C140,156 122,134 118,110 Z" fill="#93c5fd" stroke="#1d4ed8"/>
  <path d="M242,86 C232,74 212,74 184,84 L184,106 L242,106 Z" fill="#fecaca" stroke="#b91c1c"/>
  <path d="M242,110 L184,110 L184,176 C220,156 238,134 242,110 Z" fill="#fca5a5" stroke="#b91c1c"/>
  <path d="M150,58 L150,24 M192,58 L192,20 C208,20 218,30 218,46" stroke="#b91c1c" stroke-width="5"/>
</g>"##,
        ),
        "bio_nephron" => Some(
            r##"<g stroke="#1e293b" stroke-width="2" fill="none">
  <path d="M98,64 C70,64 68,112 98,112" stroke="#0284c7" stroke-width="5" fill="#e0f2fe"/>
  <circle cx="96" cy="88" r="14" fill="#fca5a5" stroke="#b91c1c"/>
  <path d="M98,112 C126,112 126,76 154,76 C174,76 174,106 174,174 C174,196 208,196 208,174 C208,120 212,76 236,76 L266,76" stroke="#0369a1" stroke-width="5"/>
  <line x1="266" y1="32" x2="266" y2="196" stroke="#b45309" stroke-width="7"/>
</g>"##,
        ),
        "bio_reflex_arc" => Some(
            r##"<g stroke="#1e293b" stroke-width="2" fill="none">
  <rect x="64" y="88" width="52" height="44" rx="8" fill="#fef3c7" stroke="#b45309"/>
  <ellipse cx="184" cy="110" rx="44" ry="62" fill="#e2e8f0" stroke="#475569"/>
  <path d="M162,74 L184,102 L206,74 M162,146 L184,118 L206,146" stroke="#64748b" stroke-width="6"/>
  <rect x="256" y="88" width="54" height="44" rx="8" fill="#fee2e2" stroke="#b91c1c"/>
  <path d="M116,98 L164,86" stroke="#0284c7" stroke-width="3"/>
  <path d="M166,134 L256,118" stroke="#15803d" stroke-width="3"/>
</g>"##,
        ),
        "bio_transcription_unit" => Some(
            r##"<g stroke="#1e293b" stroke-width="2" fill="none">
  <line x1="48" y1="88" x2="312" y2="88" stroke="#0369a1" stroke-width="4"/>
  <line x1="48" y1="128" x2="312" y2="128" stroke="#b91c1c" stroke-width="4"/>
  <rect x="74" y="76" width="56" height="64" rx="6" fill="#fef3c7" fill-opacity="0.7" stroke="#d97706"/>
  <rect x="130" y="76" width="108" height="64" rx="6" fill="#dcfce7" fill-opacity="0.7" stroke="#15803d"/>
  <rect x="238" y="76" width="52" height="64" rx="6" fill="#fee2e2" fill-opacity="0.7" stroke="#dc2626"/>
</g>"##,
        ),
        _ => None,
    }
}

fn compile_geometry_svg(spec: &GeometryDrawingSpec, mode: &str) -> String {
    let [vx, vy, vw, vh] = spec.view_box;
    let is_solution = mode == "solution";
    let is_print = mode == "print";
    let stroke_main = "#111827";
    let stroke_ans = if is_print { "#111827" } else { "#059669" };

    let mut point_map: HashMap<&str, (f64, f64)> = HashMap::new();
    for pt in &spec.points {
        point_map.insert(pt.id.as_str(), (pt.x, pt.y));
    }

    let mut body = String::new();
    body.push_str(&format!(
        r##"<rect x="{vx}" y="{vy}" width="{vw}" height="{vh}" fill="#ffffff"/>"##
    ));

    if spec.show_grid.unwrap_or(false) {
        let step = 20.0_f64;
        let mut gx = (vx / step).floor() * step;
        while gx <= vx + vw {
            body.push_str(&format!(
                r##"<line x1="{gx}" y1="{vy}" x2="{gx}" y2="{}" stroke="#e2e8f0" stroke-width="0.7"/>"##,
                vy + vh
            ));
            gx += step;
        }
        let mut gy = (vy / step).floor() * step;
        while gy <= vy + vh {
            body.push_str(&format!(
                r##"<line x1="{vx}" y1="{gy}" x2="{}" y2="{gy}" stroke="#e2e8f0" stroke-width="0.7"/>"##,
                vx + vw
            ));
            gy += step;
        }
    }

    for prim in &spec.primitives {
        match prim {
            GeometryPrimitive::Axes {
                origin,
                x_range,
                y_range,
                x_label,
                y_label,
            } => {
                let [ox, oy] = *origin;
                let x1 = ox + x_range[0];
                let x2 = ox + x_range[1];
                let y1 = oy - y_range[0];
                let y2 = oy - y_range[1];
                body.push_str(&format!(
                    r##"<line x1="{x1}" y1="{oy}" x2="{x2}" y2="{oy}" stroke="{stroke_main}" stroke-width="1.6"/>
<line x1="{ox}" y1="{y1}" x2="{ox}" y2="{y2}" stroke="{stroke_main}" stroke-width="1.6"/>"##
                ));
                if let Some(xl) = x_label {
                    body.push_str(&format!(
                        r##"<text x="{}" y="{}" font-size="12" font-weight="600" fill="{stroke_main}">{}</text>"##,
                        x2 + 6.0,
                        oy + 4.0,
                        xml_escape(xl)
                    ));
                }
                if let Some(yl) = y_label {
                    body.push_str(&format!(
                        r##"<text x="{}" y="{}" font-size="12" font-weight="600" fill="{stroke_main}">{}</text>"##,
                        ox - 4.0,
                        y2 - 6.0,
                        xml_escape(yl)
                    ));
                }
            }
            GeometryPrimitive::Polygon {
                vertices,
                fill,
                stroke,
            } => {
                let pts: Vec<String> = vertices
                    .iter()
                    .filter_map(|id| point_map.get(id.as_str()).map(|(x, y)| format!("{x},{y}")))
                    .collect();
                if pts.len() >= 3 {
                    let f = if is_print {
                        "#f1f5f9"
                    } else {
                        fill.as_deref().unwrap_or("#f8fafc")
                    };
                    let s = stroke.as_deref().unwrap_or(stroke_main);
                    body.push_str(&format!(
                        r##"<polygon points="{}" fill="{f}" stroke="{s}" stroke-width="1.8"/>"##,
                        pts.join(" ")
                    ));
                }
            }
            GeometryPrimitive::Circle {
                center,
                radius,
                label,
                style,
            } => {
                if let Some(&(cx, cy)) = point_map.get(center.as_str()) {
                    let dash = if style.as_deref() == Some("dashed") {
                        r#" stroke-dasharray="5,4""#
                    } else {
                        ""
                    };
                    body.push_str(&format!(
                        r##"<circle cx="{cx}" cy="{cy}" r="{radius}" fill="none" stroke="{stroke_main}" stroke-width="1.8"{dash}/>"##
                    ));
                    if let Some(lbl) = label {
                        body.push_str(&format!(
                            r##"<text x="{}" y="{}" font-size="12" fill="{stroke_main}">{}</text>"##,
                            cx + 6.0,
                            cy - radius - 4.0,
                            xml_escape(lbl)
                        ));
                    }
                }
            }
            GeometryPrimitive::Curve {
                points,
                label,
                style,
            } => {
                if points.len() >= 2 {
                    let d: Vec<String> = points
                        .iter()
                        .enumerate()
                        .map(|(i, [x, y])| {
                            if i == 0 {
                                format!("M{x},{y}")
                            } else {
                                format!("L{x},{y}")
                            }
                        })
                        .collect();
                    let dash = if style.as_deref() == Some("dashed") {
                        r#" stroke-dasharray="5,4""#
                    } else {
                        ""
                    };
                    body.push_str(&format!(
                        r##"<path d="{}" fill="none" stroke="{stroke_main}" stroke-width="1.8"{dash}/>"##,
                        d.join(" ")
                    ));
                    if let Some(lbl) = label {
                        let [lx, ly] = points[points.len() - 1];
                        body.push_str(&format!(
                            r##"<text x="{}" y="{}" font-size="11" fill="{stroke_main}">{}</text>"##,
                            lx + 5.0,
                            ly,
                            xml_escape(lbl)
                        ));
                    }
                }
            }
            GeometryPrimitive::Segment {
                from,
                to,
                style,
                ticks,
                parallel_arrows,
                label,
                answer_only,
            } => {
                let is_ans = answer_only.unwrap_or(false);
                if is_ans && !is_solution {
                    continue;
                }
                if let (Some(&(x1, y1)), Some(&(x2, y2))) =
                    (point_map.get(from.as_str()), point_map.get(to.as_str()))
                {
                    let color = if is_ans { stroke_ans } else { stroke_main };
                    let dash = if style.as_deref() == Some("dashed") || is_ans {
                        r#" stroke-dasharray="5,4""#
                    } else {
                        ""
                    };
                    body.push_str(&format!(
                        r##"<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{color}" stroke-width="2"{dash}/>"##
                    ));
                    let mx = (x1 + x2) / 2.0;
                    let my = (y1 + y2) / 2.0;
                    let dx = x2 - x1;
                    let dy = y2 - y1;
                    let len = (dx * dx + dy * dy).sqrt().max(1.0);
                    let nx = -dy / len;
                    let ny = dx / len;
                    let ux = dx / len;
                    let uy = dy / len;

                    if let Some(t) = ticks {
                        for k in 0..(*t).min(3) {
                            let shift = (k as f64 - ((*t).min(3) as f64 - 1.0) / 2.0) * 5.0;
                            let cx = mx + ux * shift;
                            let cy = my + uy * shift;
                            body.push_str(&format!(
                                r##"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{color}" stroke-width="1.6"/>"##,
                                cx - nx * 5.0,
                                cy - ny * 5.0,
                                cx + nx * 5.0,
                                cy + ny * 5.0
                            ));
                        }
                    }

                    if let Some(pa) = parallel_arrows {
                        for k in 0..(*pa).min(2) {
                            let shift = k as f64 * 6.0;
                            let cx = mx + ux * shift;
                            let cy = my + uy * shift;
                            body.push_str(&format!(
                                r##"<polyline points="{},{} {},{} {},{}" fill="none" stroke="{color}" stroke-width="1.6"/>"##,
                                cx - ux * 5.0 - nx * 4.5,
                                cy - uy * 5.0 - ny * 4.5,
                                cx + ux * 2.0,
                                cy + uy * 2.0,
                                cx - ux * 5.0 + nx * 4.5,
                                cy - uy * 5.0 + ny * 4.5
                            ));
                        }
                    }

                    if let Some(lbl) = label {
                        let offset = if is_ans { 18.0 } else { 12.0 };
                        let weight = if is_ans { "700" } else { "500" };
                        body.push_str(&format!(
                            r##"<text x="{}" y="{}" text-anchor="middle" font-size="12" font-weight="{weight}" fill="{color}">{}</text>"##,
                            mx + nx * offset,
                            my + ny * offset + 4.0,
                            xml_escape(lbl)
                        ));
                    }
                }
            }
            GeometryPrimitive::AngleArc {
                vertex,
                from,
                to,
                radius,
                right_angle,
                label,
                answer_only,
            } => {
                let is_ans = answer_only.unwrap_or(false);
                if is_ans && !is_solution {
                    continue;
                }
                if let (Some(&(vx0, vy0)), Some(&(fx, fy)), Some(&(tx, ty))) = (
                    point_map.get(vertex.as_str()),
                    point_map.get(from.as_str()),
                    point_map.get(to.as_str()),
                ) {
                    let r = radius.unwrap_or(16.0);
                    let color = if is_ans { stroke_ans } else { stroke_main };
                    let a1 = (fy - vy0).atan2(fx - vx0);
                    let a2 = (ty - vy0).atan2(tx - vx0);
                    let u1x = a1.cos();
                    let u1y = a1.sin();
                    let u2x = a2.cos();
                    let u2y = a2.sin();

                    if right_angle.unwrap_or(false) {
                        let s = r.min(14.0);
                        let p1x = vx0 + u1x * s;
                        let p1y = vy0 + u1y * s;
                        let p2x = vx0 + (u1x + u2x) * s;
                        let p2y = vy0 + (u1y + u2y) * s;
                        let p3x = vx0 + u2x * s;
                        let p3y = vy0 + u2y * s;
                        body.push_str(&format!(
                            r##"<polyline points="{p1x},{p1y} {p2x},{p2y} {p3x},{p3y}" fill="none" stroke="{color}" stroke-width="1.6"/>"##
                        ));
                    } else {
                        let sx = vx0 + u1x * r;
                        let sy = vy0 + u1y * r;
                        let ex = vx0 + u2x * r;
                        let ey = vy0 + u2y * r;
                        let mut diff = a2 - a1;
                        while diff <= -std::f64::consts::PI {
                            diff += 2.0 * std::f64::consts::PI;
                        }
                        while diff > std::f64::consts::PI {
                            diff -= 2.0 * std::f64::consts::PI;
                        }
                        let sweep = if diff >= 0.0 { 1 } else { 0 };
                        body.push_str(&format!(
                            r##"<path d="M{sx},{sy} A{r},{r} 0 0,{sweep} {ex},{ey}" fill="none" stroke="{color}" stroke-width="1.6"/>"##
                        ));
                        if let Some(lbl) = label {
                            let mid = a1 + diff / 2.0;
                            body.push_str(&format!(
                                r##"<text x="{}" y="{}" text-anchor="middle" font-size="11" font-weight="600" fill="{color}">{}</text>"##,
                                vx0 + mid.cos() * (r + 14.0),
                                vy0 + mid.sin() * (r + 14.0) + 4.0,
                                xml_escape(lbl)
                            ));
                        }
                    }
                }
            }
        }
    }

    for pt in &spec.points {
        if pt.show_dot.unwrap_or(true) {
            body.push_str(&format!(
                r##"<circle cx="{}" cy="{}" r="2.6" fill="{stroke_main}"/>"##,
                pt.x, pt.y
            ));
        }
        if let Some(ref lbl) = pt.label {
            let [ox, oy] = pt.label_offset.unwrap_or([-10.0, -6.0]);
            body.push_str(&format!(
                r##"<text x="{}" y="{}" font-size="13" font-weight="700" fill="{stroke_main}">{}</text>"##,
                pt.x + ox,
                pt.y + oy,
                xml_escape(lbl)
            ));
        }
    }

    let alt = xml_escape(&spec.alt_text);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vx} {vy} {vw} {vh}" role="img" aria-label="{alt}" font-family="Noto Sans, system-ui, sans-serif">{body}</svg>"##
    )
}

fn compile_biology_svg(spec: &BiologyDiagramSpec, mode: &str, lang_code: &str) -> String {
    let [vx, vy, vw, vh] = spec.view_box;
    let is_solution = mode == "solution";
    let is_print = mode == "print";
    let base_raw = spec
        .base_svg
        .as_deref()
        .map(sanitize_svg_markup)
        .or_else(|| {
            spec.template_id
                .as_deref()
                .and_then(biology_template_svg)
                .map(String::from)
        })
        .unwrap_or_default();
    let base = if is_print {
        normalize_svg_for_print(&base_raw)
    } else {
        base_raw
    };

    let mut body = String::new();
    body.push_str(&format!(
        r##"<rect x="{vx}" y="{vy}" width="{vw}" height="{vh}" fill="#ffffff"/>"##
    ));
    body.push_str(&base);

    for c in &spec.callouts {
        let [ax, ay] = c.anchor;
        let [lx, ly] = c.label_pos;
        let stroke = if is_print { "#111827" } else { "#334155" };
        let accent = if is_print { "#111827" } else { "#1B5E4B" };
        body.push_str(&format!(
            r##"<line x1="{ax}" y1="{ay}" x2="{lx}" y2="{ly}" stroke="{stroke}" stroke-width="1.3" stroke-dasharray="3,2"/>
<circle cx="{ax}" cy="{ay}" r="3.2" fill="{accent}" stroke="#ffffff" stroke-width="1"/>"##
        ));

        let hide = c.hide_in_question.unwrap_or(spec.label_mode != "labeled");
        let text = if !is_solution && hide {
            format!("({})", c.pin)
        } else {
            let localized = c
                .label_i18n
                .get(lang_code)
                .map(|s| s.as_str())
                .unwrap_or(c.label.as_str());
            format!("{}: {}", c.pin, localized)
        };
        let anchor_align = if lx < ax { "end" } else { "start" };
        let tx = if lx < ax { lx - 4.0 } else { lx + 4.0 };
        let fill = if is_solution && hide && !is_print {
            "#059669"
        } else {
            "#0f172a"
        };
        body.push_str(&format!(
            r##"<text x="{tx}" y="{}" text-anchor="{anchor_align}" font-size="11.5" font-weight="700" fill="{fill}">{}</text>"##,
            ly + 4.0,
            xml_escape(&text)
        ));
    }

    let alt = xml_escape(&spec.alt_text);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vx} {vy} {vw} {vh}" role="img" aria-label="{alt}" font-family="Noto Sans, Noto Sans Devanagari, Noto Sans Kannada, system-ui, sans-serif">{body}</svg>"##
    )
}

/// Renders any `QuestionDiagram` variant into sanitized, self-contained inline SVG markup.
/// `mode`: `"question"` | `"solution"` | `"print"`.
pub fn render_question_diagram_svg(
    diagram: &QuestionDiagram,
    mode: &str,
    lang_code: &str,
) -> String {
    match diagram {
        QuestionDiagram::Excalidraw(spec) => {
            let raw = if mode == "solution" {
                spec.solution_svg
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(&spec.question_svg)
            } else {
                &spec.question_svg
            };
            let clean = sanitize_svg_markup(raw);
            if mode == "print" {
                normalize_svg_for_print(&clean)
            } else {
                clean
            }
        }
        QuestionDiagram::Geometry(spec) => compile_geometry_svg(spec, mode),
        QuestionDiagram::Biology(spec) => compile_biology_svg(spec, mode, lang_code),
        QuestionDiagram::Svg(spec) => {
            let clean = sanitize_svg_markup(&spec.svg_markup);
            if mode == "print" {
                normalize_svg_for_print(&clean)
            } else {
                clean
            }
        }
        QuestionDiagram::VaultImage(spec) => {
            let alt = xml_escape(&spec.alt_text);
            format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 90" role="img" aria-label="{alt}"><rect x="2" y="2" width="316" height="86" rx="8" fill="#f8fafc" stroke="#cbd5e1"/><text x="160" y="48" text-anchor="middle" font-size="12" fill="#334155">{alt}</text></svg>"##
            )
        }
        QuestionDiagram::JsxGraph(spec) => {
            let raw = if mode == "solution" {
                spec.solution_svg
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(&spec.question_svg)
            } else {
                &spec.question_svg
            };
            let clean = sanitize_svg_markup(raw);
            if mode == "print" {
                normalize_svg_for_print(&clean)
            } else {
                clean
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::test_exam::{BiologyCallout, GeometryPoint};

    #[test]
    fn sanitize_strips_scripts_foreign_object_events_and_external_images() {
        let dirty = r##"<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)" viewBox="0 0 100 100">
          <script>alert('xss')</script>
          <foreignObject x="0" y="0" width="50" height="50"><div>bad</div></foreignObject>
          <image href="https://evil.example.com/track.png" width="10" height="10"/>
          <a href="javascript:alert(2)"><rect x="5" y="5" width="40" height="40" onclick="evil()" fill="#dcfce7" stroke="#166534"/></a>
          <text x="10" y="60">Benzene</text>
        </svg>"##;
        let clean = sanitize_svg_markup(dirty);
        assert!(!clean.contains("<script"));
        assert!(!clean.contains("<foreignObject"));
        assert!(!clean.contains("onload="));
        assert!(!clean.contains("onclick="));
        assert!(!clean.contains("javascript:"));
        assert!(!clean.contains("https://evil.example.com"));
        assert!(clean.contains("<rect"));
        assert!(clean.contains("Benzene"));
    }

    #[test]
    fn geometry_compiler_gates_answer_only_overlays() {
        let spec = GeometryDrawingSpec {
            view_box: [0.0, 0.0, 280.0, 200.0],
            alt_text: "Right triangle ABC".into(),
            caption: None,
            show_grid: Some(false),
            points: vec![
                GeometryPoint { id: "A".into(), x: 60.0, y: 40.0, label: Some("A".into()), label_offset: None, show_dot: None },
                GeometryPoint { id: "B".into(), x: 60.0, y: 160.0, label: Some("B".into()), label_offset: None, show_dot: None },
                GeometryPoint { id: "C".into(), x: 220.0, y: 160.0, label: Some("C".into()), label_offset: None, show_dot: None },
            ],
            primitives: vec![
                GeometryPrimitive::Segment { from: "A".into(), to: "B".into(), style: None, ticks: None, parallel_arrows: None, label: Some("6 cm".into()), answer_only: None },
                GeometryPrimitive::Segment { from: "B".into(), to: "C".into(), style: None, ticks: None, parallel_arrows: None, label: Some("8 cm".into()), answer_only: None },
                GeometryPrimitive::Segment { from: "A".into(), to: "C".into(), style: None, ticks: None, parallel_arrows: None, label: Some("10 cm".into()), answer_only: Some(true) },
                GeometryPrimitive::AngleArc { vertex: "B".into(), from: "A".into(), to: "C".into(), radius: None, right_angle: Some(true), label: None, answer_only: None },
            ],
        };
        let q_svg = compile_geometry_svg(&spec, "question");
        let s_svg = compile_geometry_svg(&spec, "solution");
        assert!(q_svg.contains("6 cm"));
        assert!(!q_svg.contains("10 cm"));
        assert!(q_svg.contains("<polyline")); // right-angle square
        assert!(s_svg.contains("10 cm"));
    }

    #[test]
    fn biology_compiler_masks_pins_and_localizes_solution() {
        let mut i18n = HashMap::new();
        i18n.insert("hi".into(), "द्वार कोशिका".into());
        let spec = BiologyDiagramSpec {
            template_id: Some("bio_stomata_open_closed".into()),
            base_svg: None,
            base_image_relpath: None,
            view_box: [0.0, 0.0, 360.0, 220.0],
            alt_text: "Open stomata".into(),
            caption: None,
            label_mode: "blank_letters".into(),
            callouts: vec![BiologyCallout {
                pin: "A".into(),
                anchor: [150.0, 110.0],
                label_pos: [40.0, 60.0],
                label: "Guard cell".into(),
                label_i18n: i18n,
                hide_in_question: Some(true),
            }],
        };
        let q_svg = compile_biology_svg(&spec, "question", "hi");
        let s_svg = compile_biology_svg(&spec, "solution", "hi");
        assert!(q_svg.contains("(A)"));
        assert!(!q_svg.contains("Guard cell"));
        assert!(!q_svg.contains("द्वार कोशिका"));
        assert!(s_svg.contains("A: द्वार कोशिका"));
    }

    #[test]
    fn print_mode_normalizes_colors_to_monochrome() {
        let colored = r##"<svg><path stroke="#059669" fill="#dcfce7" d="M0 0 L10 10"/></svg>"##;
        let mono = normalize_svg_for_print(colored);
        assert!(mono.contains("#111827"));
        assert!(mono.contains("#f1f5f9"));
        assert!(!mono.contains("#059669"));
    }

    #[test]
    fn sanitize_preserves_embedded_bioicon_data_url() {
        let data_url = "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI+PGNpcmNsZSBjeD0iMTIiIGN5PSIxMiIgcj0iMTAiIGZpbGw9IiNkY2ZjZTciIHN0cm9rZT0iIzE2NjUzNCIvPjwvc3ZnPg==";
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200"><image x="10" y="10" width="120" height="120" href="{data_url}"/></svg>"##
        );
        let clean = sanitize_svg_markup(&svg);
        assert!(clean.contains(data_url));
        let mono = normalize_svg_for_print(&clean);
        assert!(mono.contains(data_url));
    }

    #[test]
    fn jsxgraph_diagram_sanitizes_and_normalizes_for_print() {
        use crate::domain::test_exam::JsxGraphDiagramSpec;
        let spec = QuestionDiagram::JsxGraph(JsxGraphDiagramSpec {
            subject: "math".into(),
            diagram_version: 1,
            alt_text: "Quadratic parabola".into(),
            caption: None,
            jsxgraph_spec: serde_json::json!({"version": 1, "mode": "2d"}),
            question_svg: r##"<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)" viewBox="0 0 300 200"><script>bad()</script><path stroke="#0284c7" fill="#dcfce7" d="M0 100 Q150 0 300 100"/></svg>"##.into(),
            solution_svg: Some(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 200"><path stroke="#059669" fill="none" d="M0 100 Q150 0 300 100"/><text x="140" y="50">Vertex</text></svg>"##.into()),
            interactive_in_quiz: Some(true),
        });
        let q = render_question_diagram_svg(&spec, "question", "en");
        assert!(!q.contains("<script"));
        assert!(!q.contains("onload="));
        assert!(q.contains("#0284c7"));
        let s = render_question_diagram_svg(&spec, "solution", "en");
        assert!(s.contains("Vertex"));
        assert!(s.contains("#059669"));
        let p = render_question_diagram_svg(&spec, "print", "en");
        assert!(p.contains("#111827"));
        assert!(!p.contains("#0284c7"));
    }
}
