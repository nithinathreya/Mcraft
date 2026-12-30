use crate::domain::test_exam::QuestionPayload;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkImportDefaults {
    #[serde(default = "default_grade")]
    pub grade_level: i32,
    #[serde(default = "default_subject")]
    pub subject_code: String,
    #[serde(default = "default_difficulty")]
    pub difficulty: String,
    #[serde(default = "default_blooms")]
    pub blooms_level: String,
    #[serde(default = "default_lang")]
    pub language_code: String,
    #[serde(default = "default_marks")]
    pub marks: f64,
    #[serde(default)]
    pub ncert_chapter_id: Option<String>,
}

fn default_grade() -> i32 {
    10
}
fn default_subject() -> String {
    "MATH".to_string()
}
fn default_difficulty() -> String {
    "medium".to_string()
}
fn default_blooms() -> String {
    "understand".to_string()
}
fn default_lang() -> String {
    "en".to_string()
}
fn default_marks() -> f64 {
    1.0
}

impl Default for BulkImportDefaults {
    fn default() -> Self {
        Self {
            grade_level: default_grade(),
            subject_code: default_subject(),
            difficulty: default_difficulty(),
            blooms_level: default_blooms(),
            language_code: default_lang(),
            marks: default_marks(),
            ncert_chapter_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParseWarning {
    pub question_index: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkParseResult {
    pub parsed: Vec<QuestionPayload>,
    pub warnings: Vec<ParseWarning>,
}

/// Refloow-compatible JSON question schema for lossless import/export interop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefloowJsonQuestion {
    pub question: String,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub code_language: Option<String>,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub correct: Vec<usize>,
    #[serde(default)]
    pub explanation: Option<String>,
    #[serde(default)]
    pub marks: Option<f64>,
}

fn re_question_start() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\s*\d+[\.\)]\s+(.*)$").unwrap())
}

fn re_option_prefix() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\s*(?:[•●◦▪▫\-–—]\s+|\([A-Za-z0-9]+\)\s+|[A-Za-z0-9][\.\)]\s+)(.*)$").unwrap()
    })
}

fn re_code_fence() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)```([A-Za-z0-9_+#-]*)\r?\n(.*?)\r?\n?```").unwrap())
}

fn re_q_block() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?is)<q>(.*?)</q>").unwrap())
}

fn extract_fenced_code(input: &str) -> (String, Option<String>, Option<String>) {
    if let Some(caps) = re_code_fence().captures(input) {
        let lang_raw = caps.get(1).map(|m| m.as_str().trim()).unwrap_or("");
        let code_body = caps
            .get(2)
            .map(|m| m.as_str().trim_end().to_string())
            .unwrap_or_default();
        let cleaned = re_code_fence().replace(input, "").trim().to_string();
        let lang = if lang_raw.is_empty() {
            None
        } else {
            Some(lang_raw.to_string())
        };
        (
            cleaned,
            if code_body.is_empty() {
                None
            } else {
                Some(code_body)
            },
            lang,
        )
    } else {
        (input.trim().to_string(), None, None)
    }
}

fn strip_correct_marker(raw: &str) -> (String, bool) {
    let trimmed = raw.trim();
    if let Some(stripped) = trimmed.strip_suffix("[correct]") {
        return (stripped.trim().to_string(), true);
    }
    if let Some(stripped) = trimmed.strip_suffix("[CORRECT]") {
        return (stripped.trim().to_string(), true);
    }
    if let Some(stripped) = trimmed.strip_suffix('*') {
        return (stripped.trim().to_string(), true);
    }
    // Support leading asterisk marker as well (e.g. "* Option A")
    if let Some(stripped) = trimmed.strip_prefix('*') {
        let rest = stripped.trim();
        if !rest.is_empty() {
            return (rest.to_string(), true);
        }
    }
    (trimmed.to_string(), false)
}

fn finalize_draft(
    q_idx: usize,
    raw_stem: String,
    raw_code: Option<String>,
    raw_lang: Option<String>,
    option_lines: Vec<String>,
    explanation_lines: Vec<String>,
    defaults: &BulkImportDefaults,
    warnings: &mut Vec<ParseWarning>,
) -> Option<QuestionPayload> {
    let (stem_clean, code_from_stem, lang_from_stem) = extract_fenced_code(&raw_stem);
    let code_block = raw_code.or(code_from_stem);
    let code_language = raw_lang.or(lang_from_stem);

    if stem_clean.is_empty() && code_block.is_none() {
        return None;
    }

    let mut options = Vec::new();
    let mut correct_indices = Vec::new();

    for line in option_lines {
        let without_bullet = if let Some(caps) = re_option_prefix().captures(&line) {
            caps.get(1).map(|m| m.as_str()).unwrap_or(&line).trim().to_string()
        } else {
            line.trim().to_string()
        };
        if without_bullet.is_empty() {
            continue;
        }
        // Check marker both before and after bullet stripping so "* • Option" and "• Option *" both work.
        let (opt_after_leading, had_leading) = if line.trim_start().starts_with('*') {
            strip_correct_marker(&without_bullet)
        } else {
            (without_bullet, false)
        };
        let (opt_clean, had_trailing) = strip_correct_marker(&opt_after_leading);
        let is_correct = had_leading || had_trailing;
        if opt_clean.is_empty() {
            continue;
        }
        if is_correct {
            correct_indices.push(options.len());
        }
        options.push(opt_clean);
    }

    if options.len() < 2 {
        warnings.push(ParseWarning {
            question_index: q_idx,
            message: format!(
                "Q{}: fewer than 2 answer options found ({}).",
                q_idx + 1,
                options.len()
            ),
        });
    }
    if correct_indices.is_empty() {
        warnings.push(ParseWarning {
            question_index: q_idx,
            message: format!(
                "Q{}: no correct answer marked (append * or [correct] to the right option).",
                q_idx + 1
            ),
        });
    }

    let question_type = if correct_indices.len() >= 2 {
        "mcq_multi".to_string()
    } else {
        "mcq_single".to_string()
    };

    let answer_key = QuestionPayload::format_answer_key(&correct_indices);
    let explanation = if explanation_lines.is_empty() {
        None
    } else {
        Some(explanation_lines.join("\n").trim().to_string())
    };

    Some(QuestionPayload {
        grade_level: defaults.grade_level,
        subject_code: defaults.subject_code.clone(),
        question_type,
        difficulty: defaults.difficulty.clone(),
        blooms_level: defaults.blooms_level.clone(),
        language_code: defaults.language_code.clone(),
        ncert_chapter_id: defaults.ncert_chapter_id.clone(),
        marks: defaults.marks,
        stem: stem_clean,
        options,
        answer_key,
        rubric_keywords: Vec::new(),
        version: 1,
        status: "ready".to_string(),
        parent_question_id: None,
        correct_option_indices: correct_indices,
        code_block,
        code_language,
        explanation,
        image_relpath: None,
        bank_id: None,
        category_id: None,
        tags: Vec::new(),
        ncert_lo_code: None,
        secondary_language_code: None,
        secondary_stem: None,
        secondary_options: Vec::new(),
        numerical_answer: None,
        numerical_tolerance: None,
        matching_pairs: Vec::new(),
        diagram: None,
        solution_diagram: None,
    })
}

/// Clean-room Rust port & enhancement of Refloow/Exam-Quiz-Test's human-readable converter.
///
/// Supported grammar:
/// - Question start: `1. ...` or `2) ...`
/// - Multiline stem: `<q> ... </q>` (preserves newlines, Indic UTF-8, LaTeX `$...$`)
/// - Fenced code blocks: ```` ```lang\n...\n``` ```` inside stem or `<q>` block
/// - Answer lines: optional `•`, `-`, `A.`, `(a)`, `1)` prefixes
/// - Correct marker: trailing `*` or `[correct]` (stripped from stored option text)
/// - Explanation: line starting with `Explanation:` or `// `
pub fn parse_bulk_questions_text(
    raw_text: &str,
    defaults: &BulkImportDefaults,
) -> BulkParseResult {
    let mut parsed = Vec::new();
    let mut warnings = Vec::new();

    let normalized = raw_text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.lines().collect();

    let mut i = 0usize;
    let mut current_stem: Option<String> = None;
    let mut current_code: Option<String> = None;
    let mut current_lang: Option<String> = None;
    let mut current_options: Vec<String> = Vec::new();
    let mut current_explanation: Vec<String> = Vec::new();

    let flush = |parsed: &mut Vec<QuestionPayload>,
                 warnings: &mut Vec<ParseWarning>,
                 current_stem: &mut Option<String>,
                 current_code: &mut Option<String>,
                 current_lang: &mut Option<String>,
                 current_options: &mut Vec<String>,
                 current_explanation: &mut Vec<String>| {
        if let Some(stem) = current_stem.take() {
            let idx = parsed.len();
            if let Some(draft) = finalize_draft(
                idx,
                stem,
                current_code.take(),
                current_lang.take(),
                std::mem::take(current_options),
                std::mem::take(current_explanation),
                defaults,
                warnings,
            ) {
                parsed.push(draft);
            }
        }
    };

    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();

        // Check if this starts a new numbered question (only when not inside <q> or ```)
        if let Some(caps) = re_question_start().captures(line) {
            flush(
                &mut parsed,
                &mut warnings,
                &mut current_stem,
                &mut current_code,
                &mut current_lang,
                &mut current_options,
                &mut current_explanation,
            );

            let mut stem_buf = caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string();

            // Check for multiline <q>...</q> block starting on this line
            if stem_buf.to_ascii_lowercase().contains("<q>")
                && !stem_buf.to_ascii_lowercase().contains("</q>")
            {
                i += 1;
                while i < lines.len() {
                    stem_buf.push('\n');
                    stem_buf.push_str(lines[i]);
                    if lines[i].to_ascii_lowercase().contains("</q>") {
                        break;
                    }
                    i += 1;
                }
            } else if stem_buf.contains("```") && stem_buf.matches("```").count() < 2 {
                i += 1;
                while i < lines.len() {
                    stem_buf.push('\n');
                    stem_buf.push_str(lines[i]);
                    if lines[i].contains("```") {
                        break;
                    }
                    i += 1;
                }
            }

            // Unwrap <q>...</q> tags if present
            let unwrapped = if let Some(qcaps) = re_q_block().captures(&stem_buf) {
                let inner = qcaps.get(1).map(|m| m.as_str()).unwrap_or("").trim();
                let before = re_q_block().replace(&stem_buf, "").trim().to_string();
                if before.is_empty() {
                    inner.to_string()
                } else {
                    format!("{}\n{}", before, inner)
                }
            } else {
                stem_buf
            };

            let (clean_stem, code, lang) = extract_fenced_code(&unwrapped);
            current_stem = Some(clean_stem);
            current_code = code;
            current_lang = lang;
            i += 1;
            continue;
        }

        // Ignore blank lines outside/inside questions
        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        // If we haven't started a question yet, skip preamble text
        if current_stem.is_none() {
            i += 1;
            continue;
        }

        // Multiline fenced code block immediately following the question stem (before options)
        if trimmed.starts_with("```") && current_options.is_empty() && current_code.is_none() {
            let mut fence_buf = String::from(line);
            if fence_buf.matches("```").count() < 2 {
                i += 1;
                while i < lines.len() {
                    fence_buf.push('\n');
                    fence_buf.push_str(lines[i]);
                    if lines[i].contains("```") {
                        break;
                    }
                    i += 1;
                }
            }
            let (_, code, lang) = extract_fenced_code(&fence_buf);
            current_code = code;
            current_lang = lang;
            i += 1;
            continue;
        }

        // Optional explanation line
        let lower = trimmed.to_ascii_lowercase();
        if let Some(rest) = trimmed
            .strip_prefix("//")
            .or_else(|| {
                if lower.starts_with("explanation:") {
                    Some(&trimmed["explanation:".len()..])
                } else if lower.starts_with("explain:") {
                    Some(&trimmed["explain:".len()..])
                } else {
                    None
                }
            })
        {
            let exp = rest.trim();
            if !exp.is_empty() {
                current_explanation.push(exp.to_string());
            }
            i += 1;
            continue;
        }

        // Otherwise treat as an answer option line
        current_options.push(trimmed.to_string());
        i += 1;
    }

    flush(
        &mut parsed,
        &mut warnings,
        &mut current_stem,
        &mut current_code,
        &mut current_lang,
        &mut current_options,
        &mut current_explanation,
    );

    BulkParseResult { parsed, warnings }
}

/// Imports a Refloow-compatible JSON array of questions into MCraft drafts.
pub fn parse_refloow_json_questions(
    json_text: &str,
    defaults: &BulkImportDefaults,
) -> Result<BulkParseResult, String> {
    let items: Vec<RefloowJsonQuestion> =
        serde_json::from_str(json_text).map_err(|e| format!("Invalid Refloow JSON: {e}"))?;
    let mut parsed = Vec::with_capacity(items.len());
    let mut warnings = Vec::new();

    for (idx, item) in items.into_iter().enumerate() {
        let mut correct_indices: Vec<usize> = item
            .correct
            .into_iter()
            .filter(|&c| c < item.options.len())
            .collect();
        correct_indices.sort_unstable();
        correct_indices.dedup();

        if item.options.len() < 2 {
            warnings.push(ParseWarning {
                question_index: idx,
                message: format!("Q{}: fewer than 2 options.", idx + 1),
            });
        }
        if correct_indices.is_empty() {
            warnings.push(ParseWarning {
                question_index: idx,
                message: format!("Q{}: no valid correct option indices.", idx + 1),
            });
        }

        let question_type = if correct_indices.len() >= 2 {
            "mcq_multi".to_string()
        } else {
            "mcq_single".to_string()
        };
        let answer_key = QuestionPayload::format_answer_key(&correct_indices);

        parsed.push(QuestionPayload {
            grade_level: defaults.grade_level,
            subject_code: defaults.subject_code.clone(),
            question_type,
            difficulty: defaults.difficulty.clone(),
            blooms_level: defaults.blooms_level.clone(),
            language_code: defaults.language_code.clone(),
            ncert_chapter_id: defaults.ncert_chapter_id.clone(),
            marks: item.marks.unwrap_or(defaults.marks),
            stem: item.question.trim().to_string(),
            options: item.options,
            answer_key,
            rubric_keywords: Vec::new(),
            version: 1,
            status: "ready".to_string(),
            parent_question_id: None,
            correct_option_indices: correct_indices,
            code_block: item.code.filter(|c| !c.trim().is_empty()),
            code_language: item.code_language.filter(|l| !l.trim().is_empty()),
            explanation: item.explanation.filter(|e| !e.trim().is_empty()),
            image_relpath: None,
            bank_id: None,
            category_id: None,
            tags: Vec::new(),
            ncert_lo_code: None,
            secondary_language_code: None,
            secondary_stem: None,
            secondary_options: Vec::new(),
            numerical_answer: None,
            numerical_tolerance: None,
            matching_pairs: Vec::new(),
            diagram: None,
            solution_diagram: None,
        });
    }

    Ok(BulkParseResult { parsed, warnings })
}

/// Normalizes a question stem (Unicode NFC, lowercase, stripped punctuation/whitespace)
/// while preserving KaTeX tokens and Indic characters for SHA-256 deduplication.
pub fn normalize_stem_for_dedup(stem: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let nfc: String = stem.nfc().collect();
    let mut out = String::with_capacity(nfc.len());
    let mut prev_space = false;
    for ch in nfc.chars() {
        if ch.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else if ch.is_alphanumeric() || ch == '$' || ch == '\\' || (ch as u32) >= 0x0900 {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_space = false;
        }
    }
    out.trim().to_string()
}

/// Emits a Refloow-compatible JSON array from MCraft questions.
pub fn emit_refloow_json(questions: &[QuestionPayload]) -> Vec<RefloowJsonQuestion> {
    questions
        .iter()
        .map(|q| RefloowJsonQuestion {
            question: q.stem.clone(),
            code: q.code_block.clone(),
            code_language: q.code_language.clone(),
            options: q.options.clone(),
            correct: q.effective_correct_indices(),
            explanation: q.explanation.clone(),
            marks: Some(q.marks),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_single_multi_multiline_and_code() {
        let raw = r#"
1. Which planet is known as the Red Planet?
• Earth
• Mars *
• Jupiter
• Venus
Explanation: Iron oxide gives Mars its reddish color.

2) <q>Consider the following Python snippet:
What does it print?</q>
```python
print(2 ** 3)
```
A. 6
B. 8 [correct]
C. 9
// Exponentiation operator ** computes 2^3.

3. Which of the following are prime numbers?
- 2 *
- 3 *
- 4
- 5 *
"#;
        let res = parse_bulk_questions_text(raw, &BulkImportDefaults::default());
        assert_eq!(res.parsed.len(), 3);
        assert!(res.warnings.is_empty(), "unexpected warnings: {:?}", res.warnings);

        let q1 = &res.parsed[0];
        assert_eq!(q1.question_type, "mcq_single");
        assert_eq!(q1.correct_option_indices, vec![1]);
        assert_eq!(q1.answer_key, "B");
        assert_eq!(q1.options[1], "Mars");
        assert_eq!(
            q1.explanation.as_deref(),
            Some("Iron oxide gives Mars its reddish color.")
        );

        let q2 = &res.parsed[1];
        assert_eq!(q2.code_language.as_deref(), Some("python"));
        assert_eq!(q2.code_block.as_deref(), Some("print(2 ** 3)"));
        assert_eq!(q2.correct_option_indices, vec![1]);
        assert_eq!(q2.options[1], "8");
        assert!(q2.stem.contains("What does it print?"));

        let q3 = &res.parsed[2];
        assert_eq!(q3.question_type, "mcq_multi");
        assert_eq!(q3.correct_option_indices, vec![0, 1, 3]);
        assert_eq!(q3.answer_key, "A,B,D");
    }

    #[test]
    fn test_parse_indic_utf8_and_warnings() {
        let raw = r#"
1. ಕರ್ನಾಟಕದ ರಾಜಧಾನಿ ಯಾವುದು?
• ಮೈಸೂರು
• ಬೆಂಗಳೂರು *
• ಹುಬ್ಬಳ್ಳಿ
2. द्विघात समीकरण $x^2 - 4 = 0$ का हल क्या है?
(a) 2
"#;
        let res = parse_bulk_questions_text(raw, &BulkImportDefaults::default());
        assert_eq!(res.parsed.len(), 2);
        assert_eq!(res.parsed[0].options[1], "ಬೆಂಗಳೂರು");
        assert_eq!(res.parsed[0].correct_option_indices, vec![1]);
        // Q2 has < 2 options AND 0 correct answers -> 2 warnings
        assert_eq!(res.warnings.len(), 2);
    }

    #[test]
    fn test_refloow_json_roundtrip() {
        let json = r#"[
            {"question":"2+2=?","options":["3","4","5"],"correct":[1],"explanation":"Basic math"}
        ]"#;
        let res = parse_refloow_json_questions(json, &BulkImportDefaults::default()).unwrap();
        assert_eq!(res.parsed.len(), 1);
        assert_eq!(res.parsed[0].answer_key, "B");
        let emitted = emit_refloow_json(&res.parsed);
        assert_eq!(emitted[0].correct, vec![1]);
        assert_eq!(emitted[0].question, "2+2=?");
    }
}
