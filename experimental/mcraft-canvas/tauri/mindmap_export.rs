use crate::error::AppError;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use mcraft_canvas_core::{export_svg, CanvasElement, CanvasFile};
use std::collections::HashMap;

/// Renders scene elements into a standalone UTF-8 SVG document with Indic font fallbacks.
pub fn render_mindmap_svg(
    elements_json: &[serde_json::Value],
    files: &HashMap<String, CanvasFile>,
    background_color: &str,
    padding: f64,
) -> Result<String, AppError> {
    let elements: Vec<CanvasElement> = elements_json
        .iter()
        .filter_map(|v| serde_json::from_value(v.clone()).ok())
        .collect();
    Ok(export_svg(&elements, files, background_color, padding))
}

fn hex_to_rgb(hex: &str) -> (f64, f64, f64) {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(30) as f64 / 255.0;
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(41) as f64 / 255.0;
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(59) as f64 / 255.0;
        (r, g, b)
    } else {
        (0.12, 0.16, 0.23)
    }
}

/// Renders a mind map into a crisp vector PDF (A4 landscape) using `lopdf`.
pub fn render_mindmap_pdf_bytes(
    elements_json: &[serde_json::Value],
    background_color: &str,
) -> Result<Vec<u8>, AppError> {
    let elements: Vec<CanvasElement> = elements_json
        .iter()
        .filter_map(|v| serde_json::from_value(v.clone()).ok())
        .filter(|e: &CanvasElement| !e.is_deleted)
        .collect();

    let page_w = 842.0_f64;
    let page_h = 595.0_f64;
    let margin = 36.0_f64;

    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for el in &elements {
        min_x = min_x.min(el.x);
        min_y = min_y.min(el.y);
        max_x = max_x.max(el.x + el.width.abs().max(1.0));
        max_y = max_y.max(el.y + el.height.abs().max(1.0));
    }
    if !min_x.is_finite() {
        min_x = 0.0;
        min_y = 0.0;
        max_x = 800.0;
        max_y = 500.0;
    }
    let bw = (max_x - min_x).max(1.0);
    let bh = (max_y - min_y).max(1.0);
    let scale = ((page_w - margin * 2.0) / bw).min((page_h - margin * 2.0) / bh);
    let tx = |x: f64| margin + (x - min_x) * scale;
    let ty = |y: f64| page_h - margin - (y - min_y) * scale;

    let mut ops: Vec<Operation> = Vec::new();
    let (br, bg, bb) = hex_to_rgb(background_color);
    ops.push(Operation::new("rg", vec![br.into(), bg.into(), bb.into()]));
    ops.push(Operation::new(
        "re",
        vec![0.0.into(), 0.0.into(), page_w.into(), page_h.into()],
    ));
    ops.push(Operation::new("f", vec![]));

    for el in &elements {
        let (sr, sg, sb) = hex_to_rgb(&el.stroke_color);
        ops.push(Operation::new("RG", vec![sr.into(), sg.into(), sb.into()]));
        ops.push(Operation::new("w", vec![(el.stroke_width * scale).max(0.6).into()]));
        match el.kind {
            mcraft_canvas_core::ElementType::Rectangle
            | mcraft_canvas_core::ElementType::Ellipse
            | mcraft_canvas_core::ElementType::Diamond
            | mcraft_canvas_core::ElementType::Frame => {
                let x = tx(el.x);
                let y = ty(el.y + el.height);
                let w = el.width * scale;
                let h = el.height * scale;
                let has_fill = !el.background_color.is_empty() && el.background_color != "transparent";
                if has_fill {
                    let (fr, fg, fb) = hex_to_rgb(&el.background_color);
                    ops.push(Operation::new("rg", vec![fr.into(), fg.into(), fb.into()]));
                }
                ops.push(Operation::new("re", vec![x.into(), y.into(), w.into(), h.into()]));
                ops.push(Operation::new(if has_fill { "B" } else { "S" }, vec![]));
            }
            mcraft_canvas_core::ElementType::Arrow | mcraft_canvas_core::ElementType::Line => {
                if let Some(pts) = &el.points {
                    if let Some(first) = pts.first() {
                        ops.push(Operation::new(
                            "m",
                            vec![tx(el.x + first[0]).into(), ty(el.y + first[1]).into()],
                        ));
                        for p in &pts[1..] {
                            ops.push(Operation::new(
                                "l",
                                vec![tx(el.x + p[0]).into(), ty(el.y + p[1]).into()],
                            ));
                        }
                        ops.push(Operation::new("S", vec![]));
                    }
                }
            }
            _ => {}
        }
    }

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let content = Content { operations: ops };
    let content_bytes = content
        .encode()
        .map_err(|e| AppError::ExternalTool(format!("PDF encode error: {e}")))?;
    let content_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), (page_w as i64).into(), (page_h as i64).into()],
        "Contents" => content_id,
        "Resources" => dictionary! {},
    });
    let pages = dictionary! {
        "Type" => "Pages",
        "Kids" => vec![page_id.into()],
        "Count" => 1,
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|e| AppError::ExternalTool(format!("PDF save error: {e}")))?;
    Ok(out)
}
