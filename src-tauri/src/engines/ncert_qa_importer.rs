//! Streaming NCERT Q&A Dataset Importer (JSON / JSONL / CSV) with SHA-256 Deduplication.
//! Supports:
//! - MCraft canonical `mcraft_ncert_qa_v1` JSON (preserving Excalidraw, Geometry, and Biology diagrams)
//! - `neural-arun/neet-bot` JSON/JSONL chapter packs
//! - `FoundryAILabs/k12-indian-curriculum-4.9m` & `KadamParth/Ncert_dataset` Q&A JSONL/CSV
//! - `srigalibe/NCERT_India_Grade_Mathematics` CSV/JSON exercise rows

use crate::domain::test_exam::{QuestionDiagram, QuestionPayload};
use crate::engines::diagram_svg::sanitize_svg_markup;
use crate::engines::question_parser::normalize_stem_for_dedup;
use crate::error::AppError;
use crate::storage::db::DbPool;
use crate::storage::repo::{list_json, upsert_json, Table};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NcertQaImportSummary {
    pub format_detected: String,
    pub dry_run: bool,
    pub total_seen: usize,
    pub imported_count: usize,
    pub skipped_duplicates: usize,
    pub diagrams_validated: usize,
    pub invalid_count: usize,
    pub warnings: Vec<String>,
    pub sample_stems: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NcertQaCoverageRow {
    pub grade_level: i32,
    pub subject_code: String,
    pub question_count: usize,
    pub diagram_count: usize,
    pub math_diagrams: usize,
    pub chemistry_diagrams: usize,
    pub biology_diagrams: usize,
}

#[derive(Debug, Deserialize)]
struct CanonicalEnvelope {
    #[serde(default)]
    #[allow(dead_code)]
    schema: Option<String>,
    #[serde(default)]
    edition: Option<String>,
    #[serde(default)]
    items: Vec<CanonicalQaItem>,
}

#[derive(Debug, Deserialize)]
struct CanonicalQaItem {
    #[serde(default = "default_grade")]
    grade_level: i32,
    #[serde(default = "default_subject")]
    subject_code: String,
    #[serde(default)]
    ncert_chapter_id: Option<String>,
    #[serde(default = "default_qtype")]
    question_type: String,
    #[serde(default = "default_diff")]
    difficulty: String,
    #[serde(default = "default_blooms")]
    blooms_level: String,
    #[serde(default = "default_lang")]
    language_code: String,
    #[serde(default = "default_marks")]
    marks: f64,
    #[serde(alias = "question", alias = "prompt")]
    stem: String,
    #[serde(default)]
    options: Vec<String>,
    #[serde(default, alias = "answer")]
    answer_key: String,
    #[serde(default)]
    explanation: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    ncert_lo_code: Option<String>,
    #[serde(default)]
    numerical_answer: Option<f64>,
    #[serde(default)]
    numerical_tolerance: Option<f64>,
    #[serde(default)]
    diagram: Option<QuestionDiagram>,
    #[serde(default)]
    solution_diagram: Option<QuestionDiagram>,
}

fn default_grade() -> i32 {
    10
}
fn default_subject() -> String {
    "SCI".to_string()
}
fn default_qtype() -> String {
    "short_answer".to_string()
}
fn default_diff() -> String {
    "medium".to_string()
}
fn default_blooms() -> String {
    "understand".to_string()
}
fn default_lang() -> String {
    "en".to_string()
}
fn default_marks() -> f64 {
    2.0
}

fn sanitize_diagram(d: QuestionDiagram) -> QuestionDiagram {
    match d {
        QuestionDiagram::Excalidraw(mut ex) => {
            ex.question_svg = sanitize_svg_markup(&ex.question_svg);
            ex.solution_svg = ex.solution_svg.map(|s| sanitize_svg_markup(&s));
            QuestionDiagram::Excalidraw(ex)
        }
        QuestionDiagram::Svg(mut raw) => {
            raw.svg_markup = sanitize_svg_markup(&raw.svg_markup);
            QuestionDiagram::Svg(raw)
        }
        QuestionDiagram::Biology(mut bio) => {
            bio.base_svg = bio.base_svg.map(|s| sanitize_svg_markup(&s));
            QuestionDiagram::Biology(bio)
        }
        QuestionDiagram::JsxGraph(mut jxg) => {
            jxg.question_svg = sanitize_svg_markup(&jxg.question_svg);
            jxg.solution_svg = jxg.solution_svg.map(|s| sanitize_svg_markup(&s));
            QuestionDiagram::JsxGraph(jxg)
        }
        other => other,
    }
}

pub fn dedup_hash(grade_level: i32, stem: &str) -> String {
    let norm = normalize_stem_for_dedup(stem);
    let mut hasher = Sha256::new();
    hasher.update(format!("{grade_level}:{norm}").as_bytes());
    hex::encode(hasher.finalize())
}

fn parse_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if in_quotes => {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            }
            '"' => in_quotes = true,
            ',' if !in_quotes => {
                fields.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

fn normalize_text(s: &str) -> String {
    s.nfc().collect::<String>().trim().to_string()
}

fn row_to_payload(item: CanonicalQaItem, edition_tag: Option<&str>) -> Option<(QuestionPayload, bool)> {
    let stem = normalize_text(&item.stem);
    if stem.is_empty() {
        return None;
    }
    let mut tags = item.tags;
    if let Some(ed) = edition_tag {
        if !tags.iter().any(|t| t == ed) {
            tags.push(ed.to_string());
        }
    }
    let options: Vec<String> = item.options.into_iter().map(|o| normalize_text(&o)).collect();
    let qtype = if !options.is_empty() && item.question_type == "short_answer" {
        "mcq_single".to_string()
    } else {
        item.question_type
    };
    let mut has_diagram = false;
    let diagram = item.diagram.map(|d| {
        has_diagram = true;
        sanitize_diagram(d)
    });
    let solution_diagram = item.solution_diagram.map(|d| {
        has_diagram = true;
        sanitize_diagram(d)
    });
    let answer_key = normalize_text(&item.answer_key);
    let mut correct_option_indices = Vec::new();
    let draft = QuestionPayload {
        grade_level: item.grade_level.clamp(1, 12),
        subject_code: item.subject_code.trim().to_ascii_uppercase(),
        question_type: qtype,
        difficulty: match item.difficulty.to_ascii_lowercase().as_str() {
            "easy" | "medium" | "hard" => item.difficulty.to_ascii_lowercase(),
            _ => "medium".to_string(),
        },
        blooms_level: item.blooms_level.to_ascii_lowercase(),
        language_code: if item.language_code.trim().is_empty() {
            "en".into()
        } else {
            item.language_code.trim().to_ascii_lowercase()
        },
        ncert_chapter_id: item.ncert_chapter_id,
        marks: if item.marks > 0.0 && item.marks.is_finite() {
            item.marks
        } else {
            1.0
        },
        stem,
        options,
        answer_key,
        rubric_keywords: Vec::new(),
        version: 1,
        status: "ready".into(),
        parent_question_id: None,
        correct_option_indices: Vec::new(),
        code_block: None,
        code_language: None,
        explanation: item.explanation.map(|e| normalize_text(&e)),
        image_relpath: None,
        bank_id: None,
        category_id: None,
        tags,
        ncert_lo_code: item.ncert_lo_code,
        secondary_language_code: None,
        secondary_stem: None,
        secondary_options: Vec::new(),
        numerical_answer: item.numerical_answer,
        numerical_tolerance: item.numerical_tolerance,
        matching_pairs: Vec::new(),
        diagram,
        solution_diagram,
    };
    if matches!(draft.question_type.as_str(), "mcq_single" | "mcq_multi") {
        correct_option_indices = draft.effective_correct_indices();
    }
    let mut final_q = draft;
    final_q.correct_option_indices = correct_option_indices;
    Some((final_q, has_diagram))
}

fn pick_ci_str(obj: &serde_json::Map<String, serde_json::Value>, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(val) = obj.get(*k) {
            if let Some(s) = val.as_str() {
                let t = s.trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
            }
        }
        let lower = k.to_ascii_lowercase();
        for (ok, ov) in obj {
            if ok.to_ascii_lowercase() == lower {
                if let Some(s) = ov.as_str() {
                    let t = s.trim();
                    if !t.is_empty() {
                        return Some(t.to_string());
                    }
                }
            }
        }
    }
    None
}

fn detect_indic_lang(text: &str) -> &'static str {
    for ch in text.chars() {
        let c = ch as u32;
        match c {
            0x0900..=0x097F => return "hi",
            0x0980..=0x09FF => return "bn",
            0x0A00..=0x0A7F => return "pa",
            0x0A80..=0x0AFF => return "gu",
            0x0B00..=0x0B7F => return "or",
            0x0B80..=0x0BFF => return "ta",
            0x0C00..=0x0C7F => return "te",
            0x0C80..=0x0CFF => return "kn",
            0x0D00..=0x0D7F => return "ml",
            0x0600..=0x06FF => return "ur",
            _ => {}
        }
    }
    "en"
}

fn parse_inst_text(raw: &str) -> Option<(String, String)> {
    let start = raw.find("[INST]")?;
    let end = raw[start..].find("[/INST]")?;
    let q = raw[start + 6..start + end].trim().to_string();
    let rest = raw[start + end + 7..]
        .replace("</s>", "")
        .replace("<s>", "")
        .trim()
        .to_string();
    if q.is_empty() {
        None
    } else {
        Some((q, rest))
    }
}

fn parse_flexible_json_value(val: serde_json::Value) -> Option<CanonicalQaItem> {
    if let Ok(item) = serde_json::from_value::<CanonicalQaItem>(val.clone()) {
        if !item.stem.trim().is_empty() {
            return Some(item);
        }
    }
    let obj = val.as_object()?;
    let (mut stem, mut answer_key) = (
        pick_ci_str(
            obj,
            &["stem", "question", "prompt", "instruction", "query", "problem", "input"],
        )
        .unwrap_or_default(),
        pick_ci_str(
            obj,
            &["answer_key", "answer", "response", "output", "correct_answer", "solution", "gold"],
        )
        .unwrap_or_default(),
    );

    // Support `text: "<s>[INST] ... [/INST] ... </s>"` (e.g., FoundryAILabs / Llama format)
    if stem.is_empty() {
        if let Some(txt) = pick_ci_str(obj, &["text"]) {
            if let Some((q, a)) = parse_inst_text(&txt) {
                stem = q;
                if answer_key.is_empty() {
                    answer_key = a;
                }
            }
        }
    }
    // Support `messages` / `conversations` arrays
    if stem.is_empty() {
        if let Some(arr) = obj.get("messages").or_else(|| obj.get("conversations")).and_then(|v| v.as_array()) {
            for m in arr {
                let role = m.get("role").or_else(|| m.get("from")).and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase();
                let content = m.get("content").or_else(|| m.get("value")).and_then(|v| v.as_str()).unwrap_or("").trim();
                if content.is_empty() { continue; }
                if stem.is_empty() && (role == "user" || role == "human") {
                    stem = content.to_string();
                } else if answer_key.is_empty() && (role == "assistant" || role == "gpt" || role == "bot") {
                    answer_key = content.to_string();
                }
            }
        }
    }

    if stem.trim().is_empty() {
        return None;
    }

    let explanation = pick_ci_str(obj, &["explanation", "rationale", "reasoning"]);
    let subject_code = pick_ci_str(obj, &["subject_code", "subject", "topic"])
        .unwrap_or_else(|| "SCI".to_string());
    let grade_level = ["grade_level", "grade", "class"]
        .iter()
        .find_map(|k| {
            obj.get(*k).or_else(|| {
                let lower = k.to_ascii_lowercase();
                obj.iter().find(|(ok, _)| ok.to_ascii_lowercase() == lower).map(|(_, v)| v)
            })
        })
        .and_then(|v| {
            v.as_i64().or_else(|| {
                v.as_str().and_then(|s| {
                    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
                    digits.parse::<i64>().ok()
                })
            })
        })
        .filter(|g| (1..=12).contains(g))
        .unwrap_or(10) as i32;
    let options = obj
        .get("options")
        .or_else(|| obj.get("Options"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let difficulty = pick_ci_str(obj, &["difficulty", "level"])
        .map(|d| d.to_ascii_lowercase())
        .filter(|d| matches!(d.as_str(), "easy" | "medium" | "hard"))
        .unwrap_or_else(|| "medium".to_string());
    let language_code = pick_ci_str(obj, &["language_code", "language", "lang"])
        .unwrap_or_else(|| detect_indic_lang(&stem).to_string());
    Some(CanonicalQaItem {
        grade_level,
        subject_code,
        ncert_chapter_id: pick_ci_str(obj, &["ncert_chapter_id", "chapter_id", "chapter", "topic"]),
        question_type: if options.len() >= 2 {
            "mcq_single".into()
        } else {
            "short_answer".into()
        },
        difficulty,
        blooms_level: "understand".into(),
        language_code,
        marks: if options.len() >= 2 { 1.0 } else { 2.0 },
        stem,
        options,
        answer_key,
        explanation,
        tags: vec!["ncert_qa_import".into()],
        ncert_lo_code: None,
        numerical_answer: None,
        numerical_tolerance: None,
        diagram: None,
        solution_diagram: None,
    })
}

/// Imports an NCERT Q&A dataset from JSON, JSONL, or CSV text into SQLCipher `questions`.
/// Deduplicates strictly via SHA-256 `(grade_level, normalized_stem)`.
pub fn import_ncert_qa_from_str(
    pool: &DbPool,
    raw: &str,
    format_hint: Option<&str>,
    dry_run: bool,
) -> Result<NcertQaImportSummary, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Dataset content is empty.".into()));
    }

    let hint = format_hint.unwrap_or("auto").to_ascii_lowercase();
    let detected = if hint == "json" || hint == "jsonl" || hint == "csv" {
        hint
    } else if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if trimmed.contains('\n') && !trimmed.starts_with('[') && serde_json::from_str::<serde_json::Value>(trimmed).is_err() {
            "jsonl".into()
        } else {
            "json".into()
        }
    } else {
        "csv".into()
    };

    let existing_docs = list_json::<QuestionPayload>(pool, Table::Questions)?;
    let mut seen_hashes: HashSet<String> = existing_docs
        .iter()
        .map(|d| dedup_hash(d.payload.grade_level, &d.payload.stem))
        .collect();

    let mut parsed_items: Vec<(QuestionPayload, bool)> = Vec::new();
    let mut warnings = Vec::new();
    let mut invalid_count = 0usize;
    let mut edition_tag: Option<String> = None;

    match detected.as_str() {
        "json" => {
            let val: serde_json::Value = serde_json::from_str(trimmed)
                .map_err(|e| AppError::Validation(format!("Invalid JSON dataset: {e}")))?;

            // 1. Canonical MCraft envelope (`{ "items": [...] }`)
            if val.get("items").and_then(|v| v.as_array()).is_some() {
                if let Ok(env) = serde_json::from_value::<CanonicalEnvelope>(val.clone()) {
                    edition_tag = env.edition;
                    for item in env.items {
                        match row_to_payload(item, edition_tag.as_deref()) {
                            Some(p) => parsed_items.push(p),
                            None => invalid_count += 1,
                        }
                    }
                } else {
                    for row in val["items"].as_array().unwrap() {
                        match parse_flexible_json_value(row.clone())
                            .and_then(|i| row_to_payload(i, None))
                        {
                            Some(p) => parsed_items.push(p),
                            None => invalid_count += 1,
                        }
                    }
                }
            }
            // 2. Hugging Face Dataset Viewer API `/rows` JSON (`{ "features": [...], "rows": [{ "row": {...} }] }`)
            else if let Some(hf_rows) = val.get("rows").and_then(|v| v.as_array()) {
                for entry in hf_rows {
                    let row_obj = entry.get("row").unwrap_or(entry);
                    match parse_flexible_json_value(row_obj.clone())
                        .and_then(|i| row_to_payload(i, None))
                    {
                        Some(p) => parsed_items.push(p),
                        None => invalid_count += 1,
                    }
                }
            }
            // 3. JSON array of question objects
            else if let Some(arr) = val.as_array() {
                for row in arr {
                    let row_obj = row.get("row").unwrap_or(row);
                    match parse_flexible_json_value(row_obj.clone())
                        .and_then(|i| row_to_payload(i, None))
                    {
                        Some(p) => parsed_items.push(p),
                        None => invalid_count += 1,
                    }
                }
            }
            // 4. Single question object (`{ "Question": "...", "Answer": "..." }` or `{ "instruction": "...", "output": "..." }`)
            else if let Some(p) =
                parse_flexible_json_value(val).and_then(|i| row_to_payload(i, None))
            {
                parsed_items.push(p);
            } else {
                invalid_count += 1;
                warnings.push("JSON object did not match MCraft, Hugging Face /rows, or Q&A schemas.".into());
            }
        }
        "jsonl" => {
            for (idx, line) in trimmed.lines().enumerate() {
                let l = line.trim();
                if l.is_empty() {
                    continue;
                }
                match serde_json::from_str::<serde_json::Value>(l) {
                    Ok(v) => match parse_flexible_json_value(v).and_then(|i| row_to_payload(i, None)) {
                        Some(p) => parsed_items.push(p),
                        None => {
                            invalid_count += 1;
                            warnings.push(format!("Line {}: missing question stem.", idx + 1));
                        }
                    },
                    Err(e) => {
                        invalid_count += 1;
                        warnings.push(format!("Line {}: JSON parse error ({e}).", idx + 1));
                    }
                }
            }
        }
        _ => {
            let mut lines = trimmed.lines().filter(|l| !l.trim().is_empty());
            let header = lines
                .next()
                .map(|h| parse_csv_line(h).into_iter().map(|s| s.to_ascii_lowercase()).collect::<Vec<_>>())
                .unwrap_or_default();
            let col = |names: &[&str]| -> Option<usize> {
                header.iter().position(|h| names.contains(&h.as_str()))
            };
            let stem_i = col(&["stem", "question", "prompt", "instruction", "input"]);
            let ans_i = col(&["answer", "answer_key", "solution", "output", "response"]);
            let grade_i = col(&["grade", "grade_level", "class"]);
            let subj_i = col(&["subject", "subject_code"]);
            let diff_i = col(&["difficulty"]);
            let lang_i = col(&["language", "language_code"]);
            let exp_i = col(&["explanation"]);
            if let Some(si) = stem_i {
                for line in lines {
                    let cols = parse_csv_line(line);
                    let stem = cols.get(si).cloned().unwrap_or_default();
                    if stem.trim().is_empty() {
                        invalid_count += 1;
                        continue;
                    }
                    let item = CanonicalQaItem {
                        grade_level: grade_i
                            .and_then(|i| cols.get(i))
                            .and_then(|v| v.parse::<i32>().ok())
                            .unwrap_or(10),
                        subject_code: subj_i
                            .and_then(|i| cols.get(i))
                            .cloned()
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| "SCI".into()),
                        ncert_chapter_id: None,
                        question_type: "short_answer".into(),
                        difficulty: diff_i
                            .and_then(|i| cols.get(i))
                            .cloned()
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| "medium".into()),
                        blooms_level: "understand".into(),
                        language_code: lang_i
                            .and_then(|i| cols.get(i))
                            .cloned()
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| "en".into()),
                        marks: 2.0,
                        stem,
                        options: Vec::new(),
                        answer_key: ans_i.and_then(|i| cols.get(i)).cloned().unwrap_or_default(),
                        explanation: exp_i.and_then(|i| cols.get(i)).cloned().filter(|s| !s.is_empty()),
                        tags: vec!["ncert_qa_csv".into()],
                        ncert_lo_code: None,
                        numerical_answer: None,
                        numerical_tolerance: None,
                        diagram: None,
                        solution_diagram: None,
                    };
                    if let Some(p) = row_to_payload(item, edition_tag.as_deref()) {
                        parsed_items.push(p);
                    }
                }
            } else {
                return Err(AppError::Validation(
                    "CSV header must include a `stem` or `question` column.".into(),
                ));
            }
        }
    }

    let total_seen = parsed_items.len() + invalid_count;
    let mut imported_count = 0usize;
    let mut skipped_duplicates = 0usize;
    let mut diagrams_validated = 0usize;
    let mut sample_stems = Vec::new();

    for (q, has_diagram) in parsed_items {
        let h = dedup_hash(q.grade_level, &q.stem);
        if !seen_hashes.insert(h) {
            skipped_duplicates += 1;
            continue;
        }
        if has_diagram {
            diagrams_validated += 1;
        }
        if sample_stems.len() < 5 {
            sample_stems.push(q.stem.clone());
        }
        if !dry_run {
            let id = format!("ncert_qa_{}", Uuid::new_v4().simple());
            upsert_json(pool, Table::Questions, &id, 1, &q)?;
        }
        imported_count += 1;
    }

    Ok(NcertQaImportSummary {
        format_detected: detected,
        dry_run,
        total_seen,
        imported_count,
        skipped_duplicates,
        diagrams_validated,
        invalid_count,
        warnings,
        sample_stems,
    })
}

/// Computes Class 1–12 × Subject coverage counts including diagram breakdowns.
pub fn compute_ncert_qa_coverage(pool: &DbPool) -> Result<Vec<NcertQaCoverageRow>, AppError> {
    let qs = list_json::<QuestionPayload>(pool, Table::Questions)?;
    let mut map: HashMap<(i32, String), NcertQaCoverageRow> = HashMap::new();
    for doc in qs {
        let q = doc.payload;
        let subj = q.subject_code.trim().to_ascii_uppercase();
        let entry = map
            .entry((q.grade_level, subj.clone()))
            .or_insert(NcertQaCoverageRow {
                grade_level: q.grade_level,
                subject_code: subj,
                question_count: 0,
                diagram_count: 0,
                math_diagrams: 0,
                chemistry_diagrams: 0,
                biology_diagrams: 0,
            });
        entry.question_count += 1;
        if let Some(ref d) = q.diagram {
            entry.diagram_count += 1;
            match d.subject_hint() {
                "math" => entry.math_diagrams += 1,
                "chemistry" => entry.chemistry_diagrams += 1,
                "biology" => entry.biology_diagrams += 1,
                _ => {}
            }
        }
    }
    let mut rows: Vec<NcertQaCoverageRow> = map.into_values().collect();
    rows.sort_by(|a, b| a.grade_level.cmp(&b.grade_level).then_with(|| a.subject_code.cmp(&b.subject_code)));
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::db::init_pool;

    #[test]
    fn importer_deduplicates_and_preserves_katex_indic_and_diagrams() {
        let dir = std::env::temp_dir().join(format!("mcraft_qa_imp_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let pool = init_pool(&dir.join("test.db"), "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into()).unwrap();

        let json_sample = r#"{
          "schema": "mcraft_ncert_qa_v1",
          "edition": "ncf_2023",
          "items": [
            {
              "grade_level": 10,
              "subject_code": "SCI",
              "question_type": "short_answer",
              "stem": "Identify gases A and B in $2\\text{H}_2\\text{O} \\to 2\\text{H}_2 + \\text{O}_2$ (जल का विद्युत अपघटन).",
              "answer_key": "A: O2, B: H2",
              "diagram": {
                "kind": "excalidraw",
                "subject": "chemistry",
                "alt_text": "Electrolysis",
                "question_svg": "<svg><script>bad()</script><rect width='10' height='10'/></svg>"
              }
            },
            {
              "grade_level": 8,
              "subject_code": "MATH",
              "question_type": "short_answer",
              "stem": "Find hypotenuse for 6 cm and 8 cm.",
              "answer_key": "10 cm",
              "diagram": {
                "kind": "geometry",
                "viewBox": [0, 0, 280, 200],
                "alt_text": "Right triangle",
                "points": [],
                "primitives": []
              }
            }
          ]
        }"#;

        let first = import_ncert_qa_from_str(&pool, json_sample, Some("json"), false).unwrap();
        assert_eq!(first.imported_count, 2);
        assert_eq!(first.skipped_duplicates, 0);
        assert_eq!(first.diagrams_validated, 2);

        // Re-importing same payload creates 0 duplicates
        let second = import_ncert_qa_from_str(&pool, json_sample, Some("json"), false).unwrap();
        assert_eq!(second.imported_count, 0);
        assert_eq!(second.skipped_duplicates, 2);

        // Verify SVG script stripped and Unicode preserved
        let stored = list_json::<QuestionPayload>(&pool, Table::Questions).unwrap();
        assert_eq!(stored.len(), 2);
        let chem = stored.iter().find(|q| q.payload.subject_code == "SCI").unwrap();
        assert!(chem.payload.stem.contains("जल"));
        if let Some(QuestionDiagram::Excalidraw(ref ex)) = chem.payload.diagram {
            assert!(!ex.question_svg.contains("<script"));
        } else {
            panic!("expected excalidraw diagram");
        }

        // JSONL import
        let jsonl = r#"{"question":"What is $F=ma$?","answer":"Newton's second law","subject":"PHY","grade":11}"#;
        let third = import_ncert_qa_from_str(&pool, jsonl, Some("jsonl"), false).unwrap();
        assert_eq!(third.imported_count, 1);

        let cov = compute_ncert_qa_coverage(&pool).unwrap();
        assert!(cov.iter().any(|r| r.grade_level == 10 && r.chemistry_diagrams == 1));
        assert!(cov.iter().any(|r| r.grade_level == 8 && r.math_diagrams == 1));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn imports_raw_hf_rows_envelope_kadamparth_and_foundry_schemas() {
        let dir = std::env::temp_dir().join(format!("mcraft_hf_env_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let pool = init_pool(&dir.join("test.db"), "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into()).unwrap();

        let raw_hf_payload = r#"{
          "features": [{"name": "Question"}, {"name": "Answer"}],
          "rows": [
            {
              "row_idx": 0,
              "row": {
                "Topic": "Electric Charges and Fields",
                "Explanation": "Static electricity buildup.",
                "Question": "What causes a spark when removing synthetic clothes?",
                "Answer": "Buildup and sudden discharge of static electricity.",
                "Difficulty": "Easy",
                "subject": "Physics",
                "grade": 12
              }
            },
            {
              "row_idx": 1,
              "row": {
                "instruction": "দুটি উদাহরণসহ 'নেটিকেট' (Netiquette)-এর ধারণাটি ব্যাখ্যা করো।",
                "output": "নেটিকেট হলো 'নেটওয়ার্ক এটিকেট'-এর সংক্ষিপ্ত রূপ।",
                "subject": "CS",
                "grade": 10
              }
            },
            {
              "row_idx": 2,
              "row": {
                "text": "<s>[INST] Define Ohm's law. [/INST] Current is proportional to voltage at constant temperature. </s>"
              }
            }
          ]
        }"#;

        let res = import_ncert_qa_from_str(&pool, raw_hf_payload, Some("auto"), false).unwrap();
        assert_eq!(res.invalid_count, 0);
        assert_eq!(res.imported_count, 3);

        let stored = list_json::<QuestionPayload>(&pool, Table::Questions).unwrap();
        let bn = stored.iter().find(|q| q.payload.stem.contains("নেটিকেট")).unwrap();
        assert_eq!(bn.payload.language_code, "bn");
        let inst = stored.iter().find(|q| q.payload.stem.contains("Ohm's law")).unwrap();
        assert!(inst.payload.answer_key.contains("proportional to voltage"));
        let phy = stored.iter().find(|q| q.payload.stem.contains("synthetic clothes")).unwrap();
        assert_eq!(phy.payload.grade_level, 12);
        assert_eq!(phy.payload.difficulty, "easy");

        // Also test single standalone object (no items wrapper)
        let single_obj = r#"{"Question":"What are the two main types of reproduction?","Answer":"Asexual and sexual.","Difficulty":"Easy","subject":"Biology","grade":12}"#;
        let single_res = import_ncert_qa_from_str(&pool, single_obj, Some("auto"), false).unwrap();
        assert_eq!(single_res.imported_count, 1);
        assert_eq!(single_res.invalid_count, 0);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
