//! Tauri IPC commands for the Mirage (Cactus Compute, 22MB) Vision & Layout OCR Layer.

use crate::engines::mirage_ocr_engine::{
    check_mirage_runtime_status, clear_mirage_cache, install_mirage_runtime,
    run_mirage_for_pdf_page, MiragePageDocument, MirageRuntimeStatus,
};
use crate::error::AppError;
use crate::security::rbac::{require_permission, Permission};
use crate::state::AppState;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Clone, serde::Serialize)]
pub struct MirageBatchProgressEvent {
    pub current_page: u32,
    pub total_pages: u32,
    pub page_number: u32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MirageInstallProgressEvent {
    pub stage: String,
    pub message: String,
    pub percent: u8,
}

pub(crate) fn check_mirage_ocr_status_lan_core() -> Result<MirageRuntimeStatus, AppError> {
    Ok(check_mirage_runtime_status())
}

#[tauri::command]
pub fn check_mirage_ocr_status() -> Result<MirageRuntimeStatus, AppError> {
    crate::commands::mirage_ocr_cmd::check_mirage_ocr_status_lan_core()
}

#[tauri::command]
pub async fn install_mirage_vision_model(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<MirageRuntimeStatus, AppError> {
    require_permission(&state, Permission::ManageAiAndOcrRuntime)?;
    tokio::task::spawn_blocking(move || {
        install_mirage_runtime(|stage, message, percent| {
            let _ = app.emit(
                "mirage-ocr:install-progress",
                MirageInstallProgressEvent {
                    stage: stage.to_string(),
                    message: message.to_string(),
                    percent,
                },
            );
        })
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Mirage installer task failed: {e}")))?
}

#[tauri::command]
pub async fn run_mirage_pdf_page_ocr(
    state: State<'_, AppState>,
    pdf_path: String,
    page_number: u32,
    lang_hint: Option<String>,
    force_refresh: Option<bool>,
) -> Result<MiragePageDocument, AppError> {
    let vault_root = state.vault_root.clone();
    let lang = lang_hint.unwrap_or_else(|| "auto".to_string());
    let force = force_refresh.unwrap_or(false);
    tokio::task::spawn_blocking(move || {
        run_mirage_for_pdf_page(&vault_root, &PathBuf::from(&pdf_path), page_number, &lang, force)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Mirage OCR worker failed: {e}")))?
}

#[tauri::command]
pub async fn run_mirage_pdf_batch_ocr(
    app: AppHandle,
    state: State<'_, AppState>,
    pdf_path: String,
    from_page: u32,
    to_page: u32,
    lang_hint: Option<String>,
) -> Result<Vec<MiragePageDocument>, AppError> {
    let vault_root = state.vault_root.clone();
    let lang = lang_hint.unwrap_or_else(|| "auto".to_string());
    let lo = from_page.max(1);
    let hi = to_page.max(lo);
    let total = hi - lo + 1;

    tokio::task::spawn_blocking(move || {
        let mut docs = Vec::with_capacity(total as usize);
        for (idx, p) in (lo..=hi).enumerate() {
            let doc = run_mirage_for_pdf_page(&vault_root, &PathBuf::from(&pdf_path), p, &lang, false)?;
            docs.push(doc);
            let _ = app.emit(
                "mirage-ocr:progress",
                MirageBatchProgressEvent {
                    current_page: (idx + 1) as u32,
                    total_pages: total,
                    page_number: p,
                },
            );
        }
        Ok(docs)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Mirage batch worker failed: {e}")))?
}

#[tauri::command]
pub fn clear_mirage_ocr_cache(
    state: State<'_, AppState>,
    pdf_path: Option<String>,
) -> Result<usize, AppError> {
    require_permission(&state, Permission::ManageAiAndOcrRuntime)?;
    let path_opt = pdf_path
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from);
    clear_mirage_cache(&state.vault_root, path_opt.as_deref())
}
