use crate::domain::mindmap::MindMapPayload;
use crate::domain::ncert::{
    NcertAnnotation, NcertBookPayload, NcertHighlight, NcertMarkup, PdfPageContent, PdfPageLine,
    PdfReadResult, PdfTextItem,
};
use crate::domain::news::{BoardFeedSource, BoardNewsPayload};
use crate::domain::study_plan::StudyPlanPayload;
use crate::engines::news_aggregator::fetch_board_source;
use crate::error::AppError;
use crate::security::sanitize::{safe_vault_join, validate_pdf_bytes};
use crate::state::AppState;
use crate::storage::repo::{
    delete_by_id, get_json, index_fts, list_json, patch_json_path, upsert_json, JsonDocument,
    Table,
};
use chrono::Utc;
use serde_json::json;
use tauri::State;
use uuid::Uuid;

// --- Mind Map Commands ---
const MAX_MINDMAP_ASSET_BYTES: usize = 15 * 1024 * 1024; // 15 MB

fn sanitize_asset_segment(seg: &str, field: &str) -> Result<String, AppError> {
    if seg.is_empty()
        || seg.len() > 128
        || !seg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(AppError::Security(format!(
            "Invalid {field}: only alphanumeric, '_' and '-' are allowed"
        )));
    }
    Ok(seg.to_string())
}

fn validate_mindmap_image_bytes(bytes: &[u8], mime_type: &str) -> Result<&'static str, AppError> {
    if bytes.is_empty() || bytes.len() > MAX_MINDMAP_ASSET_BYTES {
        return Err(AppError::Validation(format!(
            "Mind map asset must be between 1 byte and {} MB",
            MAX_MINDMAP_ASSET_BYTES / (1024 * 1024)
        )));
    }
    if bytes.len() >= 4 && bytes[0] == 0x89 && bytes[1] == 0x50 && bytes[2] == 0x4E && bytes[3] == 0x47
    {
        return Ok("png");
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Ok("jpg");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok("webp");
    }
    if mime_type.contains("svg") || {
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]);
        let trimmed = head.trim_start();
        trimmed.starts_with("<svg") || trimmed.starts_with("<?xml")
    } {
        return Ok("svg");
    }
    Err(AppError::Validation(
        "Unsupported mind map image format: expected PNG, JPEG, WebP, or SVG".into(),
    ))
}

fn extract_mindmap_fts_text(payload: &MindMapPayload) -> String {
    let mut parts: Vec<String> = Vec::new();
    for el in &payload.scene_elements {
        if el.get("isDeleted").and_then(|v| v.as_bool()) == Some(true) {
            continue;
        }
        if let Some(txt) = el.get("text").and_then(|v| v.as_str()) {
            let trimmed = txt.trim();
            if !trimmed.is_empty() {
                parts.push(trimmed.to_string());
            }
        }
    }
    if parts.is_empty() {
        for node in &payload.nodes {
            if let Some(lbl) = node
                .get("data")
                .and_then(|d| d.get("label"))
                .and_then(|v| v.as_str())
            {
                let trimmed = lbl.trim();
                if !trimmed.is_empty() {
                    parts.push(trimmed.to_string());
                }
            }
        }
    }
    parts.join(" ")
}

fn escape_mermaid_label(s: &str) -> String {
    s.replace('"', "'").replace('\n', " ").trim().to_string()
}

fn build_mermaid_from_study_plan(plan: &StudyPlanPayload) -> String {
    let mut lines = vec![
        "flowchart TD".to_string(),
        format!("    root[\"{}\"]", escape_mermaid_label(&plan.title)),
    ];
    for wk in &plan.weekly_blocks {
        let wk_id = format!("wk_{}", wk.week_number);
        lines.push(format!(
            "    {wk_id}[\"W{}: {}\"]",
            wk.week_number,
            escape_mermaid_label(&wk.title)
        ));
        lines.push(format!("    root --> {wk_id}"));
        let outcomes = wk.learning_outcomes.trim();
        if !outcomes.is_empty() {
            let out_id = format!("wk_{}_out", wk.week_number);
            let short_out: String = outcomes.chars().take(72).collect();
            lines.push(format!(
                "    {out_id}(\"{}\")",
                escape_mermaid_label(&short_out)
            ));
            lines.push(format!("    {wk_id} --> {out_id}"));
        }
    }
    lines.join("\n")
}

#[derive(Debug, serde::Serialize)]
pub struct HydratedMindMapScene {
    pub doc: JsonDocument<MindMapPayload>,
    pub files_data_urls: std::collections::HashMap<String, HydratedMindMapFile>,
}

#[derive(Debug, serde::Serialize)]
pub struct HydratedMindMapFile {
    pub id: String,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
    #[serde(rename = "dataURL")]
    pub data_url: String,
    pub created: i64,
}

#[derive(Debug, serde::Deserialize)]
pub struct MindMapNewFile {
    #[serde(rename = "mimeType")]
    pub mime_type: String,
    #[serde(rename = "dataURL")]
    pub data_url: String,
}

const B64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn encode_base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(B64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_ALPHABET[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn decode_base64(input: &str) -> Result<Vec<u8>, AppError> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for &byte in input.as_bytes() {
        if byte.is_ascii_whitespace() || byte == b'=' {
            continue;
        }
        let val = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(AppError::Validation("Invalid base64 character".into())),
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

fn decode_data_url(data_url: &str, fallback_mime: &str) -> Result<(String, Vec<u8>), AppError> {
    let Some(comma) = data_url.find(',') else {
        return Err(AppError::Validation("Invalid data URL".into()));
    };
    let meta = &data_url[..comma];
    let body = &data_url[comma + 1..];
    let mime = meta
        .strip_prefix("data:")
        .and_then(|s| s.split(';').next())
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_mime)
        .to_string();
    let bytes = if meta.contains(";base64") {
        decode_base64(body)?
    } else {
        body.as_bytes().to_vec()
    };
    Ok((mime, bytes))
}

fn mime_from_rel_path(rel_path: &str) -> &'static str {
    if rel_path.ends_with(".jpg") || rel_path.ends_with(".jpeg") {
        "image/jpeg"
    } else if rel_path.ends_with(".webp") {
        "image/webp"
    } else if rel_path.ends_with(".svg") {
        "image/svg+xml"
    } else {
        "image/png"
    }
}

fn nearest_rect_anchors(
    src: (f64, f64, f64, f64),
    dst: (f64, f64, f64, f64),
) -> (f64, f64, f64, f64) {
    let (sx, sy, sw, sh) = src;
    let (dx, dy, dw, dh) = dst;
    let scx = sx + sw / 2.0;
    let scy = sy + sh / 2.0;
    let dcx = dx + dw / 2.0;
    let dcy = dy + dh / 2.0;
    let vx = dcx - scx;
    let vy = dcy - scy;
    if vx.abs() > vy.abs() {
        if vx >= 0.0 {
            (sx + sw, scy, dx, dcy)
        } else {
            (sx, scy, dx + dw, dcy)
        }
    } else if vy >= 0.0 {
        (scx, sy + sh, dcx, dy)
    } else {
        (scx, sy, dcx, dy + dh)
    }
}

/// Losslessly converts legacy React Flow nodes/edges into Excalidraw scene elements in Rust.
fn convert_legacy_flow_to_scene_elements(payload: &MindMapPayload) -> Vec<serde_json::Value> {
    if payload.nodes.is_empty() {
        return Vec::new();
    }
    let mut elements: Vec<serde_json::Value> = Vec::new();
    let mut node_boxes: std::collections::HashMap<String, (f64, f64, f64, f64)> =
        std::collections::HashMap::new();
    let mut node_elem_idx: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();

    for (i, n) in payload.nodes.iter().enumerate() {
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
        let text_id = format!("{id}_txt");
        let font_size = if is_root { 18.0 } else { 15.0 };

        node_boxes.insert(id.clone(), (x, y, width, height));
        node_elem_idx.insert(id.clone(), elements.len());

        elements.push(json!({
            "id": id,
            "type": "rectangle",
            "x": x,
            "y": y,
            "width": width,
            "height": height,
            "angle": 0,
            "strokeColor": if is_root { "#4338ca" } else { "#334155" },
            "backgroundColor": if is_root { "#e0e7ff" } else { "#f8fafc" },
            "fillStyle": "solid",
            "strokeWidth": 2,
            "strokeStyle": "solid",
            "roughness": 1,
            "opacity": 100,
            "groupIds": [],
            "frameId": null,
            "roundness": { "type": 3 },
            "seed": (i as i64 + 1) * 131,
            "version": 1,
            "versionNonce": (i as i64 + 1) * 997,
            "isDeleted": false,
            "boundElements": [{ "id": text_id, "type": "text" }],
            "updated": 1,
            "link": null,
            "locked": false
        }));

        elements.push(json!({
            "id": text_id,
            "type": "text",
            "x": x + 12.0,
            "y": y + 22.0,
            "width": width - 24.0,
            "height": 24.0,
            "angle": 0,
            "strokeColor": "#1e293b",
            "backgroundColor": "transparent",
            "fillStyle": "solid",
            "strokeWidth": 1,
            "strokeStyle": "solid",
            "roughness": 1,
            "opacity": 100,
            "groupIds": [],
            "frameId": null,
            "roundness": null,
            "seed": (i as i64 + 1) * 173,
            "version": 1,
            "versionNonce": (i as i64 + 1) * 773,
            "isDeleted": false,
            "boundElements": null,
            "updated": 1,
            "link": null,
            "locked": false,
            "text": label,
            "fontSize": font_size,
            "fontFamily": 1,
            "textAlign": "center",
            "verticalAlign": "middle",
            "containerId": id,
            "originalText": label,
            "autoResize": true,
            "lineHeight": 1.25
        }));
    }

    for (i, e) in payload.edges.iter().enumerate() {
        let Some(src) = e.get("source").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(dst) = e.get("target").and_then(|v| v.as_str()) else {
            continue;
        };
        let (Some(&(sx, sy, sw, sh)), Some(&(dx, dy, dw, _dh))) =
            (node_boxes.get(src), node_boxes.get(dst))
        else {
            continue;
        };
        let edge_id = e
            .get("id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("legacy_edge_{i}"));
        let (start_x, start_y, end_x, end_y) = nearest_rect_anchors((sx, sy, sw, sh), (dx, dy, dw, _dh));
        let rel_dx = end_x - start_x;
        let rel_dy = end_y - start_y;

        if let Some(&src_idx) = node_elem_idx.get(src) {
            if let Some(bound) = elements[src_idx]
                .get_mut("boundElements")
                .and_then(|v| v.as_array_mut())
            {
                bound.push(json!({ "id": edge_id, "type": "arrow" }));
            }
        }
        if let Some(&dst_idx) = node_elem_idx.get(dst) {
            if let Some(bound) = elements[dst_idx]
                .get_mut("boundElements")
                .and_then(|v| v.as_array_mut())
            {
                bound.push(json!({ "id": edge_id, "type": "arrow" }));
            }
        }

        elements.push(json!({
            "id": edge_id,
            "type": "arrow",
            "x": start_x,
            "y": start_y,
            "width": rel_dx.abs().max(1.0),
            "height": rel_dy.abs().max(1.0),
            "angle": 0,
            "strokeColor": "#4f46e5",
            "backgroundColor": "transparent",
            "fillStyle": "solid",
            "strokeWidth": 2,
            "strokeStyle": "solid",
            "roughness": 1,
            "opacity": 100,
            "groupIds": [],
            "frameId": null,
            "roundness": { "type": 2 },
            "seed": (i as i64 + 1) * 313,
            "version": 1,
            "versionNonce": (i as i64 + 1) * 557,
            "isDeleted": false,
            "boundElements": null,
            "updated": 1,
            "link": null,
            "locked": false,
            "points": [[0.0, 0.0], [rel_dx, rel_dy]],
            "lastCommittedPoint": null,
            "startBinding": { "elementId": src, "focus": 0.0, "gap": 4.0 },
            "endBinding": { "elementId": dst, "focus": 0.0, "gap": 4.0 },
            "startArrowhead": null,
            "endArrowhead": "arrow",
            "elbowed": false
        }));
    }

    elements
}

pub(crate) fn hydrate_mindmap_scene_lan_core(state: &AppState, map_id: String) -> Result<HydratedMindMapScene, AppError> {
    let mut doc: JsonDocument<MindMapPayload> = state.with_pool(|pool| {
        get_json(pool, Table::MindMaps, &map_id)?
            .ok_or_else(|| AppError::NotFound("Mind map not found".into()))
    })?;

    // Auto-migrate legacy React Flow nodes/edges in Rust if scene_elements is empty
    if doc.payload.scene_elements.is_empty() && !doc.payload.nodes.is_empty() {
        let migrated = convert_legacy_flow_to_scene_elements(&doc.payload);
        if !migrated.is_empty() {
            doc.payload.engine_mode = "whiteboard".to_string();
            doc.payload.scene_elements = migrated;
            let fts_body = extract_mindmap_fts_text(&doc.payload);
            state.with_pool(|pool| {
                upsert_json(pool, Table::MindMaps, &doc.id, 1, &doc.payload)?;
                index_fts(
                    pool,
                    "mind_map",
                    &doc.id,
                    &doc.payload.title,
                    &fts_body,
                    &doc.payload.subject_code,
                )?;
                Ok(())
            })?;
        }
    }

    let canon_root = state
        .vault_root
        .canonicalize()
        .unwrap_or_else(|_| state.vault_root.clone());
    let mut files_data_urls = std::collections::HashMap::new();
    let now_ms = Utc::now().timestamp_millis();

    for (file_id, rel_path) in &doc.payload.files_manifest {
        if rel_path.contains("..") || std::path::Path::new(rel_path).is_absolute() {
            continue;
        }
        let target = state.vault_root.join(rel_path);
        if let Ok(canon_target) = target.canonicalize() {
            if canon_target.starts_with(&canon_root) {
                if let Ok(bytes) = std::fs::read(&canon_target) {
                    let mime = mime_from_rel_path(rel_path);
                    let b64 = encode_base64(&bytes);
                    files_data_urls.insert(
                        file_id.clone(),
                        HydratedMindMapFile {
                            id: file_id.clone(),
                            mime_type: mime.to_string(),
                            data_url: format!("data:{mime};base64,{b64}"),
                            created: now_ms,
                        },
                    );
                }
            }
        }
    }

    Ok(HydratedMindMapScene {
        doc,
        files_data_urls,
    })
}

#[tauri::command]
pub fn hydrate_mindmap_scene(
    state: State<'_, AppState>,
    map_id: String,
) -> Result<HydratedMindMapScene, AppError> {
    crate::commands::mindmap_ncert_news_cmd::hydrate_mindmap_scene_lan_core(&state, map_id)
}

pub(crate) fn save_mindmap_bundle_lan_core(state: &AppState, id: Option<String>, mut payload: MindMapPayload, new_files: std::collections::HashMap<String, MindMapNewFile>) -> Result<JsonDocument<MindMapPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let safe_map = sanitize_asset_segment(&doc_id, "map_id")?;

    for (file_id, file_data) in new_files {
        if payload.files_manifest.contains_key(&file_id) {
            continue;
        }
        let safe_file = sanitize_asset_segment(&file_id, "file_id")?;
        let (mime, raw_bytes) = decode_data_url(&file_data.data_url, &file_data.mime_type)?;
        let ext = validate_mindmap_image_bytes(&raw_bytes, &mime)?;
        let rel_path = format!("mindmap_assets/{safe_map}/{safe_file}.{ext}");
        let dest = safe_vault_join(&state.vault_root, &rel_path)?;
        std::fs::write(&dest, &raw_bytes)?;
        payload.files_manifest.insert(file_id, rel_path);
    }

    state.with_pool(|pool| {
        upsert_json(pool, Table::MindMaps, &doc_id, 1, &payload)?;
        let fts_body = extract_mindmap_fts_text(&payload);
        index_fts(
            pool,
            "mind_map",
            &doc_id,
            &payload.title,
            &fts_body,
            &payload.subject_code,
        )?;
        get_json(pool, Table::MindMaps, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Mind map not found".into()))
    })
}

#[tauri::command]
pub fn save_mindmap_bundle(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: MindMapPayload,
    new_files: std::collections::HashMap<String, MindMapNewFile>,
) -> Result<JsonDocument<MindMapPayload>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::save_mindmap_bundle_lan_core(&state, id, payload, new_files)
}

pub(crate) fn build_study_plan_mermaid_lan_core(state: &AppState, study_plan_id: String) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let plan: JsonDocument<StudyPlanPayload> =
            get_json(pool, Table::StudyPlans, &study_plan_id)?
                .ok_or_else(|| AppError::NotFound("Study plan not found".into()))?;
        Ok(build_mermaid_from_study_plan(&plan.payload))
    })
}

#[tauri::command]
pub fn build_study_plan_mermaid(
    state: State<'_, AppState>,
    study_plan_id: String,
) -> Result<String, AppError> {
    crate::commands::mindmap_ncert_news_cmd::build_study_plan_mermaid_lan_core(&state, study_plan_id)
}

pub(crate) fn get_or_seed_mindmap_library_lan_core(state: &AppState) -> Result<Vec<serde_json::Value>, AppError> {
    const KEY: &str = "mindmap_shape_library";
    const LIBRARY_SCHEMA_VERSION: i64 = 2;
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut stmt =
            conn.prepare("SELECT schema_version, payload FROM app_settings WHERE key = ?1")?;
        let mut rows = stmt.query(rusqlite::params![KEY])?;
        if let Some(row) = rows.next()? {
            let ver: i64 = row.get(0)?;
            let raw: String = row.get(1)?;
            if ver >= LIBRARY_SCHEMA_VERSION {
                if let Ok(parsed) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) {
                    if !parsed.is_empty() {
                        return Ok(parsed);
                    }
                }
            }
        }
        drop(rows);
        drop(stmt);

        let defaults = build_default_indian_curriculum_library();
        let now = Utc::now().to_rfc3339();
        let json_str = serde_json::to_string(&defaults)?;
        conn.execute(
            "INSERT INTO app_settings (key, schema_version, payload, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(key) DO UPDATE SET schema_version = excluded.schema_version, payload = excluded.payload, updated_at = excluded.updated_at",
            rusqlite::params![KEY, LIBRARY_SCHEMA_VERSION, json_str, now],
        )?;
        Ok(defaults)
    })
}

#[tauri::command]
pub fn get_or_seed_mindmap_library(
    state: State<'_, AppState>,
) -> Result<Vec<serde_json::Value>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::get_or_seed_mindmap_library_lan_core(&state)
}

fn build_default_indian_curriculum_library() -> Vec<serde_json::Value> {
    let mut hub = MindMapPayload {
        title: "Central Mind Map Hub".into(),
        class_id: "".into(),
        subject_code: "".into(),
        linked_study_plan_id: None,
        linked_ncert_chapter_id: None,
        linked_question_ids: vec![],
        engine_mode: "whiteboard".into(),
        scene_elements: vec![],
        app_state: json!({}),
        files_manifest: std::collections::HashMap::new(),
        mermaid_source: None,
        nodes: vec![
            json!({ "id": "hub_c", "position": { "x": 160, "y": 120 }, "data": { "label": "Core Topic", "nodeType": "root_topic" } }),
            json!({ "id": "hub_1", "position": { "x": 0, "y": 0 }, "data": { "label": "Definition" } }),
            json!({ "id": "hub_2", "position": { "x": 340, "y": 0 }, "data": { "label": "Formula / Rule" } }),
            json!({ "id": "hub_3", "position": { "x": 0, "y": 240 }, "data": { "label": "Examples" } }),
            json!({ "id": "hub_4", "position": { "x": 340, "y": 240 }, "data": { "label": "NCERT Qs" } }),
        ],
        edges: vec![
            json!({ "id": "he1", "source": "hub_c", "target": "hub_1" }),
            json!({ "id": "he2", "source": "hub_c", "target": "hub_2" }),
            json!({ "id": "he3", "source": "hub_c", "target": "hub_3" }),
            json!({ "id": "he4", "source": "hub_c", "target": "hub_4" }),
        ],
        viewport: json!({}),
    };
    let hub_els = convert_legacy_flow_to_scene_elements(&hub);
    hub.nodes.clear();
    hub.edges.clear();

    vec![
        json!({
            "id": "mcraft_lib_hub",
            "status": "published",
            "name": "Central Mind Map Hub",
            "created": 1734400000000i64,
            "elements": hub_els
        }),
        json!({
            "id": "mcraft_lib_ncert_card",
            "status": "published",
            "name": "NCERT Chapter Summary Card",
            "created": 1734400000000i64,
            "elements": convert_legacy_flow_to_scene_elements(&MindMapPayload {
                nodes: vec![json!({ "id": "nc_card", "position": { "x": 0, "y": 0 }, "data": { "label": "NCERT Chapter Summary — Key Formula & Exam Tip", "nodeType": "root_topic" } })],
                ..hub.clone()
            })
        }),
        json!({
            "id": "mcraft_lib_cycle",
            "status": "published",
            "name": "4-Step Process Cycle",
            "created": 1734400000000i64,
            "elements": convert_legacy_flow_to_scene_elements(&MindMapPayload {
                nodes: vec![
                    json!({ "id": "c1", "position": { "x": 120, "y": 0 }, "data": { "label": "1. Stage" } }),
                    json!({ "id": "c2", "position": { "x": 280, "y": 100 }, "data": { "label": "2. Stage" } }),
                    json!({ "id": "c3", "position": { "x": 120, "y": 200 }, "data": { "label": "3. Stage" } }),
                    json!({ "id": "c4", "position": { "x": -40, "y": 100 }, "data": { "label": "4. Stage" } }),
                ],
                edges: vec![
                    json!({ "id": "ce1", "source": "c1", "target": "c2" }),
                    json!({ "id": "ce2", "source": "c2", "target": "c3" }),
                    json!({ "id": "ce3", "source": "c3", "target": "c4" }),
                    json!({ "id": "ce4", "source": "c4", "target": "c1" }),
                ],
                ..hub.clone()
            })
        }),
        json!({
            "id": "mcraft_lib_timeline",
            "status": "published",
            "name": "History / Polity Timeline Strip",
            "created": 1734400000000i64,
            "elements": convert_legacy_flow_to_scene_elements(&MindMapPayload {
                nodes: vec![
                    json!({ "id": "t1", "position": { "x": 0, "y": 0 }, "data": { "label": "Event 1" } }),
                    json!({ "id": "t2", "position": { "x": 240, "y": 0 }, "data": { "label": "Event 2" } }),
                    json!({ "id": "t3", "position": { "x": 480, "y": 0 }, "data": { "label": "Event 3" } }),
                ],
                edges: vec![
                    json!({ "id": "te1", "source": "t1", "target": "t2" }),
                    json!({ "id": "te2", "source": "t2", "target": "t3" }),
                ],
                ..hub
            })
        }),
    ]
}

#[tauri::command]
pub fn upsert_mind_map(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: MindMapPayload,
) -> Result<JsonDocument<MindMapPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::MindMaps, &doc_id, 1, &payload)?;
        let fts_body = extract_mindmap_fts_text(&payload);
        index_fts(
            pool,
            "mind_map",
            &doc_id,
            &payload.title,
            &fts_body,
            &payload.subject_code,
        )?;
        get_json(pool, Table::MindMaps, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Mind map not found".into()))
    })
}

#[tauri::command]
pub fn list_mind_maps(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<MindMapPayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::MindMaps))
}

pub(crate) fn save_mindmap_asset_lan_core(state: &AppState, map_id: String, file_id: String, mime_type: String, raw_bytes: Vec<u8>) -> Result<String, AppError> {
    let safe_map = sanitize_asset_segment(&map_id, "map_id")?;
    let safe_file = sanitize_asset_segment(&file_id, "file_id")?;
    let ext = validate_mindmap_image_bytes(&raw_bytes, &mime_type)?;
    let rel_path = format!("mindmap_assets/{safe_map}/{safe_file}.{ext}");
    let dest = safe_vault_join(&state.vault_root, &rel_path)?;
    std::fs::write(&dest, &raw_bytes)?;
    Ok(rel_path)
}

#[tauri::command]
pub fn save_mindmap_asset(
    state: State<'_, AppState>,
    map_id: String,
    file_id: String,
    mime_type: String,
    raw_bytes: Vec<u8>,
) -> Result<String, AppError> {
    crate::commands::mindmap_ncert_news_cmd::save_mindmap_asset_lan_core(&state, map_id, file_id, mime_type, raw_bytes)
}

pub(crate) fn load_mindmap_asset_lan_core(state: &AppState, rel_path: String) -> Result<Vec<u8>, AppError> {
    if rel_path.contains("..") || std::path::Path::new(&rel_path).is_absolute() {
        return Err(AppError::Security(
            "Invalid asset path: traversal or absolute path rejected".into(),
        ));
    }
    let canon_root = state
        .vault_root
        .canonicalize()
        .unwrap_or_else(|_| state.vault_root.clone());
    let target = state.vault_root.join(&rel_path);
    let canon_target = target
        .canonicalize()
        .map_err(|_| AppError::NotFound("Mind map asset not found".into()))?;
    if !canon_target.starts_with(&canon_root) {
        return Err(AppError::Security(
            "Asset path escapes vault root boundary".into(),
        ));
    }
    Ok(std::fs::read(&canon_target)?)
}

#[tauri::command]
pub fn load_mindmap_asset(
    state: State<'_, AppState>,
    rel_path: String,
) -> Result<Vec<u8>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::load_mindmap_asset_lan_core(&state, rel_path)
}

pub(crate) fn generate_mind_map_from_study_plan_lan_core(state: &AppState, study_plan_id: String) -> Result<JsonDocument<MindMapPayload>, AppError> {
    state.with_pool(|pool| {
        let plan: JsonDocument<StudyPlanPayload> =
            get_json(pool, Table::StudyPlans, &study_plan_id)?
                .ok_or_else(|| AppError::NotFound("Study plan not found".into()))?;

        let mut nodes = vec![json!({
            "id": "root",
            "type": "default",
            "position": { "x": 300, "y": 40 },
            "data": { "label": plan.payload.title, "nodeType": "root_topic" }
        })];
        let mut edges = vec![];

        for (idx, wk) in plan.payload.weekly_blocks.iter().enumerate() {
            let nid = format!("wk_{}", wk.week_number);
            nodes.push(json!({
                "id": nid,
                "position": { "x": 80 + (idx as i32 * 220), "y": 180 },
                "data": { "label": format!("W{}: {}", wk.week_number, wk.title), "nodeType": "chapter" }
            }));
            edges.push(json!({
                "id": format!("e_root_{nid}"),
                "source": "root",
                "target": nid
            }));
        }

        let mermaid_source = build_mermaid_from_study_plan(&plan.payload);
        let mm_id = Uuid::new_v4().to_string();
        let payload = MindMapPayload {
            title: format!("{} — Mind Map", plan.payload.title),
            class_id: plan.payload.class_id.clone(),
            subject_code: plan.payload.subject_code.clone(),
            linked_study_plan_id: Some(study_plan_id),
            linked_ncert_chapter_id: None,
            linked_question_ids: Vec::new(),
            engine_mode: "whiteboard".to_string(),
            scene_elements: Vec::new(),
            app_state: json!({}),
            files_manifest: std::collections::HashMap::new(),
            mermaid_source: Some(mermaid_source),
            nodes,
            edges,
            viewport: json!({ "x": 0, "y": 0, "zoom": 1 }),
        };
        upsert_json(pool, Table::MindMaps, &mm_id, 1, &payload)?;
        let fts_body = extract_mindmap_fts_text(&payload);
        index_fts(
            pool,
            "mind_map",
            &mm_id,
            &payload.title,
            &fts_body,
            &payload.subject_code,
        )?;
        get_json(pool, Table::MindMaps, &mm_id)?
            .ok_or_else(|| AppError::NotFound("Mind map not found".into()))
    })
}

#[tauri::command]
pub fn generate_mind_map_from_study_plan(
    state: State<'_, AppState>,
    study_plan_id: String,
) -> Result<JsonDocument<MindMapPayload>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::generate_mind_map_from_study_plan_lan_core(&state, study_plan_id)
}

// --- NCERT Hub Commands ---
const SEED_NCERT_JSON: &str = include_str!("../../resources/ncert_catalog_1_12.json");

#[tauri::command]
pub fn list_ncert_books(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<NcertBookPayload>>, AppError> {
    state.with_pool(|pool| {
        let existing: Vec<JsonDocument<NcertBookPayload>> = list_json(pool, Table::NcertBooks)?;
        let has_live_catalog = existing
            .iter()
            .any(|b| b.id == "ncert_live_kn_fl_2026_c1_p1");
        if !has_live_catalog {
            // Remove stale legacy seed books and old KN FL placeholders that have no user work
            for old in &existing {
                let has_user_work = !old.payload.annotations.is_empty()
                    || !old.payload.highlights.is_empty()
                    || !old.payload.markups.is_empty()
                    || old.payload.local_pdf_relpath.is_some();
                let is_old_kn_placeholder = old.id.starts_with("ncert_live_kn_fl_c")
                    && !old.id.starts_with("ncert_live_kn_fl_c11")
                    && !old.id.starts_with("ncert_live_kn_fl_c12");
                if (!old.id.starts_with("ncert_live_") || is_old_kn_placeholder) && !has_user_work {
                    let _ = delete_by_id(pool, Table::NcertBooks, &old.id);
                }
            }

            #[derive(serde::Deserialize)]
            struct SeedBook {
                id: String,
                payload: NcertBookPayload,
            }
            let existing_ids: std::collections::HashSet<String> =
                existing.iter().map(|b| b.id.clone()).collect();
            let seeds: Vec<SeedBook> = serde_json::from_str(SEED_NCERT_JSON)?;
            for s in seeds {
                if existing_ids.contains(&s.id) {
                    continue;
                }
                upsert_json(pool, Table::NcertBooks, &s.id, 1, &s.payload)?;
                index_fts(
                    pool,
                    "ncert_book",
                    &s.id,
                    &s.payload.book_title,
                    &s.payload
                        .chapters
                        .iter()
                        .map(|c| c.title.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                    &s.payload.subject_category,
                )?;
            }
            return list_json(pool, Table::NcertBooks);
        }
        let mut refreshed = false;
        let has_stale_kn = existing.iter().any(|b| {
            b.id.starts_with("ncert_live_kn_fl_")
                && !b.payload.ncert_portal_url.contains("textbooks.karnataka.gov.in")
        });
        if has_stale_kn {
            #[derive(serde::Deserialize)]
            struct SeedBookUrl {
                id: String,
                payload: NcertBookPayload,
            }
            if let Ok(seeds) = serde_json::from_str::<Vec<SeedBookUrl>>(SEED_NCERT_JSON) {
                let seed_map: std::collections::HashMap<String, String> = seeds
                    .into_iter()
                    .filter(|s| s.id.starts_with("ncert_live_kn_fl_"))
                    .map(|s| (s.id, s.payload.ncert_portal_url))
                    .collect();
                for b in &existing {
                    if b.id.starts_with("ncert_live_kn_fl_")
                        && !b.payload.ncert_portal_url.contains("textbooks.karnataka.gov.in")
                    {
                        if let Some(new_url) = seed_map.get(&b.id) {
                            let mut updated = b.payload.clone();
                            updated.ncert_portal_url = new_url.clone();
                            let _ = upsert_json(pool, Table::NcertBooks, &b.id, 1, &updated);
                            refreshed = true;
                        }
                    }
                }
            }
        }
        if refreshed {
            return list_json(pool, Table::NcertBooks);
        }
        Ok(existing)
    })
}

fn extract_ncert_book_code(portal_url: &str) -> Option<String> {
    let q = portal_url.split('?').nth(1)?;
    let code = q.split('=').next()?.trim();
    if code.is_empty() {
        None
    } else {
        Some(code.to_lowercase())
    }
}

fn resolve_pdfreader_script() -> Option<std::path::PathBuf> {
    let candidates = [
        std::path::PathBuf::from("vendor/npm-pdfreader/mcraft-extract.mjs"),
        std::path::PathBuf::from("../vendor/npm-pdfreader/mcraft-extract.mjs"),
        std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../vendor/npm-pdfreader/mcraft-extract.mjs"
        )),
    ];
    candidates.into_iter().find(|p| p.exists())
}

async fn try_fetch_pdf_bytes(client: &reqwest::Client, pdf_url: &str) -> Result<Vec<u8>, AppError> {
    let req_res = client
        .get(pdf_url)
        .header("Referer", "https://ncert.nic.in/textbook.php")
        .header("Accept", "application/pdf,*/*")
        .send()
        .await;

    if let Ok(resp) = req_res {
        if resp.status().is_success() {
            let is_html = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_lowercase().contains("text/html"))
                .unwrap_or(false);
            if is_html {
                return Err(AppError::Validation(
                    "NCERT returned an HTML page instead of a PDF (this chapter or legacy edition may be archived/moved on ncert.nic.in)".into(),
                ));
            }
            let b = resp
                .bytes()
                .await
                .map_err(|e| AppError::Network(format!("Failed to read PDF body: {e}")))?
                .to_vec();
            if validate_pdf_bytes(&b).is_ok() {
                return Ok(b);
            }
        }
    }

    let curl_out = std::process::Command::new("curl")
        .args([
            "-fsSL",
            "--http1.1",
            "--retry",
            "2",
            "--max-time",
            "90",
            "-A",
            "Mozilla/5.0",
            "-e",
            "https://ncert.nic.in/textbook.php",
            pdf_url,
        ])
        .output()
        .map_err(|e| AppError::Network(format!("curl fallback failed: {e}")))?;

    if !curl_out.status.success() {
        let stderr = String::from_utf8_lossy(&curl_out.stderr);
        return Err(AppError::Network(format!(
            "NCERT server did not return a valid PDF for {} ({})",
            pdf_url,
            stderr.trim()
        )));
    }
    validate_pdf_bytes(&curl_out.stdout)?;
    Ok(curl_out.stdout)
}

async fn scrape_chapter_pdf_urls_from_portal(
    client: &reqwest::Client,
    portal_url: &str,
    book_code: &str,
) -> Vec<String> {
    let Ok(resp) = client.get(portal_url).send().await else {
        return Vec::new();
    };
    let Ok(html) = resp.text().await else {
        return Vec::new();
    };
    let code_lower = book_code.to_lowercase();
    let mut urls = Vec::new();
    let doc = scraper::Html::parse_document(&html);
    if let Ok(sel) = scraper::Selector::parse("a[href]") {
        for el in doc.select(&sel) {
            if let Some(href) = el.value().attr("href") {
                let href_lower = href.to_lowercase();
                if href_lower.contains(".pdf") && href_lower.contains(&code_lower) {
                    let full = if href.starts_with("http") {
                        href.to_string()
                    } else if href.starts_with('/') {
                        format!("https://ncert.nic.in{}", href)
                    } else {
                        format!("https://ncert.nic.in/textbook/{}", href.trim_start_matches("./"))
                    };
                    if !urls.contains(&full) {
                        urls.push(full);
                    }
                }
            }
        }
    }
    urls
}

fn replacement_ncert_codes(code: &str) -> Vec<&'static str> {
    match code {
        // Legacy -> NEP 2023/2026 NCERT codes currently live on ncert.nic.in
        "aemh1" => vec!["aejm1"],
        "ahmh1" => vec!["ahjm1"],
        "aeen1" => vec!["aemr1"],
        "ahhn1" => vec!["ahsr1"],
        "bemh1" => vec!["bejm1"],
        "bhmh1" => vec!["bhjm1"],
        "bhhn1" => vec!["bhsr1"],
        "been1" => vec!["bemr1"],
        "cemh1" => vec!["cejm1", "cemm1"],
        "chmh1" => vec!["chjm1", "chmm1"],
        "chhn1" => vec!["chvn1"],
        "ceen1" => vec!["cesa1"],
        "ceap1" => vec!["ceww1"],
        "chap1" => vec!["chww1"],
        "demh1" => vec!["demm1"],
        "eemh1" => vec!["eemm1"],
        "femh1" => vec!["fegp1"],
        "gemh1" => vec!["gegp1"],
        "hemh1" => vec!["hegp1"],
        "gkngp2" => vec!["gegp2"],
        _ => vec![],
    }
}

pub(crate) async fn download_ncert_chapter_pdf_lan_core(state: &AppState, book_id: String, chapter_number: u32) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    let book: JsonDocument<NcertBookPayload> = state.with_pool(|pool| {
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })?;

    let rel = format!("vault/ncert_local/{}_ch{}.pdf", book_id, chapter_number);
    let dest = safe_vault_join(&state.vault_root, &rel)?;

    let has_valid_cached = dest.exists()
        && std::fs::read(&dest)
            .map(|b| validate_pdf_bytes(&b).is_ok())
            .unwrap_or(false);

    if !has_valid_cached {
        let client = reqwest::Client::builder()
            .http1_only()
            .timeout(std::time::Duration::from_secs(90))
            .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36")
            .build()
            .map_err(|e| AppError::Network(e.to_string()))?;

        let portal_lower = book.payload.ncert_portal_url.to_lowercase();
        let bytes = if portal_lower.ends_with(".pdf") || portal_lower.contains(".pdf?") {
            try_fetch_pdf_bytes(&client, book.payload.ncert_portal_url.trim()).await?
        } else {
            let code = extract_ncert_book_code(&book.payload.ncert_portal_url).ok_or_else(|| {
                AppError::Validation(
                    "This state/regional textbook is hosted on an external portal rather than ncert.nic.in/textbook/pdf/. Click 'NCERT Portal' to download the PDF, then use 'Attach Local PDF' to read & markup offline.".into(),
                )
            })?;

            let mut candidate_codes = vec![code.clone()];
            for alt in replacement_ncert_codes(&code) {
                candidate_codes.push(alt.to_string());
            }

            let mut downloaded: Option<Vec<u8>> = None;
            let mut last_err: Option<AppError> = None;
            let mut last_url = String::new();

            for c in candidate_codes {
                let url = format!("https://ncert.nic.in/textbook/pdf/{}{:02}.pdf", c, chapter_number);
                last_url = url.clone();
                match try_fetch_pdf_bytes(&client, &url).await {
                    Ok(b) => {
                        downloaded = Some(b);
                        break;
                    }
                    Err(e) => last_err = Some(e),
                }
            }

            if downloaded.is_none() {
                let scraped_urls = scrape_chapter_pdf_urls_from_portal(
                    &client,
                    &book.payload.ncert_portal_url,
                    &code,
                )
                .await;
                if let Some(target_url) = scraped_urls
                    .get((chapter_number as usize).saturating_sub(1))
                    .or_else(|| scraped_urls.first())
                {
                    last_url = target_url.clone();
                    match try_fetch_pdf_bytes(&client, target_url).await {
                        Ok(b) => downloaded = Some(b),
                        Err(e) => last_err = Some(e),
                    }
                }
            }

            match downloaded {
                Some(b) => b,
                None => {
                    let err_msg = last_err
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "Unknown PDF error".into());
                    return Err(AppError::Validation(format!(
                        "{} (URL: {}). NCERT may have moved this book—try another chapter, open NCERT Portal, or Attach Local PDF.",
                        err_msg, last_url
                    )));
                }
            }
        };
        std::fs::write(&dest, &bytes)?;
    }

    state.with_pool(|pool| {
        patch_json_path(pool, Table::NcertBooks, &book_id, "$.local_pdf_relpath", &json!(rel))?;
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })
}

#[tauri::command]
pub async fn download_ncert_chapter_pdf(
    state: State<'_, AppState>,
    book_id: String,
    chapter_number: u32,
) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::download_ncert_chapter_pdf_lan_core(&state, book_id, chapter_number).await
}

fn resolve_ncert_pdf_path(
    state: &AppState,
    book_id: &str,
    chapter_number: Option<u32>,
) -> Result<(String, std::path::PathBuf), AppError> {
    let book: JsonDocument<NcertBookPayload> = state.with_pool(|pool| {
        get_json(pool, Table::NcertBooks, book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })?;

    let target_rel = if let Some(ch) = chapter_number {
        let ch_rel = format!("vault/ncert_local/{}_ch{}.pdf", book_id, ch);
        let ch_path = safe_vault_join(&state.vault_root, &ch_rel)?;
        if ch_path.exists() {
            ch_rel
        } else if let Some(ref manual_rel) = book.payload.local_pdf_relpath {
            // Only fall back to local_pdf_relpath if it is a general attached PDF (not another chapter's _chN.pdf)
            if !manual_rel.contains("_ch") {
                manual_rel.clone()
            } else {
                return Err(AppError::NotFound(format!(
                    "Chapter {} PDF is not downloaded yet.",
                    ch
                )));
            }
        } else {
            return Err(AppError::NotFound(format!(
                "Chapter {} PDF is not downloaded yet.",
                ch
            )));
        }
    } else {
        book.payload
            .local_pdf_relpath
            .clone()
            .ok_or_else(|| AppError::NotFound("No local or downloaded PDF attached for this book yet".into()))?
    };

    let pdf_path = safe_vault_join(&state.vault_root, &target_rel)?;
    if !pdf_path.exists() {
        return Err(AppError::NotFound("Attached PDF file does not exist on disk".into()));
    }
    Ok((target_rel, pdf_path))
}

pub(crate) fn read_ncert_pdf_bytes_vec_lan_core(state: &AppState, book_id: String, chapter_number: Option<u32>) -> Result<Vec<u8>, AppError> {
    let (_rel, pdf_path) = resolve_ncert_pdf_path(state, &book_id, chapter_number)?;
    let bytes = std::fs::read(&pdf_path)?;
    Ok(bytes)
}

pub(crate) fn read_ncert_pdf_bytes_lan_core(state: &AppState, book_id: String, chapter_number: Option<u32>) -> Result<tauri::ipc::Response, AppError> {
    let bytes = read_ncert_pdf_bytes_vec_lan_core(state, book_id, chapter_number)?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
pub fn read_ncert_pdf_bytes(
    state: State<'_, AppState>,
    book_id: String,
    chapter_number: Option<u32>,
) -> Result<tauri::ipc::Response, AppError> {
    crate::commands::mindmap_ncert_news_cmd::read_ncert_pdf_bytes_lan_core(&state, book_id, chapter_number)
}

fn group_pdf_items_into_lines(items: &[PdfTextItem]) -> Vec<PdfPageLine> {
    let mut sorted: Vec<PdfTextItem> = items.to_vec();
    sorted.sort_by(|a, b| {
        if (a.y - b.y).abs() > 0.45 {
            a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal)
        } else {
            a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal)
        }
    });

    let mut lines: Vec<PdfPageLine> = Vec::new();
    for item in sorted {
        let item_w = if item.w > 0.0 {
            item.w
        } else {
            item.text.len() as f64 * 0.45
        };
        let item_h = if item.h > 0.0 { item.h } else { 1.2 };
        let item_fs = if item.font_size > 0.0 {
            item.font_size
        } else {
            11.0
        };

        if let Some(last) = lines.last_mut() {
            if (last.y - item.y).abs() <= 0.45 {
                let gap = item.x - (last.x + last.w);
                let starts_punct = item
                    .text
                    .chars()
                    .next()
                    .is_some_and(|c| matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']'));
                let needs_space = gap > 0.18
                    && !last.text.ends_with(' ')
                    && !item.text.starts_with(' ')
                    && !starts_punct;
                if needs_space {
                    last.text.push(' ');
                }
                last.text.push_str(&item.text);
                let right = (last.x + last.w).max(item.x + item_w);
                last.w = right - last.x;
                last.font_size = last.font_size.max(item_fs);
                last.bold = last.bold || item.bold;
                continue;
            }
        }
        lines.push(PdfPageLine {
            text: item.text,
            x: item.x,
            y: item.y,
            w: item_w,
            h: item_h,
            font_size: item_fs,
            bold: item.bold,
            italic: item.italic,
        });
    }
    lines
}

pub(crate) fn convert_indic_script_bhasini_lan_core(text: String, source_script: Option<String>, target_lang: String, native_digits: Option<bool>) -> Result<String, AppError> {
    Ok(crate::engines::indic_pdf_decoder::convert_indic_script_bhasini(
        &text,
        source_script.as_deref(),
        &target_lang,
        native_digits.unwrap_or(false),
    ))
}

#[tauri::command]
pub fn convert_indic_script_bhasini(
    text: String,
    source_script: Option<String>,
    target_lang: String,
    native_digits: Option<bool>,
) -> Result<String, AppError> {
    crate::commands::mindmap_ncert_news_cmd::convert_indic_script_bhasini_lan_core(text, source_script, target_lang, native_digits)
}

pub(crate) fn decode_legacy_indic_text_lan_core(text: String, encoding: String) -> Result<String, AppError> {
    let out = match encoding.as_str() {
        "nudi_kannada" | "nudi" => crate::engines::indic_pdf_decoder::decode_nudi_kannada(&text),
        "kruti_dev" | "krutidev" => crate::engines::indic_pdf_decoder::decode_kruti_dev(&text),
        "bamini_tamil" | "bamini" => crate::engines::indic_pdf_decoder::decode_bamini_tamil(&text),
        _ => crate::engines::indic_pdf_decoder::normalize_indic_unicode(&text, ""),
    };
    Ok(out)
}

#[tauri::command]
pub fn decode_legacy_indic_text(text: String, encoding: String) -> Result<String, AppError> {
    crate::commands::mindmap_ncert_news_cmd::decode_legacy_indic_text_lan_core(text, encoding)
}

pub(crate) async fn read_ncert_pdf_pages_lan_core(state: &AppState, book_id: String, chapter_number: Option<u32>, force_ocr: Option<bool>, force_encoding: Option<String>, ocr_engine: Option<String>) -> Result<PdfReadResult, AppError> {
    let (target_rel, pdf_path) = resolve_ncert_pdf_path(&state, &book_id, chapter_number)?;
    let expected_lang = state
        .with_pool(|pool| {
            let book: Option<JsonDocument<NcertBookPayload>> =
                get_json(pool, Table::NcertBooks, &book_id)?;
            Ok(book.map(|b| b.payload.language_code).unwrap_or_default())
        })
        .unwrap_or_default();

    let script_path_opt = resolve_pdfreader_script();
    let force_ocr_flag = force_ocr.unwrap_or(false);
    let force_enc = force_encoding.unwrap_or_else(|| "auto".into());
    let engine_pref = crate::engines::ocr_pipeline::OcrEnginePreference::from_opt(ocr_engine.as_deref());

    tokio::task::spawn_blocking(move || -> Result<PdfReadResult, AppError> {
        let cache_path = pdf_path.with_extension("pdf.pages.v2.json");

        // 1. Instant v2 disk cache hit (only when not forcing OCR/re-decode)
        if !force_ocr_flag && force_enc == "auto" && cache_path.exists() {
            if let Ok(cached_bytes) = std::fs::read(&cache_path) {
                if let Ok(cached) = serde_json::from_slice::<PdfReadResult>(&cached_bytes) {
                    if cached.quality_score >= 0.55 {
                        return Ok(cached);
                    }
                }
            }
        }

        let font_names = crate::engines::indic_pdf_decoder::inspect_pdf_font_encodings(&pdf_path);
        let mut pages: Vec<PdfPageContent> = Vec::new();
        let mut parser_used = String::new();

        if !force_ocr_flag && force_enc != "ocr" {
            // Stage 1A: Prefer pdftotext (poppler) when available for full CMap/ToUnicode decoding
            if let Ok(pdftotext_out) = std::process::Command::new("pdftotext")
                .arg("-enc")
                .arg("UTF-8")
                .arg(&pdf_path)
                .arg("-")
                .output()
            {
                if pdftotext_out.status.success() {
                    let raw = String::from_utf8_lossy(&pdftotext_out.stdout);
                    if !raw.trim().is_empty() {
                        for (idx, page_str) in raw.split('\x0C').enumerate() {
                            if page_str.trim().is_empty() && idx > 0 {
                                continue;
                            }
                            let items: Vec<PdfTextItem> = page_str
                                .lines()
                                .enumerate()
                                .filter(|(_, l)| !l.trim().is_empty())
                                .map(|(li, l)| PdfTextItem {
                                    text: l.trim().to_string(),
                                    x: 2.5,
                                    y: 3.0 + (li as f64) * 1.4,
                                    w: 32.0,
                                    h: 1.0,
                                    font_size: 11.0,
                                    bold: false,
                                    italic: false,
                                })
                                .collect();
                            let lines = group_pdf_items_into_lines(&items);
                            pages.push(PdfPageContent {
                                page: (idx + 1) as u32,
                                width: 37.0,
                                height: 52.0,
                                items,
                                lines,
                            });
                        }
                        if !pages.is_empty() {
                            parser_used = "pdftotext (poppler)".into();
                        }
                    }
                }
            }

            // Stage 1B: Fallback to npm-pdfreader (real coordinates)
            if pages.is_empty() {
                if let Some(script_path) = script_path_opt {
                    if let Ok(out) = std::process::Command::new("node")
                        .arg(&script_path)
                        .arg(&pdf_path)
                        .output()
                    {
                        if out.status.success() {
                            #[derive(serde::Deserialize)]
                            struct ExtractedJson {
                                pages: Vec<PdfPageContent>,
                            }
                            if let Ok(parsed) = serde_json::from_slice::<ExtractedJson>(&out.stdout) {
                                if !parsed.pages.is_empty() {
                                    pages = parsed.pages;
                                    parser_used = "npm-pdfreader (pdf2json)".into();
                                }
                            }
                        }
                    }
                }
            }

            // Stage 1C: Fallback to Rust lopdf
            if pages.is_empty() {
                if let Ok(doc) = lopdf::Document::load(&pdf_path) {
                    for (idx, (page_num, _)) in doc.get_pages().into_iter().enumerate() {
                        let text = doc.extract_text(&[page_num]).unwrap_or_default();
                        let items: Vec<PdfTextItem> = text
                            .lines()
                            .enumerate()
                            .filter(|(_, line)| !line.trim().is_empty())
                            .map(|(li, line)| PdfTextItem {
                                text: line.trim().to_string(),
                                x: 2.5,
                                y: 3.0 + (li as f64) * 1.4,
                                w: 30.0,
                                h: 1.0,
                                font_size: 11.0,
                                bold: false,
                                italic: false,
                            })
                            .collect();
                        let lines = group_pdf_items_into_lines(&items);
                        pages.push(PdfPageContent {
                            page: (idx + 1) as u32,
                            width: 37.0,
                            height: 52.0,
                            items,
                            lines,
                        });
                    }
                    if !pages.is_empty() {
                        parser_used = "lopdf (rust-native)".into();
                    }
                }
            }
        }

        // Stage 2 & 3: Legacy font decoding + Bhasini 22-language Unicode normalization + Quality scoring
        let sample_text: String = pages
            .iter()
            .take(2)
            .flat_map(|p| p.items.iter().take(40).map(|it| it.text.as_str()))
            .collect::<Vec<_>>()
            .join(" ");

        let detected_encoding = if force_enc != "auto" && force_enc != "ocr" {
            force_enc.clone()
        } else {
            crate::engines::indic_pdf_decoder::detect_legacy_font_signature(
                &font_names,
                &sample_text,
                &expected_lang,
            )
            .to_string()
        };

        for page in &mut pages {
            for item in &mut page.items {
                let decoded = match detected_encoding.as_str() {
                    "nudi_kannada" => crate::engines::indic_pdf_decoder::decode_nudi_kannada(&item.text),
                    "kruti_dev" => crate::engines::indic_pdf_decoder::decode_kruti_dev(&item.text),
                    "bamini_tamil" => crate::engines::indic_pdf_decoder::decode_bamini_tamil(&item.text),
                    _ => item.text.clone(),
                };
                item.text = crate::engines::indic_pdf_decoder::normalize_indic_unicode(
                    &decoded,
                    &expected_lang,
                );
            }
            page.lines = group_pdf_items_into_lines(&page.items);
        }

        let norm_sample: String = pages
            .iter()
            .take(2)
            .flat_map(|p| p.items.iter().take(40).map(|it| it.text.as_str()))
            .collect::<Vec<_>>()
            .join(" ");
        let mut quality_score =
            crate::engines::indic_pdf_decoder::score_indic_text_quality(&norm_sample, &expected_lang);
        let mut final_encoding = detected_encoding;

        // Stage 4: Automatic Hybrid Indic OCR Fallback when quality_score < 0.55 or force_ocr
        if force_ocr_flag || force_enc == "ocr" || quality_score < 0.55 || pages.is_empty() {
            let tmp_dir = std::env::temp_dir().join(format!(
                "mcraft_ncert_ocr_{}",
                &crate::security::crypto::sha256_hex(target_rel.as_bytes())[..12]
            ));
            if let Ok(pngs) = crate::engines::ocr_pipeline::rasterize_pdf_to_pngs(&pdf_path, &tmp_dir) {
                let langs = vec![if expected_lang.is_empty() {
                    "auto".into()
                } else {
                    expected_lang.clone()
                }];
                if let Ok(hybrid) = crate::engines::ocr_pipeline::run_hybrid_indic_ocr(
                    &pngs,
                    &langs,
                    engine_pref,
                    &tmp_dir,
                ) {
                    if !hybrid.words.is_empty() {
                        let mut by_page: std::collections::BTreeMap<u32, Vec<PdfTextItem>> =
                            std::collections::BTreeMap::new();
                        for w in hybrid.words {
                            by_page.entry(w.page_number).or_default().push(PdfTextItem {
                                text: w.text,
                                x: (w.left as f64 / 24.0).clamp(0.0, 98.0),
                                y: (w.top as f64 / 24.0).clamp(0.0, 98.0),
                                w: (w.width as f64 / 24.0).max(1.0),
                                h: (w.height as f64 / 24.0).max(0.8),
                                font_size: 11.0,
                                bold: false,
                                italic: false,
                            });
                        }
                        pages = by_page
                            .into_iter()
                            .map(|(page_num, items)| {
                                let lines = group_pdf_items_into_lines(&items);
                                PdfPageContent {
                                    page: page_num,
                                    width: 100.0,
                                    height: 140.0,
                                    items,
                                    lines,
                                }
                            })
                            .collect();
                        parser_used = format!("ocr ({})", hybrid.engine_used);
                        final_encoding = format!("ocr_{}", hybrid.engine_used);
                        let ocr_sample: String = pages
                            .iter()
                            .take(2)
                            .flat_map(|p| p.items.iter().take(40).map(|it| it.text.as_str()))
                            .collect::<Vec<_>>()
                            .join(" ");
                        quality_score = crate::engines::indic_pdf_decoder::score_indic_text_quality(
                            &ocr_sample,
                            &expected_lang,
                        )
                        .max(0.75);
                    }
                }
            }
            let _ = std::fs::remove_dir_all(&tmp_dir);
        }

        if pages.is_empty() {
            return Err(AppError::ExternalTool("Unable to extract text from PDF".into()));
        }

        let result = PdfReadResult {
            source_path: target_rel,
            parser: if parser_used.is_empty() {
                "indic_pdf_decoder".into()
            } else {
                parser_used
            },
            detected_script: expected_lang.clone(),
            detected_encoding: final_encoding,
            quality_score,
            is_rtl: crate::engines::indic_pdf_decoder::is_rtl_language(&expected_lang),
            pages,
        };

        // Never cache low-quality/mojibake extractions
        if result.quality_score >= 0.55 {
            if let Ok(serialized) = serde_json::to_vec(&result) {
                let _ = std::fs::write(&cache_path, serialized);
            }
        }

        Ok(result)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("PDF extraction task failed: {e}")))?
}

#[tauri::command]
pub async fn read_ncert_pdf_pages(
    state: State<'_, AppState>,
    book_id: String,
    chapter_number: Option<u32>,
    force_ocr: Option<bool>,
    force_encoding: Option<String>,
    ocr_engine: Option<String>,
) -> Result<PdfReadResult, AppError> {
    crate::commands::mindmap_ncert_news_cmd::read_ncert_pdf_pages_lan_core(&state, book_id, chapter_number, force_ocr, force_encoding, ocr_engine).await
}

#[tauri::command]
pub fn attach_local_ncert_pdf(
    state: State<'_, AppState>,
    book_id: String,
    source_pdf_path: String,
) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    let bytes = std::fs::read(&source_pdf_path)?;
    validate_pdf_bytes(&bytes)?;
    let rel = format!("vault/ncert_local/{}.pdf", book_id);
    let dest = safe_vault_join(&state.vault_root, &rel)?;
    std::fs::write(dest, bytes)?;

    state.with_pool(|pool| {
        patch_json_path(pool, Table::NcertBooks, &book_id, "$.local_pdf_relpath", &json!(rel))?;
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn save_ncert_annotation_lan_core(state: &AppState, book_id: String, chapter_id: String, page: u32, note_text: String, x: Option<f64>, y: Option<f64>, color: Option<String>) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    state.with_pool(|pool| {
        let mut book: JsonDocument<NcertBookPayload> = get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))?;
        book.payload.annotations.push(NcertAnnotation {
            id: Uuid::new_v4().to_string(),
            chapter_id,
            page,
            note_text,
            x,
            y,
            color,
            created_at: Utc::now().to_rfc3339(),
        });
        upsert_json(pool, Table::NcertBooks, &book_id, 1, &book.payload)?;
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })
}

#[tauri::command]
pub fn save_ncert_annotation(
    state: State<'_, AppState>,
    book_id: String,
    chapter_id: String,
    page: u32,
    note_text: String,
    x: Option<f64>,
    y: Option<f64>,
    color: Option<String>,
) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::save_ncert_annotation_lan_core(&state, book_id, chapter_id, page, note_text, x, y, color)
}

pub(crate) fn delete_ncert_annotation_lan_core(state: &AppState, book_id: String, annotation_id: String) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    state.with_pool(|pool| {
        let mut book: JsonDocument<NcertBookPayload> = get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))?;
        book.payload.annotations.retain(|a| a.id != annotation_id);
        upsert_json(pool, Table::NcertBooks, &book_id, 1, &book.payload)?;
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })
}

#[tauri::command]
pub fn delete_ncert_annotation(
    state: State<'_, AppState>,
    book_id: String,
    annotation_id: String,
) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::delete_ncert_annotation_lan_core(&state, book_id, annotation_id)
}

pub(crate) fn save_ncert_highlight_lan_core(state: &AppState, book_id: String, highlight: NcertHighlight) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    state.with_pool(|pool| {
        let mut book: JsonDocument<NcertBookPayload> = get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))?;
        let mut h = highlight;
        if h.id.is_empty() {
            h.id = Uuid::new_v4().to_string();
        }
        if h.created_at.is_empty() {
            h.created_at = Utc::now().to_rfc3339();
        }
        book.payload.highlights.push(h);
        upsert_json(pool, Table::NcertBooks, &book_id, 1, &book.payload)?;
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })
}

#[tauri::command]
pub fn save_ncert_highlight(
    state: State<'_, AppState>,
    book_id: String,
    highlight: NcertHighlight,
) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::save_ncert_highlight_lan_core(&state, book_id, highlight)
}

pub(crate) fn delete_ncert_highlight_lan_core(state: &AppState, book_id: String, highlight_id: String) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    state.with_pool(|pool| {
        let mut book: JsonDocument<NcertBookPayload> = get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))?;
        book.payload.highlights.retain(|h| h.id != highlight_id);
        upsert_json(pool, Table::NcertBooks, &book_id, 1, &book.payload)?;
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })
}

#[tauri::command]
pub fn delete_ncert_highlight(
    state: State<'_, AppState>,
    book_id: String,
    highlight_id: String,
) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::delete_ncert_highlight_lan_core(&state, book_id, highlight_id)
}

pub(crate) fn save_ncert_markup_lan_core(state: &AppState, book_id: String, markup: NcertMarkup) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    state.with_pool(|pool| {
        let mut book: JsonDocument<NcertBookPayload> = get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))?;
        let mut m = markup;
        if m.id.is_empty() {
            m.id = Uuid::new_v4().to_string();
        }
        if m.created_at.is_empty() {
            m.created_at = Utc::now().to_rfc3339();
        }
        book.payload.markups.push(m);
        upsert_json(pool, Table::NcertBooks, &book_id, 1, &book.payload)?;
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })
}

#[tauri::command]
pub fn save_ncert_markup(
    state: State<'_, AppState>,
    book_id: String,
    markup: NcertMarkup,
) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::save_ncert_markup_lan_core(&state, book_id, markup)
}

pub(crate) fn upsert_ncert_markup_lan_core(state: &AppState, book_id: String, markup: NcertMarkup) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    state.with_pool(|pool| {
        let mut book: JsonDocument<NcertBookPayload> = get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))?;
        let mut m = markup;
        if m.id.is_empty() {
            m.id = Uuid::new_v4().to_string();
        }
        if m.created_at.is_empty() {
            m.created_at = Utc::now().to_rfc3339();
        }
        if let Some(existing) = book.payload.markups.iter_mut().find(|item| item.id == m.id) {
            *existing = m;
        } else {
            book.payload.markups.push(m);
        }
        upsert_json(pool, Table::NcertBooks, &book_id, 1, &book.payload)?;
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })
}

#[tauri::command]
pub fn upsert_ncert_markup(
    state: State<'_, AppState>,
    book_id: String,
    markup: NcertMarkup,
) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::upsert_ncert_markup_lan_core(&state, book_id, markup)
}

pub(crate) fn replace_chapter_markups_lan_core(state: &AppState, book_id: String, chapter_id: String, highlights: Vec<NcertHighlight>, markups: Vec<NcertMarkup>) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    state.with_pool(|pool| {
        let mut book: JsonDocument<NcertBookPayload> = get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))?;
        book.payload.highlights.retain(|h| h.chapter_id != chapter_id);
        book.payload.highlights.extend(highlights);
        book.payload.markups.retain(|m| m.chapter_id != chapter_id);
        book.payload.markups.extend(markups);
        upsert_json(pool, Table::NcertBooks, &book_id, 1, &book.payload)?;
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })
}

#[tauri::command]
pub fn replace_chapter_markups(
    state: State<'_, AppState>,
    book_id: String,
    chapter_id: String,
    highlights: Vec<NcertHighlight>,
    markups: Vec<NcertMarkup>,
) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::replace_chapter_markups_lan_core(&state, book_id, chapter_id, highlights, markups)
}

#[tauri::command]
pub fn save_exported_pdf_bytes(
    dest_path: String,
    pdf_bytes: Vec<u8>,
) -> Result<String, AppError> {
    validate_pdf_bytes(&pdf_bytes)?;
    let path = std::path::PathBuf::from(&dest_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, &pdf_bytes)?;
    Ok(dest_path)
}

pub(crate) fn delete_ncert_markup_lan_core(state: &AppState, book_id: String, markup_id: String) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    state.with_pool(|pool| {
        let mut book: JsonDocument<NcertBookPayload> = get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))?;
        book.payload.markups.retain(|m| m.id != markup_id);
        upsert_json(pool, Table::NcertBooks, &book_id, 1, &book.payload)?;
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })
}

#[tauri::command]
pub fn delete_ncert_markup(
    state: State<'_, AppState>,
    book_id: String,
    markup_id: String,
) -> Result<JsonDocument<NcertBookPayload>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::delete_ncert_markup_lan_core(&state, book_id, markup_id)
}

// --- Indian Education Board News Commands ---
const SEED_BOARDS_JSON: &str = include_str!("../../resources/indian_boards_feeds.json");

pub(crate) fn list_board_sources_lan_core() -> Result<Vec<BoardFeedSource>, AppError> {
    let sources: Vec<BoardFeedSource> = serde_json::from_str(SEED_BOARDS_JSON)?;
    Ok(sources)
}

#[tauri::command]
pub fn list_board_sources() -> Result<Vec<BoardFeedSource>, AppError> {
    crate::commands::mindmap_ncert_news_cmd::list_board_sources_lan_core()
}

pub(crate) async fn refresh_board_news_lan_core(state: &AppState, board_code_filter: Option<String>, state_code_filter: Option<String>) -> Result<usize, AppError> {
    let sources: Vec<BoardFeedSource> = serde_json::from_str(SEED_BOARDS_JSON)?;
    let filtered: Vec<BoardFeedSource> = sources
        .into_iter()
        .filter(|src| {
            if let Some(ref f) = board_code_filter {
                if &src.board_code != f {
                    return false;
                }
            }
            if let Some(ref sc) = state_code_filter {
                if src.state_code.as_deref() != Some(sc.as_str()) {
                    return false;
                }
            }
            true
        })
        .collect();

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(6));
    let mut join_set = tokio::task::JoinSet::new();
    for src in filtered {
        let permit = sem.clone();
        join_set.spawn(async move {
            let _guard = permit.acquire_owned().await.ok()?;
            fetch_board_source(&src).await.ok()
        });
    }

    let mut fetched_items: Vec<BoardNewsPayload> = Vec::new();
    while let Some(res) = join_set.join_next().await {
        if let Ok(Some(mut items)) = res {
            fetched_items.append(&mut items);
        }
    }

    let count = fetched_items.len();
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let tx = conn.unchecked_transaction()?;
        let now = Utc::now().to_rfc3339();
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO board_news (id, schema_version, payload, created_at, updated_at)
                 VALUES (?1, 1, ?2, ?3, ?3)
                 ON CONFLICT(id) DO UPDATE SET
                     schema_version = excluded.schema_version,
                     payload = excluded.payload,
                     updated_at = excluded.updated_at",
            )?;
            for item in &fetched_items {
                let id = format!("news_{}", &item.content_hash[..16]);
                let json_str = serde_json::to_string(item)?;
                stmt.execute(rusqlite::params![id, json_str, now])?;
                let _ = crate::storage::repo::index_fts_tx(
                    &tx,
                    "board_news",
                    &id,
                    &item.title,
                    &item.summary_text,
                    &item.board_code,
                );
            }
        }
        tx.commit()?;
        Ok(count)
    })
}

#[tauri::command]
pub async fn refresh_board_news(
    state: State<'_, AppState>,
    board_code_filter: Option<String>,
    state_code_filter: Option<String>,
) -> Result<usize, AppError> {
    crate::commands::mindmap_ncert_news_cmd::refresh_board_news_lan_core(&state, board_code_filter, state_code_filter).await
}

pub fn seed_board_news_if_empty(conn: &rusqlite::Connection) -> Result<bool, AppError> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM board_news", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(false);
    }
    let sources: Vec<BoardFeedSource> = serde_json::from_str(SEED_BOARDS_JSON)?;
    let now = Utc::now().to_rfc3339();
    let published = now[..10].to_string();
    let tx = conn.unchecked_transaction()?;
    {
        let mut stmt = tx.prepare_cached(
            "INSERT INTO board_news (id, schema_version, payload, created_at, updated_at)
             VALUES (?1, 1, ?2, ?3, ?3)
             ON CONFLICT(id) DO UPDATE SET
                 schema_version = excluded.schema_version,
                 payload = excluded.payload,
                 updated_at = excluded.updated_at",
        )?;
        for src in sources {
            let title = format!("{} — Official Circulars & Exam Updates Portal", src.board_name);
            let hash = crate::security::crypto::sha256_hex(
                format!("seed_{}_{}", src.board_code, src.feed_url).as_bytes(),
            );
            let id = format!("news_{}", &hash[..16]);
            let payload = BoardNewsPayload {
                board_code: src.board_code.clone(),
                board_name: src.board_name.clone(),
                board_tier: src.board_tier.clone(),
                state_code: src.state_code.clone(),
                state_name: src.state_name.clone(),
                region: src.region.clone(),
                title,
                summary_text: format!(
                    "Official {} portal ({}) for syllabus, model papers, and board notifications.",
                    src.state_name.as_deref().unwrap_or("India"),
                    src.board_name
                ),
                circular_url: src.feed_url.clone(),
                content_hash: hash,
                published_at: published.clone(),
                class_tags: vec!["Class 10".into(), "Class 12".into()],
                is_bookmarked: 0,
            };
            let json_str = serde_json::to_string(&payload)?;
            stmt.execute(rusqlite::params![id, json_str, now])?;
        }
    }
    tx.commit()?;
    Ok(true)
}

#[tauri::command]
pub fn list_board_news(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<BoardNewsPayload>>, AppError> {
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let _ = seed_board_news_if_empty(&conn)?;
        drop(conn);
        list_json(pool, Table::BoardNews)
    })
}

pub(crate) fn toggle_bookmark_news_lan_core(state: &AppState, news_id: String, is_bookmarked: i32) -> Result<(), AppError> {
    state.with_pool(|pool| {
        patch_json_path(
            pool,
            Table::BoardNews,
            &news_id,
            "$.is_bookmarked",
            &json!(is_bookmarked),
        )
    })
}

#[tauri::command]
pub fn toggle_bookmark_news(
    state: State<'_, AppState>,
    news_id: String,
    is_bookmarked: i32,
) -> Result<(), AppError> {
    crate::commands::mindmap_ncert_news_cmd::toggle_bookmark_news_lan_core(&state, news_id, is_bookmarked)
}

// --- NCERT Q&A Dataset Import & Question Diagram Commands ---

#[tauri::command]
pub fn import_ncert_qa_bundle(
    state: State<'_, AppState>,
    file_path: Option<String>,
    raw_content: Option<String>,
    format_hint: Option<String>,
    dry_run: bool,
) -> Result<crate::engines::ncert_qa_importer::NcertQaImportSummary, AppError> {
    let raw = if let Some(text) = raw_content.filter(|s| !s.trim().is_empty()) {
        text
    } else if let Some(path) = file_path.filter(|s| !s.trim().is_empty()) {
        std::fs::read_to_string(&path)
            .map_err(|e| AppError::Validation(format!("Failed to read dataset file: {e}")))?
    } else {
        return Err(AppError::Validation(
            "Provide either a dataset file path or pasted JSON/JSONL/CSV content.".into(),
        ));
    };
    state.with_pool(|pool| {
        crate::engines::ncert_qa_importer::import_ncert_qa_from_str(
            pool,
            &raw,
            format_hint.as_deref(),
            dry_run,
        )
    })
}

#[tauri::command]
pub fn list_ncert_qa_coverage(
    state: State<'_, AppState>,
) -> Result<Vec<crate::engines::ncert_qa_importer::NcertQaCoverageRow>, AppError> {
    state.with_pool(crate::engines::ncert_qa_importer::compute_ncert_qa_coverage)
}

#[tauri::command]
pub fn render_question_diagram_svg(
    diagram: crate::domain::test_exam::QuestionDiagram,
    mode: String,
    lang_code: Option<String>,
) -> Result<String, AppError> {
    Ok(crate::engines::diagram_svg::render_question_diagram_svg(
        &diagram,
        &mode,
        lang_code.as_deref().unwrap_or("en"),
    ))
}

#[tauri::command]
pub fn sanitize_excalidraw_diagram_svgs(
    question_svg: String,
    solution_svg: Option<String>,
) -> Result<crate::engines::diagram_svg::SanitizedDiagramSvgs, AppError> {
    Ok(crate::engines::diagram_svg::sanitize_excalidraw_svgs(
        &question_svg,
        solution_svg.as_deref(),
    ))
}

#[tauri::command]
pub async fn hf_list_dataset_splits(
    dataset: String,
    hf_token: Option<String>,
) -> Result<crate::engines::huggingface_datasets::HfDatasetSplitsResult, AppError> {
    crate::engines::huggingface_datasets::list_hf_dataset_splits(&dataset, hf_token.as_deref()).await
}

#[tauri::command]
pub async fn hf_fetch_and_import_dataset(
    state: State<'_, AppState>,
    request: crate::engines::huggingface_datasets::HfDatasetImportRequest,
) -> Result<crate::engines::huggingface_datasets::HfDatasetImportResult, AppError> {
    let (jsonl, rows_fetched, num_rows_total, features, endpoint_used) =
        crate::engines::huggingface_datasets::fetch_hf_rows_as_jsonl(&request).await?;
    state.with_pool(|pool| {
        crate::engines::huggingface_datasets::import_hf_jsonl_into_pool(
            pool,
            &request,
            &jsonl,
            rows_fetched,
            num_rows_total,
            features,
            endpoint_used,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::db::init_pool;
    use crate::storage::repo::search_fts;

    #[test]
    fn test_mindmap_asset_validation_and_traversal_rejection() {
        assert!(sanitize_asset_segment("../etc", "map_id").is_err());
        assert!(sanitize_asset_segment("map/1", "map_id").is_err());
        assert!(sanitize_asset_segment("", "file_id").is_err());
        assert_eq!(sanitize_asset_segment("map_10-a", "map_id").unwrap(), "map_10-a");

        assert!(validate_mindmap_image_bytes(b"not-an-image", "image/png").is_err());
        assert!(validate_mindmap_image_bytes(b"", "image/png").is_err());
        assert_eq!(
            validate_mindmap_image_bytes(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A], "image/png").unwrap(),
            "png"
        );
        assert_eq!(
            validate_mindmap_image_bytes(&[0xFF, 0xD8, 0xFF, 0xE0], "image/jpeg").unwrap(),
            "jpg"
        );
        assert_eq!(
            validate_mindmap_image_bytes(b"<svg xmlns='http://www.w3.org/2000/svg'></svg>", "image/svg+xml").unwrap(),
            "svg"
        );
    }

    #[test]
    fn test_mindmap_fts5_element_text_indexing() {
        let db_path = std::env::temp_dir().join(format!("mcraft_mm_fts_{}.db", Uuid::new_v4()));
        let test_key = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let pool = init_pool(&db_path, test_key.to_string()).unwrap();

        let payload = MindMapPayload {
            title: "Class 10 Quadratic Equations".into(),
            class_id: "cls_10_a".into(),
            subject_code: "MATH".into(),
            linked_study_plan_id: None,
            linked_ncert_chapter_id: None,
            linked_question_ids: vec![],
            engine_mode: "whiteboard".into(),
            scene_elements: vec![
                json!({ "id": "t1", "type": "text", "text": "Discriminant b^2 - 4ac", "isDeleted": false }),
                json!({ "id": "t2", "type": "text", "text": "DeletedSecretPhrase", "isDeleted": true }),
            ],
            app_state: json!({}),
            files_manifest: std::collections::HashMap::new(),
            mermaid_source: None,
            nodes: vec![],
            edges: vec![],
            viewport: json!({ "x": 0, "y": 0, "zoom": 1 }),
        };

        upsert_json(&pool, Table::MindMaps, "mm_1", 1, &payload).unwrap();
        let body = extract_mindmap_fts_text(&payload);
        assert!(body.contains("Discriminant"));
        assert!(!body.contains("DeletedSecretPhrase"));
        index_fts(&pool, "mind_map", "mm_1", &payload.title, &body, &payload.subject_code).unwrap();

        let hits = search_fts(&pool, "Discriminant", 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].entity_id, "mm_1");

        let deleted_hits = search_fts(&pool, "DeletedSecretPhrase", 10).unwrap();
        assert!(deleted_hits.is_empty());
    }

    #[test]
    fn test_rust_base64_and_legacy_flow_migration() {
        let sample = b"MCraft\x89PNG\r\n\x1a\nhello";
        let b64 = encode_base64(sample);
        assert_eq!(decode_base64(&b64).unwrap(), sample);

        let url = format!("data:image/png;base64,{b64}");
        let (mime, decoded) = decode_data_url(&url, "application/octet-stream").unwrap();
        assert_eq!(mime, "image/png");
        assert_eq!(decoded, sample);

        let legacy = MindMapPayload {
            title: "Legacy".into(),
            class_id: "cls_10_a".into(),
            subject_code: "MATH".into(),
            linked_study_plan_id: None,
            linked_ncert_chapter_id: None,
            linked_question_ids: vec![],
            engine_mode: "legacy_flow".into(),
            scene_elements: vec![],
            app_state: json!({}),
            files_manifest: std::collections::HashMap::new(),
            mermaid_source: None,
            nodes: vec![
                json!({ "id": "n1", "position": { "x": 100, "y": 20 }, "data": { "label": "Root", "nodeType": "root_topic" } }),
                json!({ "id": "n2", "position": { "x": 100, "y": 150 }, "data": { "label": "Child" } }),
            ],
            edges: vec![json!({ "id": "e1", "source": "n1", "target": "n2" })],
            viewport: json!({}),
        };
        let converted = convert_legacy_flow_to_scene_elements(&legacy);
        // 2 rectangles + 2 bound text elements + 1 arrow = 5 elements
        assert_eq!(converted.len(), 5);
        let arrow = converted.iter().find(|e| e["type"] == "arrow").unwrap();
        assert_eq!(arrow["elbowed"], false);
        assert!(arrow["width"].as_f64().unwrap() >= 0.0);
        assert!(arrow["height"].as_f64().unwrap() >= 0.0);
        let arrow_id = arrow["id"].as_str().unwrap();
        for rect in converted.iter().filter(|e| e["type"] == "rectangle") {
            let bound = rect["boundElements"].as_array().unwrap();
            assert!(
                bound.iter().any(|b| b["id"] == arrow_id && b["type"] == "arrow"),
                "rectangle {} missing bound arrow {}",
                rect["id"],
                arrow_id
            );
        }
    }

    #[test]
    fn test_nearest_rect_anchors_horizontal_and_upward() {
        // Target to the right: source right-mid -> target left-mid
        let (sx, sy, ex, ey) = nearest_rect_anchors((0.0, 0.0, 100.0, 60.0), (200.0, 0.0, 100.0, 60.0));
        assert_eq!((sx, sy, ex, ey), (100.0, 30.0, 200.0, 30.0));
        // Target above: source top-mid -> target bottom-mid
        let (sx, sy, ex, ey) = nearest_rect_anchors((0.0, 200.0, 100.0, 60.0), (0.0, 0.0, 100.0, 60.0));
        assert_eq!((sx, sy, ex, ey), (50.0, 200.0, 50.0, 60.0));
    }

    #[test]
    fn test_legacy_ncert_markup_deserialization() {
        let legacy_markup_json = r##"{
            "id": "mk_1",
            "chapter_id": "ch_1",
            "page": 2,
            "kind": "pen",
            "color": "#ef4444",
            "points": [[10.0, 20.0], [30.0, 40.0]],
            "created_at": "2026-12-01T00:00:00Z"
        }"##;
        let parsed: NcertMarkup = serde_json::from_str(legacy_markup_json).unwrap();
        assert_eq!(parsed.id, "mk_1");
        assert_eq!(parsed.stroke_width, 2.0);
        assert_eq!(parsed.opacity, 1.0);
        assert_eq!(parsed.rotation_deg, 0.0);
        assert!(parsed.bbox.is_none());
        assert!(parsed.text_content.is_none());
        assert!(parsed.asset_data_url.is_none());
        assert!(parsed.stamp_kind.is_none());

        let legacy_ann_json = r#"{
            "id": "ann_1",
            "chapter_id": "ch_1",
            "page": 1,
            "note_text": "Important theorem",
            "created_at": "2026-12-01T00:00:00Z"
        }"#;
        let parsed_ann: NcertAnnotation = serde_json::from_str(legacy_ann_json).unwrap();
        assert_eq!(parsed_ann.note_text, "Important theorem");
        assert!(parsed_ann.x.is_none());
        assert!(parsed_ann.y.is_none());
        assert!(parsed_ann.color.is_none());
    }
}
