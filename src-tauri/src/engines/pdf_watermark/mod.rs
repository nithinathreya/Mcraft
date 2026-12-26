//! Pure-Rust PDF Watermark Removal Pre-Pipeline (Stage 0 before Clean Reading & Text Layout).
//!
//! Combines structural `lopdf` layer removal (Fast Mode), pre-proofread vector/text-item
//! filtering (Stage 0B), and RGB/HSV pixel thresholding (Deep Mode) — 100% offline & MIT-clean.

pub mod deep_remove;
pub mod fast_remove;
pub mod text_filter;

#[cfg(test)]
mod tests;

pub use deep_remove::{
    clean_page_image_deep, clean_rgb_image_deep, is_body_text_pixel, is_text_color_hsv,
    is_text_color_rgb, ColorCombineMode, DeepWatermarkConfig, WatermarkColorPreset,
};
pub use fast_remove::clean_pdf_fast;
pub use text_filter::filter_watermark_text_items;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatermarkCleanReport {
    pub output_path: String,
    pub mode: String, // "fast" | "deep"
    pub pages_processed: u32,
    pub ocg_layers_removed: u32,
    pub annotations_removed: u32,
    pub xobjects_removed: u32,
    pub artifact_blocks_removed: u32,
    pub elapsed_ms: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchWatermarkProgressEvent {
    pub job_id: String,
    pub current_file_index: u32,
    pub total_files: u32,
    pub current_filename: String,
    pub percent: u8,
    pub eta_seconds: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchWatermarkReport {
    pub total_files: u32,
    pub succeeded: u32,
    pub failed: Vec<String>,
    pub output_dir: String,
    pub total_elapsed_ms: f32,
}
