//! Stage 0A: Fast Mode — Pure-Rust Structural PDF Watermark Layer Removal (`lopdf`).
//!
//! Strips:
//! - OCG watermark layers (`/OCProperties` + `/OC` `BDC..EMC` blocks)
//! - `/Subtype /Watermark` & `/Subtype /Stamp` annotations (preserving user highlights/ink/notes)
//! - `/Artifact << /Subtype /Watermark >> BDC..EMC` operators
//! - Watermark-named or low-opacity (`/ca < 0.55`) Form `/XObject` invocations

use super::WatermarkCleanReport;
use crate::error::AppError;
use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, ObjectId};
use std::collections::HashSet;
use std::path::Path;
use std::time::Instant;

const WM_NAME_TOKENS: &[&str] = &[
    "watermark",
    "stamp",
    "draft",
    "confidential",
    "background",
    "wm_",
    "_wm",
    "fm_wm",
    "header_wm",
    "ncert_wm",
];

fn looks_like_watermark_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "wm" || WM_NAME_TOKENS.iter().any(|t| lower.contains(t))
}

fn dict_is_watermark_ocg(doc: &Document, dict: &lopdf::Dictionary) -> bool {
    if let Ok(name_obj) = dict.get(b"Name") {
        let s = match name_obj {
            Object::String(bytes, _) => String::from_utf8_lossy(bytes).to_string(),
            Object::Name(bytes) => String::from_utf8_lossy(bytes).to_string(),
            _ => String::new(),
        };
        if looks_like_watermark_name(&s) {
            return true;
        }
    }
    if let Ok(usage_obj) = dict.get(b"Usage") {
        let usage = resolve_dict(doc, usage_obj);
        if let Some(ud) = usage {
            if let Ok(pe_obj) = ud.get(b"PageElement") {
                if let Some(pe) = resolve_dict(doc, pe_obj) {
                    if let Ok(Object::Name(sub)) = pe.get(b"Subtype") {
                        if sub == b"Watermark" {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

fn resolve_dict<'a>(doc: &'a Document, obj: &'a Object) -> Option<&'a lopdf::Dictionary> {
    match obj {
        Object::Dictionary(d) => Some(d),
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        _ => None,
    }
}

fn find_watermark_ocg_ids(doc: &Document) -> HashSet<ObjectId> {
    let mut ids = HashSet::new();
    let Ok(catalog) = doc.catalog() else {
        return ids;
    };
    let Ok(ocp_obj) = catalog.get(b"OCProperties") else {
        return ids;
    };
    let Some(ocp) = resolve_dict(doc, ocp_obj) else {
        return ids;
    };
    let Ok(Object::Array(ocgs)) = ocp.get(b"OCGs") else {
        return ids;
    };
    for item in ocgs {
        if let Object::Reference(oid) = item {
            if let Ok(dict) = doc.get_dictionary(*oid) {
                if dict_is_watermark_ocg(doc, dict) {
                    ids.insert(*oid);
                }
            }
        }
    }
    ids
}

fn collect_page_wm_oc_tags(
    doc: &Document,
    resources: Option<&lopdf::Dictionary>,
    wm_ocg_ids: &HashSet<ObjectId>,
) -> HashSet<Vec<u8>> {
    let mut tags = HashSet::new();
    let Some(res) = resources else {
        return tags;
    };
    let Ok(props_obj) = res.get(b"Properties") else {
        return tags;
    };
    let Some(props) = resolve_dict(doc, props_obj) else {
        return tags;
    };
    for (tag, val) in props.iter() {
        match val {
            Object::Reference(oid) if wm_ocg_ids.contains(oid) => {
                tags.insert(tag.clone());
            }
            Object::Dictionary(d) if dict_is_watermark_ocg(doc, d) => {
                tags.insert(tag.clone());
            }
            _ => {}
        }
    }
    tags
}

fn collect_low_opacity_gs(
    doc: &Document,
    resources: Option<&lopdf::Dictionary>,
) -> HashSet<Vec<u8>> {
    let mut names = HashSet::new();
    let Some(res) = resources else {
        return names;
    };
    let Ok(gs_obj) = res.get(b"ExtGState") else {
        return names;
    };
    let Some(gs_dict) = resolve_dict(doc, gs_obj) else {
        return names;
    };
    for (name, val) in gs_dict.iter() {
        if let Some(d) = resolve_dict(doc, val) {
            let ca_fill = d
                .get(b"ca")
                .ok()
                .and_then(|o| o.as_f32().ok())
                .unwrap_or(1.0);
            let ca_stroke = d
                .get(b"CA")
                .ok()
                .and_then(|o| o.as_f32().ok())
                .unwrap_or(1.0);
            if ca_fill < 0.55 || ca_stroke < 0.55 {
                names.insert(name.clone());
            }
        }
    }
    names
}

fn collect_wm_form_xobjects(
    doc: &Document,
    resources: Option<&lopdf::Dictionary>,
) -> HashSet<Vec<u8>> {
    let mut names = HashSet::new();
    let Some(res) = resources else {
        return names;
    };
    let Ok(xo_obj) = res.get(b"XObject") else {
        return names;
    };
    let Some(xo_dict) = resolve_dict(doc, xo_obj) else {
        return names;
    };
    for (name, val) in xo_dict.iter() {
        let name_str = String::from_utf8_lossy(name);
        let oid = match val {
            Object::Reference(id) => Some(*id),
            _ => None,
        };
        let is_form = oid
            .and_then(|id| doc.get_dictionary(id).ok())
            .and_then(|d| d.get(b"Subtype").ok())
            .is_some_and(|s| matches!(s, Object::Name(n) if n == b"Form"));
        if is_form && looks_like_watermark_name(&name_str) {
            names.insert(name.clone());
        }
    }
    names
}

fn op_is_artifact_watermark(op: &Operation) -> bool {
    if op.operator != "BDC" || op.operands.len() < 2 {
        return false;
    }
    let is_artifact = matches!(&op.operands[0], Object::Name(n) if n == b"Artifact");
    if !is_artifact {
        return false;
    }
    if let Object::Dictionary(d) = &op.operands[1] {
        let sub_wm = d
            .get(b"Subtype")
            .ok()
            .is_some_and(|v| matches!(v, Object::Name(n) if n == b"Watermark"));
        let typ_wm = d
            .get(b"Type")
            .ok()
            .is_some_and(|v| matches!(v, Object::Name(n) if n == b"Watermark"));
        return sub_wm || typ_wm;
    }
    false
}

fn op_is_oc_watermark(op: &Operation, wm_oc_tags: &HashSet<Vec<u8>>) -> bool {
    if op.operator != "BDC" || op.operands.len() < 2 || wm_oc_tags.is_empty() {
        return false;
    }
    let is_oc = matches!(&op.operands[0], Object::Name(n) if n == b"OC");
    if !is_oc {
        return false;
    }
    matches!(&op.operands[1], Object::Name(tag) if wm_oc_tags.contains(tag))
}

/// Clean PDF structurally in-place on a loaded copy without mutating `source_path`.
pub fn clean_pdf_fast(
    source_path: &Path,
    output_path: &Path,
) -> Result<WatermarkCleanReport, AppError> {
    let started = Instant::now();
    let mut doc = Document::load(source_path).map_err(|e| {
        AppError::ExternalTool(format!("Failed to load PDF for watermark cleaning: {e}"))
    })?;

    let wm_ocg_ids = find_watermark_ocg_ids(&doc);
    let ocg_layers_removed = wm_ocg_ids.len() as u32;
    let mut annotations_removed = 0u32;
    let mut xobjects_removed = 0u32;
    let mut artifact_blocks_removed = 0u32;

    let page_ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let pages_processed = page_ids.len() as u32;

    for page_id in page_ids {
        // 1. Strip /Subtype /Watermark and /Subtype /Stamp annotations
        let mut keep_annots: Option<Vec<Object>> = None;
        if let Ok(page_dict) = doc.get_dictionary(page_id) {
            if let Ok(Object::Array(annots)) = page_dict.get(b"Annots") {
                let mut filtered = Vec::with_capacity(annots.len());
                let mut removed_here = false;
                for annot in annots {
                    let mut drop_it = false;
                    if let Some(ad) = resolve_dict(&doc, annot) {
                        let is_wm_sub = ad.get(b"Subtype").ok().is_some_and(|s| {
                            matches!(s, Object::Name(n) if n == b"Watermark" || n == b"Stamp")
                        });
                        let nm_wm = ad.get(b"NM").ok().is_some_and(|o| match o {
                            Object::String(b, _) => {
                                looks_like_watermark_name(&String::from_utf8_lossy(b))
                            }
                            _ => false,
                        });
                        if is_wm_sub || nm_wm {
                            drop_it = true;
                        }
                    }
                    if drop_it {
                        annotations_removed += 1;
                        removed_here = true;
                    } else {
                        filtered.push(annot.clone());
                    }
                }
                if removed_here {
                    keep_annots = Some(filtered);
                }
            }
        }
        if let Some(filtered) = keep_annots {
            if let Ok(page_dict) = doc.get_dictionary_mut(page_id) {
                if filtered.is_empty() {
                    page_dict.remove(b"Annots");
                } else {
                    page_dict.set("Annots", Object::Array(filtered));
                }
            }
        }

        // 2. Inspect page resources for watermark OCG tags, low-opacity ExtGState, & Form XObjects
        let res_owned = doc
            .get_page_resources(page_id)
            .ok()
            .and_then(|(opt, _)| opt.cloned());
        let wm_oc_tags = collect_page_wm_oc_tags(&doc, res_owned.as_ref(), &wm_ocg_ids);
        let low_gs = collect_low_opacity_gs(&doc, res_owned.as_ref());
        let wm_xobjects = collect_wm_form_xobjects(&doc, res_owned.as_ref());

        // 3. Rewrite page content stream (stripping BDC..EMC watermark blocks and watermark Do ops)
        if let Ok(raw_content) = doc.get_page_content(page_id) {
            if let Ok(content) = Content::decode(&raw_content) {
                let mut new_ops = Vec::with_capacity(content.operations.len());
                let mut skip_depth: usize = 0;
                let mut gs_stack: Vec<bool> = vec![false]; // true => current graphics state is low-opacity
                let mut modified = false;

                for op in content.operations {
                    if skip_depth > 0 {
                        if op.operator == "BDC" || op.operator == "BMC" {
                            skip_depth += 1;
                        } else if op.operator == "EMC" {
                            skip_depth -= 1;
                        }
                        continue;
                    }

                    if op_is_artifact_watermark(&op) || op_is_oc_watermark(&op, &wm_oc_tags) {
                        skip_depth = 1;
                        artifact_blocks_removed += 1;
                        modified = true;
                        continue;
                    }

                    match op.operator.as_str() {
                        "q" => {
                            let cur = *gs_stack.last().unwrap_or(&false);
                            gs_stack.push(cur);
                        }
                        "Q" => {
                            if gs_stack.len() > 1 {
                                gs_stack.pop();
                            }
                        }
                        "gs" => {
                            if let Some(Object::Name(gn)) = op.operands.first() {
                                if let Some(top) = gs_stack.last_mut() {
                                    *top = low_gs.contains(gn);
                                }
                            }
                        }
                        "Do" => {
                            if let Some(Object::Name(xn)) = op.operands.first() {
                                let in_low_gs = *gs_stack.last().unwrap_or(&false);
                                if wm_xobjects.contains(xn) || (in_low_gs && looks_like_watermark_name(&String::from_utf8_lossy(xn))) {
                                    xobjects_removed += 1;
                                    modified = true;
                                    continue;
                                }
                            }
                        }
                        _ => {}
                    }

                    new_ops.push(op);
                }

                if modified {
                    let encoded = Content { operations: new_ops }.encode().map_err(|e| {
                        AppError::ExternalTool(format!("Failed encoding cleaned PDF stream: {e}"))
                    })?;
                    let _ = doc.change_page_content(page_id, encoded);
                }
            }
        }
    }

    // Remove watermark OCGs from catalog /OCProperties
    if !wm_ocg_ids.is_empty() {
        if let Ok(Some(cid)) = doc.catalog().map(|_| {
            doc.trailer
                .get(b"Root")
                .ok()
                .and_then(|o| o.as_reference().ok())
        }) {
            let mut new_ocp: Option<lopdf::Dictionary> = None;
            if let Ok(cat) = doc.get_dictionary(cid) {
                if let Ok(ocp_obj) = cat.get(b"OCProperties") {
                    if let Some(ocp) = resolve_dict(&doc, ocp_obj) {
                        let mut cloned = ocp.clone();
                        if let Ok(Object::Array(arr)) = cloned.get(b"OCGs") {
                            let kept: Vec<Object> = arr
                                .iter()
                                .filter(|o| match o {
                                    Object::Reference(id) => !wm_ocg_ids.contains(id),
                                    _ => true,
                                })
                                .cloned()
                                .collect();
                            cloned.set("OCGs", Object::Array(kept));
                            new_ocp = Some(cloned);
                        }
                    }
                }
            }
            if let Some(ocp) = new_ocp {
                if let Ok(cat) = doc.get_dictionary_mut(cid) {
                    cat.set("OCProperties", Object::Dictionary(ocp));
                }
            }
        }
    }

    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            AppError::ExternalTool(format!("Failed to create clean PDF directory: {e}"))
        })?;
    }

    let total_removed =
        ocg_layers_removed + annotations_removed + xobjects_removed + artifact_blocks_removed;
    if total_removed == 0 {
        // Nothing stripped — copy original PDF byte-for-byte to avoid unnecessary
        // lopdf re-serialization that can alter stream lengths or xref tables.
        std::fs::copy(source_path, output_path).map_err(|e| {
            AppError::ExternalTool(format!("Failed to copy PDF: {e}"))
        })?;
    } else {
        // Normalize every stream's /Length to an exact integer matching its byte length
        // so Poppler (pdftoppm) and pdf.js never see stale or indirect /Length mismatches.
        for obj in doc.objects.values_mut() {
            if let Object::Stream(stream) = obj {
                let len = stream.content.len() as i64;
                stream.dict.set("Length", Object::Integer(len));
            }
        }
        doc.save(output_path).map_err(|e| {
            AppError::ExternalTool(format!("Failed to save cleaned PDF: {e}"))
        })?;
    }

    Ok(WatermarkCleanReport {
        output_path: output_path.to_string_lossy().to_string(),
        mode: "fast".to_string(),
        pages_processed,
        ocg_layers_removed,
        annotations_removed,
        xobjects_removed,
        artifact_blocks_removed,
        elapsed_ms: started.elapsed().as_secs_f32() * 1000.0,
    })
}
