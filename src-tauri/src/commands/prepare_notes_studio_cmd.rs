use crate::commands::prepare_notes_cmd::persist_note;
use crate::domain::prepare_notes::{
    BacklinkHit, BackupEntry, DailyWritingEntry, MountFolderResult, NoteFilterPayload,
    NoteFilterRecord, NoteFolderPayload, NoteFolderRecord, NoteMetaPatch, NotePlannerPayload,
    NoteSnapshot, NoteWorkspacePayload, NoteWorkspaceRecord, NoteWritingAnalysis,
    PreparedNotePayload, PreparedNoteRecord, ProofingIssue,
};
use crate::engines::notes_backup::{
    create_notes_backup, list_notes_backups, read_notes_backup, scan_external_markdown_folder,
    sync_notes_to_folder,
};
use crate::engines::notes_proofing::{
    apply_proofing_fix, apply_writing_transform, extract_wiki_links, make_preview_snippet,
    render_epub_xhtml, render_styled_html, strip_inline_notes,
};
use crate::engines::wordcraft_engine::{
    atomic_write_file, convert_doc, note_dir_safe, render_page_png,
};
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{delete_by_id, get_json, list_json, upsert_json, JsonDocument, Table};
use chrono::Utc;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::PathBuf;
use tauri::State;
use uuid::Uuid;

fn read_note_md_blocking(vault_root: &std::path::Path, note_id: &str) -> Result<String, AppError> {
    let dir = note_dir_safe(vault_root, note_id)?;
    let doc_path = dir.join("note.docx");
    if !doc_path.exists() {
        return Ok(String::new());
    }
    let tmp_md = dir.join(format!(".tmp_{}.md", Uuid::new_v4().simple()));
    convert_doc(&doc_path, &tmp_md, false, None)?;
    let text = std::fs::read_to_string(&tmp_md).unwrap_or_default();
    let _ = std::fs::remove_file(&tmp_md);
    Ok(text)
}

fn write_note_md_blocking(
    vault_root: &std::path::Path,
    note_id: &str,
    markdown: &str,
) -> Result<PathBuf, AppError> {
    let dir = note_dir_safe(vault_root, note_id)?;
    std::fs::create_dir_all(&dir)?;
    let doc_path = dir.join("note.docx");
    let md_path = dir.join(format!(".save_{}.md", Uuid::new_v4().simple()));
    std::fs::write(&md_path, markdown.as_bytes())?;
    convert_doc(&md_path, &doc_path, false, None)?;
    let _ = std::fs::remove_file(&md_path);
    Ok(doc_path)
}

fn doc_to_note(d: JsonDocument<PreparedNotePayload>) -> PreparedNoteRecord {
    PreparedNoteRecord {
        id: d.id,
        payload: d.payload,
        created_at: d.created_at,
        updated_at: d.updated_at,
    }
}

// ============================================================================
// Workspaces, Folders & Smart Filters
// ============================================================================

#[tauri::command]
pub async fn list_note_workspaces(
    state: State<'_, AppState>,
) -> Result<Vec<NoteWorkspaceRecord>, AppError> {
    state.with_pool(|pool| {
        let mut docs: Vec<JsonDocument<NoteWorkspacePayload>> =
            list_json(pool, Table::NoteWorkspaces)?;
        if docs.is_empty() {
            let def = NoteWorkspacePayload {
                name: "Classroom Handbook".into(),
                icon: "book".into(),
                color: "amber".into(),
                goal: Default::default(),
                template: "curriculum".into(),
            };
            upsert_json(pool, Table::NoteWorkspaces, "default", 1, &def)?;
            // Seed starter folders
            for (i, fname) in ["Chapters", "Reference", "Worksheets"].iter().enumerate() {
                let fid = format!("fld_default_{i}");
                let fp = NoteFolderPayload {
                    workspace_id: "default".into(),
                    parent_id: None,
                    name: (*fname).to_string(),
                    color: match i {
                        0 => "amber",
                        1 => "sage",
                        _ => "slate",
                    }
                    .into(),
                    goal: Default::default(),
                    expanded: true,
                    sort_order: i as i64,
                    external_path: None,
                };
                upsert_json(pool, Table::NoteFolders, &fid, 1, &fp)?;
            }
            docs = list_json(pool, Table::NoteWorkspaces)?;
        }
        docs.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        Ok(docs
            .into_iter()
            .map(|d| NoteWorkspaceRecord {
                id: d.id,
                payload: d.payload,
                created_at: d.created_at,
                updated_at: d.updated_at,
            })
            .collect())
    })
}

pub(crate) async fn create_note_workspace_lan_core(state: &AppState, name: String, template: String) -> Result<NoteWorkspaceRecord, AppError> {
    let ws_id = format!("ws_{}", Uuid::new_v4().simple());
    let tpl = template.to_ascii_lowercase();
    let payload = NoteWorkspacePayload {
        name: name.trim().to_string(),
        icon: "book".into(),
        color: "amber".into(),
        goal: Default::default(),
        template: tpl.clone(),
    };
    let starter_folders: &[&str] = match tpl.as_str() {
        "curriculum" => &["Chapters", "Reference", "Worksheets"],
        "lessons" => &["Lectures", "Activities"],
        "research" => &["Sections", "Citations & Notes"],
        "handbook" => &["Published", "Drafts"],
        _ => &[],
    };
    state.with_pool(|pool| {
        upsert_json(pool, Table::NoteWorkspaces, &ws_id, 1, &payload)?;
        for (i, fname) in starter_folders.iter().enumerate() {
            let fid = format!("fld_{}", Uuid::new_v4().simple());
            let fp = NoteFolderPayload {
                workspace_id: ws_id.clone(),
                parent_id: None,
                name: (*fname).to_string(),
                color: "neutral".into(),
                goal: Default::default(),
                expanded: true,
                sort_order: i as i64,
                external_path: None,
            };
            upsert_json(pool, Table::NoteFolders, &fid, 1, &fp)?;
        }
        let doc: JsonDocument<NoteWorkspacePayload> =
            get_json(pool, Table::NoteWorkspaces, &ws_id)?
                .ok_or_else(|| AppError::Database("Failed to reload workspace".into()))?;
        Ok(NoteWorkspaceRecord {
            id: doc.id,
            payload: doc.payload,
            created_at: doc.created_at,
            updated_at: doc.updated_at,
        })
    })
}

#[tauri::command]
pub async fn create_note_workspace(
    state: State<'_, AppState>,
    name: String,
    template: String,
) -> Result<NoteWorkspaceRecord, AppError> {
    crate::commands::prepare_notes_studio_cmd::create_note_workspace_lan_core(&state, name, template).await
}

#[tauri::command]
pub async fn list_note_folders(
    state: State<'_, AppState>,
    workspace_id: String,
) -> Result<Vec<NoteFolderRecord>, AppError> {
    state.with_pool(|pool| {
        let mut docs: Vec<JsonDocument<NoteFolderPayload>> = list_json(pool, Table::NoteFolders)?;
        docs.retain(|d| d.payload.workspace_id == workspace_id);
        docs.sort_by_key(|d| (d.payload.sort_order, d.payload.name.clone()));
        Ok(docs
            .into_iter()
            .map(|d| NoteFolderRecord {
                id: d.id,
                payload: d.payload,
                created_at: d.created_at,
                updated_at: d.updated_at,
            })
            .collect())
    })
}

#[tauri::command]
pub async fn upsert_note_folder(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: NoteFolderPayload,
) -> Result<NoteFolderRecord, AppError> {
    let fid = id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("fld_{}", Uuid::new_v4().simple()));
    state.with_pool(|pool| {
        upsert_json(pool, Table::NoteFolders, &fid, 1, &payload)?;
        let doc: JsonDocument<NoteFolderPayload> = get_json(pool, Table::NoteFolders, &fid)?
            .ok_or_else(|| AppError::Database("Failed to reload folder".into()))?;
        Ok(NoteFolderRecord {
            id: doc.id,
            payload: doc.payload,
            created_at: doc.created_at,
            updated_at: doc.updated_at,
        })
    })
}

#[tauri::command]
pub async fn delete_note_folder(
    state: State<'_, AppState>,
    folder_id: String,
) -> Result<(), AppError> {
    state.with_pool(|pool| {
        let _ = delete_by_id(pool, Table::NoteFolders, &folder_id)?;
        // Unfile notes from deleted folder
        let notes: Vec<JsonDocument<PreparedNotePayload>> =
            list_json(pool, Table::PreparedNotes)?;
        for mut n in notes {
            if n.payload.folder_id.as_deref() == Some(&folder_id) {
                n.payload.folder_id = None;
                upsert_json(pool, Table::PreparedNotes, &n.id, 1, &n.payload)?;
            }
        }
        Ok(())
    })
}

#[tauri::command]
pub async fn list_note_filters(
    state: State<'_, AppState>,
    workspace_id: String,
) -> Result<Vec<NoteFilterRecord>, AppError> {
    state.with_pool(|pool| {
        let mut docs: Vec<JsonDocument<NoteFilterPayload>> = list_json(pool, Table::NoteFilters)?;
        docs.retain(|d| d.payload.workspace_id == workspace_id);
        Ok(docs
            .into_iter()
            .map(|d| NoteFilterRecord {
                id: d.id,
                payload: d.payload,
                created_at: d.created_at,
                updated_at: d.updated_at,
            })
            .collect())
    })
}

pub(crate) async fn upsert_note_filter_lan_core(state: &AppState, id: Option<String>, payload: NoteFilterPayload) -> Result<NoteFilterRecord, AppError> {
    let fid = id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("flt_{}", Uuid::new_v4().simple()));
    state.with_pool(|pool| {
        upsert_json(pool, Table::NoteFilters, &fid, 1, &payload)?;
        let doc: JsonDocument<NoteFilterPayload> = get_json(pool, Table::NoteFilters, &fid)?
            .ok_or_else(|| AppError::Database("Failed to reload filter".into()))?;
        Ok(NoteFilterRecord {
            id: doc.id,
            payload: doc.payload,
            created_at: doc.created_at,
            updated_at: doc.updated_at,
        })
    })
}

#[tauri::command]
pub async fn upsert_note_filter(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: NoteFilterPayload,
) -> Result<NoteFilterRecord, AppError> {
    crate::commands::prepare_notes_studio_cmd::upsert_note_filter_lan_core(&state, id, payload).await
}

pub(crate) async fn delete_note_filter_lan_core(state: &AppState, filter_id: String) -> Result<(), AppError> {
    state.with_pool(|pool| {
        let _ = delete_by_id(pool, Table::NoteFilters, &filter_id)?;
        Ok(())
    })
}

#[tauri::command]
pub async fn delete_note_filter(
    state: State<'_, AppState>,
    filter_id: String,
) -> Result<(), AppError> {
    crate::commands::prepare_notes_studio_cmd::delete_note_filter_lan_core(&state, filter_id).await
}

// ============================================================================
// Note Meta Patch, Lifecycle, Snapshots & Backlinks
// ============================================================================

pub(crate) async fn update_prepared_note_meta_lan_core(state: &AppState, note_id: String, patch: NoteMetaPatch) -> Result<PreparedNoteRecord, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<PreparedNotePayload> =
            get_json(pool, Table::PreparedNotes, &note_id)?
                .ok_or_else(|| AppError::NotFound("Prepared note not found".into()))?;
        if let Some(t) = patch.title {
            doc.payload.title = t;
        }
        if let Some(fid) = patch.folder_id {
            doc.payload.folder_id = fid;
        }
        if let Some(ws) = patch.workspace_id {
            doc.payload.workspace_id = ws;
        }
        if let Some(st) = patch.status {
            doc.payload.status = st;
        }
        if let Some(fav) = patch.favorite {
            doc.payload.favorite = fav;
        }
        if let Some(mat) = patch.is_material {
            doc.payload.is_material = mat;
        }
        if let Some(tr) = patch.trashed {
            doc.payload.trashed = tr;
        }
        if let Some(so) = patch.sort_order {
            doc.payload.sort_order = so;
        }
        if let Some(sc) = patch.sidecar_notes {
            doc.payload.sidecar_notes = sc;
        }
        if let Some(g) = patch.goal {
            doc.payload.goal = g;
        }
        if let Some(tags) = patch.tags {
            doc.payload.tags = tags;
        }
        if let Some(imgs) = patch.images {
            doc.payload.images = imgs;
        }
        if let Some(cc) = patch.custom_created_at {
            doc.payload.custom_created_at = cc;
        }
        if let Some(lc) = patch.language_code {
            doc.payload.language_code = lc;
        }
        upsert_json(pool, Table::PreparedNotes, &note_id, 1, &doc.payload)?;
        let reloaded: JsonDocument<PreparedNotePayload> =
            get_json(pool, Table::PreparedNotes, &note_id)?
                .ok_or_else(|| AppError::Database("Failed to reload note".into()))?;
        Ok(doc_to_note(reloaded))
    })
}

#[tauri::command]
pub async fn update_prepared_note_meta(
    state: State<'_, AppState>,
    note_id: String,
    patch: NoteMetaPatch,
) -> Result<PreparedNoteRecord, AppError> {
    crate::commands::prepare_notes_studio_cmd::update_prepared_note_meta_lan_core(&state, note_id, patch).await
}

pub(crate) async fn duplicate_prepared_note_lan_core(state: &AppState, note_id: String) -> Result<PreparedNoteRecord, AppError> {
    let orig: JsonDocument<PreparedNotePayload> = state.with_pool(|pool| {
        get_json(pool, Table::PreparedNotes, &note_id)?
            .ok_or_else(|| AppError::NotFound("Prepared note not found".into()))
    })?;
    let root = state.vault_root.clone();
    let new_id = format!("note_{}", Uuid::new_v4().simple());
    let orig_id = note_id.clone();
    let new_id_clone = new_id.clone();
    let doc_path = tokio::task::spawn_blocking(move || -> Result<PathBuf, AppError> {
        let src = note_dir_safe(&root, &orig_id)?.join("note.docx");
        let dst_dir = note_dir_safe(&root, &new_id_clone)?;
        std::fs::create_dir_all(&dst_dir)?;
        let dst = dst_dir.join("note.docx");
        let bytes = std::fs::read(&src)?;
        atomic_write_file(&dst, &bytes)?;
        Ok(dst)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Duplicate failed: {e}")))??;

    let mut payload = orig.payload;
    payload.title = format!("{} (Copy)", payload.title);
    payload.external_file_path = None;
    payload.trashed = false;
    persist_note(&state, new_id, payload, doc_path)
}

#[tauri::command]
pub async fn duplicate_prepared_note(
    state: State<'_, AppState>,
    note_id: String,
) -> Result<PreparedNoteRecord, AppError> {
    crate::commands::prepare_notes_studio_cmd::duplicate_prepared_note_lan_core(&state, note_id).await
}

pub(crate) async fn glue_prepared_notes_lan_core(state: &AppState, primary_note_id: String, secondary_note_id: String) -> Result<PreparedNoteRecord, AppError> {
    if primary_note_id == secondary_note_id {
        return Err(AppError::Validation("Cannot glue a note to itself".into()));
    }
    let root = state.vault_root.clone();
    let p_id = primary_note_id.clone();
    let s_id = secondary_note_id.clone();
    let (primary_doc, _secondary_doc) = state.with_pool(|pool| {
        let p: JsonDocument<PreparedNotePayload> =
            get_json(pool, Table::PreparedNotes, &primary_note_id)?
                .ok_or_else(|| AppError::NotFound("Primary note not found".into()))?;
        let s: JsonDocument<PreparedNotePayload> =
            get_json(pool, Table::PreparedNotes, &secondary_note_id)?
                .ok_or_else(|| AppError::NotFound("Secondary note not found".into()))?;
        Ok((p, s))
    })?;

    let doc_path = tokio::task::spawn_blocking(move || -> Result<PathBuf, AppError> {
        let md1 = read_note_md_blocking(&root, &p_id)?;
        let md2 = read_note_md_blocking(&root, &s_id)?;
        let merged = format!("{}\n\n---\n\n{}", md1.trim_end(), md2.trim_start());
        write_note_md_blocking(&root, &p_id, &merged)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Glue failed: {e}")))??;

    // Soft-trash secondary note
    state.with_pool(|pool| {
        if let Some(mut s) = get_json::<PreparedNotePayload>(pool, Table::PreparedNotes, &secondary_note_id)? {
            s.payload.trashed = true;
            upsert_json(pool, Table::PreparedNotes, &secondary_note_id, 1, &s.payload)?;
        }
        Ok(())
    })?;

    persist_note(&state, primary_note_id, primary_doc.payload, doc_path)
}

#[tauri::command]
pub async fn glue_prepared_notes(
    state: State<'_, AppState>,
    primary_note_id: String,
    secondary_note_id: String,
) -> Result<PreparedNoteRecord, AppError> {
    crate::commands::prepare_notes_studio_cmd::glue_prepared_notes_lan_core(&state, primary_note_id, secondary_note_id).await
}

pub(crate) async fn create_note_snapshot_lan_core(state: &AppState, note_id: String, label: String, content: String) -> Result<NoteSnapshot, AppError> {
    let snap = NoteSnapshot {
        id: format!("snap_{}", Uuid::new_v4().simple()),
        label: if label.trim().is_empty() {
            "Snapshot".into()
        } else {
            label.trim().to_string()
        },
        created_at: Utc::now().to_rfc3339(),
        word_count: content.split_whitespace().count() as u32,
        content,
    };
    state.with_pool(|pool| {
        let mut doc: JsonDocument<PreparedNotePayload> =
            get_json(pool, Table::PreparedNotes, &note_id)?
                .ok_or_else(|| AppError::NotFound("Prepared note not found".into()))?;
        doc.payload.snapshots.insert(0, snap.clone());
        doc.payload.snapshots.truncate(30);
        upsert_json(pool, Table::PreparedNotes, &note_id, 1, &doc.payload)?;
        Ok(snap)
    })
}

#[tauri::command]
pub async fn create_note_snapshot(
    state: State<'_, AppState>,
    note_id: String,
    label: String,
    content: String,
) -> Result<NoteSnapshot, AppError> {
    crate::commands::prepare_notes_studio_cmd::create_note_snapshot_lan_core(&state, note_id, label, content).await
}

pub(crate) async fn restore_note_snapshot_lan_core(state: &AppState, note_id: String, snapshot_id: String) -> Result<PreparedNoteRecord, AppError> {
    let (mut payload, content) = state.with_pool(|pool| {
        let doc: JsonDocument<PreparedNotePayload> =
            get_json(pool, Table::PreparedNotes, &note_id)?
                .ok_or_else(|| AppError::NotFound("Prepared note not found".into()))?;
        let snap = doc
            .payload
            .snapshots
            .iter()
            .find(|s| s.id == snapshot_id)
            .ok_or_else(|| AppError::NotFound("Snapshot not found".into()))?;
        Ok((doc.payload.clone(), snap.content.clone()))
    })?;
    let root = state.vault_root.clone();
    let nid = note_id.clone();
    let doc_path =
        tokio::task::spawn_blocking(move || write_note_md_blocking(&root, &nid, &content))
            .await
            .map_err(|e| AppError::ExternalTool(format!("Restore snapshot failed: {e}")))??;
    payload.preview_snippet = make_preview_snippet(&strip_inline_notes(""));
    persist_note(&state, note_id, payload, doc_path)
}

#[tauri::command]
pub async fn restore_note_snapshot(
    state: State<'_, AppState>,
    note_id: String,
    snapshot_id: String,
) -> Result<PreparedNoteRecord, AppError> {
    crate::commands::prepare_notes_studio_cmd::restore_note_snapshot_lan_core(&state, note_id, snapshot_id).await
}

pub(crate) async fn list_note_backlinks_lan_core(state: &AppState, note_id: String) -> Result<Vec<BacklinkHit>, AppError> {
    let (target_title, others) = state.with_pool(|pool| {
        let target: JsonDocument<PreparedNotePayload> =
            get_json(pool, Table::PreparedNotes, &note_id)?
                .ok_or_else(|| AppError::NotFound("Note not found".into()))?;
        let all: Vec<JsonDocument<PreparedNotePayload>> = list_json(pool, Table::PreparedNotes)?;
        let others: Vec<(String, String, String)> = all
            .into_iter()
            .filter(|d| d.id != note_id && !d.payload.trashed)
            .map(|d| (d.id, d.payload.title, d.payload.preview_snippet))
            .collect();
        Ok((target.payload.title, others))
    })?;
    let root = state.vault_root.clone();
    let hits = tokio::task::spawn_blocking(move || {
        let mut out = Vec::new();
        for (oid, otitle, osnip) in others {
            if let Ok(md) = read_note_md_blocking(&root, &oid) {
                let links = extract_wiki_links(&md);
                if links
                    .iter()
                    .any(|l| l.eq_ignore_ascii_case(&target_title))
                {
                    out.push(BacklinkHit {
                        note_id: oid,
                        title: otitle,
                        snippet: osnip,
                    });
                }
            }
        }
        out
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Backlink scan failed: {e}")))?;
    Ok(hits)
}

#[tauri::command]
pub async fn list_note_backlinks(
    state: State<'_, AppState>,
    note_id: String,
) -> Result<Vec<BacklinkHit>, AppError> {
    crate::commands::prepare_notes_studio_cmd::list_note_backlinks_lan_core(&state, note_id).await
}

// ============================================================================
// Proofing, Stats & Daily Writing History
// ============================================================================

pub(crate) async fn analyze_note_writing_lan_core(state: &AppState, text: String, language_code: String, include_deep_grammar: bool) -> Result<NoteWritingAnalysis, AppError> {
    let pool_opt = state.pool.lock().ok().and_then(|g| g.clone());
    tokio::task::spawn_blocking(move || {
        crate::engines::notes_proofing::proof_note_text_with_pool(
            &text,
            &language_code,
            include_deep_grammar,
            pool_opt.as_ref(),
        )
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Proofing analysis failed: {e}")))
}

#[tauri::command]
pub async fn analyze_note_writing(
    state: State<'_, AppState>,
    text: String,
    language_code: String,
    include_deep_grammar: bool,
) -> Result<NoteWritingAnalysis, AppError> {
    crate::commands::prepare_notes_studio_cmd::analyze_note_writing_lan_core(&state, text, language_code, include_deep_grammar).await
}

pub(crate) async fn apply_note_proofing_fix_lan_core(text: String, issue: ProofingIssue) -> Result<String, AppError> {
    Ok(apply_proofing_fix(&text, &issue))
}

#[tauri::command]
pub async fn apply_note_proofing_fix(
    text: String,
    issue: ProofingIssue,
) -> Result<String, AppError> {
    crate::commands::prepare_notes_studio_cmd::apply_note_proofing_fix_lan_core(text, issue).await
}

pub(crate) async fn apply_note_writing_transform_lan_core(text: String, kind: String) -> Result<String, AppError> {
    Ok(apply_writing_transform(&text, &kind))
}

#[tauri::command]
pub async fn apply_note_writing_transform(text: String, kind: String) -> Result<String, AppError> {
    crate::commands::prepare_notes_studio_cmd::apply_note_writing_transform_lan_core(text, kind).await
}

pub(crate) async fn list_note_writing_history_lan_core(state: &AppState, days: Option<usize>) -> Result<Vec<DailyWritingEntry>, AppError> {
    let cap = days.unwrap_or(7).clamp(1, 90);
    state.with_pool(|pool| {
        let mut docs: Vec<JsonDocument<DailyWritingEntry>> =
            list_json(pool, Table::NoteWritingHistory)?;
        docs.sort_by(|a, b| b.id.cmp(&a.id));
        docs.truncate(cap);
        Ok(docs.into_iter().map(|d| d.payload).collect())
    })
}

#[tauri::command]
pub async fn list_note_writing_history(
    state: State<'_, AppState>,
    days: Option<usize>,
) -> Result<Vec<DailyWritingEntry>, AppError> {
    crate::commands::prepare_notes_studio_cmd::list_note_writing_history_lan_core(&state, days).await
}

pub(crate) async fn record_note_writing_progress_lan_core(state: &AppState, words_delta: u32, total_words: u32, sprint_minutes: u32) -> Result<DailyWritingEntry, AppError> {
    let today = Utc::now().format("%Y-%m-%d").to_string();
    state.with_pool(|pool| {
        let existing =
            get_json::<DailyWritingEntry>(pool, Table::NoteWritingHistory, &today)?
                .map(|d| d.payload);
        let updated = DailyWritingEntry {
            date: today.clone(),
            words_written: existing
                .as_ref()
                .map(|e| e.words_written)
                .unwrap_or(0)
                .saturating_add(words_delta),
            total_words,
            sprint_minutes: existing
                .as_ref()
                .map(|e| e.sprint_minutes)
                .unwrap_or(0)
                .saturating_add(sprint_minutes),
        };
        upsert_json(pool, Table::NoteWritingHistory, &today, 1, &updated)?;
        Ok(updated)
    })
}

#[tauri::command]
pub async fn record_note_writing_progress(
    state: State<'_, AppState>,
    words_delta: u32,
    total_words: u32,
    sprint_minutes: u32,
) -> Result<DailyWritingEntry, AppError> {
    crate::commands::prepare_notes_studio_cmd::record_note_writing_progress_lan_core(&state, words_delta, total_words, sprint_minutes).await
}

// ============================================================================
// Visual Curriculum Planner CRUD
// ============================================================================

pub(crate) async fn get_note_planner_lan_core(state: &AppState, workspace_id: String) -> Result<NotePlannerPayload, AppError> {
    state.with_pool(|pool| {
        let doc = get_json::<NotePlannerPayload>(pool, Table::NotePlanners, &workspace_id)?;
        Ok(doc.map(|d| d.payload).unwrap_or_default())
    })
}

#[tauri::command]
pub async fn get_note_planner(
    state: State<'_, AppState>,
    workspace_id: String,
) -> Result<NotePlannerPayload, AppError> {
    crate::commands::prepare_notes_studio_cmd::get_note_planner_lan_core(&state, workspace_id).await
}

pub(crate) async fn save_note_planner_lan_core(state: &AppState, workspace_id: String, payload: NotePlannerPayload) -> Result<NotePlannerPayload, AppError> {
    state.with_pool(|pool| {
        upsert_json(pool, Table::NotePlanners, &workspace_id, 1, &payload)?;
        Ok(payload)
    })
}

#[tauri::command]
pub async fn save_note_planner(
    state: State<'_, AppState>,
    workspace_id: String,
    payload: NotePlannerPayload,
) -> Result<NotePlannerPayload, AppError> {
    crate::commands::prepare_notes_studio_cmd::save_note_planner_lan_core(&state, workspace_id, payload).await
}

// ============================================================================
// External Markdown Folder Mount, Vault Backups & Compiled Export
// ============================================================================

#[tauri::command]
pub async fn mount_external_markdown_folder(
    state: State<'_, AppState>,
    workspace_id: String,
    folder_path: String,
) -> Result<MountFolderResult, AppError> {
    let fp = PathBuf::from(&folder_path);
    let folder_name = fp
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("External Notes")
        .to_string();
    let files = tokio::task::spawn_blocking(move || scan_external_markdown_folder(&fp))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Scan folder failed: {e}")))??;

    let fid = format!("fld_ext_{}", Uuid::new_v4().simple());
    let fpayload = NoteFolderPayload {
        workspace_id: workspace_id.clone(),
        parent_id: None,
        name: folder_name,
        color: "sage".into(),
        goal: Default::default(),
        expanded: true,
        sort_order: 99,
        external_path: Some(folder_path.clone()),
    };
    let folder_rec = state.with_pool(|pool| {
        upsert_json(pool, Table::NoteFolders, &fid, 1, &fpayload)?;
        let doc: JsonDocument<NoteFolderPayload> = get_json(pool, Table::NoteFolders, &fid)?
            .ok_or_else(|| AppError::Database("Failed to reload mounted folder".into()))?;
        Ok(NoteFolderRecord {
            id: doc.id,
            payload: doc.payload,
            created_at: doc.created_at,
            updated_at: doc.updated_at,
        })
    })?;

    let mut imported_count = 0;
    for f in files {
        let note_id = format!("note_{}", Uuid::new_v4().simple());
        let root = state.vault_root.clone();
        let nid = note_id.clone();
        let content = f.content.clone();
        let doc_path =
            tokio::task::spawn_blocking(move || write_note_md_blocking(&root, &nid, &content))
                .await
                .map_err(|e| AppError::ExternalTool(format!("Import ext md failed: {e}")))??;
        let payload = PreparedNotePayload {
            title: f.title,
            class_id: "cls_10_a".into(),
            subject_code: "GEN".into(),
            language_code: "en".into(),
            theme_name: "Craft".into(),
            word_count: f.content.split_whitespace().count() as u32,
            page_count: 1,
            track_changes_enabled: false,
            linked_study_plan_id: None,
            linked_ncert_book_id: None,
            linked_ncert_chapter_id: None,
            linked_mindmap_id: None,
            linked_slide_deck_id: None,
            doc_rel_path: format!("vault/notes/{note_id}/note.docx"),
            tags: vec!["external".into()],
            workspace_id: workspace_id.clone(),
            folder_id: Some(fid.clone()),
            status: Default::default(),
            favorite: false,
            is_material: false,
            trashed: false,
            sort_order: 0,
            sidecar_notes: String::new(),
            goal: Default::default(),
            snapshots: Vec::new(),
            images: Vec::new(),
            external_file_path: Some(f.path),
            custom_created_at: None,
            preview_snippet: make_preview_snippet(&f.content),
        };
        let _ = persist_note(&state, note_id, payload, doc_path)?;
        imported_count += 1;
    }

    Ok(MountFolderResult {
        folder: folder_rec,
        imported_count,
        updated_count: 0,
    })
}

fn build_vault_snapshot_json(state: &AppState) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let workspaces: Vec<JsonDocument<Value>> = list_json(pool, Table::NoteWorkspaces)?;
        let folders: Vec<JsonDocument<Value>> = list_json(pool, Table::NoteFolders)?;
        let filters: Vec<JsonDocument<Value>> = list_json(pool, Table::NoteFilters)?;
        let notes: Vec<JsonDocument<Value>> = list_json(pool, Table::PreparedNotes)?;
        let planners: Vec<JsonDocument<Value>> = list_json(pool, Table::NotePlanners)?;
        let history: Vec<JsonDocument<Value>> = list_json(pool, Table::NoteWritingHistory)?;
        let bundle = json!({
            "version": 1,
            "exported_at": Utc::now().to_rfc3339(),
            "workspaces": workspaces,
            "folders": folders,
            "filters": filters,
            "notes": notes,
            "planners": planners,
            "history": history,
        });
        serde_json::to_string_pretty(&bundle).map_err(AppError::from)
    })
}

#[tauri::command]
pub async fn create_notes_vault_backup(
    state: State<'_, AppState>,
) -> Result<BackupEntry, AppError> {
    let snap = build_vault_snapshot_json(&state)?;
    let root = state.vault_root.clone();
    tokio::task::spawn_blocking(move || create_notes_backup(&root, &snap))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Backup task failed: {e}")))?
}

#[tauri::command]
pub async fn list_notes_vault_backups(
    state: State<'_, AppState>,
) -> Result<Vec<BackupEntry>, AppError> {
    let root = state.vault_root.clone();
    tokio::task::spawn_blocking(move || list_notes_backups(&root))
        .await
        .map_err(|e| AppError::ExternalTool(format!("List backups failed: {e}")))?
}

#[tauri::command]
pub async fn restore_notes_vault_backup(
    state: State<'_, AppState>,
    filename: String,
) -> Result<u32, AppError> {
    let root = state.vault_root.clone();
    let raw = tokio::task::spawn_blocking(move || read_notes_backup(&root, &filename))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Read backup failed: {e}")))??;
    let parsed: Value = serde_json::from_str(&raw)?;
    let mut restored = 0_u32;
    state.with_pool(|pool| {
        for (key, tbl) in [
            ("workspaces", Table::NoteWorkspaces),
            ("folders", Table::NoteFolders),
            ("filters", Table::NoteFilters),
            ("notes", Table::PreparedNotes),
            ("planners", Table::NotePlanners),
            ("history", Table::NoteWritingHistory),
        ] {
            if let Some(arr) = parsed.get(key).and_then(|v| v.as_array()) {
                for item in arr {
                    if let (Some(id), Some(payload)) = (
                        item.get("id").and_then(|v| v.as_str()),
                        item.get("payload"),
                    ) {
                        upsert_json(pool, tbl, id, 1, payload)?;
                        restored += 1;
                    }
                }
            }
        }
        Ok(restored)
    })
}

#[tauri::command]
pub async fn sync_notes_vault_to_folder(
    state: State<'_, AppState>,
    dest_folder: String,
) -> Result<String, AppError> {
    let snap = build_vault_snapshot_json(&state)?;
    let dest = PathBuf::from(dest_folder);
    tokio::task::spawn_blocking(move || sync_notes_to_folder(&dest, &snap))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Sync folder failed: {e}")))?
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn export_compiled_notes(
    state: State<'_, AppState>,
    scope: String, // "note" | "folder"
    target_id: String,
    format: String, // "html" | "print-html" | "xhtml" | "md" | "docx" | "pdf" | "png" | "tex" | "odt" | "rtf" | "txt"
    style_preset: String, // "classic" | "modern" | "academic" | "manuscript"
    custom_css: String,
    dest_path: String,
    print_markup: bool,
    password: Option<String>,
) -> Result<Value, AppError> {
    let (title, note_ids) = state.with_pool(|pool| {
        if scope == "folder" {
            let folder: JsonDocument<NoteFolderPayload> =
                get_json(pool, Table::NoteFolders, &target_id)?
                    .ok_or_else(|| AppError::NotFound("Folder not found".into()))?;
            let all_folders: Vec<JsonDocument<NoteFolderPayload>> =
                list_json(pool, Table::NoteFolders)?;
            let mut folder_set: HashSet<String> = HashSet::new();
            folder_set.insert(target_id.clone());
            // Collect nested child folders
            let mut changed = true;
            while changed {
                changed = false;
                for f in &all_folders {
                    if let Some(pid) = &f.payload.parent_id {
                        if folder_set.contains(pid) && folder_set.insert(f.id.clone()) {
                            changed = true;
                        }
                    }
                }
            }
            let mut notes: Vec<JsonDocument<PreparedNotePayload>> =
                list_json(pool, Table::PreparedNotes)?;
            notes.retain(|n| {
                !n.payload.trashed
                    && !n.payload.is_material
                    && n.payload
                        .folder_id
                        .as_ref()
                        .is_some_and(|fid| folder_set.contains(fid))
            });
            notes.sort_by_key(|n| (n.payload.sort_order, n.payload.title.clone()));
            let ids: Vec<(String, String)> =
                notes.into_iter().map(|n| (n.id, n.payload.title)).collect();
            Ok((folder.payload.name, ids))
        } else {
            let note: JsonDocument<PreparedNotePayload> =
                get_json(pool, Table::PreparedNotes, &target_id)?
                    .ok_or_else(|| AppError::NotFound("Note not found".into()))?;
            Ok((note.payload.title, vec![(note.id, String::new())]))
        }
    })?;

    if note_ids.is_empty() {
        return Err(AppError::Validation(
            "No exportable notes found (materials and trashed notes are excluded).".into(),
        ));
    }

    let root = state.vault_root.clone();
    let dest = PathBuf::from(&dest_path);
    let fmt = format.to_ascii_lowercase();
    let is_folder = scope == "folder";

    let bytes_len = tokio::task::spawn_blocking(move || -> Result<u64, AppError> {
        let mut combined_md = String::new();
        for (idx, (nid, ntitle)) in note_ids.iter().enumerate() {
            let raw = read_note_md_blocking(&root, nid)?;
            let clean = strip_inline_notes(&raw);
            if idx > 0 {
                combined_md.push_str("\n\n---\n\n");
            }
            if is_folder && !ntitle.is_empty() {
                combined_md.push_str(&format!("# {ntitle}\n\n"));
            }
            combined_md.push_str(clean.trim());
        }

        match fmt.as_str() {
            "html" => {
                let html = render_styled_html(&title, &combined_md, &style_preset, &custom_css, false);
                atomic_write_file(&dest, html.as_bytes())?;
            }
            "print-html" => {
                let html = render_styled_html(&title, &combined_md, &style_preset, &custom_css, true);
                atomic_write_file(&dest, html.as_bytes())?;
            }
            "xhtml" | "epub" => {
                let xhtml = render_epub_xhtml(&title, &combined_md, &custom_css);
                atomic_write_file(&dest, xhtml.as_bytes())?;
            }
            "md" => {
                atomic_write_file(&dest, combined_md.as_bytes())?;
            }
            "png" if !is_folder => {
                let doc_path = note_dir_safe(&root, &note_ids[0].0)?.join("note.docx");
                render_page_png(&doc_path, &dest, 1, 2.0)?;
            }
            _ => {
                let tmp_md = std::env::temp_dir().join(format!("mcraft_exp_{}.md", Uuid::new_v4().simple()));
                std::fs::write(&tmp_md, combined_md.as_bytes())?;
                convert_doc(&tmp_md, &dest, print_markup, password.as_deref())?;
                let _ = std::fs::remove_file(&tmp_md);
            }
        }
        Ok(std::fs::metadata(&dest)?.len())
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Compiled export failed: {e}")))??;

    Ok(json!({
        "path": dest_path,
        "format": format,
        "bytes": bytes_len,
        "scope": scope
    }))
}
