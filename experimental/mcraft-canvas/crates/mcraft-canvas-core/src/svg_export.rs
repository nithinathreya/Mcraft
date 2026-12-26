use crate::geometry::Aabb;
use crate::render_list::{build_element_ops, DrawOp};
use crate::rough::PathSeg;
use crate::schema::{CanvasElement, CanvasFile};
use crate::spatial::element_aabb;
use std::collections::HashMap;
use std::fmt::Write;

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn path_to_svg_d(cmds: &[PathSeg]) -> String {
    let mut d = String::with_capacity(cmds.len() * 18);
    for seg in cmds {
        match seg {
            PathSeg::M { x, y } => {
                let _ = write!(d, "M {x:.2} {y:.2} ");
            }
            PathSeg::L { x, y } => {
                let _ = write!(d, "L {x:.2} {y:.2} ");
            }
            PathSeg::Q { cx, cy, x, y } => {
                let _ = write!(d, "Q {cx:.2} {cy:.2} {x:.2} {y:.2} ");
            }
            PathSeg::C {
                cx1,
                cy1,
                cx2,
                cy2,
                x,
                y,
            } => {
                let _ = write!(d, "C {cx1:.2} {cy1:.2} {cx2:.2} {cy2:.2} {x:.2} {y:.2} ");
            }
            PathSeg::Z => d.push_str("Z "),
        }
    }
    d
}

fn font_family_stack(family: u8) -> &'static str {
    match family {
        2 => "Inter, 'Noto Sans Devanagari', 'Noto Sans Kannada', 'Noto Sans Tamil', sans-serif",
        3 => "'JetBrains Mono', ui-monospace, monospace",
        _ => "'Plus Jakarta Sans', 'Noto Sans Devanagari', 'Noto Sans Kannada', 'Noto Sans Tamil', 'Noto Sans Telugu', sans-serif",
    }
}

/// Pure-Rust standalone SVG exporter (UTF-8 + Indic font fallback stack).
pub fn export_svg(
    elements: &[CanvasElement],
    files: &HashMap<String, CanvasFile>,
    background_color: &str,
    padding: f64,
) -> String {
    let mut bounds: Option<Aabb> = None;
    for el in elements {
        if el.is_deleted {
            continue;
        }
        let b = element_aabb(el);
        bounds = Some(match bounds {
            Some(u) => u.union(&b),
            None => b,
        });
    }
    let vp = bounds
        .unwrap_or_else(|| Aabb::from_rect(0.0, 0.0, 800.0, 600.0))
        .expanded(padding);
    let w = vp.width().max(100.0);
    let h = vp.height().max(100.0);

    let mut svg = String::with_capacity(4096);
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{:.2} {:.2} {:.2} {:.2}" width="{:.0}" height="{:.0}">"#,
        vp.min_x, vp.min_y, w, h, w, h
    );
    let _ = writeln!(
        svg,
        r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="{}" />"#,
        vp.min_x,
        vp.min_y,
        w,
        h,
        escape_xml(background_color)
    );

    let mut ops = Vec::new();
    for el in elements {
        build_element_ops(el, &mut ops);
    }

    for op in ops {
        match op {
            DrawOp::FillPath {
                commands,
                color,
                opacity,
                cx,
                cy,
                angle,
            } => {
                let tr = if angle.abs() > 1e-6 {
                    format!(r#" transform="rotate({:.2} {cx:.2} {cy:.2})""#, angle.to_degrees())
                } else {
                    String::new()
                };
                let _ = writeln!(
                    svg,
                    r#"<path d="{}" fill="{}" fill-opacity="{opacity:.2}" stroke="none"{tr} />"#,
                    path_to_svg_d(&commands),
                    escape_xml(&color)
                );
            }
            DrawOp::StrokePath {
                commands,
                color,
                width,
                dash,
                opacity,
                cx,
                cy,
                angle,
            } => {
                let tr = if angle.abs() > 1e-6 {
                    format!(r#" transform="rotate({:.2} {cx:.2} {cy:.2})""#, angle.to_degrees())
                } else {
                    String::new()
                };
                let dash_attr = if dash.is_empty() {
                    String::new()
                } else {
                    let s: Vec<String> = dash.iter().map(|v| format!("{v:.1}")).collect();
                    format!(r#" stroke-dasharray="{}""#, s.join(" "))
                };
                let _ = writeln!(
                    svg,
                    r#"<path d="{}" fill="none" stroke="{}" stroke-width="{width:.2}" stroke-linecap="round" stroke-linejoin="round" stroke-opacity="{opacity:.2}"{dash_attr}{tr} />"#,
                    path_to_svg_d(&commands),
                    escape_xml(&color)
                );
            }
            DrawOp::TextRun {
                lines,
                x,
                y,
                width,
                height,
                font_size,
                font_family,
                color,
                align,
                line_height,
                opacity,
                ..
            } => {
                let anchor = match align.as_str() {
                    "center" => "middle",
                    "right" => "end",
                    _ => "start",
                };
                let tx = match align.as_str() {
                    "center" => x + width * 0.5,
                    "right" => x + width,
                    _ => x,
                };
                let total_h = (lines.len() as f64) * font_size * line_height;
                let start_y = y + (height - total_h).max(0.0) * 0.5 + font_size * 0.9;
                for (i, line) in lines.iter().enumerate() {
                    let ly = start_y + (i as f64) * font_size * line_height;
                    let _ = writeln!(
                        svg,
                        r#"<text x="{tx:.2}" y="{ly:.2}" font-family="{}" font-size="{font_size:.1}" fill="{}" fill-opacity="{opacity:.2}" text-anchor="{anchor}">{}</text>"#,
                        escape_xml(font_family_stack(font_family)),
                        escape_xml(&color),
                        escape_xml(line)
                    );
                }
            }
            DrawOp::ImageDraw {
                file_id,
                x,
                y,
                width,
                height,
                opacity,
                ..
            } => {
                if let Some(file) = files.get(&file_id) {
                    let _ = writeln!(
                        svg,
                        r#"<image x="{x:.2}" y="{y:.2}" width="{width:.2}" height="{height:.2}" opacity="{opacity:.2}" href="{}" />"#,
                        escape_xml(&file.data_url)
                    );
                }
            }
            DrawOp::FrameOutline {
                name,
                x,
                y,
                width,
                height,
                opacity,
            } => {
                let _ = writeln!(
                    svg,
                    r##"<rect x="{x:.2}" y="{y:.2}" width="{width:.2}" height="{height:.2}" rx="8" fill="none" stroke="#94a3b8" stroke-dasharray="6 4" stroke-opacity="{opacity:.2}" />"##
                );
                let _ = writeln!(
                    svg,
                    r##"<text x="{:.2}" y="{:.2}" font-size="12" fill="#64748b">{}</text>"##,
                    x + 6.0,
                    y - 6.0,
                    escape_xml(&name)
                );
            }
        }
    }

    svg.push_str("</svg>\n");
    svg
}
