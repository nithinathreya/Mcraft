//! Mirage (Cactus Compute, Apache-2.0) Vision & Layout OCR Engine.
//! Pipeline: PDF Page -> pdftoppm PNG -> Persistent Mirage Python daemon
//!   -> Column-aware reading order + watermark/header suppression
//!   -> Smart Indic script router (`indic_pdf_decoder` / `ocr_pipeline`)
//!   -> Spatial Box-to-KaTeX LaTeX Assembler
//!   -> Content-addressed cache (`vault/ocr_cache/mirage/{sha256}_p{page}.json`).

use crate::engines::indic_pdf_decoder::{is_indic_or_rtl_char, normalize_indic_unicode};
use crate::error::AppError;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MirageBBox {
    pub x: f64,      // Normalized 0.0..=1.0 (left)
    pub y: f64,      // Normalized 0.0..=1.0 (top)
    pub width: f64,  // Normalized 0.0..=1.0
    pub height: f64, // Normalized 0.0..=1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirageLayoutBlock {
    pub id: String,
    pub reading_order: u32,
    pub column_index: u8, // 0 = full-width, 1 = left col, 2 = right col
    pub block_type: String,
    pub bbox: MirageBBox,
    pub raw_text: String,
    pub katex_markdown: String,
    pub plain_clean_text: String,
    pub script: String,
    pub ocr_engine: String,
    pub confidence: f64,
    #[serde(default)]
    pub figure_crop_data_url: Option<String>,
    #[serde(default)]
    pub suppressed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MiragePageDocument {
    pub schema_version: u32,
    pub pdf_hash: String,
    pub page_number: u32,
    pub page_width_px: u32,
    pub page_height_px: u32,
    pub column_count: u8,
    pub engine_chain: String,
    pub elapsed_ms: u64,
    pub math_block_count: usize,
    pub figure_count: usize,
    pub suppressed_watermark_count: usize,
    pub blocks: Vec<MirageLayoutBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirageRuntimeStatus {
    pub mirage_available: bool,
    pub python_path: Option<String>,
    pub cactus_version: Option<String>,
    pub model_cached: bool,
    pub model_size_mb: Option<f64>,
    pub telemetry_disabled: bool,
    pub pdftoppm_available: bool,
    pub pdftoppm_path: Option<String>,
}

fn home_dir() -> Option<PathBuf> {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
}

fn venv_python_path(venv_dir: &Path) -> PathBuf {
    if cfg!(target_os = "windows") {
        venv_dir.join("Scripts").join("python.exe")
    } else {
        venv_dir.join("bin").join("python3")
    }
}

fn find_pdftoppm_bin() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = if cfg!(target_os = "windows") {
        let mut win = vec![PathBuf::from("pdftoppm.exe"), PathBuf::from("pdftoppm")];
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            win.push(PathBuf::from(&local).join("Microsoft").join("WinGet").join("Links").join("pdftoppm.exe"));
        }
        if let Ok(pf) = std::env::var("ProgramFiles") {
            win.push(PathBuf::from(&pf).join("poppler").join("Library").join("bin").join("pdftoppm.exe"));
        }
        if let Some(h) = home_dir() {
            win.push(h.join("scoop").join("shims").join("pdftoppm.exe"));
        }
        win.push(PathBuf::from("C:\\ProgramData\\chocolatey\\bin\\pdftoppm.exe"));
        win
    } else {
        vec![
            PathBuf::from("/opt/homebrew/bin/pdftoppm"),
            PathBuf::from("/usr/local/bin/pdftoppm"),
            PathBuf::from("/usr/bin/pdftoppm"),
            PathBuf::from("pdftoppm"),
        ]
    };

    for c in candidates.drain(..) {
        if Command::new(&c).arg("-v").output().is_ok() {
            return Some(c);
        }
    }
    None
}

fn command_exists(bin: &str) -> bool {
    Command::new(bin)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn find_brew_bin() -> Option<PathBuf> {
    let candidates = ["/opt/homebrew/bin/brew", "/usr/local/bin/brew", "brew"];
    for c in candidates {
        if command_exists(c) {
            return Some(PathBuf::from(c));
        }
    }
    None
}

fn install_poppler_best_effort<F>(on_progress: &mut F) -> Result<(), AppError>
where
    F: FnMut(&str, &str, u8),
{
    if find_pdftoppm_bin().is_some() {
        return Ok(());
    }

    on_progress(
        "poppler",
        "Installing Poppler (pdftoppm) for PDF page rendering…",
        10,
    );

    if cfg!(target_os = "macos") {
        if let Some(brew) = find_brew_bin() {
            let pop_out = Command::new(&brew)
                .env("HOMEBREW_NO_AUTO_UPDATE", "1")
                .args(["install", "poppler"])
                .output()
                .map_err(|e| {
                    AppError::ExternalTool(format!("Failed to run Homebrew for poppler: {e}"))
                })?;
            if !pop_out.status.success() {
                let stderr = String::from_utf8_lossy(&pop_out.stderr);
                let tail = stderr
                    .lines()
                    .rev()
                    .take(5)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("\n");
                return Err(AppError::ExternalTool(format!(
                    "Failed to install poppler (pdftoppm): {tail}"
                )));
            }
            return Ok(());
        }
        on_progress(
            "poppler_missing",
            "Homebrew not found; continuing without pdftoppm (install via `brew install poppler` for PDF pages)…",
            12,
        );
        return Ok(());
    }

    if cfg!(target_os = "windows") {
        let attempts: [(&str, &[&str]); 3] = [
            (
                "winget",
                &[
                    "install",
                    "--id",
                    "oschwartz10612.Poppler",
                    "--accept-package-agreements",
                    "--accept-source-agreements",
                    "--silent",
                ],
            ),
            ("choco", &["install", "poppler", "-y"]),
            ("scoop", &["install", "poppler"]),
        ];
        for (bin, args) in attempts {
            if command_exists(bin) {
                let out = Command::new(bin).args(args).output();
                if let Ok(o) = out {
                    if o.status.success() || find_pdftoppm_bin().is_some() {
                        return Ok(());
                    }
                    let stderr = String::from_utf8_lossy(&o.stderr);
                    let tail = stderr.lines().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
                    return Err(AppError::ExternalTool(format!(
                        "Failed to install Poppler via {bin}: {tail}"
                    )));
                }
            }
        }
        on_progress(
            "poppler_missing",
            "No Windows package manager (winget/choco/scoop) found; continuing without pdftoppm…",
            12,
        );
        return Ok(());
    }

    if cfg!(target_os = "linux") {
        let pkg_managers: [(&str, &[&str]); 5] = [
            ("apt-get", &["install", "-y", "poppler-utils"]),
            ("dnf", &["install", "-y", "poppler-utils"]),
            ("pacman", &["-S", "--noconfirm", "poppler"]),
            ("zypper", &["--non-interactive", "install", "poppler-tools"]),
            ("apk", &["add", "poppler-utils"]),
        ];
        for (mgr, args) in pkg_managers {
            if !command_exists(mgr) {
                continue;
            }
            // Prefer direct execution (if root), then non-interactive sudo, then pkexec.
            let candidates: Vec<(&str, Vec<&str>)> = vec![
                (mgr, args.to_vec()),
                ("sudo", std::iter::once("-n").chain(std::iter::once(mgr)).chain(args.iter().copied()).collect()),
                ("pkexec", std::iter::once(mgr).chain(args.iter().copied()).collect()),
            ];
            for (bin, full_args) in candidates {
                if let Ok(o) = Command::new(bin).args(&full_args).output() {
                    if o.status.success() || find_pdftoppm_bin().is_some() {
                        return Ok(());
                    }
                }
            }
            on_progress(
                "poppler_missing",
                "Elevated privileges required for Poppler; continuing without pdftoppm (install poppler-utils manually)…",
                12,
            );
            return Ok(());
        }
        on_progress(
            "poppler_missing",
            "Supported Linux package manager not found; continuing without pdftoppm…",
            12,
        );
    }

    Ok(())
}

struct MirageDaemon {
    _child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

static MIRAGE_DAEMON: OnceLock<Mutex<Option<MirageDaemon>>> = OnceLock::new();

fn bridge_script_path() -> PathBuf {
    let candidates = [
        PathBuf::from("vendor/mirage-ocr/mcraft_mirage_bridge.py"),
        PathBuf::from("../vendor/mirage-ocr/mcraft_mirage_bridge.py"),
    ];
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("vendor/mirage-ocr/mcraft_mirage_bridge.py"))
}

fn candidate_python_bins() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(env_py) = std::env::var("MCRAFT_MIRAGE_PYTHON") {
        let trimmed = env_py.trim();
        if !trimmed.is_empty() {
            out.push(PathBuf::from(trimmed));
        }
    }
    if let Some(h) = home_dir() {
        out.push(venv_python_path(&h.join(".mcraft").join("venvs").join("mirage-ocr")));
        out.push(venv_python_path(&h.join(".mcraft").join("venvs").join("indic-photo-ocr")));
    }
    if cfg!(target_os = "windows") {
        out.push(PathBuf::from("python"));
    }
    out.push(PathBuf::from("python3"));
    out
}

pub fn check_mirage_runtime_status() -> MirageRuntimeStatus {
    let pdftoppm = find_pdftoppm_bin();
    let pdftoppm_available = pdftoppm.is_some();
    let pdftoppm_path = pdftoppm.map(|p| p.to_string_lossy().to_string());
    let script = bridge_script_path();
    if !script.is_file() {
        return MirageRuntimeStatus {
            mirage_available: false,
            python_path: None,
            cactus_version: None,
            model_cached: false,
            model_size_mb: None,
            telemetry_disabled: true,
            pdftoppm_available,
            pdftoppm_path,
        };
    }
    for py in candidate_python_bins() {
        let output = Command::new(&py)
            .env("CACTUS_TELEMETRY", "0")
            .arg(&script)
            .arg("--probe")
            .output();
        if let Ok(out) = output {
            if out.status.success() {
                if let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                    if val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
                        return MirageRuntimeStatus {
                            mirage_available: true,
                            python_path: Some(py.to_string_lossy().to_string()),
                            cactus_version: val
                                .get("cactus_version")
                                .and_then(|v| v.as_str())
                                .map(|s| s.to_string()),
                            model_cached: val
                                .get("model_cached")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false),
                            model_size_mb: val.get("model_size_mb").and_then(|v| v.as_f64()),
                            telemetry_disabled: val
                                .get("telemetry_disabled")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(true),
                            pdftoppm_available,
                            pdftoppm_path,
                        };
                    }
                }
            }
        }
    }
    MirageRuntimeStatus {
        mirage_available: false,
        python_path: None,
        cactus_version: None,
        model_cached: false,
        model_size_mb: None,
        telemetry_disabled: true,
        pdftoppm_available,
        pdftoppm_path,
    }
}

fn ensure_daemon_response(req_json: &serde_json::Value) -> Result<serde_json::Value, AppError> {
    let status = check_mirage_runtime_status();
    let py = status.python_path.ok_or_else(|| {
        AppError::ExternalTool(
            "Mirage runtime not installed. Run `pip install -U cactus-compute` to enable Mirage 22MB vision OCR."
                .into(),
        )
    })?;
    let script = bridge_script_path();
    let mutex = MIRAGE_DAEMON.get_or_init(|| Mutex::new(None));
    let mut guard = mutex
        .lock()
        .map_err(|_| AppError::ExternalTool("Mirage daemon mutex poisoned".into()))?;

    if guard.is_none() {
        let mut child = Command::new(&py)
            .env("CACTUS_TELEMETRY", "0")
            .arg(&script)
            .arg("--daemon")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| AppError::ExternalTool(format!("Failed spawning Mirage daemon: {e}")))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| AppError::ExternalTool("Mirage stdin unavailable".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| AppError::ExternalTool("Mirage stdout unavailable".into()))?;
        *guard = Some(MirageDaemon {
            _child: child,
            stdin,
            stdout: BufReader::new(stdout),
        });
    }

    let daemon = guard.as_mut().unwrap();
    let line_out = format!("{}\n", req_json);
    if daemon.stdin.write_all(line_out.as_bytes()).is_err() || daemon.stdin.flush().is_err() {
        *guard = None;
        return Err(AppError::ExternalTool("Mirage daemon pipe closed".into()));
    }
    let mut resp_line = String::new();
    let n = daemon
        .stdout
        .read_line(&mut resp_line)
        .map_err(|e| AppError::ExternalTool(format!("Mirage daemon read failed: {e}")))?;
    if n == 0 {
        *guard = None;
        return Err(AppError::ExternalTool("Mirage daemon exited unexpectedly".into()));
    }
    serde_json::from_str::<serde_json::Value>(&resp_line)
        .map_err(|e| AppError::ExternalTool(format!("Invalid Mirage daemon JSON: {e}")))
}

/// Detects script category for smart Indic routing while keeping Mirage boxes intact.
pub fn detect_script_label(text: &str) -> &'static str {
    let mut has_indic = false;
    let mut has_latin = false;
    for ch in text.chars() {
        let code = ch as u32;
        if is_indic_or_rtl_char(ch) {
            has_indic = true;
            match code {
                0x0900..=0x097F => return "devanagari",
                0x0C80..=0x0CFF => return "kannada",
                0x0B80..=0x0BFF => return "tamil",
                0x0C00..=0x0C7F => return "telugu",
                0x0D00..=0x0D7F => return "malayalam",
                0x0980..=0x09FF => return "bengali",
                0x0A80..=0x0AFF => return "gujarati",
                0x0A00..=0x0A7F => return "gurmukhi",
                0x0B00..=0x0B7F => return "oriya",
                0x0600..=0x06FF => return "urdu",
                _ => {}
            }
        } else if ch.is_ascii_alphabetic() {
            has_latin = true;
        }
    }
    if has_indic && has_latin {
        "mixed"
    } else {
        "latin"
    }
}

/// Routes non-Latin Indic blocks through `indic_pdf_decoder::normalize_indic_unicode`
/// while preserving Mirage's exact bounding box and reading order.
pub fn route_indic_text_block(block: &mut MirageLayoutBlock, lang_hint: &str) {
    let script = detect_script_label(&block.raw_text);
    block.script = script.to_string();
    if script != "latin" {
        let normalized = normalize_indic_unicode(&block.raw_text, lang_hint);
        block.plain_clean_text = normalized.clone();
        block.katex_markdown = normalize_math_to_katex(&normalized, block.block_type == "equation_display");
        if !block.ocr_engine.contains("indic") {
            block.ocr_engine = format!("{}+indic_proofread", block.ocr_engine);
        }
    }
}

/// Converts OCR math confusions, chemical formulas, physics units, and ASCII operators
/// into clean KaTeX-compatible LaTeX markup.
pub fn normalize_math_to_katex(raw: &str, force_display: bool) -> String {
    static RE_SQRT: OnceLock<Regex> = OnceLock::new();
    static RE_CHEM: OnceLock<Regex> = OnceLock::new();
    static RE_EXP: OnceLock<Regex> = OnceLock::new();
    static RE_UNIT_POW: OnceLock<Regex> = OnceLock::new();

    let mut s = raw.trim().to_string();
    if s.is_empty() {
        return s;
    }
    // Common ASCII math operators
    s = s
        .replace("<=", "\\le ")
        .replace(">=", "\\ge ")
        .replace("!=", "\\ne ")
        .replace("+-", "\\pm ")
        .replace("->", "\\rightarrow ");

    // sqrt(expr) -> \sqrt{expr}
    let re_sqrt = RE_SQRT.get_or_init(|| Regex::new(r"sqrt\(([^()]+)\)").unwrap());
    s = re_sqrt.replace_all(&s, "\\sqrt{$1}").to_string();

    // Chemical formulas like H2O, H2SO4, CO2 -> H_{2}O, H_{2}SO_{4}, CO_{2}
    if s.contains("H2SO4") || s.contains("H2O") || s.contains("CO2") || s.contains("NH3") || s.contains("CH4") {
        s = s
            .replace("H2SO4", "H_{2}SO_{4}")
            .replace("H2O", "H_{2}O")
            .replace("CO2", "CO_{2}")
            .replace("NH3", "NH_{3}")
            .replace("CH4", "CH_{4}");
    }
    let _ = &RE_CHEM;

    // Power tokens like 10^-3, x^-2, m/s^2 -> braced exponents
    let re_unit = RE_UNIT_POW.get_or_init(|| Regex::new(r"(\d+|[A-Za-z])\^(-?\d+)").unwrap());
    s = re_unit
        .replace_all(&s, |caps: &regex::Captures| format!("{}^{{{}}}", &caps[1], &caps[2]))
        .to_string();

    let re_exp = RE_EXP.get_or_init(|| Regex::new(r"\b([xyzabc])2\b").unwrap());
    s = re_exp.replace_all(&s, "$1^{2}").to_string();

    if force_display && !s.starts_with("$$") {
        format!("$${s}$$")
    } else {
        s
    }
}

/// Assembles stacked vertical fractions (`numerator` above horizontal bar above `denominator`)
/// and raised superscripts into KaTeX LaTeX markup.
pub fn assemble_spatial_fraction_or_sup(
    numerator: &MirageLayoutBlock,
    denominator: &MirageLayoutBlock,
) -> Option<String> {
    let n_left = numerator.bbox.x;
    let n_right = numerator.bbox.x + numerator.bbox.width;
    let d_left = denominator.bbox.x;
    let d_right = denominator.bbox.x + denominator.bbox.width;
    let overlap = (n_right.min(d_right) - n_left.max(d_left)).max(0.0);
    let min_w = numerator.bbox.width.min(denominator.bbox.width).max(0.001);
    let vert_gap = denominator.bbox.y - (numerator.bbox.y + numerator.bbox.height);
    if overlap / min_w >= 0.5 && (-0.01..=0.05).contains(&vert_gap) {
        Some(format!(
            "$$\\frac{{{}}}{{{}}}$$",
            numerator.raw_text.trim(),
            denominator.raw_text.trim()
        ))
    } else {
        None
    }
}

/// Assigns column indices (0 = full-width, 1 = left, 2 = right), sorts into strict
/// column-major reading order, and flags watermarks/running headers/footers as suppressed.
pub fn sort_reading_order_and_suppress(blocks: &mut [MirageLayoutBlock]) -> (u8, usize) {
    let mut suppressed_count = 0usize;
    for b in blocks.iter_mut() {
        let lower = b.raw_text.trim().to_ascii_lowercase();
        let is_running_edge = (b.bbox.y < 0.05 || b.bbox.y > 0.95)
            && (lower.starts_with("page ")
                || lower.chars().all(|c| c.is_ascii_digit() || c == '/' || c == ' ')
                || b.block_type == "header_footer");
        if b.block_type == "watermark" || is_running_edge {
            b.suppressed = true;
            suppressed_count += 1;
        }
    }

    // Require true side-by-side non-overlapping left/right block pairs on the same row
    // so a 1-column exam paper with a right-aligned header or mark never gets split into 2 columns!
    let mut paired_rows = 0usize;
    let active_indices: Vec<usize> = blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| !b.suppressed && b.bbox.width < 0.48)
        .map(|(i, _)| i)
        .collect();
    for &i in &active_indices {
        let bi = &blocks[i];
        let bi_cx = bi.bbox.x + bi.bbox.width * 0.5;
        if bi_cx >= 0.5 {
            continue;
        }
        for &j in &active_indices {
            if i == j {
                continue;
            }
            let bj = &blocks[j];
            let bj_cx = bj.bbox.x + bj.bbox.width * 0.5;
            if bj_cx < 0.5 {
                continue;
            }
            let same_row = (bi.bbox.y - bj.bbox.y).abs() <= 0.035;
            let non_overlapping_x = bi.bbox.x + bi.bbox.width <= bj.bbox.x + 0.02;
            if same_row && non_overlapping_x {
                paired_rows += 1;
                break;
            }
        }
    }
    let column_count: u8 = if paired_rows >= 2 { 2 } else { 1 };

    for b in blocks.iter_mut() {
        if column_count == 2 && !b.suppressed && b.bbox.width < 0.48 {
            b.column_index = if b.bbox.x + b.bbox.width * 0.5 < 0.5 {
                1
            } else {
                2
            };
        } else {
            b.column_index = 0;
        }
    }

    blocks.sort_by(|a, b| {
        let group = |col: u8, y: f64| {
            if col == 0 && y < 0.18 {
                0u8
            } else if col == 1 {
                1u8
            } else if col == 2 {
                2u8
            } else {
                3u8
            }
        };
        group(a.column_index, a.bbox.y)
            .cmp(&group(b.column_index, b.bbox.y))
            .then_with(|| {
                a.bbox
                    .y
                    .partial_cmp(&b.bbox.y)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| {
                a.bbox
                    .x
                    .partial_cmp(&b.bbox.x)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    for (idx, b) in blocks.iter_mut().enumerate() {
        b.reading_order = (idx + 1) as u32;
    }
    (column_count, suppressed_count)
}

pub fn sha256_file_hex(path: &Path) -> Result<String, AppError> {
    let bytes = std::fs::read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(hex::encode(hasher.finalize()))
}

pub fn mirage_cache_path(vault_root: &Path, pdf_hash: &str, page_number: u32) -> PathBuf {
    vault_root
        .join("ocr_cache")
        .join("mirage")
        .join(format!("{pdf_hash}_p{page_number}.json"))
}

pub fn load_cached_mirage_page(
    vault_root: &Path,
    pdf_hash: &str,
    page_number: u32,
) -> Option<MiragePageDocument> {
    let p = mirage_cache_path(vault_root, pdf_hash, page_number);
    let raw = std::fs::read_to_string(p).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_cached_mirage_page(
    vault_root: &Path,
    doc: &MiragePageDocument,
) -> Result<PathBuf, AppError> {
    let p = mirage_cache_path(vault_root, &doc.pdf_hash, doc.page_number);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string(doc)?;
    std::fs::write(&p, json)?;
    Ok(p)
}

/// Runs the full Mirage -> Indic Router -> KaTeX pipeline for a single PDF page.
pub fn run_mirage_for_pdf_page(
    vault_root: &Path,
    pdf_path: &Path,
    page_number: u32,
    lang_hint: &str,
    force_refresh: bool,
) -> Result<MiragePageDocument, AppError> {
    let started = Instant::now();
    let pdf_hash = sha256_file_hex(pdf_path)?;
    if !force_refresh {
        if let Some(cached) = load_cached_mirage_page(vault_root, &pdf_hash, page_number) {
            return Ok(cached);
        }
    }

    let tmp_dir = vault_root
        .join("ocr_cache")
        .join("mirage_tmp")
        .join(format!("{pdf_hash}_p{page_number}"));
    std::fs::create_dir_all(&tmp_dir)?;
    let prefix = tmp_dir.join("page");
    let pdftoppm_bin = find_pdftoppm_bin().ok_or_else(|| {
        AppError::ExternalTool(
            "pdftoppm (Poppler) is not installed. Click 'Install Mirage Vision Model' in Settings to install it."
                .into(),
        )
    })?;
    let pdftoppm_out = Command::new(&pdftoppm_bin)
        .args([
            "-png",
            "-r",
            "200",
            "-f",
            &page_number.to_string(),
            "-l",
            &page_number.to_string(),
            "-singlefile",
        ])
        .arg(pdf_path)
        .arg(&prefix)
        .output()
        .map_err(|e| AppError::ExternalTool(format!("pdftoppm failed: {e}")))?;
    let png_path = tmp_dir.join("page.png");
    if !pdftoppm_out.status.success() && !png_path.is_file() {
        let stderr = String::from_utf8_lossy(&pdftoppm_out.stderr);
        let tail = stderr
            .lines()
            .rev()
            .take(5)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        return Err(AppError::ExternalTool(if tail.is_empty() {
            "pdftoppm could not render PDF page".into()
        } else {
            format!("pdftoppm could not render PDF page: {tail}")
        }));
    }
    let req = serde_json::json!({
        "image_path": png_path.to_string_lossy(),
        "lang_hint": lang_hint,
        "extract_layout": true,
        "word_by_word": true,
    });
    let resp = ensure_daemon_response(&req)?;
    if !resp.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
        let msg = resp
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown Mirage error");
        return Err(AppError::ExternalTool(format!("Mirage OCR failed: {msg}")));
    }

    let width = resp.get("width").and_then(|v| v.as_u64()).unwrap_or(1000) as u32;
    let height = resp.get("height").and_then(|v| v.as_u64()).unwrap_or(1414) as u32;
    let mut blocks = Vec::new();
    for item in resp
        .get("blocks")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default()
    {
        let raw_text = item
            .get("raw_text")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let btype = item
            .get("block_type")
            .and_then(|v| v.as_str())
            .unwrap_or("prose")
            .to_string();
        let bbox: MirageBBox = item
            .get("bbox")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or(MirageBBox {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 0.05,
            });
        let conf = item.get("confidence").and_then(|v| v.as_f64()).unwrap_or(0.85);
        let mut blk = MirageLayoutBlock {
            id: item
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("b")
                .to_string(),
            reading_order: 0,
            column_index: 0,
            block_type: btype.clone(),
            bbox,
            raw_text: raw_text.clone(),
            katex_markdown: normalize_math_to_katex(&raw_text, btype == "equation_display"),
            plain_clean_text: raw_text,
            script: "latin".to_string(),
            ocr_engine: "mirage".to_string(),
            confidence: conf,
            figure_crop_data_url: None,
            suppressed: false,
        };
        route_indic_text_block(&mut blk, lang_hint);
        blocks.push(blk);
    }

    let (column_count, suppressed_watermark_count) = sort_reading_order_and_suppress(&mut blocks);
    let math_block_count = blocks
        .iter()
        .filter(|b| b.block_type == "equation_display" || b.katex_markdown.contains('\\'))
        .count();
    let figure_count = blocks.iter().filter(|b| b.block_type == "figure").count();

    let word_by_word_used = resp
        .get("word_by_word_used")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let doc = MiragePageDocument {
        schema_version: 1,
        pdf_hash,
        page_number,
        page_width_px: width,
        page_height_px: height,
        column_count,
        engine_chain: if word_by_word_used {
            "mirage(22MB,word-by-word)+katex+indic_proofread".to_string()
        } else {
            "mirage(22MB)+katex+indic_proofread".to_string()
        },
        elapsed_ms: started.elapsed().as_millis() as u64,
        math_block_count,
        figure_count,
        suppressed_watermark_count,
        blocks,
    };
    let _ = save_cached_mirage_page(vault_root, &doc);
    let _ = std::fs::remove_dir_all(&tmp_dir);
    Ok(doc)
}

pub fn mirage_venv_dir() -> Result<PathBuf, AppError> {
    let home = home_dir().ok_or_else(|| {
        AppError::ExternalTool("Neither HOME nor USERPROFILE environment variable is set".into())
    })?;
    Ok(home.join(".mcraft").join("venvs").join("mirage-ocr"))
}

fn find_system_python3() -> Option<(PathBuf, Vec<&'static str>)> {
    let candidates: &[(&str, &[&str])] = if cfg!(target_os = "windows") {
        &[("py", &["-3"]), ("python", &[]), ("python3", &[])]
    } else {
        &[
            ("/opt/homebrew/bin/python3", &[]),
            ("/usr/local/bin/python3", &[]),
            ("/usr/bin/python3", &[]),
            ("python3", &[]),
            ("python", &[]),
        ]
    };
    for (bin, prefix_args) in candidates {
        let mut cmd = Command::new(bin);
        cmd.args(*prefix_args).arg("--version");
        if let Ok(o) = cmd.output() {
            if o.status.success() {
                return Some((PathBuf::from(bin), prefix_args.to_vec()));
            }
        }
    }
    None
}

/// Installs Poppler (`pdftoppm`), creates `~/.mcraft/venvs/mirage-ocr`, installs
/// `cactus-compute`, and caches the Mirage (~22 MB) vision model with telemetry disabled.
/// Supports macOS (Homebrew), Windows (winget/choco/scoop), and Linux (apt/dnf/pacman/zypper/apk).
pub fn install_mirage_runtime<F>(mut on_progress: F) -> Result<MirageRuntimeStatus, AppError>
where
    F: FnMut(&str, &str, u8),
{
    // 1. Ensure Poppler (`pdftoppm`) is installed for PDF-to-PNG rasterization.
    install_poppler_best_effort(&mut on_progress)?;

    let venv_dir = mirage_venv_dir()?;
    let venv_python = venv_python_path(&venv_dir);

    if !venv_python.is_file() {
        on_progress(
            "venv",
            "Creating isolated Python environment at ~/.mcraft/venvs/mirage-ocr…",
            22,
        );
        if let Some(parent) = venv_dir.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let (sys_py, prefix_args) = find_system_python3().ok_or_else(|| {
            AppError::ExternalTool(
                "Python 3 not found. Please install Python 3 (macOS: `brew install python3`, Windows: `winget install Python.Python.3.12`, Linux: `sudo apt install python3 python3-venv`) and try again."
                    .into(),
            )
        })?;
        let out = Command::new(&sys_py)
            .args(&prefix_args)
            .args(["-m", "venv"])
            .arg(&venv_dir)
            .output()
            .map_err(|e| AppError::ExternalTool(format!("Failed to create Python venv: {e}")))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(AppError::ExternalTool(format!(
                "Python venv creation failed: {}",
                stderr.trim()
            )));
        }
    }

    on_progress(
        "install_pkg",
        "Installing cactus-compute (Apache-2.0, telemetry off)…",
        45,
    );
    let pip_out = Command::new(&venv_python)
        .env("CACTUS_TELEMETRY", "0")
        .env("PIP_DISABLE_PIP_VERSION_CHECK", "1")
        .args(["-m", "pip", "install", "--upgrade", "--no-input", "cactus-compute"])
        .output()
        .map_err(|e| AppError::ExternalTool(format!("Failed to run pip: {e}")))?;
    if !pip_out.status.success() {
        let stderr = String::from_utf8_lossy(&pip_out.stderr);
        let tail = stderr
            .lines()
            .rev()
            .take(6)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        return Err(AppError::ExternalTool(format!(
            "Failed to install cactus-compute: {tail}"
        )));
    }

    on_progress(
        "download_model",
        "Downloading & caching Mirage vision model (~22 MB)…",
        78,
    );
    let warmup_out = Command::new(&venv_python)
        .env("CACTUS_TELEMETRY", "0")
        .args([
            "-c",
            "import os; os.environ['CACTUS_TELEMETRY']='0'; import cactus; cactus.Mirage()",
        ])
        .output()
        .map_err(|e| AppError::ExternalTool(format!("Failed to initialize Mirage model: {e}")))?;

    if !warmup_out.status.success() {
        let stderr = String::from_utf8_lossy(&warmup_out.stderr);
        let tail = stderr
            .lines()
            .rev()
            .take(5)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        on_progress(
            "verify",
            "Package installed; model warm-up reported a warning. Checking status…",
            92,
        );
        // Reset daemon so fresh runtime is picked up next time
        if let Some(mutex) = MIRAGE_DAEMON.get() {
            if let Ok(mut guard) = mutex.lock() {
                *guard = None;
            }
        }
        let status = check_mirage_runtime_status();
        if status.mirage_available {
            return Ok(status);
        }
        return Err(AppError::ExternalTool(format!(
            "Mirage model warm-up failed: {tail}"
        )));
    }

    if let Some(mutex) = MIRAGE_DAEMON.get() {
        if let Ok(mut guard) = mutex.lock() {
            *guard = None;
        }
    }

    on_progress("done", "Mirage vision model installed and ready (offline).", 100);
    Ok(check_mirage_runtime_status())
}

pub fn clear_mirage_cache(vault_root: &Path, pdf_path: Option<&Path>) -> Result<usize, AppError> {
    let dir = vault_root.join("ocr_cache").join("mirage");
    if !dir.is_dir() {
        return Ok(0);
    }
    let filter_hash = pdf_path.and_then(|p| sha256_file_hex(p).ok());
    let mut removed = 0usize;
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some(ref fh) = filter_hash {
            if !name.starts_with(fh) {
                continue;
            }
        }
        if std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_block(id: &str, btype: &str, x: f64, y: f64, w: f64, h: f64, text: &str) -> MirageLayoutBlock {
        MirageLayoutBlock {
            id: id.into(),
            reading_order: 0,
            column_index: 0,
            block_type: btype.into(),
            bbox: MirageBBox { x, y, width: w, height: h },
            raw_text: text.into(),
            katex_markdown: text.into(),
            plain_clean_text: text.into(),
            script: "latin".into(),
            ocr_engine: "mirage".into(),
            confidence: 0.9,
            figure_crop_data_url: None,
            suppressed: false,
        }
    }

    #[test]
    fn test_two_column_reading_order_sort() {
        let mut blocks = vec![
            mk_block("r1", "prose", 0.54, 0.25, 0.40, 0.08, "Right top"),
            mk_block("l2", "prose", 0.06, 0.45, 0.40, 0.08, "Left bottom"),
            mk_block("l1", "prose", 0.06, 0.25, 0.40, 0.08, "Left top"),
            mk_block("r2", "prose", 0.54, 0.45, 0.40, 0.08, "Right bottom"),
        ];
        let (cols, _) = sort_reading_order_and_suppress(&mut blocks);
        assert_eq!(cols, 2);
        let ids: Vec<&str> = blocks.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(ids, vec!["l1", "l2", "r1", "r2"]);
    }

    #[test]
    fn test_watermark_and_running_header_suppression() {
        let mut blocks = vec![
            mk_block("wm", "watermark", 0.2, 0.4, 0.6, 0.1, "CONFIDENTIAL"),
            mk_block("hdr", "prose", 0.85, 0.01, 0.1, 0.03, "Page 4"),
            mk_block("body", "prose", 0.1, 0.3, 0.8, 0.1, "Actual question"),
        ];
        let (_, sup) = sort_reading_order_and_suppress(&mut blocks);
        assert_eq!(sup, 2);
        assert!(blocks.iter().find(|b| b.id == "wm").unwrap().suppressed);
        assert!(blocks.iter().find(|b| b.id == "hdr").unwrap().suppressed);
        assert!(!blocks.iter().find(|b| b.id == "body").unwrap().suppressed);
    }

    #[test]
    fn test_spatial_fraction_and_superscript_to_katex() {
        let num = mk_block("n", "prose", 0.2, 0.3, 0.12, 0.04, "a + b");
        let den = mk_block("d", "prose", 0.2, 0.35, 0.12, 0.04, "c");
        let frac = assemble_spatial_fraction_or_sup(&num, &den).unwrap();
        assert_eq!(frac, "$$\\frac{a + b}{c}$$");
    }

    #[test]
    fn test_chemical_and_physics_math_normalization() {
        assert!(normalize_math_to_katex("H2SO4 + CO2", false).contains("H_{2}SO_{4}"));
        assert!(normalize_math_to_katex("10^-3", false).contains("10^{-3}"));
        assert!(normalize_math_to_katex("x <= y -> sqrt(x+1)", false).contains("\\le "));
        assert!(normalize_math_to_katex("x <= y -> sqrt(x+1)", false).contains("\\sqrt{x+1}"));
    }

    #[test]
    fn test_indic_script_routing_preserves_mirage_bbox() {
        let orig = MirageBBox { x: 0.12, y: 0.34, width: 0.45, height: 0.06 };
        let mut blk = mk_block("hi1", "prose", orig.x, orig.y, orig.width, orig.height, "बल का SI मात्रक क्या है?");
        route_indic_text_block(&mut blk, "hi");
        assert_eq!(blk.script, "devanagari");
        assert_eq!(blk.bbox, orig);
        assert!(blk.ocr_engine.contains("indic"));
    }

    #[test]
    fn test_mirage_page_cache_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("mcraft_mirage_cache_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let doc = MiragePageDocument {
            schema_version: 1,
            pdf_hash: "abc123".into(),
            page_number: 2,
            page_width_px: 1000,
            page_height_px: 1414,
            column_count: 2,
            engine_chain: "mirage(22MB)+katex+indic_proofread".into(),
            elapsed_ms: 88,
            math_block_count: 1,
            figure_count: 0,
            suppressed_watermark_count: 1,
            blocks: vec![mk_block("b1", "equation_display", 0.1, 0.2, 0.5, 0.08, "E = mc^{2}")],
        };
        save_cached_mirage_page(&tmp, &doc).unwrap();
        let reloaded = load_cached_mirage_page(&tmp, "abc123", 2).unwrap();
        assert_eq!(reloaded.page_number, 2);
        assert_eq!(reloaded.blocks[0].raw_text, "E = mc^{2}");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
