use crate::engines::indic_pdf_decoder::{
    lang_to_indic_photo_ocr_name, lang_to_tesseract_codes, normalize_indic_unicode,
};
use crate::error::AppError;
use crate::security::sanitize::{validate_image_bytes, validate_pdf_bytes};
use image::DynamicImage;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct OcrWord {
    pub text: String,
    pub confidence: f64,
    pub script: String,
    pub page_number: u32,
    pub line_num: i32,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrEnginePreference {
    Auto,
    IndicPhotoOcr,
    Tesseract,
}

impl OcrEnginePreference {
    pub fn from_opt(s: Option<&str>) -> Self {
        match s.unwrap_or("auto").to_lowercase().as_str() {
            "indicphotoocr" => Self::IndicPhotoOcr,
            "tesseract" => Self::Tesseract,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OcrRuntimeStatus {
    pub indic_photo_ocr_available: bool,
    pub device: String,
    pub tesseract_available: bool,
    pub installed_tesseract_langs: Vec<String>,
    pub pdftoppm_available: bool,
}

#[derive(Debug, Clone)]
pub struct HybridOcrResult {
    pub words: Vec<OcrWord>,
    pub engine_used: String,
    pub detected_scripts: Vec<String>,
}

static INDIC_OCR_PYTHON: OnceLock<Option<(PathBuf, String)>> = OnceLock::new();

pub fn detect_indic_photo_ocr_python() -> Option<&'static (PathBuf, String)> {
    INDIC_OCR_PYTHON
        .get_or_init(|| {
            let mut candidates: Vec<PathBuf> = Vec::new();
            if let Ok(env_py) = std::env::var("MCRAFT_INDIC_OCR_PYTHON") {
                if !env_py.trim().is_empty() {
                    candidates.push(PathBuf::from(env_py));
                }
            }
            if let Ok(home) = std::env::var("HOME") {
                candidates.push(
                    PathBuf::from(&home).join(".mcraft/venvs/indic-photo-ocr/bin/python3"),
                );
            }
            candidates.push(PathBuf::from("python3"));

            for py in candidates {
                let probe = Command::new(&py)
                    .args([
                        "-c",
                        "import IndicPhotoOCR, torch; dev='mps' if getattr(torch.backends,'mps',None) and torch.backends.mps.is_available() else ('cuda' if torch.cuda.is_available() else 'cpu'); print(dev)",
                    ])
                    .output();
                if let Ok(out) = probe {
                    if out.status.success() {
                        let dev = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        return Some((py, if dev.is_empty() { "cpu".into() } else { dev }));
                    }
                }
            }
            None
        })
        .as_ref()
}

pub fn check_ocr_runtime_status() -> OcrRuntimeStatus {
    let indic = detect_indic_photo_ocr_python();
    let tess_out = Command::new("tesseract").arg("--list-langs").output();
    let (tesseract_available, installed_tesseract_langs) = match tess_out {
        Ok(out) if out.status.success() => {
            let langs = String::from_utf8_lossy(&out.stdout)
                .lines()
                .skip(1)
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            (true, langs)
        }
        _ => (false, Vec::new()),
    };
    let pdftoppm_available = Command::new("pdftoppm")
        .arg("-v")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    OcrRuntimeStatus {
        indic_photo_ocr_available: indic.is_some(),
        device: indic.map(|(_, d)| d.clone()).unwrap_or_else(|| "cpu".into()),
        tesseract_available,
        installed_tesseract_langs,
        pdftoppm_available,
    }
}

/// Convert a PDF file into 300 DPI PNG pages using `pdftoppm`.
pub fn rasterize_pdf_to_pngs(pdf_path: &Path, out_dir: &Path) -> Result<Vec<PathBuf>, AppError> {
    let bytes = std::fs::read(pdf_path)?;
    validate_pdf_bytes(&bytes)?;
    std::fs::create_dir_all(out_dir)?;

    let prefix = out_dir.join("page");
    let status = Command::new("pdftoppm")
        .arg("-png")
        .arg("-r")
        .arg("300")
        .arg(pdf_path)
        .arg(&prefix)
        .status()
        .map_err(|e| {
            AppError::ExternalTool(format!(
                "Failed to invoke pdftoppm (install poppler): {e}"
            ))
        })?;

    if !status.success() {
        return Err(AppError::ExternalTool(
            "pdftoppm exited with non-zero status".into(),
        ));
    }

    let mut pages: Vec<PathBuf> = std::fs::read_dir(out_dir)?
        .filter_map(|e| e.ok().map(|d| d.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("png"))
        .collect();
    pages.sort();
    Ok(pages)
}

/// Adaptive contrast-preserving grayscale preprocessing for Tesseract 5 LSTM.
/// Avoids destructive global Otsu thresholding that erases faint Indic matras and shirorekha bars.
pub fn preprocess_image_for_ocr(input_path: &Path, out_path: &Path) -> Result<(), AppError> {
    let bytes = std::fs::read(input_path)?;
    validate_image_bytes(&bytes)?;

    let img: DynamicImage = image::load_from_memory(&bytes)
        .map_err(|e| AppError::Validation(format!("Image decode error: {e}")))?;
    let resized = if img.width() > 2400 {
        img.resize(2400, u32::MAX, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let mut gray = resized.to_luma8();

    // Compute 2nd and 98th percentile luminance for gentle illumination normalization
    let mut hist = [0u32; 256];
    for p in gray.pixels() {
        hist[p.0[0] as usize] += 1;
    }
    let total = gray.width() * gray.height();
    let low_target = (total as f64 * 0.02) as u32;
    let high_target = (total as f64 * 0.98) as u32;
    let mut acc = 0u32;
    let mut low = 0u8;
    let mut high = 255u8;
    for (idx, &count) in hist.iter().enumerate() {
        acc += count;
        if acc >= low_target && low == 0 {
            low = idx as u8;
        }
        if acc >= high_target {
            high = idx as u8;
            break;
        }
    }

    if high > low + 16 {
        let span = (high - low) as f32;
        for p in gray.pixels_mut() {
            let v = p.0[0].saturating_sub(low) as f32;
            p.0[0] = ((v / span) * 255.0).clamp(0.0, 255.0) as u8;
        }
    }

    gray.save(out_path)
        .map_err(|e| AppError::Io(std::io::Error::other(e)))?;
    Ok(())
}

fn parse_tesseract_tsv_output(tsv: &str, page_number: u32, script_hint: &str) -> Vec<OcrWord> {
    let mut words = Vec::new();
    for (idx, line) in tsv.lines().enumerate() {
        if idx == 0 {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 12 {
            continue;
        }
        let text = cols[11].trim();
        if text.is_empty() {
            continue;
        }
        let conf_raw: f64 = cols[10].parse().unwrap_or(0.0);
        if conf_raw < 0.0 {
            continue;
        }
        words.push(OcrWord {
            text: text.to_string(),
            confidence: (conf_raw / 100.0).clamp(0.0, 1.0),
            script: script_hint.to_string(),
            page_number,
            line_num: cols[4].parse().unwrap_or(0),
            left: cols[6].parse().unwrap_or(0),
            top: cols[7].parse().unwrap_or(0),
            width: cols[8].parse().unwrap_or(0),
            height: cols[9].parse().unwrap_or(0),
        });
    }
    words
}

/// Run Tesseract OCR with multi-PSM fallback (`--psm 6` -> `3` -> `4`) to handle multi-column and skewed scans.
pub fn run_tesseract_tsv(image_path: &Path, languages: &[String]) -> Result<Vec<OcrWord>, AppError> {
    let lang_arg = if languages.is_empty() {
        "eng".to_string()
    } else {
        languages.join("+")
    };
    let script_hint = languages.first().cloned().unwrap_or_else(|| "eng".into());

    let run_psm = |psm: &str| -> Result<Vec<OcrWord>, AppError> {
        let output = Command::new("tesseract")
            .arg(image_path)
            .arg("stdout")
            .arg("-l")
            .arg(&lang_arg)
            .arg("--psm")
            .arg(psm)
            .arg("tsv")
            .output()
            .map_err(|e| {
                AppError::ExternalTool(format!(
                    "Failed to invoke tesseract (install tesseract & tesseract-lang): {e}"
                ))
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(AppError::ExternalTool(format!("Tesseract failed: {stderr}")));
        }
        let tsv = String::from_utf8_lossy(&output.stdout);
        Ok(parse_tesseract_tsv_output(&tsv, 1, &script_hint))
    };

    let mut best = run_psm("6")?;
    let mean_conf = |ws: &[OcrWord]| -> f64 {
        if ws.is_empty() {
            0.0
        } else {
            ws.iter().map(|w| w.confidence).sum::<f64>() / ws.len() as f64
        }
    };

    if best.len() < 5 || mean_conf(&best) < 0.55 {
        for psm in ["3", "4"] {
            if let Ok(cand) = run_psm(psm) {
                if cand.len() > best.len() || mean_conf(&cand) > mean_conf(&best) + 0.05 {
                    best = cand;
                }
            }
        }
    }

    Ok(best)
}

#[derive(Deserialize)]
struct BridgeWord {
    text: String,
    confidence: f64,
    script: String,
    line_num: i32,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
}

#[derive(Deserialize)]
struct BridgePage {
    page_index: usize,
    words: Vec<BridgeWord>,
}

#[derive(Deserialize)]
struct BridgeOutput {
    pages: Vec<BridgePage>,
}

fn find_indic_bridge_script() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("vendor/indic-photo-ocr/mcraft_indic_ocr_bridge.py"),
        PathBuf::from("../vendor/indic-photo-ocr/mcraft_indic_ocr_bridge.py"),
    ];
    candidates.into_iter().find(|p| p.exists())
}

/// Run Bhashini-IITJ/IndicPhotoOCR across all original RGB page PNGs in a single batched invocation.
pub fn run_indic_photo_ocr_batch(
    page_pngs: &[PathBuf],
    lang_hint: &str,
) -> Result<Vec<Vec<OcrWord>>, AppError> {
    let (py_bin, _) = detect_indic_photo_ocr_python().ok_or_else(|| {
        AppError::ExternalTool("IndicPhotoOCR Python environment is not installed".into())
    })?;
    let bridge = find_indic_bridge_script().ok_or_else(|| {
        AppError::NotFound("mcraft_indic_ocr_bridge.py not found".into())
    })?;

    let mut cmd = Command::new(py_bin);
    cmd.arg(&bridge).arg("--images");
    for p in page_pngs {
        cmd.arg(p);
    }
    cmd.arg("--lang").arg(lang_hint).arg("--device").arg("auto");

    let output = cmd
        .output()
        .map_err(|e| AppError::ExternalTool(format!("Failed to launch IndicPhotoOCR bridge: {e}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::ExternalTool(format!(
            "IndicPhotoOCR bridge failed: {stderr}"
        )));
    }

    let parsed: BridgeOutput = serde_json::from_slice(&output.stdout)?;
    let mut per_page = vec![Vec::new(); page_pngs.len()];
    for bp in parsed.pages {
        if bp.page_index < per_page.len() {
            let page_num = (bp.page_index + 1) as u32;
            per_page[bp.page_index] = bp
                .words
                .into_iter()
                .map(|w| OcrWord {
                    text: w.text,
                    confidence: w.confidence,
                    script: w.script,
                    page_number: page_num,
                    line_num: w.line_num,
                    left: w.left,
                    top: w.top,
                    width: w.width,
                    height: w.height,
                })
                .collect();
        }
    }
    Ok(per_page)
}

/// Unified Hybrid Indic OCR entrypoint: dispatches to IndicPhotoOCR (batched RGB) when available
/// and requested/auto, otherwise falls back to adaptive-contrast multi-PSM Tesseract, and normalizes
/// all output words via Bhasini 22-script Unicode normalization.
pub fn run_hybrid_indic_ocr(
    page_pngs: &[PathBuf],
    lang_codes: &[String],
    pref: OcrEnginePreference,
    tmp_dir: &Path,
) -> Result<HybridOcrResult, AppError> {
    if page_pngs.is_empty() {
        return Ok(HybridOcrResult {
            words: Vec::new(),
            engine_used: "none".into(),
            detected_scripts: Vec::new(),
        });
    }

    let primary_lang = lang_codes.first().map(|s| s.as_str()).unwrap_or("auto");
    let indic_lang_opt = lang_to_indic_photo_ocr_name(primary_lang);

    if pref != OcrEnginePreference::Tesseract {
        if let Some(indic_lang) = indic_lang_opt {
            if detect_indic_photo_ocr_python().is_some() {
                if let Ok(per_page) = run_indic_photo_ocr_batch(page_pngs, indic_lang) {
                    let mut all_words = Vec::new();
                    let mut scripts = std::collections::BTreeSet::new();
                    for words in per_page {
                        for mut w in words {
                            w.text = normalize_indic_unicode(&w.text, primary_lang);
                            if !w.script.is_empty() {
                                scripts.insert(w.script.clone());
                            }
                            all_words.push(w);
                        }
                    }
                    if !all_words.is_empty() || pref == OcrEnginePreference::IndicPhotoOcr {
                        return Ok(HybridOcrResult {
                            words: all_words,
                            engine_used: "indicphotoocr".into(),
                            detected_scripts: scripts.into_iter().collect(),
                        });
                    }
                }
            }
        }
    }

    // Enhanced Tesseract fallback (parallel bounded workers)
    let tess_langs: Vec<String> = if lang_codes.is_empty() || primary_lang == "auto" {
        lang_to_tesseract_codes("auto")
    } else if lang_codes.iter().all(|l| l.len() <= 3) {
        lang_codes.to_vec()
    } else {
        lang_to_tesseract_codes(primary_lang)
    };

    let max_workers = std::thread::available_parallelism()
        .map(|n| n.get().min(4))
        .unwrap_or(2);
    let mut all_words = Vec::new();
    let mut page_offset = 0usize;

    for chunk in page_pngs.chunks(max_workers) {
        let chunk_results: Vec<Vec<OcrWord>> = std::thread::scope(|scope| {
            let handles: Vec<_> = chunk
                .iter()
                .enumerate()
                .map(|(idx, p)| {
                    let page_num = (page_offset + idx + 1) as u32;
                    let prep = tmp_dir.join(format!("prep_{page_num}.png"));
                    let langs_ref = &tess_langs;
                    scope.spawn(move || {
                        let mut ws = if preprocess_image_for_ocr(p, &prep).is_ok() {
                            run_tesseract_tsv(&prep, langs_ref).unwrap_or_default()
                        } else {
                            Vec::new()
                        };
                        for w in &mut ws {
                            w.page_number = page_num;
                            w.text = normalize_indic_unicode(&w.text, primary_lang);
                        }
                        ws
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().unwrap_or_default())
                .collect()
        });
        for mut ws in chunk_results {
            all_words.append(&mut ws);
        }
        page_offset += chunk.len();
    }

    Ok(HybridOcrResult {
        words: all_words,
        engine_used: "tesseract".into(),
        detected_scripts: tess_langs,
    })
}
