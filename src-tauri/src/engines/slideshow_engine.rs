use crate::domain::ncert::{NcertBookPayload, NcertChapter};
use crate::domain::slideshow::{SlideEngineStatus, SlideExportRequest};
use crate::domain::study_plan::StudyPlanPayload;
use crate::domain::test_exam::QuestionPayload;
use crate::error::AppError;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Valid theme names exposed by DeckCraft (re-branded as MCraft Slide Studio in UI).
pub fn map_theme_name(theme_id: Option<&str>) -> &'static str {
    match theme_id
        .unwrap_or("deckcraft")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "harbor" => "Harbor",
        "ember" => "Ember",
        "meadow" => "Meadow",
        "nocturne" => "Nocturne",
        "paper" => "Paper",
        "coral reef" | "coral_reef" | "coral" => "Coral Reef",
        "slate" => "Slate",
        _ => "DeckCraft",
    }
}

/// Validates a deck id so it can never escape `vault/slides/`.
pub fn validate_deck_id(deck_id: &str) -> Result<(), AppError> {
    if deck_id.is_empty() || deck_id.len() > 120 {
        return Err(AppError::Validation("Invalid deck ID length".into()));
    }
    if deck_id.contains("..")
        || deck_id.contains('/')
        || deck_id.contains('\\')
        || deck_id.contains('\0')
        || !deck_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(AppError::Security(
            "Rejected unsafe deck ID (path traversal protection)".into(),
        ));
    }
    Ok(())
}

pub fn slides_vault_root(vault_root: &Path) -> PathBuf {
    vault_root.join("vault").join("slides")
}

pub fn deck_dir_safe(vault_root: &Path, deck_id: &str) -> Result<PathBuf, AppError> {
    validate_deck_id(deck_id)?;
    let root = slides_vault_root(vault_root);
    std::fs::create_dir_all(&root)?;
    let candidate = root.join(deck_id);
    if !candidate.starts_with(&root) {
        return Err(AppError::Security("Deck path escapes slides vault".into()));
    }
    Ok(candidate)
}

pub fn validate_zip_magic(bytes: &[u8]) -> Result<(), AppError> {
    if bytes.len() < 4 {
        return Err(AppError::Validation(
            "Invalid .deckcraft archive: file too small".into(),
        ));
    }
    let is_zip = (bytes[0] == b'P' && bytes[1] == b'K' && bytes[2] == 0x03 && bytes[3] == 0x04)
        || (bytes[0] == b'P' && bytes[1] == b'K' && bytes[2] == 0x05 && bytes[3] == 0x06);
    if !is_zip {
        return Err(AppError::Validation(
            "Invalid .deckcraft archive: missing ZIP magic header (PK)".into(),
        ));
    }
    Ok(())
}

pub fn reject_image_save_extension(path: &str) -> Result<(), AppError> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".gif")
        || lower.ends_with(".webp")
    {
        return Err(AppError::Validation(
            "Image extensions (.png/.jpg/.gif) are not valid for deck save — use Export instead"
                .into(),
        ));
    }
    Ok(())
}

/// Atomic write via sibling `.deckcraft.<pid>.<n>.saving` temp file + fsync + rename.
pub fn atomic_write_file(dest: &Path, bytes: &[u8]) -> Result<(), AppError> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let file_name = dest
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("deck.deckcraft");
    let tmp_path = dest.with_file_name(format!(".{file_name}.{pid}.{seq}.saving"));
    {
        let mut f = std::fs::File::create(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp_path, dest)?;
    Ok(())
}

/// Locates the `deckcraft-cli` binary (bundled sidecar, workspace target, or PATH).
pub fn resolve_deckcraft_cli() -> Option<PathBuf> {
    let triple_names: &[&str] = if cfg!(target_os = "macos") && cfg!(target_arch = "aarch64") {
        &["deckcraft-cli-aarch64-apple-darwin", "deckcraft-cli"]
    } else if cfg!(target_os = "macos") && cfg!(target_arch = "x86_64") {
        &["deckcraft-cli-x86_64-apple-darwin", "deckcraft-cli"]
    } else if cfg!(target_os = "windows") {
        &["deckcraft-cli-x86_64-pc-windows-msvc.exe", "deckcraft-cli.exe"]
    } else {
        &["deckcraft-cli-x86_64-unknown-linux-gnu", "deckcraft-cli"]
    };

    // 1. Next to current executable (packaged app sidecar)
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in triple_names {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }

    // 1b. User-writable companion bin dir (1-click Setup / Settings download)
    if let Some(p) = crate::engines::companion_installer::find_in_companion_bin_dir("deckcraft-cli") {
        return Some(p);
    }

    // 2. Dev workspace candidates
    let mut candidates = Vec::new();
    for base in [
        PathBuf::from("."),
        PathBuf::from(".."),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".."),
    ] {
        for name in triple_names {
            candidates.push(base.join("src-tauri").join("binaries").join(name));
            candidates.push(base.join("binaries").join(name));
        }
        candidates.push(
            base.join("vendor")
                .join("deckcraft")
                .join("target")
                .join("release")
                .join(if cfg!(target_os = "windows") {
                    "deckcraft-cli.exe"
                } else {
                    "deckcraft-cli"
                }),
        );
    }
    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }

    // 3. System PATH fallback
    let probe = if cfg!(target_os = "windows") {
        Command::new("where").arg("deckcraft-cli").output()
    } else {
        Command::new("which").arg("deckcraft-cli").output()
    };
    if let Ok(out) = probe {
        if out.status.success() {
            let line = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !line.is_empty() {
                let p = PathBuf::from(line);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn run_cli(args: &[String]) -> Result<String, AppError> {
    let bin = resolve_deckcraft_cli().ok_or_else(|| {
        AppError::ExternalTool(
            "Slide engine CLI (deckcraft-cli) is not built or installed yet.".into(),
        )
    })?;
    let out = Command::new(&bin)
        .args(args)
        .output()
        .map_err(|e| AppError::ExternalTool(format!("Failed to launch slide engine CLI: {e}")))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(AppError::ExternalTool(format!(
            "Slide engine command failed: {msg}"
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

pub fn get_engine_status(vault_root: &Path) -> SlideEngineStatus {
    let slides_root = slides_vault_root(vault_root);
    let _ = std::fs::create_dir_all(&slides_root);
    let cli = resolve_deckcraft_cli();
    let (version, command_count) = if cli.is_some() {
        let ver = run_cli(&["version".into()])
            .ok()
            .map(|s| s.trim().to_string());
        let cnt = run_cli(&["commands".into()])
            .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
            .unwrap_or(0);
        (ver, cnt)
    } else {
        (None, 0)
    };
    let root_str = slides_root.to_string_lossy().to_string();
    SlideEngineStatus {
        available: cli.is_some(),
        cli_path: cli.map(|p| p.to_string_lossy().to_string()),
        version,
        command_count,
        web_host_available: false,
        mcp_read_root: root_str.clone(),
        mcp_write_root: root_str,
    }
}

/// Formats a `(command_id, params)` entry for `deckcraft-cli --cmd-file`.
fn format_cmd_line(entry: &Value) -> Result<String, AppError> {
    if let Some(s) = entry.as_str() {
        return Ok(s.to_string());
    }
    let id = entry
        .get("command")
        .or_else(|| entry.get("cmd"))
        .or_else(|| entry.get("id"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            AppError::Validation("Command entry must contain string field `command` or `id`".into())
        })?;
    let params = entry
        .get("params")
        .or_else(|| entry.get("args"))
        .cloned()
        .unwrap_or_else(|| json!({}));
    if params == json!({}) || params.is_null() {
        Ok(id.to_string())
    } else {
        Ok(format!("{id}={}", serde_json::to_string(&params)?))
    }
}

pub fn run_cli_commands(
    deck_in: Option<&Path>,
    cmds: &[Value],
    save_out: Option<&Path>,
    export_out: Option<&Path>,
    export_params: Option<&Value>,
    print: bool,
) -> Result<String, AppError> {
    if let Some(save) = save_out {
        reject_image_save_extension(&save.to_string_lossy())?;
    }

    let mut args: Vec<String> = vec!["run".into()];
    if let Some(inp) = deck_in {
        args.push("--in".into());
        args.push(inp.to_string_lossy().to_string());
    }

    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_cmd_file = if !cmds.is_empty() {
        let p = std::env::temp_dir().join(format!(
            "mcraft_slide_cmds_{}_{}.txt",
            std::process::id(),
            seq
        ));
        let mut lines = Vec::with_capacity(cmds.len());
        for c in cmds {
            lines.push(format_cmd_line(c)?);
        }
        std::fs::write(&p, lines.join("\n"))?;
        args.push("--cmd-file".into());
        args.push(p.to_string_lossy().to_string());
        Some(p)
    } else {
        None
    };

    if let Some(save) = save_out {
        if let Some(parent) = save.parent() {
            std::fs::create_dir_all(parent)?;
        }
        args.push("--save".into());
        args.push(save.to_string_lossy().to_string());
    }
    if let Some(exp) = export_out {
        if let Some(parent) = exp.parent() {
            std::fs::create_dir_all(parent)?;
        }
        args.push("--export".into());
        args.push(exp.to_string_lossy().to_string());
        if let Some(ep) = export_params {
            args.push("--export-params".into());
            args.push(serde_json::to_string(ep)?);
        }
    }
    if print {
        args.push("--print".into());
    }

    let res = run_cli(&args);
    if let Some(p) = tmp_cmd_file {
        let _ = std::fs::remove_file(p);
    }
    res
}

pub fn inspect_deck_info(deck_path: &Path) -> Result<Value, AppError> {
    let raw = run_cli(&["info".into(), deck_path.to_string_lossy().to_string()])?;
    let val: Value = serde_json::from_str(&raw)?;
    Ok(val)
}

/// Read-only inspection of a single slide's objects (ids, boxes, kinds, text, fills, etc.)
/// via `deckcraft-cli run ... --cmd slide.inspect=... --print` (never writes the deck file).
pub fn inspect_slide_shapes(deck_path: &Path, slide_index: u32) -> Result<Value, AppError> {
    let cmd = json!({
        "command": "slide.inspect",
        "params": { "index": slide_index }
    });
    let stdout = run_cli_commands(Some(deck_path), &[cmd], None, None, None, true)?;
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("slide.inspect → ") {
            let val: Value = serde_json::from_str(rest.trim())?;
            return Ok(val);
        }
        if let Some(idx) = line.find("slide.inspect") {
            if let Some(brace) = line[idx..].find('{') {
                if let Ok(val) = serde_json::from_str::<Value>(&line[idx + brace..]) {
                    return Ok(val);
                }
            }
        }
    }
    Ok(json!({ "shapes": [], "index": slide_index }))
}

pub fn extract_fts_text(info_json: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(slides) = info_json.get("slides").and_then(|v| v.as_array()) {
        for s in slides {
            if let Some(t) = s.get("title").and_then(|v| v.as_str()) {
                if !t.trim().is_empty() {
                    parts.push(t.trim().to_string());
                }
            }
            if let Some(n) = s.get("notes").and_then(|v| v.as_str()) {
                if !n.trim().is_empty() {
                    parts.push(n.trim().to_string());
                }
            }
            if let Some(txt) = s.get("text").and_then(|v| v.as_str()) {
                if !txt.trim().is_empty() {
                    parts.push(txt.trim().to_string());
                }
            }
        }
    }
    parts.join("\n")
}

pub fn extract_slide_count(info_json: &Value) -> u32 {
    info_json
        .get("slides")
        .and_then(|v| v.as_array())
        .map(|a| a.len() as u32)
        .unwrap_or(1)
        .max(1)
}

pub fn extract_sections(info_json: &Value) -> Vec<String> {
    info_json
        .get("sections")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    item.get("name")
                        .or_else(|| item.get("title"))
                        .and_then(|v| v.as_str())
                        .or_else(|| item.as_str())
                        .map(|s| s.to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn render_slide_pngs(
    deck_path: &Path,
    out_target: &Path,
    slide_index: Option<u32>,
    scale: Option<f32>,
    transparent: bool,
) -> Result<Vec<PathBuf>, AppError> {
    let mut args = vec!["render".into(), deck_path.to_string_lossy().to_string()];
    if let Some(idx) = slide_index {
        args.push("--slide".into());
        args.push(idx.to_string());
    } else {
        args.push("--all".into());
        std::fs::create_dir_all(out_target)?;
    }
    if let Some(sc) = scale {
        args.push("--scale".into());
        args.push(format!("{:.2}", sc.clamp(0.25, 6.0)));
    }
    if transparent {
        args.push("--transparent".into());
    }
    args.push(out_target.to_string_lossy().to_string());
    let stdout = run_cli(&args)?;

    let mut files = Vec::new();
    if slide_index.is_some() {
        if out_target.exists() {
            files.push(out_target.to_path_buf());
        }
    } else if let Ok(entries) = std::fs::read_dir(out_target) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("png") {
                files.push(p);
            }
        }
        files.sort();
    }
    if files.is_empty() && !stdout.trim().is_empty() {
        if let Some(first) = stdout.lines().next() {
            let path_part = first.split_whitespace().next().unwrap_or("");
            if !path_part.is_empty() {
                files.push(PathBuf::from(path_part));
            }
        }
    }
    Ok(files)
}

pub fn render_transition_frames(
    deck_path: &Path,
    out_file: &Path,
    slide_index: u32,
    timestamps: &[f32],
) -> Result<Vec<PathBuf>, AppError> {
    if let Some(parent) = out_file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let ts_str = if timestamps.is_empty() {
        "0.25,0.5,0.75".to_string()
    } else {
        timestamps
            .iter()
            .map(|t| format!("{:.3}", t.clamp(0.0, 1.0)))
            .collect::<Vec<_>>()
            .join(",")
    };
    let args = vec![
        "render-transition".into(),
        deck_path.to_string_lossy().to_string(),
        "--slide".into(),
        slide_index.to_string(),
        "--t".into(),
        ts_str,
        out_file.to_string_lossy().to_string(),
    ];
    let out = run_cli(&args)?;
    let mut paths = Vec::new();
    for line in out.lines() {
        if let Some(first) = line.split_whitespace().next() {
            let p = PathBuf::from(first);
            if p.exists() {
                paths.push(p);
            }
        }
    }
    Ok(paths)
}

pub fn convert_deck(in_path: &Path, out_path: &Path) -> Result<(), AppError> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    run_cli(&[
        "convert".into(),
        in_path.to_string_lossy().to_string(),
        out_path.to_string_lossy().to_string(),
    ])?;
    Ok(())
}

pub fn list_commands(filter: Option<&str>) -> Result<Value, AppError> {
    let mut args = vec!["commands".into()];
    if let Some(f) = filter {
        if !f.trim().is_empty() {
            args.push(f.trim().to_string());
        }
    }
    let raw = run_cli(&args)?;
    let mut items = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (id, rest) = trimmed.split_once(" — ").unwrap_or((trimmed, ""));
        let (label, params) = rest.split_once(": ").unwrap_or((rest, ""));
        items.push(json!({
            "id": id.trim(),
            "label": label.trim(),
            "params": params.trim(),
        }));
    }
    Ok(json!({
        "count": items.len(),
        "commands": items,
    }))
}

pub fn parse_slide_range_indices(range_str: &str, max_slides: u32) -> Vec<u32> {
    let mut out = Vec::new();
    for part in range_str.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if let Some((a_s, b_s)) = p.split_once('-') {
            if let (Ok(a), Ok(b)) = (a_s.trim().parse::<u32>(), b_s.trim().parse::<u32>()) {
                let lo = a.max(1).min(b);
                let hi = b.max(a).min(max_slides.max(1));
                for n in lo..=hi {
                    if !out.contains(&(n - 1)) {
                        out.push(n - 1);
                    }
                }
            }
        } else if let Ok(n) = p.parse::<u32>() {
            if n >= 1 && n <= max_slides.max(1) && !out.contains(&(n - 1)) {
                out.push(n - 1);
            }
        }
    }
    out
}

pub fn build_export_params(req: &SlideExportRequest, max_slides: u32) -> Value {
    let mut map = serde_json::Map::new();
    let fmt = req.format.to_ascii_lowercase();
    if fmt == "pdf" {
        if let Some(layout) = &req.pdf_layout {
            map.insert("layout".into(), json!(layout));
        }
        if let Some(n) = req.handouts_per_page {
            map.insert("slidesPerPage".into(), json!(n));
        }
        if let Some(paper) = &req.paper_size {
            map.insert("paper".into(), json!(paper.to_ascii_lowercase()));
        }
        if let Some(orient) = &req.orientation {
            map.insert("orientation".into(), json!(orient.to_ascii_lowercase()));
        }
        map.insert("includeHidden".into(), json!(req.include_hidden));
    } else if fmt == "gif" {
        if let Some(w) = req.gif_width {
            map.insert("width".into(), json!(w.clamp(16, 3840)));
        }
        if let Some(sps) = req.gif_seconds_per_slide {
            map.insert("secondsPerSlide".into(), json!(sps.clamp(0.1, 600.0)));
        }
        if let Some(lp) = req.gif_loop {
            map.insert("loop".into(), json!(lp));
        }
    } else if fmt == "png" || fmt == "jpeg" || fmt == "jpg" {
        if let Some(sc) = req.scale {
            map.insert("scale".into(), json!(sc.clamp(0.25, 6.0)));
        }
        if req.transparent_background {
            map.insert("transparent".into(), json!(true));
        }
    }
    if let Some(range) = &req.slide_range {
        let indices = parse_slide_range_indices(range, max_slides);
        if !indices.is_empty() {
            map.insert("slides".into(), json!(indices));
        }
    }
    Value::Object(map)
}

// ============================================================================
// Starter Decks & MCraft Classroom Deck Command Builders
// ============================================================================

/// Maps UI starter template IDs to DeckCraft's exact `file.templates` display names.
fn map_builtin_template_name(tpl_id: &str) -> Option<&'static str> {
    match tpl_id {
        "briefing" => Some("Briefing"),
        "lesson" => Some("Lesson"),
        "pitch" => Some("Pitch"),
        "field_notes" | "field notes" => Some("Field Notes"),
        "quarterly" => Some("Quarterly"),
        "evening_talk" | "evening talk" => Some("Evening Talk"),
        _ => None,
    }
}

pub fn build_starter_commands(
    title: &str,
    template: Option<&str>,
    theme_id: Option<&str>,
) -> Vec<Value> {
    let theme_name = map_theme_name(theme_id);
    let tpl = template.unwrap_or("blank").trim().to_ascii_lowercase();

    // Built-in upstream starter decks via `file.new { template }` (must NOT also pass `theme` in `file.new`).
    if let Some(builtin_name) = map_builtin_template_name(&tpl) {
        return vec![
            json!({
                "command": "file.new",
                "params": { "template": builtin_name }
            }),
            json!({
                "command": "design.theme",
                "params": { "name": theme_name }
            }),
            json!({
                "command": "slide.go",
                "params": { "index": 0 }
            }),
        ];
    }

    let mut cmds = vec![json!({
        "command": "design.theme",
        "params": { "name": theme_name }
    })];

    match tpl.as_str() {
        "ncert_lesson" => {
            cmds.push(json!({"command": "insert.textBox", "params": {"rect": [64, 150, 832, 110], "text": title}}));
            cmds.push(json!({"command": "format.size", "params": {"size": 40}}));
            cmds.push(json!({"command": "format.bold", "params": {"on": true}}));
            cmds.push(json!({"command": "insert.textBox", "params": {"rect": [64, 280, 760, 60], "text": "NCERT Classroom Lesson • NEP 2020 Competency-Based Deck"}}));
            cmds.push(json!({"command": "slide.notes", "params": {"index": 0, "text": "Greet class, state learning objectives, and connect prior knowledge from previous chapter."}}));
            cmds.push(json!({"command": "slide.new", "params": {"layout": "titleAndContent", "title": "Learning Objectives", "body": "• Understand core concepts and definitions\n• Solve textbook examples step-by-step\n• Connect theory to real-life Indian contexts\n• Check mastery with exit-ticket questions"}}));
            cmds.push(json!({"command": "slide.new", "params": {"layout": "twoContent", "title": "Key Concepts & Worked Example", "body": "• Define key terms with units\n• Highlight common board-exam pitfalls"}}));
            cmds.push(json!({"command": "slide.new", "params": {"layout": "titleAndContent", "title": "Class Activity & Think-Pair-Share", "body": "• Work in pairs for 5 minutes\n• Compare answers with neighboring bench\n• Share one takeaway with the class"}}));
            cmds.push(json!({"command": "slide.new", "params": {"layout": "titleAndContent", "title": "Recap & Homework", "body": "• Summarize 3 key takeaways\n• Practice NCERT Exercise Questions\n• Prepare one doubt for tomorrow"}}));
            cmds.push(json!({"command": "slide.go", "params": {"index": 0}}));
        }
        "science_lab" => {
            cmds.push(json!({"command": "insert.textBox", "params": {"rect": [64, 160, 832, 100], "text": title}}));
            cmds.push(json!({"command": "format.size", "params": {"size": 38}}));
            cmds.push(json!({"command": "insert.textBox", "params": {"rect": [64, 280, 760, 50], "text": "Science Laboratory Practical • Aim, Apparatus, Procedure & Observations"}}));
            cmds.push(json!({"command": "slide.new", "params": {"layout": "titleAndContent", "title": "Aim & Apparatus", "body": "• Aim: State the experimental goal clearly\n• Apparatus: List instruments with least count\n• Safety precautions before starting"}}));
            cmds.push(json!({"command": "slide.new", "params": {"layout": "titleAndContent", "title": "Procedure", "body": "1. Set up apparatus on a level table\n2. Record zero error if applicable\n3. Take at least 3 consistent trials\n4. Note ambient conditions"}}));
            cmds.push(json!({"command": "slide.new", "params": {"layout": "titleAndContent", "title": "Observation Table & Calculations", "body": "• Tabulate readings with SI units\n• Compute mean value and percentage error\n• Plot graph neatly with labeled axes"}}));
            cmds.push(json!({"command": "slide.new", "params": {"layout": "titleAndContent", "title": "Result, Precautions & Viva", "body": "• Final result with proper unit\n• 3 key precautions observed\n• Viva-voce check questions"}}));
            cmds.push(json!({"command": "slide.go", "params": {"index": 0}}));
        }
        "board_revision" => {
            cmds.push(json!({"command": "insert.textBox", "params": {"rect": [64, 155, 832, 100], "text": title}}));
            cmds.push(json!({"command": "format.size", "params": {"size": 38}}));
            cmds.push(json!({"command": "insert.textBox", "params": {"rect": [64, 275, 760, 50], "text": "CBSE / State Board Exam Rapid Revision Deck"}}));
            cmds.push(json!({"command": "slide.new", "params": {"layout": "titleAndContent", "title": "Weightage & Blueprint", "body": "• MCQs & Assertion-Reasoning: 20%\n• Competency / Case-Based: 30%\n• Short & Long Answer: 50%"}}));
            cmds.push(json!({"command": "slide.new", "params": {"layout": "titleAndContent", "title": "Formula / Concept Cheat Sheet", "body": "• Core laws, dates, and definitions\n• Must-remember diagrams & labeling"}}));
            cmds.push(json!({"command": "slide.new", "params": {"layout": "titleAndContent", "title": "High-Frequency Board Questions", "body": "• Practice 3 previous-year questions\n• Focus on step-wise marking keywords"}}));
            cmds.push(json!({"command": "slide.go", "params": {"index": 0}}));
        }
        _ => {
            cmds.push(json!({"command": "insert.textBox", "params": {"rect": [64, 180, 832, 100], "text": title}}));
            cmds.push(json!({"command": "format.size", "params": {"size": 40}}));
            cmds.push(json!({"command": "format.bold", "params": {"on": true}}));
            cmds.push(json!({"command": "insert.textBox", "params": {"rect": [64, 295, 760, 50], "text": "Created with MCraft Slide Studio"}}));
        }
    }
    cmds
}

pub fn build_study_plan_commands(plan: &StudyPlanPayload, theme_id: Option<&str>) -> Vec<Value> {
    let theme_name = map_theme_name(theme_id);
    let mut cmds = vec![
        json!({"command": "design.theme", "params": {"name": theme_name}}),
        json!({"command": "insert.textBox", "params": {"rect": [64, 150, 832, 110], "text": plan.title}}),
        json!({"command": "format.size", "params": {"size": 38}}),
        json!({"command": "format.bold", "params": {"on": true}}),
        json!({"command": "insert.textBox", "params": {"rect": [64, 275, 780, 60], "text": format!("{} • {} • Term: {} to {}", plan.board_code, plan.subject_code, plan.term_start, plan.term_end)}}),
        json!({"command": "slide.notes", "params": {"index": 0, "text": format!("Generated from MCraft Study Plan ({}). Language: {}", plan.status, plan.language_code)}}),
    ];

    if plan.weekly_blocks.is_empty() {
        let snippet: String = plan.plain_text.chars().take(600).collect();
        cmds.push(json!({
            "command": "slide.new",
            "params": {
                "layout": "titleAndContent",
                "title": "Lesson Overview",
                "body": if snippet.trim().is_empty() { "Add weekly pacing blocks in Study Plan to populate structured slides." } else { &snippet }
            }
        }));
    } else {
        for (idx, wb) in plan.weekly_blocks.iter().enumerate() {
            let mut body = Vec::new();
            if !wb.learning_outcomes.trim().is_empty() {
                body.push(format!("• Learning Outcomes: {}", wb.learning_outcomes.trim()));
            }
            if !wb.classroom_activities.trim().is_empty() {
                body.push(format!("• Classroom Activities: {}", wb.classroom_activities.trim()));
            }
            if !wb.assessment_checkpoint.trim().is_empty() {
                body.push(format!("• Checkpoint: {}", wb.assessment_checkpoint.trim()));
            }
            if !wb.ncert_chapter_ids.is_empty() {
                body.push(format!("• NCERT Refs: {}", wb.ncert_chapter_ids.join(", ")));
            }
            cmds.push(json!({
                "command": "slide.new",
                "params": {
                    "layout": "titleAndContent",
                    "title": format!("Week {}: {}", wb.week_number, wb.title),
                    "body": body.join("\n")
                }
            }));
            if !wb.homework.trim().is_empty() {
                cmds.push(json!({
                    "command": "slide.notes",
                    "params": {
                        "index": idx + 1,
                        "text": format!("Homework: {}\nCompletion: {}%", wb.homework.trim(), wb.completion_pct)
                    }
                }));
            }
        }
    }
    cmds
}

pub fn build_ncert_chapter_commands(
    book: &NcertBookPayload,
    chapter: Option<&NcertChapter>,
    chapter_id: &str,
    theme_id: Option<&str>,
) -> Vec<Value> {
    let theme_name = map_theme_name(theme_id);
    let ch_title = chapter
        .map(|c| format!("Chapter {}: {}", c.number, c.title))
        .unwrap_or_else(|| format!("Chapter {}", chapter_id));

    let mut cmds = vec![
        json!({"command": "design.theme", "params": {"name": theme_name}}),
        json!({"command": "insert.textBox", "params": {"rect": [64, 150, 832, 110], "text": book.book_title}}),
        json!({"command": "format.size", "params": {"size": 36}}),
        json!({"command": "format.bold", "params": {"on": true}}),
        json!({"command": "insert.textBox", "params": {"rect": [64, 275, 780, 60], "text": format!("{} • Class {}", ch_title, book.grade_level)}}),
    ];

    let highlights: Vec<_> = book
        .highlights
        .iter()
        .filter(|h| h.chapter_id == chapter_id)
        .collect();
    let notes: Vec<_> = book
        .annotations
        .iter()
        .filter(|a| a.chapter_id == chapter_id)
        .collect();

    if !highlights.is_empty() {
        for chunk in highlights.chunks(5) {
            let body = chunk
                .iter()
                .map(|h| format!("• [p.{}] {}", h.page, h.text.trim()))
                .collect::<Vec<_>>()
                .join("\n");
            cmds.push(json!({
                "command": "slide.new",
                "params": {
                    "layout": "titleAndContent",
                    "title": format!("{} — Key Highlights", ch_title),
                    "body": body
                }
            }));
        }
    }

    if !notes.is_empty() {
        for chunk in notes.chunks(5) {
            let body = chunk
                .iter()
                .map(|n| format!("• [p.{}] {}", n.page, n.note_text.trim()))
                .collect::<Vec<_>>()
                .join("\n");
            cmds.push(json!({
                "command": "slide.new",
                "params": {
                    "layout": "titleAndContent",
                    "title": format!("{} — Teacher Notes", ch_title),
                    "body": body
                }
            }));
        }
    }

    if highlights.is_empty() && notes.is_empty() {
        cmds.push(json!({
            "command": "slide.new",
            "params": {
                "layout": "titleAndContent",
                "title": ch_title,
                "body": "• Core textbook concepts & definitions\n• Key diagrams and examples\n• Highlight passages or pin notes in NCERT Hub to auto-populate revision slides"
            }
        }));
    }
    cmds
}

pub fn build_quiz_commands(
    questions: &[(String, QuestionPayload)],
    title: &str,
    theme_id: Option<&str>,
) -> Vec<Value> {
    let theme_name = map_theme_name(theme_id);
    let mut cmds = vec![
        json!({"command": "design.theme", "params": {"name": theme_name}}),
        json!({"command": "insert.textBox", "params": {"rect": [64, 160, 832, 100], "text": title}}),
        json!({"command": "format.size", "params": {"size": 38}}),
        json!({"command": "format.bold", "params": {"on": true}}),
        json!({"command": "insert.textBox", "params": {"rect": [64, 280, 760, 50], "text": format!("Interactive Classroom Quiz • {} Question(s) • Click to reveal answers", questions.len())}}),
    ];

    for (idx, (_id, q)) in questions.iter().enumerate() {
        let mut q_lines = vec![q.stem.clone()];
        if !q.options.is_empty() {
            q_lines.push(String::new());
            for (oi, opt) in q.options.iter().enumerate() {
                let letter = (b'A' + (oi as u8).min(25)) as char;
                q_lines.push(format!("{letter}) {opt}"));
            }
        }
        cmds.push(json!({
            "command": "slide.new",
            "params": {
                "layout": "titleOnly",
                "title": format!("Q{} ({} • {} marks)", idx + 1, q.difficulty, q.marks)
            }
        }));
        cmds.push(json!({
            "command": "insert.textBox",
            "params": {
                "rect": [64, 120, 832, 260],
                "text": q_lines.join("\n")
            }
        }));
        let answer_text = if !q.answer_key.trim().is_empty() {
            format!("Answer: {}", q.answer_key.trim())
        } else if !q.rubric_keywords.is_empty() {
            format!("Key Rubric Points: {}", q.rubric_keywords.join(", "))
        } else {
            "Discuss solution with class".into()
        };
        cmds.push(json!({
            "command": "shape.insert",
            "params": {
                "preset": "roundRect",
                "rect": [64, 410, 832, 74],
                "text": answer_text
            }
        }));
        // Click-triggered Entrance: Fade reveal for interactive classroom quiz delivery
        cmds.push(json!({
            "command": "animation.add",
            "params": {
                "effect": "fade",
                "class": "entrance",
                "start": "onClick",
                "duration": 500
            }
        }));
        cmds.push(json!({
            "command": "slide.notes",
            "params": {
                "index": idx + 1,
                "text": format!("Bloom's Level: {} | Type: {} | Answer Key: {}", q.blooms_level, q.question_type, q.answer_key)
            }
        }));
    }
    cmds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_deck_id_rejects_traversal() {
        assert!(validate_deck_id("deck_10_sci_01").is_ok());
        assert!(validate_deck_id("../secret").is_err());
        assert!(validate_deck_id("a/b").is_err());
        assert!(validate_deck_id("a\\b").is_err());
        assert!(validate_deck_id("").is_err());
    }

    #[test]
    fn test_zip_magic_and_image_ext_guards() {
        assert!(validate_zip_magic(&[b'P', b'K', 0x03, 0x04, 0x00]).is_ok());
        assert!(validate_zip_magic(b"not a zip").is_err());
        assert!(reject_image_save_extension("/tmp/foo.deckcraft").is_ok());
        assert!(reject_image_save_extension("/tmp/foo.png").is_err());
        assert!(reject_image_save_extension("/tmp/foo.JPG").is_err());
    }

    #[test]
    fn test_slide_range_parsing_and_fts_extraction() {
        assert_eq!(parse_slide_range_indices("1-3, 5", 6), vec![0, 1, 2, 4]);
        let info = json!({
            "slides": [
                {"title": "Photosynthesis", "notes": "Discuss chlorophyll"},
                {"title": "Light Reaction", "text": "ATP & NADPH"}
            ],
            "sections": [{"name": "Unit 1"}]
        });
        let fts = extract_fts_text(&info);
        assert!(fts.contains("Photosynthesis"));
        assert!(fts.contains("chlorophyll"));
        assert_eq!(extract_slide_count(&info), 2);
        assert_eq!(extract_sections(&info), vec!["Unit 1".to_string()]);
    }

    #[test]
    fn test_all_starter_templates_build_valid_cli_decks() {
        let Some(_) = resolve_deckcraft_cli() else {
            return;
        };
        let templates = [
            "blank",
            "ncert_lesson",
            "science_lab",
            "board_revision",
            "briefing",
            "lesson",
            "pitch",
            "field_notes",
            "quarterly",
            "evening_talk",
        ];
        for tpl in templates {
            let cmds = build_starter_commands("Test Deck", Some(tpl), Some("harbor"));
            let out = std::env::temp_dir().join(format!(
                "mcraft_starter_test_{}_{}.deckcraft",
                tpl,
                std::process::id()
            ));
            let res = run_cli_commands(None, &cmds, Some(&out), None, None, false);
            assert!(res.is_ok(), "Template `{tpl}` failed: {:?}", res.err());
            let meta = std::fs::metadata(&out).expect("deck file missing");
            assert!(meta.len() > 0, "Template `{tpl}` produced empty file");
            let _ = std::fs::remove_file(&out);
        }
    }
}
