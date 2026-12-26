//! Stage 0C: Deep Mode — Pure-Rust RGB/HSV Pixel Watermark Removal.
//!
//! Direct clean-room Rust port of `ZingZing001/WaterMarkRemovalTool`'s `is_text_color_rgb`
//! and `is_text_color_hsv` thresholding using MCraft's existing `image` crate (zero Python/OpenCV).

use crate::error::AppError;
use image::{Rgb, RgbImage};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatermarkColorPreset {
    Auto,
    LightGray,
    FaintColored,
    DarkClear,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorCombineMode {
    Intersection,
    Union,
    HsvOnly,
    RgbOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepWatermarkConfig {
    pub preset: WatermarkColorPreset,
    pub rgb_threshold: u8,
    pub hsv_sat_max: u8,
    pub hsv_val_max: u8,
    pub combine_mode: ColorCombineMode,
    pub min_component_pixels: u32,
    #[serde(default = "default_true")]
    pub preserve_diagrams: bool,
}

fn default_true() -> bool {
    true
}

impl Default for DeepWatermarkConfig {
    fn default() -> Self {
        Self::from_preset(WatermarkColorPreset::Auto)
    }
}

impl DeepWatermarkConfig {
    pub fn from_preset(preset: WatermarkColorPreset) -> Self {
        let (rgb_threshold, hsv_sat_max, hsv_val_max) = match preset {
            WatermarkColorPreset::LightGray => (165, 45, 180),
            WatermarkColorPreset::FaintColored => (140, 35, 160),
            WatermarkColorPreset::DarkClear => (120, 35, 145),
            WatermarkColorPreset::Auto | WatermarkColorPreset::Custom => (140, 40, 160),
        };
        Self {
            preset,
            rgb_threshold,
            hsv_sat_max,
            hsv_val_max,
            combine_mode: ColorCombineMode::Intersection,
            min_component_pixels: 4,
            preserve_diagrams: true,
        }
    }
}

/// Port of `WaterMarkRemovalTool::is_text_color_rgb`.
/// True iff pixel is dark/near-black body text (all channels < `rgb_threshold`).
#[inline]
pub fn is_text_color_rgb(r: u8, g: u8, b: u8, rgb_threshold: u8) -> bool {
    r < rgb_threshold && g < rgb_threshold && b < rgb_threshold
}

/// Port of `WaterMarkRemovalTool::is_text_color_hsv` (exact OpenCV 0..=255 S, V scale).
/// True iff pixel has low color saturation (`S < hsv_sat_max`) and dark brightness (`V < hsv_val_max`).
#[inline]
pub fn is_text_color_hsv(r: u8, g: u8, b: u8, hsv_sat_max: u8, hsv_val_max: u8) -> bool {
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    let v = max_c;
    let s: u8 = if max_c == 0 {
        0
    } else {
        (((max_c - min_c) as u32 * 255) / (max_c as u32)) as u8
    };
    s < hsv_sat_max && v < hsv_val_max
}

#[inline]
pub fn is_body_text_pixel(r: u8, g: u8, b: u8, cfg: &DeepWatermarkConfig) -> bool {
    match cfg.combine_mode {
        ColorCombineMode::RgbOnly => is_text_color_rgb(r, g, b, cfg.rgb_threshold),
        ColorCombineMode::HsvOnly => is_text_color_hsv(r, g, b, cfg.hsv_sat_max, cfg.hsv_val_max),
        ColorCombineMode::Intersection => {
            is_text_color_rgb(r, g, b, cfg.rgb_threshold)
                && is_text_color_hsv(r, g, b, cfg.hsv_sat_max, cfg.hsv_val_max)
        }
        ColorCombineMode::Union => {
            is_text_color_rgb(r, g, b, cfg.rgb_threshold)
                || is_text_color_hsv(r, g, b, cfg.hsv_sat_max, cfg.hsv_val_max)
        }
    }
}

/// Clean an in-memory RGB page image by whitening non-text watermark pixels while optionally
/// preserving dense photographic/diagram blocks.
pub fn clean_rgb_image_deep(img: &RgbImage, cfg: &DeepWatermarkConfig) -> RgbImage {
    let (w, h) = img.dimensions();
    let mut out = img.clone();
    let effective_cfg = if cfg.preset == WatermarkColorPreset::Custom {
        cfg.clone()
    } else {
        let mut p = DeepWatermarkConfig::from_preset(cfg.preset);
        p.combine_mode = cfg.combine_mode;
        p.min_component_pixels = cfg.min_component_pixels;
        p.preserve_diagrams = cfg.preserve_diagrams;
        p
    };

    // Optional coarse grid diagram preservation mask (blocks with high saturated color density)
    let tile = 24u32;
    let gx = w.div_ceil(tile) as usize;
    let gy = h.div_ceil(tile) as usize;
    let mut preserve_grid = vec![false; gx * gy];
    if effective_cfg.preserve_diagrams && w >= 120 && h >= 120 {
        for ty in 0..gy {
            for tx in 0..gx {
                let x0 = tx as u32 * tile;
                let y0 = ty as u32 * tile;
                let x1 = (x0 + tile).min(w);
                let y1 = (y0 + tile).min(h);
                let mut total = 0u32;
                let mut vivid = 0u32;
                for y in y0..y1 {
                    for x in x0..x1 {
                        let p = img.get_pixel(x, y);
                        let max_c = p[0].max(p[1]).max(p[2]);
                        let min_c = p[0].min(p[1]).min(p[2]);
                        if max_c > 30 && ((max_c - min_c) as u32 * 255) / (max_c as u32) >= 75 {
                            vivid += 1;
                        }
                        total += 1;
                    }
                }
                if total > 0 && vivid * 100 >= total * 28 {
                    preserve_grid[ty * gx + tx] = true;
                }
            }
        }
    }

    let white = Rgb([255, 255, 255]);
    for y in 0..h {
        let ty = (y / tile) as usize;
        for x in 0..w {
            let tx = (x / tile) as usize;
            if effective_cfg.preserve_diagrams && ty < gy && tx < gx && preserve_grid[ty * gx + tx] {
                continue;
            }
            let p = img.get_pixel(x, y);
            if !is_body_text_pixel(p[0], p[1], p[2], &effective_cfg) {
                out.put_pixel(x, y, white);
            }
        }
    }

    // Light isolated speckle cleanup (single/double orphan dark pixels surrounded by white)
    if effective_cfg.min_component_pixels >= 2 && w >= 3 && h >= 3 {
        let snap = out.clone();
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let p = snap.get_pixel(x, y);
                if p[0] == 255 && p[1] == 255 && p[2] == 255 {
                    continue;
                }
                let mut dark_neighbors = 0u32;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let np = snap.get_pixel((x as i32 + dx) as u32, (y as i32 + dy) as u32);
                        if np[0] < 245 || np[1] < 245 || np[2] < 245 {
                            dark_neighbors += 1;
                        }
                    }
                }
                if dark_neighbors == 0 {
                    out.put_pixel(x, y, white);
                }
            }
        }
    }

    out
}

/// Deep-clean a scanned page image on disk and write to `output_path` (never mutating `input_path`).
pub fn clean_page_image_deep(
    input_path: &Path,
    output_path: &Path,
    cfg: &DeepWatermarkConfig,
) -> Result<String, AppError> {
    let img = image::open(input_path)
        .map_err(|e| AppError::ExternalTool(format!("Failed to open page image: {e}")))?
        .to_rgb8();
    let cleaned = clean_rgb_image_deep(&img, cfg);
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            AppError::ExternalTool(format!("Failed to create output directory: {e}"))
        })?;
    }
    cleaned
        .save(output_path)
        .map_err(|e| AppError::ExternalTool(format!("Failed to save cleaned page image: {e}")))?;
    Ok(output_path.to_string_lossy().to_string())
}
