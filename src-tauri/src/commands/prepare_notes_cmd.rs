use crate::domain::ncert::NcertBookPayload;
use crate::domain::prepare_notes::{NotesEngineStatus, PreparedNotePayload, PreparedNoteRecord};
use crate::domain::slideshow::SlideDeckPayload;
use crate::domain::study_plan::StudyPlanPayload;
use crate::engines::indic_ime;
use crate::engines::slideshow_engine;
use crate::engines::wordcraft_engine::{
    atomic_write_file, build_ncert_chapter_note_markdown, build_starter_note_markdown,
    build_study_plan_note_markdown, check_web_host_available, convert_doc, extract_info,
    extract_plain_text, get_version_and_command_count, list_commands_json, note_dir_safe,
    notes_vault_root, render_page_png, resolve_wordcraft_cli, run_script,
    save_markdown_with_equations, validate_docx_zip_magic, validate_note_id,
};
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{
    delete_by_id, get_json, index_fts, list_json, upsert_json, JsonDocument, Table,
};
use serde_json::{json, Value};
use std::path::PathBuf;
use tauri::State;
use uuid::Uuid;

fn doc_to_record(doc: JsonDocument<PreparedNotePayload>) -> PreparedNoteRecord {
    PreparedNoteRecord {
        id: doc.id,
        payload: doc.payload,
        created_at: doc.created_at,
        updated_at: doc.updated_at,
    }
}

fn index_note_fts(
    state: &AppState,
    note_id: &str,
    payload: &PreparedNotePayload,
    body_text: &str,
) -> Result<(), AppError> {
    let tags = format!(
        "prepare_note document {} {} {} {}",
        payload.class_id,
        payload.subject_code,
        payload.language_code,
        payload.tags.join(" ")
    );
    state.with_pool(|pool| {
        index_fts(
            pool,
            "prepared_note",
            note_id,
            &payload.title,
            body_text,
            &tags,
        )
    })
}

pub(crate) fn persist_note(
    state: &AppState,
    note_id: String,
    mut payload: PreparedNotePayload,
    doc_path: PathBuf,
) -> Result<PreparedNoteRecord, AppError> {
    let info = extract_info(&doc_path).unwrap_or_else(|_| json!({}));
    let plain = extract_plain_text(&doc_path).unwrap_or_default();
    let wc = info
        .get("words")
        .and_then(|v| v.as_u64())
        .map(|n| n as u32)
        .unwrap_or_else(|| plain.split_whitespace().count() as u32);
    let pc = info
        .get("pages")
        .and_then(|v| v.as_u64())
        .map(|n| n.max(1) as u32)
        .unwrap_or(1);

    payload.word_count = wc;
    payload.page_count = pc;
    payload.preview_snippet = crate::engines::notes_proofing::make_preview_snippet(&plain);
    payload.doc_rel_path = format!("vault/notes/{note_id}/note.docx");

    let saved = state.with_pool(|pool| {
        upsert_json(pool, Table::PreparedNotes, &note_id, 1, &payload)?;
        let doc: JsonDocument<PreparedNotePayload> =
            get_json(pool, Table::PreparedNotes, &note_id)?
                .ok_or_else(|| AppError::Database("Failed to reload prepared note".into()))?;
        Ok(doc_to_record(doc))
    })?;
    let _ = index_note_fts(state, &note_id, &saved.payload, &plain);
    Ok(saved)
}

pub(crate) async fn get_notes_engine_status_lan_core(state: &AppState) -> Result<NotesEngineStatus, AppError> {
    let root = state.vault_root.clone();
    tokio::task::spawn_blocking(move || {
        let notes_dir = notes_vault_root(&root);
        let _ = std::fs::create_dir_all(&notes_dir);
        let cli = resolve_wordcraft_cli();
        let (ver, cnt) = get_version_and_command_count();
        let indic_count = indic_ime::language_count();
        NotesEngineStatus {
            wordcraft_available: cli.is_some(),
            wordcraft_cli_path: cli.map(|p| p.to_string_lossy().to_string()),
            wordcraft_version: ver,
            wordcraft_command_count: cnt,
            web_host_available: check_web_host_available(),
            indic_languages_count: indic_count,
            indic_engine: "rust-cleanroom-mit".into(),
            notes_root: notes_dir.to_string_lossy().to_string(),
        }
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Status task failed: {e}")))
}

#[tauri::command]
pub async fn get_notes_engine_status(
    state: State<'_, AppState>,
) -> Result<NotesEngineStatus, AppError> {
    crate::commands::prepare_notes_cmd::get_notes_engine_status_lan_core(&state).await
}

// ============================================================================
// WordCraft Prepare Notes CRUD, Import/Export & Automation IPC
// ============================================================================

#[tauri::command]
pub async fn list_prepared_notes(
    state: State<'_, AppState>,
    class_id: Option<String>,
    subject_code: Option<String>,
) -> Result<Vec<PreparedNoteRecord>, AppError> {
    state.with_pool(|pool| {
        let mut docs: Vec<JsonDocument<PreparedNotePayload>> =
            list_json(pool, Table::PreparedNotes)?;
        docs.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(docs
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
            .collect())
    })
}

struct NoteDraftSpec {
    title: String,
    class_id: String,
    subject_code: String,
    language_code: String,
    md_content: String,
    tags: Vec<String>,
    linked_study_plan_id: Option<String>,
    linked_ncert_book_id: Option<String>,
    linked_ncert_chapter_id: Option<String>,
}

fn create_note_from_markdown(
    state: &AppState,
    spec: NoteDraftSpec,
) -> Result<PreparedNoteRecord, AppError> {
    let note_id = format!("note_{}", Uuid::new_v4().simple());
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    std::fs::create_dir_all(&dir)?;
    let md_path = dir.join("seed.md");
    let doc_path = dir.join("note.docx");
    std::fs::write(&md_path, spec.md_content.as_bytes())?;
    convert_doc(&md_path, &doc_path, false, None)?;
    let _ = std::fs::remove_file(&md_path);

    let payload = PreparedNotePayload {
        title: spec.title,
        class_id: spec.class_id,
        subject_code: spec.subject_code,
        language_code: spec.language_code,
        theme_name: "Craft".into(),
        word_count: 0,
        page_count: 1,
        track_changes_enabled: false,
        linked_study_plan_id: spec.linked_study_plan_id,
        linked_ncert_book_id: spec.linked_ncert_book_id,
        linked_ncert_chapter_id: spec.linked_ncert_chapter_id,
        linked_mindmap_id: None,
        linked_slide_deck_id: None,
        doc_rel_path: format!("vault/notes/{note_id}/note.docx"),
        tags: spec.tags,
        workspace_id: "default".into(),
        folder_id: None,
        status: Default::default(),
        favorite: false,
        is_material: false,
        trashed: false,
        sort_order: 0,
        sidecar_notes: String::new(),
        goal: Default::default(),
        snapshots: Vec::new(),
        images: Vec::new(),
        external_file_path: None,
        custom_created_at: None,
        preview_snippet: String::new(),
    };
    persist_note(state, note_id, payload, doc_path)
}

pub(crate) async fn create_prepared_note_lan_core(state: &AppState, title: String, class_id: String, subject_code: String, language_code: String, template: Option<String>) -> Result<PreparedNoteRecord, AppError> {
    let note_id = format!("note_{}", Uuid::new_v4().simple());
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    let doc_path = dir.join("note.docx");
    let md = build_starter_note_markdown(&title, template.as_deref(), &language_code);
    let dp_clone = doc_path.clone();
    let dir_clone = dir.clone();

    tokio::task::spawn_blocking(move || -> Result<(), AppError> {
        std::fs::create_dir_all(&dir_clone)?;
        let md_path = dir_clone.join("seed.md");
        std::fs::write(&md_path, md.as_bytes())?;
        convert_doc(&md_path, &dp_clone, false, None)?;
        let _ = std::fs::remove_file(&md_path);
        Ok(())
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Create note task failed: {e}")))??;

    let payload = PreparedNotePayload {
        title,
        class_id,
        subject_code,
        language_code,
        theme_name: "Craft".into(),
        word_count: 0,
        page_count: 1,
        track_changes_enabled: false,
        linked_study_plan_id: None,
        linked_ncert_book_id: None,
        linked_ncert_chapter_id: None,
        linked_mindmap_id: None,
        linked_slide_deck_id: None,
        doc_rel_path: format!("vault/notes/{note_id}/note.docx"),
        tags: template.into_iter().collect(),
        workspace_id: "default".into(),
        folder_id: None,
        status: Default::default(),
        favorite: false,
        is_material: false,
        trashed: false,
        sort_order: 0,
        sidecar_notes: String::new(),
        goal: Default::default(),
        snapshots: Vec::new(),
        images: Vec::new(),
        external_file_path: None,
        custom_created_at: None,
        preview_snippet: String::new(),
    };
    persist_note(&state, note_id, payload, doc_path)
}

#[tauri::command]
pub async fn create_prepared_note(
    state: State<'_, AppState>,
    title: String,
    class_id: String,
    subject_code: String,
    language_code: String,
    template: Option<String>,
) -> Result<PreparedNoteRecord, AppError> {
    crate::commands::prepare_notes_cmd::create_prepared_note_lan_core(&state, title, class_id, subject_code, language_code, template).await
}

pub(crate) async fn read_prepared_note_bytes_lan_core(state: &AppState, note_id: String) -> Result<Vec<u8>, AppError> {
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    let doc_path = dir.join("note.docx");
    if !doc_path.exists() {
        return Err(AppError::NotFound("Prepared note archive not found".into()));
    }
    tokio::task::spawn_blocking(move || std::fs::read(&doc_path).map_err(AppError::Io))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Read note failed: {e}")))?
}

#[tauri::command]
pub async fn read_prepared_note_bytes(
    state: State<'_, AppState>,
    note_id: String,
) -> Result<Vec<u8>, AppError> {
    crate::commands::prepare_notes_cmd::read_prepared_note_bytes_lan_core(&state, note_id).await
}

pub(crate) async fn read_prepared_note_text_lan_core(state: &AppState, note_id: String) -> Result<String, AppError> {
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    let doc_path = dir.join("note.docx");
    if !doc_path.exists() {
        return Err(AppError::NotFound("Prepared note archive not found".into()));
    }
    tokio::task::spawn_blocking(move || extract_plain_text(&doc_path))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Extract note text failed: {e}")))?
}

#[tauri::command]
pub async fn read_prepared_note_text(
    state: State<'_, AppState>,
    note_id: String,
) -> Result<String, AppError> {
    crate::commands::prepare_notes_cmd::read_prepared_note_text_lan_core(&state, note_id).await
}

pub(crate) async fn save_prepared_note_bytes_lan_core(state: &AppState, note_id: String, raw_bytes: Vec<u8>, metadata_patch: Option<PreparedNotePayload>) -> Result<PreparedNoteRecord, AppError> {
    validate_note_id(&note_id)?;
    validate_docx_zip_magic(&raw_bytes)?;
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    let doc_path = dir.join("note.docx");
    let dp_clone = doc_path.clone();

    tokio::task::spawn_blocking(move || atomic_write_file(&dp_clone, &raw_bytes))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Save note failed: {e}")))??;

    let payload = if let Some(patch) = metadata_patch {
        patch
    } else {
        state.with_pool(|pool| {
            let doc: JsonDocument<PreparedNotePayload> =
                get_json(pool, Table::PreparedNotes, &note_id)?
                    .ok_or_else(|| AppError::NotFound("Prepared note record not found".into()))?;
            Ok(doc.payload)
        })?
    };
    persist_note(&state, note_id, payload, doc_path)
}

#[tauri::command]
pub async fn save_prepared_note_bytes(
    state: State<'_, AppState>,
    note_id: String,
    raw_bytes: Vec<u8>,
    metadata_patch: Option<PreparedNotePayload>,
) -> Result<PreparedNoteRecord, AppError> {
    crate::commands::prepare_notes_cmd::save_prepared_note_bytes_lan_core(&state, note_id, raw_bytes, metadata_patch).await
}

pub(crate) async fn save_prepared_note_markdown_lan_core(state: &AppState, note_id: String, markdown: String) -> Result<PreparedNoteRecord, AppError> {
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    let doc_path = dir.join("note.docx");
    let sidecar_md = dir.join("note.md");
    let dp_clone = doc_path.clone();

    let md_clone = markdown.clone();
    tokio::task::spawn_blocking(move || -> Result<(), AppError> {
        // Persist exact raw markdown sidecar so LaTeX/wiki-links/highlights round-trip losslessly
        atomic_write_file(&sidecar_md, md_clone.as_bytes())?;
        save_markdown_with_equations(&md_clone, &dp_clone)?;
        Ok(())
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Save note markdown failed: {e}")))??;

    let payload = state.with_pool(|pool| {
        let doc: JsonDocument<PreparedNotePayload> =
            get_json(pool, Table::PreparedNotes, &note_id)?
                .ok_or_else(|| AppError::NotFound("Prepared note record not found".into()))?;
        Ok(doc.payload)
    })?;
    if let Some(ext_path) = &payload.external_file_path {
        let _ = crate::engines::notes_backup::write_external_markdown_file(
            std::path::Path::new(ext_path),
            &markdown,
        );
    }
    persist_note(&state, note_id, payload, doc_path)
}

#[tauri::command]
pub async fn save_prepared_note_markdown(
    state: State<'_, AppState>,
    note_id: String,
    markdown: String,
) -> Result<PreparedNoteRecord, AppError> {
    crate::commands::prepare_notes_cmd::save_prepared_note_markdown_lan_core(&state, note_id, markdown).await
}

pub(crate) async fn read_prepared_note_markdown_lan_core(state: &AppState, note_id: String) -> Result<String, AppError> {
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    let sidecar_md = dir.join("note.md");
    if sidecar_md.is_file() {
        return tokio::task::spawn_blocking(move || {
            std::fs::read_to_string(&sidecar_md).map_err(AppError::from)
        })
        .await
        .map_err(|e| AppError::ExternalTool(format!("Read markdown failed: {e}")))?;
    }
    let doc_path = dir.join("note.docx");
    if !doc_path.exists() {
        return Err(AppError::NotFound("Prepared note archive not found".into()));
    }
    let tmp_md = dir.join(".preview.md");
    tokio::task::spawn_blocking(move || -> Result<String, AppError> {
        convert_doc(&doc_path, &tmp_md, false, None)?;
        let text = std::fs::read_to_string(&tmp_md).unwrap_or_default();
        let _ = std::fs::remove_file(&tmp_md);
        Ok(text)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Read markdown failed: {e}")))?
}

#[tauri::command]
pub async fn read_prepared_note_markdown(
    state: State<'_, AppState>,
    note_id: String,
) -> Result<String, AppError> {
    crate::commands::prepare_notes_cmd::read_prepared_note_markdown_lan_core(&state, note_id).await
}

pub(crate) async fn render_prepared_note_preview_lan_core(state: &AppState, note_id: String, page: Option<u32>, scale: Option<f32>) -> Result<String, AppError> {
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    let doc_path = dir.join("note.docx");
    let page_num = page.unwrap_or(1).max(1);
    let out_png = dir.join("previews").join(format!("page-{page_num:02}.png"));
    tokio::task::spawn_blocking(move || {
        let p = render_page_png(&doc_path, &out_png, page_num, scale.unwrap_or(1.5))?;
        Ok(p.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Render note preview failed: {e}")))?
}

#[tauri::command]
pub async fn render_prepared_note_preview(
    state: State<'_, AppState>,
    note_id: String,
    page: Option<u32>,
    scale: Option<f32>,
) -> Result<String, AppError> {
    crate::commands::prepare_notes_cmd::render_prepared_note_preview_lan_core(&state, note_id, page, scale).await
}

pub(crate) async fn delete_prepared_note_lan_core(state: &AppState, note_id: String) -> Result<(), AppError> {
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    state.with_pool(|pool| {
        let _ = delete_by_id(pool, Table::PreparedNotes, &note_id)?;
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let _ = conn.execute(
            "DELETE FROM global_search_fts WHERE entity_id = ?1 AND entity_type = 'prepared_note'",
            rusqlite::params![note_id],
        );
        Ok(())
    })?;
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    Ok(())
}

#[tauri::command]
pub async fn delete_prepared_note(
    state: State<'_, AppState>,
    note_id: String,
) -> Result<(), AppError> {
    crate::commands::prepare_notes_cmd::delete_prepared_note_lan_core(&state, note_id).await
}

#[tauri::command]
pub async fn import_note_document(
    state: State<'_, AppState>,
    source_path: String,
    class_id: String,
    subject_code: String,
    language_code: String,
) -> Result<PreparedNoteRecord, AppError> {
    let src = PathBuf::from(&source_path);
    if !src.is_file() {
        return Err(AppError::NotFound(format!("Source file not found: {source_path}")));
    }
    let title = src
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported Note")
        .to_string();
    let note_id = format!("note_{}", Uuid::new_v4().simple());
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    let doc_path = dir.join("note.docx");
    let dp_clone = doc_path.clone();
    let dir_clone = dir.clone();

    tokio::task::spawn_blocking(move || -> Result<(), AppError> {
        std::fs::create_dir_all(&dir_clone)?;
        let ext = src
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "docx" {
            let bytes = std::fs::read(&src)?;
            validate_docx_zip_magic(&bytes)?;
            atomic_write_file(&dp_clone, &bytes)?;
        } else {
            convert_doc(&src, &dp_clone, false, None)?;
        }
        Ok(())
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Import note failed: {e}")))??;

    let payload = PreparedNotePayload {
        title,
        class_id,
        subject_code,
        language_code,
        theme_name: "Craft".into(),
        word_count: 0,
        page_count: 1,
        track_changes_enabled: false,
        linked_study_plan_id: None,
        linked_ncert_book_id: None,
        linked_ncert_chapter_id: None,
        linked_mindmap_id: None,
        linked_slide_deck_id: None,
        doc_rel_path: format!("vault/notes/{note_id}/note.docx"),
        tags: vec!["imported".into()],
        workspace_id: "default".into(),
        folder_id: None,
        status: Default::default(),
        favorite: false,
        is_material: false,
        trashed: false,
        sort_order: 0,
        sidecar_notes: String::new(),
        goal: Default::default(),
        snapshots: Vec::new(),
        images: Vec::new(),
        external_file_path: None,
        custom_created_at: None,
        preview_snippet: String::new(),
    };
    persist_note(&state, note_id, payload, doc_path)
}

#[tauri::command]
pub async fn export_prepared_note(
    state: State<'_, AppState>,
    note_id: String,
    format: String,
    dest_path: String,
    print_markup: bool,
    password: Option<String>,
) -> Result<Value, AppError> {
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    let doc_path = dir.join("note.docx");
    if !doc_path.exists() {
        return Err(AppError::NotFound("Prepared note archive not found".into()));
    }
    let dest = PathBuf::from(&dest_path);
    let dest_clone = dest.clone();
    let fmt = format.to_ascii_lowercase();

    let bytes_len = tokio::task::spawn_blocking(move || -> Result<u64, AppError> {
        if fmt == "docx" && password.as_deref().unwrap_or("").is_empty() {
            let bytes = std::fs::read(&doc_path)?;
            atomic_write_file(&dest_clone, &bytes)?;
        } else if fmt == "png" {
            render_page_png(&doc_path, &dest_clone, 1, 2.0)?;
        } else {
            convert_doc(&doc_path, &dest_clone, print_markup, password.as_deref())?;
        }
        let meta = std::fs::metadata(&dest_clone)?;
        if meta.len() == 0 {
            return Err(AppError::ExternalTool("Export produced an empty file".into()));
        }
        Ok(meta.len())
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Export note failed: {e}")))??;

    Ok(json!({
        "path": dest_path,
        "format": format,
        "bytes": bytes_len
    }))
}

pub(crate) async fn execute_note_commands_lan_core(state: &AppState, note_id: String, commands: Vec<Value>, author: Option<String>) -> Result<Value, AppError> {
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    let doc_path = dir.join("note.docx");
    let dp_clone = doc_path.clone();

    let output = tokio::task::spawn_blocking(move || {
        run_script(
            Some(&dp_clone),
            None,
            &commands,
            &[dp_clone.as_path()],
            author.as_deref(),
        )
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Execute note command failed: {e}")))??;

    let payload = state.with_pool(|pool| {
        let doc: JsonDocument<PreparedNotePayload> =
            get_json(pool, Table::PreparedNotes, &note_id)?
                .ok_or_else(|| AppError::NotFound("Prepared note not found".into()))?;
        Ok(doc.payload)
    })?;
    let updated = persist_note(&state, note_id, payload, doc_path)?;

    Ok(json!({
        "ok": true,
        "output": output.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>(),
        "note": updated
    }))
}

#[tauri::command]
pub async fn execute_note_commands(
    state: State<'_, AppState>,
    note_id: String,
    commands: Vec<Value>,
    author: Option<String>,
) -> Result<Value, AppError> {
    crate::commands::prepare_notes_cmd::execute_note_commands_lan_core(&state, note_id, commands, author).await
}

pub(crate) async fn list_note_engine_commands_lan_core(filter: Option<String>) -> Result<Value, AppError> {
    tokio::task::spawn_blocking(move || list_commands_json(filter.as_deref()))
        .await
        .map_err(|e| AppError::ExternalTool(format!("List note commands failed: {e}")))?
}

#[tauri::command]
pub async fn list_note_engine_commands(filter: Option<String>) -> Result<Value, AppError> {
    crate::commands::prepare_notes_cmd::list_note_engine_commands_lan_core(filter).await
}

#[tauri::command]
pub async fn get_notes_mcp_config(state: State<'_, AppState>) -> Result<Value, AppError> {
    let root = notes_vault_root(&state.vault_root);
    std::fs::create_dir_all(&root)?;
    let root_str = root.to_string_lossy().to_string();
    let cli = resolve_wordcraft_cli()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "wordcraft-cli".into());
    Ok(json!({
        "mcpServers": {
            "mcraft-notes": {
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

// ============================================================================
// Cross-Module Classroom Bridges
// ============================================================================

pub(crate) async fn draft_note_from_ncert_chapter_lan_core(state: &AppState, book_id: String, chapter_id: String, language_code: String) -> Result<PreparedNoteRecord, AppError> {
    let book: JsonDocument<NcertBookPayload> = state.with_pool(|pool| {
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })?;
    let chapter = book
        .payload
        .chapters
        .iter()
        .find(|c| c.chapter_id == chapter_id);
    let title = format!(
        "{} — {}",
        book.payload.book_title,
        chapter
            .map(|c| format!("Ch {} {}", c.number, c.title))
            .unwrap_or_else(|| chapter_id.clone())
    );
    let md = build_ncert_chapter_note_markdown(&book.payload, chapter, &chapter_id);
    create_note_from_markdown(
        &state,
        NoteDraftSpec {
            title,
            class_id: format!("cls_{}_a", book.payload.grade_level),
            subject_code: book.payload.subject_category,
            language_code,
            md_content: md,
            tags: vec!["ncert".into(), "generated".into()],
            linked_study_plan_id: None,
            linked_ncert_book_id: Some(book_id),
            linked_ncert_chapter_id: Some(chapter_id),
        },
    )
}

#[tauri::command]
pub async fn draft_note_from_ncert_chapter(
    state: State<'_, AppState>,
    book_id: String,
    chapter_id: String,
    language_code: String,
) -> Result<PreparedNoteRecord, AppError> {
    crate::commands::prepare_notes_cmd::draft_note_from_ncert_chapter_lan_core(&state, book_id, chapter_id, language_code).await
}

pub(crate) async fn draft_note_from_study_plan_lan_core(state: &AppState, study_plan_id: String, language_code: String) -> Result<PreparedNoteRecord, AppError> {
    let plan: JsonDocument<StudyPlanPayload> = state.with_pool(|pool| {
        get_json(pool, Table::StudyPlans, &study_plan_id)?
            .ok_or_else(|| AppError::NotFound("Study plan not found".into()))
    })?;
    let md = build_study_plan_note_markdown(&plan.payload);
    create_note_from_markdown(
        &state,
        NoteDraftSpec {
            title: format!("{} — Notes", plan.payload.title),
            class_id: plan.payload.class_id,
            subject_code: plan.payload.subject_code,
            language_code,
            md_content: md,
            tags: vec!["study-plan".into(), "generated".into()],
            linked_study_plan_id: Some(study_plan_id),
            linked_ncert_book_id: None,
            linked_ncert_chapter_id: None,
        },
    )
}

#[tauri::command]
pub async fn draft_note_from_study_plan(
    state: State<'_, AppState>,
    study_plan_id: String,
    language_code: String,
) -> Result<PreparedNoteRecord, AppError> {
    crate::commands::prepare_notes_cmd::draft_note_from_study_plan_lan_core(&state, study_plan_id, language_code).await
}

pub(crate) async fn send_note_to_slideshow_lan_core(state: &AppState, note_id: String, theme_id: Option<String>) -> Result<String, AppError> {
    let note_doc: JsonDocument<PreparedNotePayload> = state.with_pool(|pool| {
        get_json(pool, Table::PreparedNotes, &note_id)?
            .ok_or_else(|| AppError::NotFound("Prepared note not found".into()))
    })?;
    let dir = note_dir_safe(&state.vault_root, &note_id)?;
    let doc_path = dir.join("note.docx");
    let md_path = dir.join(".to_slides.md");

    let deck_id = format!("deck_{}", Uuid::new_v4().simple());
    let deck_dir = slideshow_engine::deck_dir_safe(&state.vault_root, &deck_id)?;
    let deck_path = deck_dir.join("deck.deckcraft");
    let dp_clone = deck_path.clone();

    tokio::task::spawn_blocking(move || -> Result<(), AppError> {
        std::fs::create_dir_all(&deck_dir)?;
        convert_doc(&doc_path, &md_path, false, None)?;
        slideshow_engine::convert_deck(&md_path, &dp_clone)?;
        let _ = std::fs::remove_file(&md_path);
        Ok(())
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Send to Slide Show failed: {e}")))??;

    let info = slideshow_engine::inspect_deck_info(&deck_path).unwrap_or_else(|_| json!({}));
    let slide_count = slideshow_engine::extract_slide_count(&info);
    let deck_payload = SlideDeckPayload {
        title: format!("{} — Slides", note_doc.payload.title),
        class_id: note_doc.payload.class_id,
        subject_code: note_doc.payload.subject_code,
        theme_id: slideshow_engine::map_theme_name(theme_id.as_deref()).to_ascii_lowercase(),
        aspect_ratio: "16:9".into(),
        slide_count,
        sections: Vec::new(),
        custom_shows: Vec::new(),
        linked_study_plan_id: note_doc.payload.linked_study_plan_id,
        linked_ncert_book_id: note_doc.payload.linked_ncert_book_id,
        linked_ncert_chapter_id: note_doc.payload.linked_ncert_chapter_id,
        linked_mindmap_id: note_doc.payload.linked_mindmap_id,
        linked_question_ids: Vec::new(),
        deck_rel_path: format!("vault/slides/{deck_id}/deck.deckcraft"),
        thumbnail_rel_path: None,
        tags: vec!["from-notes".into()],
    };
    state.with_pool(|pool| {
        upsert_json(pool, Table::Presentations, &deck_id, 1, &deck_payload)
    })?;
    Ok(deck_id)
}

#[tauri::command]
pub async fn send_note_to_slideshow(
    state: State<'_, AppState>,
    note_id: String,
    theme_id: Option<String>,
) -> Result<String, AppError> {
    crate::commands::prepare_notes_cmd::send_note_to_slideshow_lan_core(&state, note_id, theme_id).await
}
