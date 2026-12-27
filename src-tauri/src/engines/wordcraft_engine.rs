use crate::domain::ncert::{NcertBookPayload, NcertChapter};
use crate::domain::study_plan::StudyPlanPayload;
use crate::error::AppError;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn validate_note_id(note_id: &str) -> Result<(), AppError> {
    if note_id.is_empty() || note_id.len() > 120 {
        return Err(AppError::Validation("Invalid note ID length".into()));
    }
    if note_id.contains("..")
        || note_id.contains('/')
        || note_id.contains('\\')
        || note_id.contains('\0')
        || !note_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(AppError::Security(
            "Rejected unsafe note ID (path traversal protection)".into(),
        ));
    }
    Ok(())
}

pub fn notes_vault_root(vault_root: &Path) -> PathBuf {
    vault_root.join("vault").join("notes")
}

pub fn note_dir_safe(vault_root: &Path, note_id: &str) -> Result<PathBuf, AppError> {
    validate_note_id(note_id)?;
    let root = notes_vault_root(vault_root);
    std::fs::create_dir_all(&root)?;
    let candidate = root.join(note_id);
    if !candidate.starts_with(&root) {
        return Err(AppError::Security("Note path escapes notes vault".into()));
    }
    Ok(candidate)
}

pub fn validate_docx_zip_magic(bytes: &[u8]) -> Result<(), AppError> {
    if bytes.len() < 4 {
        return Err(AppError::Validation("Invalid .docx file: too small".into()));
    }
    let ok = (bytes[0] == b'P' && bytes[1] == b'K' && bytes[2] == 0x03 && bytes[3] == 0x04)
        || (bytes[0] == b'P' && bytes[1] == b'K' && bytes[2] == 0x05 && bytes[3] == 0x06);
    if !ok {
        return Err(AppError::Validation(
            "Invalid .docx file: missing ZIP header (PK)".into(),
        ));
    }
    Ok(())
}

pub fn atomic_write_file(dest: &Path, bytes: &[u8]) -> Result<(), AppError> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = dest.with_file_name(format!(
        ".{}.{}.{}.saving",
        dest.file_name().and_then(|s| s.to_str()).unwrap_or("note"),
        std::process::id(),
        seq
    ));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, dest)?;
    Ok(())
}

pub fn resolve_wordcraft_cli() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(target_os = "macos") && cfg!(target_arch = "aarch64") {
        &["wordcraft-cli-aarch64-apple-darwin", "wordcraft-cli"]
    } else if cfg!(target_os = "macos") && cfg!(target_arch = "x86_64") {
        &["wordcraft-cli-x86_64-apple-darwin", "wordcraft-cli"]
    } else if cfg!(target_os = "windows") {
        &["wordcraft-cli-x86_64-pc-windows-msvc.exe", "wordcraft-cli.exe"]
    } else {
        &["wordcraft-cli-x86_64-unknown-linux-gnu", "wordcraft-cli"]
    };

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for n in names {
                let p = dir.join(n);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }

    if let Some(p) = crate::engines::companion_installer::find_in_companion_bin_dir("wordcraft-cli") {
        return Some(p);
    }

    for base in [
        PathBuf::from("."),
        PathBuf::from(".."),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".."),
    ] {
        for n in names {
            let p1 = base.join("src-tauri").join("binaries").join(n);
            if p1.is_file() {
                return Some(p1);
            }
            let p2 = base.join("binaries").join(n);
            if p2.is_file() {
                return Some(p2);
            }
        }
        let p3 = base
            .join("vendor")
            .join("wordcraft")
            .join("target")
            .join("release")
            .join(if cfg!(target_os = "windows") {
                "wordcraft-cli.exe"
            } else {
                "wordcraft-cli"
            });
        if p3.is_file() {
            return Some(p3);
        }
    }

    let probe = if cfg!(target_os = "windows") {
        Command::new("where").arg("wordcraft-cli").output()
    } else {
        Command::new("which").arg("wordcraft-cli").output()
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

pub fn check_web_host_available() -> bool {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    [
        manifest_dir
            .join("..")
            .join("public")
            .join("notes-engine")
            .join("index.html"),
        manifest_dir
            .join("..")
            .join("dist")
            .join("notes-engine")
            .join("index.html"),
    ]
    .iter()
    .any(|p| p.is_file())
}

pub fn run_cli(args: &[String]) -> Result<String, AppError> {
    let bin = resolve_wordcraft_cli().ok_or_else(|| {
        AppError::ExternalTool(
            "Prepare Notes engine CLI (wordcraft-cli) is not built or staged yet.".into(),
        )
    })?;
    let out = Command::new(&bin)
        .args(args)
        .output()
        .map_err(|e| AppError::ExternalTool(format!("Failed to launch wordcraft-cli: {e}")))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let msg = if !stderr.is_empty() { stderr } else { stdout };
        return Err(AppError::ExternalTool(format!(
            "Notes engine command failed: {msg}"
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

pub fn get_version_and_command_count() -> (Option<String>, usize) {
    if resolve_wordcraft_cli().is_none() {
        return (None, 0);
    }
    let ver = run_cli(&["--version".into()])
        .ok()
        .map(|s| s.trim().to_string());
    let cnt = run_cli(&["commands".into(), "--json".into()])
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_array().map(|a| a.len()))
        .unwrap_or(0);
    (ver, cnt)
}

pub fn run_script(
    doc_in: Option<&Path>,
    template: Option<&str>,
    commands: &[Value],
    saves: &[&Path],
    author: Option<&str>,
) -> Result<String, AppError> {
    let mut script = serde_json::Map::new();
    if let Some(inp) = doc_in {
        script.insert(
            "file".into(),
            json!(inp.to_string_lossy().to_string()),
        );
    } else if let Some(tpl) = template {
        let valid = match tpl.to_ascii_lowercase().as_str() {
            "sample" => "sample",
            "letter" => "letter",
            "resume" => "resume",
            "report" => "report",
            _ => "blank",
        };
        script.insert("template".into(), json!(valid));
    } else {
        script.insert("template".into(), json!("blank"));
    }

    let normalized_cmds: Vec<Value> = commands
        .iter()
        .map(|c| {
            if c.is_string() {
                c.clone()
            } else {
                let id = c
                    .get("command")
                    .or_else(|| c.get("cmd"))
                    .or_else(|| c.get("id"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("text.insert");
                let params = c
                    .get("params")
                    .or_else(|| c.get("args"))
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                json!({ "command": id, "params": params })
            }
        })
        .collect();
    script.insert("commands".into(), Value::Array(normalized_cmds));

    if !saves.is_empty() {
        for p in saves {
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent)?;
            }
        }
        script.insert(
            "save".into(),
            Value::Array(
                saves
                    .iter()
                    .map(|p| json!(p.to_string_lossy().to_string()))
                    .collect(),
            ),
        );
    }

    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_script = std::env::temp_dir().join(format!(
        "mcraft_wc_script_{}_{}.json",
        std::process::id(),
        seq
    ));
    std::fs::write(&tmp_script, serde_json::to_vec(&Value::Object(script))?)?;

    let mut args = vec![
        "run".into(),
        "--script".into(),
        tmp_script.to_string_lossy().to_string(),
        "--print".into(),
    ];
    if let Some(a) = author {
        if !a.trim().is_empty() {
            args.push("--author".into());
            args.push(a.trim().to_string());
        }
    }
    let res = run_cli(&args);
    let _ = std::fs::remove_file(&tmp_script);
    res
}

pub fn convert_doc(
    in_path: &Path,
    out_path: &Path,
    print_markup: bool,
    password: Option<&str>,
) -> Result<(), AppError> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut args = vec![
        "convert".into(),
        in_path.to_string_lossy().to_string(),
        out_path.to_string_lossy().to_string(),
    ];
    if print_markup {
        args.push("--markup".into());
    }
    if let Some(pw) = password {
        if !pw.is_empty() {
            args.push("--password".into());
            args.push(pw.to_string());
        }
    }
    run_cli(&args)?;
    Ok(())
}

pub fn extract_info(doc_path: &Path) -> Result<Value, AppError> {
    let raw = run_cli(&["info".into(), doc_path.to_string_lossy().to_string()])?;
    Ok(serde_json::from_str(&raw).unwrap_or_else(|_| json!({})))
}

pub fn extract_plain_text(doc_path: &Path) -> Result<String, AppError> {
    run_cli(&["text".into(), doc_path.to_string_lossy().to_string()])
}

pub fn render_page_png(
    doc_path: &Path,
    out_png: &Path,
    page: u32,
    scale: f32,
) -> Result<PathBuf, AppError> {
    if let Some(parent) = out_png.parent() {
        std::fs::create_dir_all(parent)?;
    }
    run_cli(&[
        "render".into(),
        doc_path.to_string_lossy().to_string(),
        out_png.to_string_lossy().to_string(),
        "--page".into(),
        page.max(1).to_string(),
        "--scale".into(),
        format!("{:.2}", scale.clamp(0.5, 4.0)),
    ])?;
    Ok(out_png.to_path_buf())
}

pub fn list_commands_json(filter: Option<&str>) -> Result<Value, AppError> {
    let raw = run_cli(&["commands".into(), "--json".into()])?;
    let val: Value = serde_json::from_str(&raw).unwrap_or_else(|_| json!([]));
    let arr = val.as_array().cloned().unwrap_or_default();
    let flt = filter.map(|s| s.trim().to_ascii_lowercase()).unwrap_or_default();
    let filtered: Vec<Value> = arr
        .into_iter()
        .filter(|item| {
            if flt.is_empty() {
                return true;
            }
            item.to_string().to_ascii_lowercase().contains(&flt)
        })
        .collect();
    Ok(json!({
        "count": filtered.len(),
        "commands": filtered
    }))
}

pub fn build_starter_note_markdown(title: &str, template: Option<&str>, lang_code: &str) -> String {
    match template.unwrap_or("blank").trim().to_ascii_lowercase().as_str() {
        "lesson" => format!(
            "# {title}\n\n**Language:** {lang_code}  \n**Prepared with:** MCraft Prepare Notes\n\n## Learning Objectives\n- Understand core concepts and definitions\n- Apply knowledge to NCERT exercises\n\n## Key Concepts\nWrite or dictate your lesson notes here. Toggle Indic phonetic typing anytime with **Cmd/Ctrl + Shift + L**.\n\n## Classroom Activity\n- Group discussion / Think-Pair-Share\n\n## Homework & Recap\n- Exercise questions and key formulas\n"
        ),
        "report" => format!(
            "# {title}\n\n## Executive Summary\nBrief overview of academic progress and milestones.\n\n## Observations\n| Metric | Value | Remarks |\n| --- | --- | --- |\n| Attendance | — | — |\n| Assessment Avg | — | — |\n\n## Action Items\n1. Follow up on learning gaps\n2. Schedule parent-teacher sync\n"
        ),
        "letter" => format!(
            "# {title}\n\n**Date:** Today\n\nDear Parents / Guardians,\n\nPlease find the classroom update below.\n\nWarm regards,  \nClass Teacher\n"
        ),
        _ => format!("# {title}\n\nStart writing your note here.\n"),
    }
}

pub fn build_ncert_chapter_note_markdown(
    book: &NcertBookPayload,
    chapter: Option<&NcertChapter>,
    chapter_id: &str,
) -> String {
    let ch_heading = chapter
        .map(|c| format!("Chapter {}: {}", c.number, c.title))
        .unwrap_or_else(|| format!("Chapter {chapter_id}"));
    let mut md = format!(
        "# {} — {}\n\n**Class:** {}  \n**Subject:** {}  \n**Language:** {}\n\n## Table of Contents\n- Key Highlights\n- Teacher Annotations\n- Practice & Summary\n\n",
        book.book_title, ch_heading, book.grade_level, book.subject_category, book.language_code
    );

    let highlights: Vec<_> = book
        .highlights
        .iter()
        .filter(|h| h.chapter_id == chapter_id)
        .collect();
    md.push_str("## Key Highlights\n");
    if highlights.is_empty() {
        md.push_str("- No highlights saved for this chapter yet.\n");
    } else {
        for h in highlights {
            md.push_str(&format!("- **[p.{}]** {}\n", h.page, h.text.trim()));
        }
    }

    let notes: Vec<_> = book
        .annotations
        .iter()
        .filter(|a| a.chapter_id == chapter_id)
        .collect();
    md.push_str("\n## Teacher Annotations\n");
    if notes.is_empty() {
        md.push_str("- Add pinned notes in NCERT Hub to populate this section.\n");
    } else {
        for n in notes {
            md.push_str(&format!("- **[p.{}]** {}\n", n.page, n.note_text.trim()));
        }
    }

    md.push_str("\n## Practice & Summary\n- Key definitions to revise\n- Board-exam checkpoints\n");
    md
}

pub fn build_study_plan_note_markdown(plan: &StudyPlanPayload) -> String {
    let mut md = format!(
        "# {} — Teacher Handbook\n\n**Board:** {}  \n**Subject:** {}  \n**Term:** {} to {}  \n**Language:** {}\n\n",
        plan.title, plan.board_code, plan.subject_code, plan.term_start, plan.term_end, plan.language_code
    );
    if plan.weekly_blocks.is_empty() {
        md.push_str("## Plan Overview\n");
        md.push_str(plan.plain_text.trim());
        md.push('\n');
    } else {
        for wb in &plan.weekly_blocks {
            md.push_str(&format!("## Week {}: {}\n", wb.week_number, wb.title));
            if !wb.learning_outcomes.trim().is_empty() {
                md.push_str(&format!("- **Learning Outcomes:** {}\n", wb.learning_outcomes.trim()));
            }
            if !wb.classroom_activities.trim().is_empty() {
                md.push_str(&format!("- **Classroom Activities:** {}\n", wb.classroom_activities.trim()));
            }
            if !wb.homework.trim().is_empty() {
                md.push_str(&format!("- **Homework:** {}\n", wb.homework.trim()));
            }
            if !wb.assessment_checkpoint.trim().is_empty() {
                md.push_str(&format!("- **Assessment Checkpoint:** {}\n", wb.assessment_checkpoint.trim()));
            }
            md.push('\n');
        }
    }
    md
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownSegment {
    Text(String),
    Math { latex: String, display: bool },
}

/// Splits Markdown text into alternating plain text and LaTeX math segments
/// (`$$...$$`, `\[...\]`, `\(...\)`, and `$...$`), while skipping fenced code blocks,
/// inline code spans, escaped `\$`, and plain currency numbers like `$50`.
pub fn split_markdown_math_segments(source: &str) -> Vec<MarkdownSegment> {
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut segments: Vec<MarkdownSegment> = Vec::new();
    let mut text_buf = String::new();

    let flush_text = |buf: &mut String, out: &mut Vec<MarkdownSegment>| {
        if !buf.is_empty() {
            out.push(MarkdownSegment::Text(std::mem::take(buf)));
        }
    };

    while i < len {
        // 1. Fenced code block ```...```
        if source[i..].starts_with("```") {
            let start = i;
            i += 3;
            if let Some(rel_end) = source[i..].find("```") {
                i += rel_end + 3;
            } else {
                i = len;
            }
            text_buf.push_str(&source[start..i]);
            continue;
        }

        // 2. Inline code `...`
        if bytes[i] == b'`' {
            let start = i;
            i += 1;
            if let Some(rel_end) = source[i..].find('`') {
                if !source[i..i + rel_end].contains('\n') {
                    i += rel_end + 1;
                    text_buf.push_str(&source[start..i]);
                    continue;
                }
            }
            text_buf.push('`');
            continue;
        }

        // 3. Escaped dollar \$
        if source[i..].starts_with("\\$") {
            text_buf.push('$');
            i += 2;
            continue;
        }

        // 4. Display math $$...$$
        if source[i..].starts_with("$$") {
            let inner_start = i + 2;
            if let Some(rel_end) = source[inner_start..].find("$$") {
                let expr = source[inner_start..inner_start + rel_end].trim();
                if !expr.is_empty() {
                    flush_text(&mut text_buf, &mut segments);
                    segments.push(MarkdownSegment::Math {
                        latex: expr.to_string(),
                        display: true,
                    });
                    i = inner_start + rel_end + 2;
                    continue;
                }
            }
        }

        // 5. Display math \[...\]
        if source[i..].starts_with("\\[") {
            let inner_start = i + 2;
            if let Some(rel_end) = source[inner_start..].find("\\]") {
                let expr = source[inner_start..inner_start + rel_end].trim();
                if !expr.is_empty() {
                    flush_text(&mut text_buf, &mut segments);
                    segments.push(MarkdownSegment::Math {
                        latex: expr.to_string(),
                        display: true,
                    });
                    i = inner_start + rel_end + 2;
                    continue;
                }
            }
        }

        // 6. Inline math \(...\)
        if source[i..].starts_with("\\(") {
            let inner_start = i + 2;
            if let Some(rel_end) = source[inner_start..].find("\\)") {
                let expr = source[inner_start..inner_start + rel_end].trim();
                if !expr.is_empty() {
                    flush_text(&mut text_buf, &mut segments);
                    segments.push(MarkdownSegment::Math {
                        latex: expr.to_string(),
                        display: false,
                    });
                    i = inner_start + rel_end + 2;
                    continue;
                }
            }
        }

        // 7. Inline math $...$ (single line, no leading/trailing space, skip pure numbers)
        if bytes[i] == b'$' {
            let inner_start = i + 1;
            let next_ok = source[inner_start..]
                .chars()
                .next()
                .is_some_and(|c| !c.is_whitespace() && c != '$');
            if next_ok {
                let mut j = inner_start;
                let mut found_end = None;
                while j < len {
                    let Some(ch) = source[j..].chars().next() else {
                        break;
                    };
                    if ch == '\n' {
                        break;
                    }
                    if ch == '\\' && j + 1 < len {
                        j += 1;
                        let Some(escaped) = source[j..].chars().next() else {
                            break;
                        };
                        j += escaped.len_utf8();
                        continue;
                    }
                    if ch == '$' {
                        let prev_ch = source[inner_start..j].chars().last();
                        let after_ch = source[j + 1..].chars().next();
                        if prev_ch.is_some_and(|c| !c.is_whitespace())
                            && !after_ch.is_some_and(|c| c.is_ascii_digit())
                        {
                            found_end = Some(j);
                        }
                        break;
                    }
                    j += ch.len_utf8();
                }
                if let Some(end_idx) = found_end {
                    let expr = source[inner_start..end_idx].trim();
                    let is_currency = expr
                        .chars()
                        .all(|c| c.is_ascii_digit() || c == '.' || c == ',');
                    if !expr.is_empty() && !is_currency {
                        flush_text(&mut text_buf, &mut segments);
                        segments.push(MarkdownSegment::Math {
                            latex: expr.to_string(),
                            display: false,
                        });
                        i = end_idx + 1;
                        continue;
                    }
                }
            }
        }

        let Some(ch) = source[i..].chars().next() else {
            break;
        };
        text_buf.push(ch);
        i += ch.len_utf8();
    }

    flush_text(&mut text_buf, &mut segments);
    segments
}

/// Converts Markdown containing LaTeX equations into a `.docx` while preserving FULL
/// Markdown formatting (headings, bold, italic, lists, tables, code blocks, quotes):
/// 1. Replace each LaTeX equation with a unique alphanumeric placeholder (`MCRAFTEQ{i}X`).
/// 2. Run `convert_doc` so WordCraft's full Markdown parser builds the `.docx`.
/// 3. Run `select.text` + `insert.equation` (`display`, `edit: false`) to swap every
///    placeholder for a native OMML vector equation.
///
/// When no equations are present, delegates directly to `convert_doc`.
pub fn save_markdown_with_equations(markdown: &str, out_docx: &Path) -> Result<(), AppError> {
    let normalized = markdown.replace("\r\n", "\n");
    let segments = split_markdown_math_segments(&normalized);

    let mut md_with_placeholders = String::with_capacity(normalized.len());
    let mut equations: Vec<(String, String, bool)> = Vec::new();

    for seg in segments {
        match seg {
            MarkdownSegment::Text(text) => {
                md_with_placeholders.push_str(&text);
            }
            MarkdownSegment::Math { latex, display } => {
                // Pure alphanumeric token avoids Markdown emphasis (`_..._` / `*...*`) interference
                let token = format!("MCRAFTEQ{}X", equations.len());
                if display {
                    if !md_with_placeholders.is_empty() && !md_with_placeholders.ends_with("\n\n") {
                        if md_with_placeholders.ends_with('\n') {
                            md_with_placeholders.push('\n');
                        } else {
                            md_with_placeholders.push_str("\n\n");
                        }
                    }
                    md_with_placeholders.push_str(&token);
                    md_with_placeholders.push_str("\n\n");
                } else {
                    md_with_placeholders.push_str(&token);
                }
                equations.push((token, latex, display));
            }
        }
    }

    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_md = out_docx.with_file_name(format!(".edit_{}_{}.md", std::process::id(), seq));
    std::fs::write(&tmp_md, md_with_placeholders.as_bytes())?;
    let convert_res = convert_doc(&tmp_md, out_docx, false, None);
    let _ = std::fs::remove_file(&tmp_md);
    convert_res?;

    if equations.is_empty() {
        return Ok(());
    }

    let mut commands: Vec<Value> = Vec::with_capacity(equations.len() * 2);
    for (token, latex, display) in equations {
        commands.push(json!({
            "command": "select.text",
            "params": { "text": token }
        }));
        commands.push(json!({
            "command": "insert.equation",
            "params": {
                "latex": latex,
                "display": display,
                "edit": false
            }
        }));
    }

    let _ = run_script(Some(out_docx), None, &commands, &[out_docx], None)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_note_id_and_zip_magic() {
        assert!(validate_note_id("note_10_sci_01").is_ok());
        assert!(validate_note_id("../etc/passwd").is_err());
        assert!(validate_note_id("a/b").is_err());
        assert!(validate_docx_zip_magic(&[b'P', b'K', 0x03, 0x04, 0x00]).is_ok());
        assert!(validate_docx_zip_magic(b"bad").is_err());
    }

    #[test]
    fn test_split_markdown_math_segments() {
        let md = "Price is $50.\nInline $E=mc^2$ and \\(a+b\\).\nBlock:\n$$\\frac{1}{2}$$\n```\n$not_math$\n```\n`inline $code$`\n\\[x^2\\]";
        let segs = split_markdown_math_segments(md);
        let math: Vec<(&str, bool)> = segs
            .iter()
            .filter_map(|s| match s {
                MarkdownSegment::Math { latex, display } => Some((latex.as_str(), *display)),
                _ => None,
            })
            .collect();
        assert_eq!(
            math,
            vec![
                ("E=mc^2", false),
                ("a+b", false),
                ("\\frac{1}{2}", true),
                ("x^2", true),
            ]
        );
    }
}
