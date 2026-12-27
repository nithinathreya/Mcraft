use crate::domain::ncert::NcertBookPayload;
use crate::domain::slideshow::{
    SlideDeckPayload, SlideDeckRecord, SlideEngineStatus, SlideExportRequest, SlideImportResult,
};
use crate::domain::study_plan::StudyPlanPayload;
use crate::domain::test_exam::QuestionPayload;
use crate::engines::slideshow_engine::{
    atomic_write_file, build_export_params, convert_deck, deck_dir_safe, extract_fts_text,
    extract_sections, extract_slide_count, get_engine_status, inspect_deck_info,
    inspect_slide_shapes as engine_inspect_slide_shapes, list_commands, reject_image_save_extension,
    render_slide_pngs, render_transition_frames, run_cli_commands, slides_vault_root,
    validate_deck_id, validate_zip_magic,
};
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{delete_by_id, get_json, index_fts, list_json, upsert_json, JsonDocument, Table};
use serde_json::{json, Value};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;

fn doc_to_record(doc: JsonDocument<SlideDeckPayload>) -> SlideDeckRecord {
    SlideDeckRecord {
        id: doc.id,
        payload: doc.payload,
        created_at: doc.created_at,
        updated_at: doc.updated_at,
    }
}

fn index_deck_fts(
    state: &AppState,
    deck_id: &str,
    payload: &SlideDeckPayload,
    body_text: &str,
) -> Result<(), AppError> {
    let tags = format!(
        "slideshow presentation {} {} {}",
        payload.class_id,
        payload.subject_code,
        payload.tags.join(" ")
    );
    state.with_pool(|pool| {
        index_fts(
            pool,
            "slideshow",
            deck_id,
            &payload.title,
            body_text,
            &tags,
        )
    })
}

fn render_first_thumb(deck_path: &std::path::Path, dir: &std::path::Path) -> Option<PathBuf> {
    let thumb_path = dir.join("thumb.png");
    let rendered = render_slide_pngs(deck_path, &thumb_path, Some(0), Some(0.5), false).ok()?;
    rendered.into_iter().next()
}

fn persist_new_deck(
    state: &AppState,
    deck_id: String,
    mut payload: SlideDeckPayload,
    deck_path: PathBuf,
    dir: PathBuf,
) -> Result<SlideDeckRecord, AppError> {
    let info = inspect_deck_info(&deck_path).unwrap_or_else(|_| json!({}));
    let slide_count = extract_slide_count(&info);
    let sections = extract_sections(&info);
    let fts_body = extract_fts_text(&info);
    let thumb_rel = render_first_thumb(&deck_path, &dir)
        .map(|_| format!("vault/slides/{deck_id}/thumb.png"));

    payload.slide_count = slide_count;
    payload.sections = sections;
    payload.deck_rel_path = format!("vault/slides/{deck_id}/deck.deckcraft");
    payload.thumbnail_rel_path = thumb_rel;

    let saved = state.with_pool(|pool| {
        upsert_json(pool, Table::Presentations, &deck_id, 1, &payload)?;
        let doc: JsonDocument<SlideDeckPayload> = get_json(pool, Table::Presentations, &deck_id)?
            .ok_or_else(|| AppError::Database("Failed to read saved presentation".into()))?;
        Ok(doc_to_record(doc))
    })?;

    let _ = index_deck_fts(state, &deck_id, &saved.payload, &fts_body);
    Ok(saved)
}

pub(crate) async fn get_slide_engine_status_lan_core(state: &AppState) -> Result<SlideEngineStatus, AppError> {
    let root = state.vault_root.clone();
    tokio::task::spawn_blocking(move || get_engine_status(&root))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Status task failed: {e}")))
}

#[tauri::command]
pub async fn get_slide_engine_status(
    state: State<'_, AppState>,
) -> Result<SlideEngineStatus, AppError> {
    crate::commands::slideshow_cmd::get_slide_engine_status_lan_core(&state).await
}

#[tauri::command]
pub async fn list_slide_decks(
    state: State<'_, AppState>,
    class_id: Option<String>,
    subject_code: Option<String>,
) -> Result<Vec<SlideDeckRecord>, AppError> {
    state.with_pool(|pool| {
        let mut docs: Vec<JsonDocument<SlideDeckPayload>> = list_json(pool, Table::Presentations)?;
        docs.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        let out = docs
            .into_iter()
            .filter(|d| {
                class_id
                    .as_deref()
                    .filter(|c| !c.is_empty() && *c != "all")
                    .is_none_or(|c| d.payload.class_id == c)
            })
            .filter(|d| {
                subject_code
                    .as_deref()
                    .filter(|s| !s.is_empty() && *s != "all")
                    .is_none_or(|s| d.payload.subject_code.eq_ignore_ascii_case(s))
            })
            .map(doc_to_record)
            .collect();
        Ok(out)
    })
}

async fn persist_new_ir_deck(
    state: &AppState,
    deck_id: String,
    mut payload: SlideDeckPayload,
    ir: crate::engines::slide_studio_rs::SlideDeckIr,
    dir: PathBuf,
) -> Result<SlideDeckRecord, AppError> {
    let dir_clone = dir.clone();
    let ir_clone = ir.clone();
    let deck_id_for_thumb = deck_id.clone();
    let thumb_rel = tokio::task::spawn_blocking(move || {
        let _ = std::fs::create_dir_all(&dir_clone);
        // Best-effort sync to legacy .deckcraft archive (never fails when CLI is absent)
        let _ = crate::engines::slide_studio_rs::sync_ir_to_deckcraft(&dir_clone, &ir_clone, false);
        let dp = dir_clone.join("deck.deckcraft");
        if dp.is_file() {
            render_first_thumb(&dp, &dir_clone)
                .map(|_| format!("vault/slides/{deck_id_for_thumb}/thumb.png"))
        } else {
            None
        }
    })
    .await
    .ok()
    .flatten();

    crate::engines::slide_studio_rs::save_ir_atomic(&state.vault_root, &deck_id, &ir)?;
    payload.slide_count = crate::engines::slide_studio_rs::count_ir_slides(&ir);
    payload.sections = crate::engines::slide_studio_rs::extract_ir_sections(&ir);
    payload.theme_id = ir.theme_id.clone();
    payload.deck_rel_path = format!("vault/slides/{deck_id}/deck.deckcraft");
    payload.thumbnail_rel_path = thumb_rel;
    let fts_body = crate::engines::slide_studio_rs::extract_ir_fts_text(&ir);

    let saved = state.with_pool(|pool| {
        upsert_json(pool, Table::Presentations, &deck_id, 1, &payload)?;
        let doc: JsonDocument<SlideDeckPayload> = get_json(pool, Table::Presentations, &deck_id)?
            .ok_or_else(|| AppError::Database("Failed to read saved presentation".into()))?;
        Ok(doc_to_record(doc))
    })?;
    let _ = index_deck_fts(state, &deck_id, &saved.payload, &fts_body);
    Ok(saved)
}

pub(crate) async fn create_slide_deck_lan_core(state: &AppState, title: String, class_id: String, subject_code: String, template: Option<String>, theme_id: Option<String>) -> Result<SlideDeckRecord, AppError> {
    let deck_id = format!("deck_{}", Uuid::new_v4().simple());
    let dir = deck_dir_safe(&state.vault_root, &deck_id)?;
    let ir = crate::engines::slide_studio_rs::build_starter_ir(
        &title,
        template.as_deref(),
        theme_id.as_deref(),
    );

    let payload = SlideDeckPayload {
        title,
        class_id,
        subject_code,
        theme_id: ir.theme_id.clone(),
        aspect_ratio: "16:9".into(),
        slide_count: crate::engines::slide_studio_rs::count_ir_slides(&ir),
        sections: Vec::new(),
        custom_shows: Vec::new(),
        linked_study_plan_id: None,
        linked_ncert_book_id: None,
        linked_ncert_chapter_id: None,
        linked_mindmap_id: None,
        linked_question_ids: Vec::new(),
        deck_rel_path: format!("vault/slides/{deck_id}/deck.deckcraft"),
        thumbnail_rel_path: None,
        tags: template.into_iter().collect(),
    };

    persist_new_ir_deck(&state, deck_id, payload, ir, dir).await
}

#[tauri::command]
pub async fn create_slide_deck(
    state: State<'_, AppState>,
    title: String,
    class_id: String,
    subject_code: String,
    template: Option<String>,
    theme_id: Option<String>,
) -> Result<SlideDeckRecord, AppError> {
    crate::commands::slideshow_cmd::create_slide_deck_lan_core(&state, title, class_id, subject_code, template, theme_id).await
}

pub(crate) async fn read_slide_deck_bytes_lan_core(state: &AppState, deck_id: String) -> Result<Vec<u8>, AppError> {
    let dir = deck_dir_safe(&state.vault_root, &deck_id)?;
    let deck_path = dir.join("deck.deckcraft");
    if !deck_path.exists() {
        return Err(AppError::NotFound("Presentation archive not found".into()));
    }
    tokio::task::spawn_blocking(move || std::fs::read(&deck_path).map_err(AppError::Io))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Read task failed: {e}")))?
}

#[tauri::command]
pub async fn read_slide_deck_bytes(
    state: State<'_, AppState>,
    deck_id: String,
) -> Result<Vec<u8>, AppError> {
    crate::commands::slideshow_cmd::read_slide_deck_bytes_lan_core(&state, deck_id).await
}

pub(crate) async fn save_slide_deck_bytes_lan_core(state: &AppState, deck_id: String, raw_bytes: Vec<u8>, metadata_patch: Option<SlideDeckPayload>) -> Result<SlideDeckRecord, AppError> {
    validate_deck_id(&deck_id)?;
    validate_zip_magic(&raw_bytes)?;
    let dir = deck_dir_safe(&state.vault_root, &deck_id)?;
    let deck_path = dir.join("deck.deckcraft");
    reject_image_save_extension(&deck_path.to_string_lossy())?;

    let dp_clone = deck_path.clone();
    let dir_clone = dir.clone();
    let (info_json, thumb_exists) = tokio::task::spawn_blocking(move || -> Result<(Value, bool), AppError> {
        atomic_write_file(&dp_clone, &raw_bytes)?;
        let info = inspect_deck_info(&dp_clone).unwrap_or_else(|_| json!({}));
        let thumb_ok = render_first_thumb(&dp_clone, &dir_clone).is_some();
        Ok((info, thumb_ok))
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Save task failed: {e}")))??;

    let fts_body = extract_fts_text(&info_json);
    let slide_count = extract_slide_count(&info_json);
    let sections = extract_sections(&info_json);

    let saved = state.with_pool(|pool| {
        let mut payload = if let Some(patch) = metadata_patch {
            patch
        } else {
            let existing: JsonDocument<SlideDeckPayload> =
                get_json(pool, Table::Presentations, &deck_id)?
                    .ok_or_else(|| AppError::NotFound("Presentation record not found".into()))?;
            existing.payload
        };
        payload.slide_count = slide_count;
        payload.sections = sections;
        payload.deck_rel_path = format!("vault/slides/{deck_id}/deck.deckcraft");
        if thumb_exists {
            payload.thumbnail_rel_path = Some(format!("vault/slides/{deck_id}/thumb.png"));
        }
        upsert_json(pool, Table::Presentations, &deck_id, 1, &payload)?;
        let doc: JsonDocument<SlideDeckPayload> = get_json(pool, Table::Presentations, &deck_id)?
            .ok_or_else(|| AppError::Database("Failed to reload saved presentation".into()))?;
        Ok(doc_to_record(doc))
    })?;

    let _ = index_deck_fts(&state, &deck_id, &saved.payload, &fts_body);
    Ok(saved)
}

#[tauri::command]
pub async fn save_slide_deck_bytes(
    state: State<'_, AppState>,
    deck_id: String,
    raw_bytes: Vec<u8>,
    metadata_patch: Option<SlideDeckPayload>,
) -> Result<SlideDeckRecord, AppError> {
    crate::commands::slideshow_cmd::save_slide_deck_bytes_lan_core(&state, deck_id, raw_bytes, metadata_patch).await
}

pub(crate) fn delete_slide_deck_lan_core(
    state: &AppState,
    deck_id: &str,
) -> Result<(), AppError> {
    let dir = deck_dir_safe(&state.vault_root, deck_id)?;
    state.with_pool(|pool| {
        let _ = delete_by_id(pool, Table::Presentations, deck_id)?;
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let _ = conn.execute(
            "DELETE FROM global_search_fts WHERE entity_id = ?1 AND entity_type = 'slideshow'",
            rusqlite::params![deck_id],
        );
        Ok(())
    })?;
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    state.slide_undo.remove_deck(deck_id);
    Ok(())
}

#[tauri::command]
pub async fn delete_slide_deck(
    state: State<'_, AppState>,
    deck_id: String,
) -> Result<(), AppError> {
    delete_slide_deck_lan_core(&state, &deck_id)
}

pub(crate) async fn import_presentation_file_lan_core(
    state: &AppState,
    source_path: String,
    class_id: String,
    subject_code: String,
) -> Result<SlideImportResult, AppError> {
    let src = PathBuf::from(&source_path);
    if !src.is_file() {
        return Err(AppError::NotFound(format!(
            "Source presentation not found: {source_path}"
        )));
    }
    let ext = src
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let mut warnings = Vec::new();
    let lost_slides = Vec::new();
    match ext.as_str() {
        "odp" => {
            return Err(AppError::Validation(
                "OpenDocument (.odp) is not yet supported by MCraft Slide Studio. Please export as .pptx or .md first.".into(),
            ));
        }
        "pptm" => {
            warnings.push("Macro-enabled .pptm imported with VBA macros stripped for safety.".into());
        }
        "ppt" | "pot" | "pps" => {
            warnings.push("Legacy PowerPoint 97–2003 file converted to lossless .deckcraft. Review any complex objects.".into());
        }
        "pptx" | "potx" | "ppsx" | "deckcraft" | "slidecraft" | "md" | "txt" | "rtf" => {}
        _ => {
            return Err(AppError::Validation(format!(
                "Unsupported presentation extension: .{ext}"
            )));
        }
    }

    let title = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported Presentation")
        .to_string();
    let deck_id = format!("deck_{}", Uuid::new_v4().simple());
    let dir = deck_dir_safe(&state.vault_root, &deck_id)?;
    let deck_path = dir.join("deck.deckcraft");
    let dp_clone = deck_path.clone();
    let dir_clone = dir.clone();

    tokio::task::spawn_blocking(move || -> Result<(), AppError> {
        std::fs::create_dir_all(&dir_clone)?;
        if ext == "deckcraft" || ext == "slidecraft" {
            let bytes = std::fs::read(&src)?;
            validate_zip_magic(&bytes)?;
            atomic_write_file(&dp_clone, &bytes)?;
        } else {
            convert_deck(&src, &dp_clone)?;
        }
        Ok(())
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Import task failed: {e}")))??;

    let payload = SlideDeckPayload {
        title,
        class_id,
        subject_code,
        theme_id: "deckcraft".into(),
        aspect_ratio: "16:9".into(),
        slide_count: 1,
        sections: Vec::new(),
        custom_shows: Vec::new(),
        linked_study_plan_id: None,
        linked_ncert_book_id: None,
        linked_ncert_chapter_id: None,
        linked_mindmap_id: None,
        linked_question_ids: Vec::new(),
        deck_rel_path: format!("vault/slides/{deck_id}/deck.deckcraft"),
        thumbnail_rel_path: None,
        tags: vec!["imported".into()],
    };
    let deck = persist_new_deck(state, deck_id.clone(), payload, deck_path, dir)?;
    // Force full IR hydration immediately so imported pictures, tables, charts, and shapes appear
    let _ = crate::engines::slide_studio_rs::force_rehydrate_ir_from_deckcraft(
        &state.vault_root,
        &deck_id,
        &deck.payload.title,
        &deck.payload.theme_id,
    );
    Ok(SlideImportResult {
        deck,
        warnings,
        lost_slides,
    })
}

#[tauri::command]
pub async fn import_presentation_file(
    state: State<'_, AppState>,
    source_path: String,
    class_id: String,
    subject_code: String,
) -> Result<SlideImportResult, AppError> {
    import_presentation_file_lan_core(&state, source_path, class_id, subject_code).await
}

pub(crate) async fn export_slide_deck_lan_core(state: &AppState, req: SlideExportRequest) -> Result<Value, AppError> {
    let dir = deck_dir_safe(&state.vault_root, &req.deck_id)?;
    let deck_path = dir.join("deck.deckcraft");
    let ir_path = dir.join("deck.ir.json");
    let existing_payload = state
        .with_pool(|pool| {
            let doc: Option<JsonDocument<SlideDeckPayload>> =
                get_json(pool, Table::Presentations, &req.deck_id)?;
            Ok(doc.map(|d| d.payload))
        })
        .unwrap_or(None);
    let max_slides = existing_payload.as_ref().map(|p| p.slide_count).unwrap_or(100);

    // Sync canonical IR -> .deckcraft before CLI export so all visual canvas edits survive
    if ir_path.is_file() {
        let ir_bytes = std::fs::read(&ir_path)?;
        let ir: crate::engines::slide_studio_rs::SlideDeckIr = serde_json::from_slice(&ir_bytes)?;
        let dir_sync = dir.clone();
        tokio::task::spawn_blocking(move || {
            crate::engines::slide_studio_rs::sync_ir_to_deckcraft(&dir_sync, &ir, true)
        })
        .await
        .map_err(|e| AppError::ExternalTool(format!("IR sync task failed: {e}")))??;
    }

    if !deck_path.exists() {
        return Err(AppError::NotFound("Presentation archive not found".into()));
    }
    let dest = PathBuf::from(&req.dest_path);

    let export_params = build_export_params(&req, max_slides);
    let fmt = req.format.to_ascii_lowercase();
    let dest_clone = dest.clone();

    tokio::task::spawn_blocking(move || -> Result<u64, AppError> {
        if fmt == "deckcraft" {
            let bytes = std::fs::read(&deck_path)?;
            atomic_write_file(&dest_clone, &bytes)?;
        } else if fmt == "md" || fmt == "txt" || fmt == "rtf" {
            convert_deck(&deck_path, &dest_clone)?;
        } else {
            run_cli_commands(
                Some(&deck_path),
                &[],
                None,
                Some(&dest_clone),
                Some(&export_params),
                false,
            )?;
        }
        let meta = std::fs::metadata(&dest_clone)?;
        if meta.len() == 0 {
            return Err(AppError::ExternalTool("Export produced an empty file".into()));
        }
        Ok(meta.len())
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Export task failed: {e}")))?
    .map(|bytes| {
        json!({
            "path": req.dest_path,
            "format": req.format,
            "bytes": bytes
        })
    })
}

#[tauri::command]
pub async fn export_slide_deck(
    state: State<'_, AppState>,
    req: SlideExportRequest,
) -> Result<Value, AppError> {
    crate::commands::slideshow_cmd::export_slide_deck_lan_core(&state, req).await
}

pub(crate) async fn render_slide_previews_lan_core(state: &AppState, deck_id: String, slide_index: Option<u32>, scale: Option<f32>) -> Result<Vec<String>, AppError> {
    let dir = deck_dir_safe(&state.vault_root, &deck_id)?;
    let deck_path = dir.join("deck.deckcraft");
    if !deck_path.exists() {
        return Err(AppError::NotFound("Presentation archive not found".into()));
    }
    let out_target = if let Some(idx) = slide_index {
        dir.join("previews").join(format!("slide-{:02}.png", idx + 1))
    } else {
        dir.join("previews")
    };
    if let Some(parent) = out_target.parent() {
        std::fs::create_dir_all(parent)?;
    }

    tokio::task::spawn_blocking(move || {
        let paths = render_slide_pngs(&deck_path, &out_target, slide_index, scale, false)?;
        Ok(paths
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect())
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Render task failed: {e}")))?
}

#[tauri::command]
pub async fn render_slide_previews(
    state: State<'_, AppState>,
    deck_id: String,
    slide_index: Option<u32>,
    scale: Option<f32>,
) -> Result<Vec<String>, AppError> {
    crate::commands::slideshow_cmd::render_slide_previews_lan_core(&state, deck_id, slide_index, scale).await
}

pub(crate) async fn render_transition_preview_lan_core(state: &AppState, deck_id: String, slide_index: u32, timestamps: Vec<f32>) -> Result<Vec<String>, AppError> {
    let dir = deck_dir_safe(&state.vault_root, &deck_id)?;
    let deck_path = dir.join("deck.deckcraft");
    let out_file = dir
        .join("transitions")
        .join(format!("slide-{:02}.png", slide_index + 1));

    tokio::task::spawn_blocking(move || {
        let paths = render_transition_frames(&deck_path, &out_file, slide_index, &timestamps)?;
        Ok(paths
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect())
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Transition render failed: {e}")))?
}

#[tauri::command]
pub async fn render_transition_preview(
    state: State<'_, AppState>,
    deck_id: String,
    slide_index: u32,
    timestamps: Vec<f32>,
) -> Result<Vec<String>, AppError> {
    crate::commands::slideshow_cmd::render_transition_preview_lan_core(&state, deck_id, slide_index, timestamps).await
}

pub(crate) async fn execute_slide_commands_lan_core(state: &AppState, deck_id: String, commands: Vec<Value>) -> Result<Value, AppError> {
    let dir = deck_dir_safe(&state.vault_root, &deck_id)?;
    let deck_path = dir.join("deck.deckcraft");
    let vault_root = state.vault_root.clone();
    let existing_payload = state.with_pool(|pool| {
        get_json::<SlideDeckPayload>(pool, Table::Presentations, &deck_id)?
            .map(|d| d.payload)
            .ok_or_else(|| AppError::NotFound("Presentation record not found".into()))
    })?;

    let prev_ir = crate::engines::slide_studio_rs::load_or_hydrate_ir(
        &state.vault_root,
        &deck_id,
        &existing_payload.title,
        &existing_payload.theme_id,
    )?;
    state.slide_undo.push_undo(&deck_id, prev_ir.clone());

    let dp_clone = deck_path.clone();
    let dir_clone = dir.clone();
    let deck_id_clone = deck_id.clone();
    let title_clone = existing_payload.title.clone();
    let theme_clone = existing_payload.theme_id.clone();

    let (stdout, fresh_ir) = tokio::task::spawn_blocking(
        move || -> Result<(String, crate::engines::slide_studio_rs::SlideDeckIr), AppError> {
            // Sync canonical IR -> .deckcraft if IR is newer or .deckcraft missing
            if crate::engines::slide_studio_rs::ir_is_newer_than_deckcraft(&dir_clone)
                || !dp_clone.exists()
            {
                crate::engines::slide_studio_rs::sync_ir_to_deckcraft(&dir_clone, &prev_ir, true)?;
            }
            let out = run_cli_commands(
                Some(&dp_clone),
                &commands,
                Some(&dp_clone),
                None,
                None,
                true,
            )?;
            let _ = render_first_thumb(&dp_clone, &dir_clone);
            // Force re-hydrate canonical IR so Command Palette / ribbon CLI edits show immediately
            let rehydrated = crate::engines::slide_studio_rs::force_rehydrate_ir_from_deckcraft(
                &vault_root,
                &deck_id_clone,
                &title_clone,
                &theme_clone,
            )?;
            Ok((out, rehydrated))
        },
    )
    .await
    .map_err(|e| AppError::ExternalTool(format!("Command execution failed: {e}")))??;

    let env = persist_ir_and_metadata(&state, &deck_id, &fresh_ir, existing_payload)?;

    Ok(json!({
        "ok": true,
        "output": stdout.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>(),
        "slide_count": crate::engines::slide_studio_rs::count_ir_slides(&env.ir),
        "ir": env.ir,
        "can_undo": env.can_undo,
        "can_redo": env.can_redo,
    }))
}

#[tauri::command]
pub async fn execute_slide_commands(
    state: State<'_, AppState>,
    deck_id: String,
    commands: Vec<Value>,
) -> Result<Value, AppError> {
    crate::commands::slideshow_cmd::execute_slide_commands_lan_core(&state, deck_id, commands).await
}

pub(crate) async fn list_slide_engine_commands_lan_core(filter: Option<String>) -> Result<Value, AppError> {
    tokio::task::spawn_blocking(move || list_commands(filter.as_deref()))
        .await
        .map_err(|e| AppError::ExternalTool(format!("List commands failed: {e}")))?
}

#[tauri::command]
pub async fn list_slide_engine_commands(filter: Option<String>) -> Result<Value, AppError> {
    crate::commands::slideshow_cmd::list_slide_engine_commands_lan_core(filter).await
}

#[tauri::command]
pub async fn get_slide_mcp_config(state: State<'_, AppState>) -> Result<Value, AppError> {
    let root = slides_vault_root(&state.vault_root);
    std::fs::create_dir_all(&root)?;
    let root_str = root.to_string_lossy().to_string();
    let cli = crate::engines::slideshow_engine::resolve_deckcraft_cli()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "deckcraft-cli".into());
    Ok(json!({
        "mcpServers": {
            "mcraft-slides": {
                "command": cli,
                "args": [
                    "mcp",
                    "--headless",
                    "--automation-read-root",
                    root_str,
                    "--automation-write-root",
                    root_str
                ]
            }
        }
    }))
}

pub(crate) async fn inspect_slide_deck_lan_core(state: &AppState, deck_id: String) -> Result<Value, AppError> {
    let dir = deck_dir_safe(&state.vault_root, &deck_id)?;
    let deck_path = dir.join("deck.deckcraft");
    tokio::task::spawn_blocking(move || inspect_deck_info(&deck_path))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Inspect failed: {e}")))?
}

#[tauri::command]
pub async fn inspect_slide_deck(
    state: State<'_, AppState>,
    deck_id: String,
) -> Result<Value, AppError> {
    crate::commands::slideshow_cmd::inspect_slide_deck_lan_core(&state, deck_id).await
}

pub(crate) async fn inspect_slide_shapes_lan_core(state: &AppState, deck_id: String, slide_index: u32) -> Result<Value, AppError> {
    let dir = deck_dir_safe(&state.vault_root, &deck_id)?;
    let deck_path = dir.join("deck.deckcraft");
    if !deck_path.exists() {
        return Err(AppError::NotFound("Presentation archive not found".into()));
    }
    tokio::task::spawn_blocking(move || engine_inspect_slide_shapes(&deck_path, slide_index))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Slide shape inspect failed: {e}")))?
}

#[tauri::command]
pub async fn inspect_slide_shapes(
    state: State<'_, AppState>,
    deck_id: String,
    slide_index: u32,
) -> Result<Value, AppError> {
    crate::commands::slideshow_cmd::inspect_slide_shapes_lan_core(&state, deck_id, slide_index).await
}

pub(crate) async fn generate_deck_from_study_plan_lan_core(state: &AppState, study_plan_id: String, theme_id: Option<String>) -> Result<SlideDeckRecord, AppError> {
    let plan_doc: JsonDocument<StudyPlanPayload> = state.with_pool(|pool| {
        get_json(pool, Table::StudyPlans, &study_plan_id)?
            .ok_or_else(|| AppError::NotFound("Study plan not found".into()))
    })?;
    let deck_id = format!("deck_{}", Uuid::new_v4().simple());
    let dir = deck_dir_safe(&state.vault_root, &deck_id)?;
    let ir = crate::engines::slide_studio_rs::build_study_plan_ir(
        &plan_doc.payload,
        theme_id.as_deref(),
    );

    let payload = SlideDeckPayload {
        title: format!("{} — Lesson Deck", plan_doc.payload.title),
        class_id: plan_doc.payload.class_id,
        subject_code: plan_doc.payload.subject_code,
        theme_id: ir.theme_id.clone(),
        aspect_ratio: "16:9".into(),
        slide_count: crate::engines::slide_studio_rs::count_ir_slides(&ir),
        sections: Vec::new(),
        custom_shows: Vec::new(),
        linked_study_plan_id: Some(study_plan_id),
        linked_ncert_book_id: None,
        linked_ncert_chapter_id: None,
        linked_mindmap_id: None,
        linked_question_ids: Vec::new(),
        deck_rel_path: format!("vault/slides/{deck_id}/deck.deckcraft"),
        thumbnail_rel_path: None,
        tags: vec!["study-plan".into(), "generated".into()],
    };
    persist_new_ir_deck(&state, deck_id, payload, ir, dir).await
}

#[tauri::command]
pub async fn generate_deck_from_study_plan(
    state: State<'_, AppState>,
    study_plan_id: String,
    theme_id: Option<String>,
) -> Result<SlideDeckRecord, AppError> {
    crate::commands::slideshow_cmd::generate_deck_from_study_plan_lan_core(&state, study_plan_id, theme_id).await
}

pub(crate) async fn generate_deck_from_ncert_chapter_lan_core(state: &AppState, book_id: String, chapter_id: String, theme_id: Option<String>, class_id: Option<String>) -> Result<SlideDeckRecord, AppError> {
    let book_doc: JsonDocument<NcertBookPayload> = state.with_pool(|pool| {
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })?;
    let chapter = book_doc
        .payload
        .chapters
        .iter()
        .find(|c| c.chapter_id == chapter_id);
    let ch_title = chapter
        .map(|c| format!("Ch {} {}", c.number, c.title))
        .unwrap_or_else(|| chapter_id.clone());

    let deck_id = format!("deck_{}", Uuid::new_v4().simple());
    let dir = deck_dir_safe(&state.vault_root, &deck_id)?;
    let ir = crate::engines::slide_studio_rs::build_ncert_chapter_ir(
        &book_doc.payload,
        chapter,
        &chapter_id,
        theme_id.as_deref(),
    );

    let payload = SlideDeckPayload {
        title: format!("{} — {}", book_doc.payload.book_title, ch_title),
        class_id: class_id.filter(|c| !c.trim().is_empty()).unwrap_or_default(),
        subject_code: book_doc.payload.subject_category,
        theme_id: ir.theme_id.clone(),
        aspect_ratio: "16:9".into(),
        slide_count: crate::engines::slide_studio_rs::count_ir_slides(&ir),
        sections: Vec::new(),
        custom_shows: Vec::new(),
        linked_study_plan_id: None,
        linked_ncert_book_id: Some(book_id),
        linked_ncert_chapter_id: Some(chapter_id),
        linked_mindmap_id: None,
        linked_question_ids: Vec::new(),
        deck_rel_path: format!("vault/slides/{deck_id}/deck.deckcraft"),
        thumbnail_rel_path: None,
        tags: vec!["ncert".into(), "generated".into()],
    };
    persist_new_ir_deck(&state, deck_id, payload, ir, dir).await
}

#[tauri::command]
pub async fn generate_deck_from_ncert_chapter(
    state: State<'_, AppState>,
    book_id: String,
    chapter_id: String,
    theme_id: Option<String>,
    class_id: Option<String>,
) -> Result<SlideDeckRecord, AppError> {
    crate::commands::slideshow_cmd::generate_deck_from_ncert_chapter_lan_core(&state, book_id, chapter_id, theme_id, class_id).await
}

pub(crate) async fn generate_quiz_deck_from_questions_lan_core(state: &AppState, question_ids: Vec<String>, title: String, class_id: String, subject_code: String, theme_id: Option<String>) -> Result<SlideDeckRecord, AppError> {
    let qs: Vec<(String, QuestionPayload)> = state.with_pool(|pool| {
        let all: Vec<JsonDocument<QuestionPayload>> = list_json(pool, Table::Questions)?;
        let selected: Vec<(String, QuestionPayload)> = all
            .into_iter()
            .filter(|q| question_ids.is_empty() || question_ids.contains(&q.id))
            .take(30)
            .map(|q| (q.id, q.payload))
            .collect();
        if selected.is_empty() {
            return Err(AppError::Validation(
                "No matching questions found in Question Bank".into(),
            ));
        }
        Ok(selected)
    })?;
    let linked_ids: Vec<String> = qs.iter().map(|(id, _)| id.clone()).collect();

    let deck_id = format!("deck_{}", Uuid::new_v4().simple());
    let dir = deck_dir_safe(&state.vault_root, &deck_id)?;
    let ir = crate::engines::slide_studio_rs::build_quiz_ir(&qs, &title, theme_id.as_deref());

    let payload = SlideDeckPayload {
        title,
        class_id,
        subject_code,
        theme_id: ir.theme_id.clone(),
        aspect_ratio: "16:9".into(),
        slide_count: crate::engines::slide_studio_rs::count_ir_slides(&ir),
        sections: Vec::new(),
        custom_shows: Vec::new(),
        linked_study_plan_id: None,
        linked_ncert_book_id: None,
        linked_ncert_chapter_id: None,
        linked_mindmap_id: None,
        linked_question_ids: linked_ids,
        deck_rel_path: format!("vault/slides/{deck_id}/deck.deckcraft"),
        thumbnail_rel_path: None,
        tags: vec!["quiz".into(), "generated".into()],
    };
    persist_new_ir_deck(&state, deck_id, payload, ir, dir).await
}

#[tauri::command]
pub async fn generate_quiz_deck_from_questions(
    state: State<'_, AppState>,
    question_ids: Vec<String>,
    title: String,
    class_id: String,
    subject_code: String,
    theme_id: Option<String>,
) -> Result<SlideDeckRecord, AppError> {
    crate::commands::slideshow_cmd::generate_quiz_deck_from_questions_lan_core(&state, question_ids, title, class_id, subject_code, theme_id).await
}

#[tauri::command]
pub async fn open_presenter_window(
    app: AppHandle,
    deck_id: String,
    start_slide: u32,
) -> Result<(), AppError> {
    validate_deck_id(&deck_id)?;
    let label = "presenter-view";
    if let Some(win) = app.get_webview_window(label) {
        let _ = win.set_focus();
        return Ok(());
    }
    let url = format!("index.html?presenter=1&deck={deck_id}&slide={start_slide}");
    WebviewWindowBuilder::new(&app, label, WebviewUrl::App(url.into()))
        .title("MCraft Slide Studio — Presenter View")
        .inner_size(1100.0, 720.0)
        .min_inner_size(760.0, 520.0)
        .build()
        .map_err(|e| AppError::ExternalTool(format!("Failed to open Presenter View: {e}")))?;
    Ok(())
}

// =========================================================================
// Native Rust Reveal.js-Inspired Slide IR Engine IPC Commands (<5ms edits)
// =========================================================================

fn load_deck_ir_helper(
    state: &AppState,
    deck_id: &str,
) -> Result<(crate::engines::slide_studio_rs::SlideDeckIr, SlideDeckPayload), AppError> {
    let payload = state.with_pool(|pool| {
        get_json::<SlideDeckPayload>(pool, Table::Presentations, deck_id)?
            .map(|d| d.payload)
            .ok_or_else(|| AppError::NotFound("Presentation record not found".into()))
    })?;
    let ir = crate::engines::slide_studio_rs::load_or_hydrate_ir(
        &state.vault_root,
        deck_id,
        &payload.title,
        &payload.theme_id,
    )?;
    Ok((ir, payload))
}

fn persist_ir_and_metadata(
    state: &AppState,
    deck_id: &str,
    ir: &crate::engines::slide_studio_rs::SlideDeckIr,
    mut payload: SlideDeckPayload,
) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    crate::engines::slide_studio_rs::save_ir_atomic(&state.vault_root, deck_id, ir)?;
    payload.slide_count = crate::engines::slide_studio_rs::count_ir_slides(ir);
    payload.sections = crate::engines::slide_studio_rs::extract_ir_sections(ir);
    payload.theme_id = ir.theme_id.clone();
    let fts_body = crate::engines::slide_studio_rs::extract_ir_fts_text(ir);
    state.with_pool(|pool| upsert_json(pool, Table::Presentations, deck_id, 1, &payload))?;
    let _ = index_deck_fts(state, deck_id, &payload, &fts_body);
    let (can_undo, can_redo) = state.slide_undo.status(deck_id);
    Ok(crate::engines::slide_studio_rs::SlideIrEnvelope {
        ir: ir.clone(),
        can_undo,
        can_redo,
    })
}

pub(crate) async fn slide_ir_load_lan_core(state: &AppState, deck_id: String) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    let (ir, _) = load_deck_ir_helper(&state, &deck_id)?;
    let (can_undo, can_redo) = state.slide_undo.status(&deck_id);
    Ok(crate::engines::slide_studio_rs::SlideIrEnvelope {
        ir,
        can_undo,
        can_redo,
    })
}

#[tauri::command]
pub async fn slide_ir_load(
    state: State<'_, AppState>,
    deck_id: String,
) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    crate::commands::slideshow_cmd::slide_ir_load_lan_core(&state, deck_id).await
}

pub(crate) async fn slide_ir_upsert_element_lan_core(state: &AppState, deck_id: String, h: usize, v: usize, element: crate::engines::slide_studio_rs::SlideElement) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    let (mut ir, payload) = load_deck_ir_helper(&state, &deck_id)?;
    state.slide_undo.push_undo(&deck_id, ir.clone());
    crate::engines::slide_studio_rs::upsert_element_in_ir(&mut ir, h, v, element)?;
    persist_ir_and_metadata(&state, &deck_id, &ir, payload)
}

#[tauri::command]
pub async fn slide_ir_upsert_element(
    state: State<'_, AppState>,
    deck_id: String,
    h: usize,
    v: usize,
    element: crate::engines::slide_studio_rs::SlideElement,
) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    crate::commands::slideshow_cmd::slide_ir_upsert_element_lan_core(&state, deck_id, h, v, element).await
}

pub(crate) async fn slide_ir_delete_element_lan_core(state: &AppState, deck_id: String, h: usize, v: usize, element_id: String) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    let (mut ir, payload) = load_deck_ir_helper(&state, &deck_id)?;
    state.slide_undo.push_undo(&deck_id, ir.clone());
    crate::engines::slide_studio_rs::delete_element_in_ir(&mut ir, h, v, &element_id)?;
    persist_ir_and_metadata(&state, &deck_id, &ir, payload)
}

#[tauri::command]
pub async fn slide_ir_delete_element(
    state: State<'_, AppState>,
    deck_id: String,
    h: usize,
    v: usize,
    element_id: String,
) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    crate::commands::slideshow_cmd::slide_ir_delete_element_lan_core(&state, deck_id, h, v, element_id).await
}

pub(crate) async fn slide_ir_add_slide_lan_core(state: &AppState, deck_id: String, h: usize, v: usize, direction: String, layout: String, title: String) -> Result<Value, AppError> {
    let (mut ir, payload) = load_deck_ir_helper(&state, &deck_id)?;
    state.slide_undo.push_undo(&deck_id, ir.clone());
    let (nh, nv) =
        crate::engines::slide_studio_rs::add_slide_in_ir(&mut ir, h, v, &direction, &layout, &title)?;
    let env = persist_ir_and_metadata(&state, &deck_id, &ir, payload)?;
    Ok(json!({ "ir": env.ir, "can_undo": env.can_undo, "can_redo": env.can_redo, "h": nh, "v": nv }))
}

#[tauri::command]
pub async fn slide_ir_add_slide(
    state: State<'_, AppState>,
    deck_id: String,
    h: usize,
    v: usize,
    direction: String,
    layout: String,
    title: String,
) -> Result<Value, AppError> {
    crate::commands::slideshow_cmd::slide_ir_add_slide_lan_core(&state, deck_id, h, v, direction, layout, title).await
}

pub(crate) async fn slide_ir_delete_slide_lan_core(state: &AppState, deck_id: String, h: usize, v: usize) -> Result<Value, AppError> {
    let (mut ir, payload) = load_deck_ir_helper(&state, &deck_id)?;
    state.slide_undo.push_undo(&deck_id, ir.clone());
    let (nh, nv) = crate::engines::slide_studio_rs::delete_slide_in_ir(&mut ir, h, v)?;
    let env = persist_ir_and_metadata(&state, &deck_id, &ir, payload)?;
    Ok(json!({ "ir": env.ir, "can_undo": env.can_undo, "can_redo": env.can_redo, "h": nh, "v": nv }))
}

#[tauri::command]
pub async fn slide_ir_delete_slide(
    state: State<'_, AppState>,
    deck_id: String,
    h: usize,
    v: usize,
) -> Result<Value, AppError> {
    crate::commands::slideshow_cmd::slide_ir_delete_slide_lan_core(&state, deck_id, h, v).await
}

pub(crate) async fn slide_ir_duplicate_slide_lan_core(state: &AppState, deck_id: String, h: usize, v: usize) -> Result<Value, AppError> {
    let (mut ir, payload) = load_deck_ir_helper(&state, &deck_id)?;
    state.slide_undo.push_undo(&deck_id, ir.clone());
    let (nh, nv) = crate::engines::slide_studio_rs::duplicate_slide_in_ir(&mut ir, h, v)?;
    let env = persist_ir_and_metadata(&state, &deck_id, &ir, payload)?;
    Ok(json!({ "ir": env.ir, "can_undo": env.can_undo, "can_redo": env.can_redo, "h": nh, "v": nv }))
}

#[tauri::command]
pub async fn slide_ir_duplicate_slide(
    state: State<'_, AppState>,
    deck_id: String,
    h: usize,
    v: usize,
) -> Result<Value, AppError> {
    crate::commands::slideshow_cmd::slide_ir_duplicate_slide_lan_core(&state, deck_id, h, v).await
}

pub(crate) async fn slide_ir_reorder_slides_lan_core(state: &AppState, deck_id: String, from_h: usize, from_v: usize, to_h: usize, to_v: usize) -> Result<Value, AppError> {
    let (mut ir, payload) = load_deck_ir_helper(&state, &deck_id)?;
    state.slide_undo.push_undo(&deck_id, ir.clone());
    let (nh, nv) =
        crate::engines::slide_studio_rs::reorder_slides_in_ir(&mut ir, from_h, from_v, to_h, to_v)?;
    let env = persist_ir_and_metadata(&state, &deck_id, &ir, payload)?;
    Ok(json!({ "ir": env.ir, "can_undo": env.can_undo, "can_redo": env.can_redo, "h": nh, "v": nv }))
}

#[tauri::command]
pub async fn slide_ir_reorder_slides(
    state: State<'_, AppState>,
    deck_id: String,
    from_h: usize,
    from_v: usize,
    to_h: usize,
    to_v: usize,
) -> Result<Value, AppError> {
    crate::commands::slideshow_cmd::slide_ir_reorder_slides_lan_core(&state, deck_id, from_h, from_v, to_h, to_v).await
}

pub(crate) async fn slide_ir_update_slide_meta_lan_core(state: &AppState, deck_id: String, h: usize, v: usize, patch: crate::engines::slide_studio_rs::SlideMetaPatch) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    let (mut ir, payload) = load_deck_ir_helper(&state, &deck_id)?;
    state.slide_undo.push_undo(&deck_id, ir.clone());
    crate::engines::slide_studio_rs::update_slide_meta_in_ir(&mut ir, h, v, patch)?;
    persist_ir_and_metadata(&state, &deck_id, &ir, payload)
}

#[tauri::command]
pub async fn slide_ir_update_slide_meta(
    state: State<'_, AppState>,
    deck_id: String,
    h: usize,
    v: usize,
    patch: crate::engines::slide_studio_rs::SlideMetaPatch,
) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    crate::commands::slideshow_cmd::slide_ir_update_slide_meta_lan_core(&state, deck_id, h, v, patch).await
}

pub(crate) async fn slide_ir_undo_lan_core(state: &AppState, deck_id: String) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    let (ir, payload) = load_deck_ir_helper(&state, &deck_id)?;
    if let Some(prev) = state.slide_undo.undo(&deck_id, ir.clone()) {
        persist_ir_and_metadata(&state, &deck_id, &prev, payload)
    } else {
        let (can_undo, can_redo) = state.slide_undo.status(&deck_id);
        Ok(crate::engines::slide_studio_rs::SlideIrEnvelope {
            ir,
            can_undo,
            can_redo,
        })
    }
}

#[tauri::command]
pub async fn slide_ir_undo(
    state: State<'_, AppState>,
    deck_id: String,
) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    crate::commands::slideshow_cmd::slide_ir_undo_lan_core(&state, deck_id).await
}

pub(crate) async fn slide_ir_redo_lan_core(state: &AppState, deck_id: String) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    let (ir, payload) = load_deck_ir_helper(&state, &deck_id)?;
    if let Some(next) = state.slide_undo.redo(&deck_id, ir.clone()) {
        persist_ir_and_metadata(&state, &deck_id, &next, payload)
    } else {
        let (can_undo, can_redo) = state.slide_undo.status(&deck_id);
        Ok(crate::engines::slide_studio_rs::SlideIrEnvelope {
            ir,
            can_undo,
            can_redo,
        })
    }
}

#[tauri::command]
pub async fn slide_ir_redo(
    state: State<'_, AppState>,
    deck_id: String,
) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    crate::commands::slideshow_cmd::slide_ir_redo_lan_core(&state, deck_id).await
}

pub(crate) async fn slide_ir_compute_auto_animate_lan_core(state: &AppState, deck_id: String, from_h: usize, from_v: usize, to_h: usize, to_v: usize) -> Result<Vec<crate::engines::slide_studio_rs::AutoAnimatePair>, AppError> {
    let (ir, _) = load_deck_ir_helper(&state, &deck_id)?;
    let from = crate::engines::slide_studio_rs::get_slide(&ir, from_h, from_v)?;
    let to = crate::engines::slide_studio_rs::get_slide(&ir, to_h, to_v)?;
    Ok(crate::engines::slide_studio_rs::compute_auto_animate_pairs(
        from, to,
    ))
}

#[tauri::command]
pub async fn slide_ir_compute_auto_animate(
    state: State<'_, AppState>,
    deck_id: String,
    from_h: usize,
    from_v: usize,
    to_h: usize,
    to_v: usize,
) -> Result<Vec<crate::engines::slide_studio_rs::AutoAnimatePair>, AppError> {
    crate::commands::slideshow_cmd::slide_ir_compute_auto_animate_lan_core(&state, deck_id, from_h, from_v, to_h, to_v).await
}

pub(crate) async fn slide_ir_compile_markdown_lan_core(state: &AppState, deck_id: String, markdown: String) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    let (cur, payload) = load_deck_ir_helper(&state, &deck_id)?;
    state.slide_undo.push_undo(&deck_id, cur.clone());
    let next = crate::engines::slide_studio_rs::compile_markdown_to_ir(
        &cur.title,
        &cur.theme_id,
        &markdown,
    );
    persist_ir_and_metadata(&state, &deck_id, &next, payload)
}

#[tauri::command]
pub async fn slide_ir_compile_markdown(
    state: State<'_, AppState>,
    deck_id: String,
    markdown: String,
) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    crate::commands::slideshow_cmd::slide_ir_compile_markdown_lan_core(&state, deck_id, markdown).await
}

pub(crate) async fn slide_ir_export_html_lan_core(
    state: &AppState,
    deck_id: String,
    dest_path: String,
) -> Result<Value, AppError> {
    let (ir, _) = load_deck_ir_helper(state, &deck_id)?;
    let bytes = crate::engines::slide_studio_rs::export_standalone_reveal_html(
        &state.vault_root,
        &deck_id,
        &ir,
        &dest_path,
    )?;
    Ok(json!({ "path": dest_path, "format": "html", "bytes": bytes }))
}

#[tauri::command]
pub async fn slide_ir_export_html(
    state: State<'_, AppState>,
    deck_id: String,
    dest_path: String,
) -> Result<Value, AppError> {
    slide_ir_export_html_lan_core(&state, deck_id, dest_path).await
}

pub(crate) async fn slide_ir_read_media_data_url_lan_core(state: &AppState, deck_id: String, relpath: String) -> Result<String, AppError> {
    crate::engines::slide_studio_rs::read_media_data_url(&state.vault_root, &deck_id, &relpath)
}

#[tauri::command]
pub async fn slide_ir_read_media_data_url(
    state: State<'_, AppState>,
    deck_id: String,
    relpath: String,
) -> Result<String, AppError> {
    crate::commands::slideshow_cmd::slide_ir_read_media_data_url_lan_core(&state, deck_id, relpath).await
}

pub(crate) async fn slide_ir_save_media_lan_core(state: &AppState, deck_id: String, filename: String, base64_data: String) -> Result<String, AppError> {
    let bytes = crate::engines::slide_studio_rs::base64_decode(&base64_data)?;
    crate::engines::slide_studio_rs::save_media_bytes(&state.vault_root, &deck_id, &filename, &bytes)
}

#[tauri::command]
pub async fn slide_ir_save_media(
    state: State<'_, AppState>,
    deck_id: String,
    filename: String,
    base64_data: String,
) -> Result<String, AppError> {
    crate::commands::slideshow_cmd::slide_ir_save_media_lan_core(&state, deck_id, filename, base64_data).await
}

pub(crate) async fn slide_ir_clone_slides_lan_core(state: &AppState, target_deck_id: String, source_deck_id: String, slide_indices: Vec<usize>, keep_source_theme: Option<bool>) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    let (source_ir, _) = load_deck_ir_helper(&state, &source_deck_id)?;
    let (mut target_ir, target_payload) = load_deck_ir_helper(&state, &target_deck_id)?;
    state.slide_undo.push_undo(&target_deck_id, target_ir.clone());
    if keep_source_theme.unwrap_or(false) {
        target_ir.theme_id = source_ir.theme_id.clone();
    }
    crate::engines::slide_studio_rs::clone_slides_between_irs(
        &state.vault_root,
        &source_deck_id,
        &source_ir,
        &target_deck_id,
        &mut target_ir,
        &slide_indices,
    )?;
    persist_ir_and_metadata(&state, &target_deck_id, &target_ir, target_payload)
}

#[tauri::command]
pub async fn slide_ir_clone_slides(
    state: State<'_, AppState>,
    target_deck_id: String,
    source_deck_id: String,
    slide_indices: Vec<usize>,
    keep_source_theme: Option<bool>,
) -> Result<crate::engines::slide_studio_rs::SlideIrEnvelope, AppError> {
    crate::commands::slideshow_cmd::slide_ir_clone_slides_lan_core(&state, target_deck_id, source_deck_id, slide_indices, keep_source_theme).await
}
