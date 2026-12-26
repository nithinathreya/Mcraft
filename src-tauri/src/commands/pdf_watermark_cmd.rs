//! Tauri IPC commands for MCraft's pure-Rust PDF Watermark Removal Pre-Pipeline.

use crate::engines::pdf_watermark::{
    self, BatchWatermarkProgressEvent, BatchWatermarkReport, DeepWatermarkConfig,
    WatermarkCleanReport,
};
use crate::error::AppError;
use crate::state::AppState;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

fn default_clean_cache_path(vault_root: &Path, source_path: &Path, suffix: &str) -> PathBuf {
    let mut hasher = Sha256::new();
    hasher.update(source_path.to_string_lossy().as_bytes());
    let hash = hex::encode(hasher.finalize());
    vault_root
        .join("cache")
        .join("wm_clean")
        .join(format!("{}_{suffix}", &hash[..16]))
}

#[tauri::command]
pub async fn clean_pdf_watermarks_fast(
    state: State<'_, AppState>,
    source_path: String,
    output_path: Option<String>,
) -> Result<WatermarkCleanReport, AppError> {
    let vault_root = state.vault_root.clone();
    tokio::task::spawn_blocking(move || {
        let src = PathBuf::from(&source_path);
        if !src.exists() {
            return Err(AppError::NotFound(format!(
                "Source PDF not found: {source_path}"
            )));
        }
        let dst = output_path
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| default_clean_cache_path(&vault_root, &src, "fast.pdf"));
        if dst == src {
            return Err(AppError::Validation(
                "Output path must differ from original PDF (non-destructive policy).".into(),
            ));
        }
        pdf_watermark::clean_pdf_fast(&src, &dst)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Watermark fast clean failed: {e}")))?
}

#[tauri::command]
pub async fn clean_pdf_page_image_deep(
    state: State<'_, AppState>,
    image_path: String,
    config: DeepWatermarkConfig,
) -> Result<String, AppError> {
    let vault_root = state.vault_root.clone();
    tokio::task::spawn_blocking(move || {
        let src = PathBuf::from(&image_path);
        if !src.exists() {
            return Err(AppError::NotFound(format!(
                "Page image not found: {image_path}"
            )));
        }
        let dst = default_clean_cache_path(&vault_root, &src, "deep.png");
        pdf_watermark::clean_page_image_deep(&src, &dst, &config)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Watermark deep clean failed: {e}")))?
}

#[tauri::command]
pub async fn batch_clean_pdf_watermarks(
    app: AppHandle,
    source_paths: Vec<String>,
    output_dir: String,
    mode: String,
    deep_config: Option<DeepWatermarkConfig>,
) -> Result<BatchWatermarkReport, AppError> {
    let total = source_paths.len() as u32;
    let job_id = Uuid::new_v4().to_string();
    let out_dir = PathBuf::from(&output_dir);

    tokio::task::spawn_blocking(move || {
        let started = Instant::now();
        std::fs::create_dir_all(&out_dir).map_err(|e| {
            AppError::ExternalTool(format!("Failed to create output directory: {e}"))
        })?;

        let mut succeeded = 0u32;
        let mut failed = Vec::new();
        let _cfg = deep_config.unwrap_or_default();

        for (idx, src_str) in source_paths.iter().enumerate() {
            let src = PathBuf::from(src_str);
            let filename = src
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("document.pdf")
                .to_string();
            let dst = out_dir.join(format!("clean_{filename}"));

            let res = if mode.eq_ignore_ascii_case("deep") && is_image_ext(&src) {
                pdf_watermark::clean_page_image_deep(&src, &dst, &_cfg).map(|_| ())
            } else {
                pdf_watermark::clean_pdf_fast(&src, &dst).map(|_| ())
            };

            match res {
                Ok(_) => succeeded += 1,
                Err(err) => failed.push(format!("{filename}: {err}")),
            }

            let done = (idx + 1) as u32;
            let elapsed = started.elapsed().as_secs_f32();
            let per_file = elapsed / done.max(1) as f32;
            let eta_seconds = per_file * total.saturating_sub(done) as f32;
            let percent = ((done as f32 / total.max(1) as f32) * 100.0).round() as u8;

            let _ = app.emit(
                "watermark-batch-progress",
                BatchWatermarkProgressEvent {
                    job_id: job_id.clone(),
                    current_file_index: done,
                    total_files: total,
                    current_filename: filename,
                    percent,
                    eta_seconds,
                },
            );
        }

        Ok(BatchWatermarkReport {
            total_files: total,
            succeeded,
            failed,
            output_dir,
            total_elapsed_ms: started.elapsed().as_secs_f32() * 1000.0,
        })
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Batch watermark clean failed: {e}")))?
}

#[tauri::command]
pub async fn build_document_watermark_profile(
    sampled_pages: Vec<Vec<crate::engines::indic_proofread::RawPdfTextItem>>,
) -> Result<Vec<String>, AppError> {
    tokio::task::spawn_blocking(move || {
        pdf_watermark::text_filter::build_document_watermark_profile(&sampled_pages)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Watermark profile failed: {e}")))
}

fn is_image_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp" | "tif" | "tiff"))
}
