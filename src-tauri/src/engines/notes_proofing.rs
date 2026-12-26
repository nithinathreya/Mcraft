//! Pure-Rust offline writing analytics, Markdown structure extraction, unified proofing
//! (fast line-indexed rules + MCraft's `harper-core` / `Rust_Grammar` engine),
//! smart paste conversion, and styled HTML / ePub XHTML export compilers.

use crate::domain::prepare_notes::{
    AnnotationItem, FrequentWord, NoteStats, NoteWritingAnalysis, OutlineItem, ProofingIssue,
};
use crate::engines::grammar_engine::analyze_writing_full;
use crate::engines::indic_proofread;
use crate::storage::db::DbPool;
use std::collections::HashMap;

const STOP_WORDS: &[&str] = &[
    "the", "and", "that", "have", "for", "not", "with", "you", "this", "but", "his", "from",
    "they", "say", "her", "she", "will", "one", "all", "would", "there", "their", "what", "out",
    "about", "who", "get", "which", "when", "make", "can", "like", "time", "just", "him", "know",
    "take", "into", "your", "some", "could", "them", "see", "other", "than", "then", "now", "only",
    "come", "its", "over", "also", "back", "after", "use", "two", "how", "our", "work", "first",
    "well", "way", "even", "new", "want", "because", "any", "these", "give", "most", "were",
    "been", "are", "was", "has", "had", "does", "did", "very", "more", "such", "many", "where",
    "each", "being", "through", "between", "under", "while", "should",
];

/// Strip `%%...%%` inline comments and `++...++` inline annotations for clean word counts and exports.
pub fn strip_inline_notes(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    let bytes = md.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    while i < len {
        if i + 1 < len && bytes[i] == b'%' && bytes[i + 1] == b'%' {
            if let Some(end) = md[i + 2..].find("%%") {
                i += 2 + end + 2;
                continue;
            }
        }
        if i + 1 < len && bytes[i] == b'+' && bytes[i + 1] == b'+' {
            if let Some(end) = md[i + 2..].find("++") {
                i += 2 + end + 2;
                continue;
            }
        }
        let Some(ch) = md[i..].chars().next() else {
            break;
        };
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

pub fn make_preview_snippet(md: &str) -> String {
    let cleaned = strip_inline_notes(md);
    let mut lines: Vec<&str> = Vec::new();
    for line in cleaned.lines() {
        let trimmed = line.trim().trim_start_matches('#').trim();
        if !trimmed.is_empty() && !trimmed.starts_with("```") && !trimmed.starts_with("---") {
            lines.push(trimmed);
            if lines.len() >= 6 {
                break;
            }
        }
    }
    let joined = lines.join(" ");
    if joined.chars().count() > 280 {
        format!("{}…", joined.chars().take(280).collect::<String>())
    } else {
        joined
    }
}

pub fn compute_note_stats(md: &str) -> NoteStats {
    let clean = strip_inline_notes(md);
    let words_vec: Vec<&str> = clean.split_whitespace().collect();
    let words = words_vec.len();
    let chars_with_spaces = clean.chars().count();
    let chars_no_spaces = clean.chars().filter(|c| !c.is_whitespace()).count();
    let sentences = clean
        .chars()
        .filter(|c| matches!(c, '.' | '!' | '?' | '।'))
        .count()
        .max(if words > 0 { 1 } else { 0 });
    let paragraphs = clean
        .split("\n\n")
        .filter(|p| !p.trim().is_empty())
        .count();

    let mut freq: HashMap<String, usize> = HashMap::new();
    for raw in words_vec {
        let w = raw
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        if w.chars().count() >= 4 && !STOP_WORDS.contains(&w.as_str()) {
            *freq.entry(w).or_insert(0) += 1;
        }
    }
    let mut freq_vec: Vec<FrequentWord> = freq
        .into_iter()
        .map(|(word, count)| FrequentWord { word, count })
        .collect();
    freq_vec.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.word.cmp(&b.word)));
    freq_vec.truncate(8);

    NoteStats {
        words,
        chars_with_spaces,
        chars_no_spaces,
        sentences,
        paragraphs,
        estimated_pages: (words as f32 / 250.0 * 10.0).round() / 10.0,
        reading_minutes: (words as f32 / 200.0 * 10.0).round() / 10.0,
        frequent_words: freq_vec,
    }
}

pub fn extract_outline(md: &str) -> Vec<OutlineItem> {
    let mut items = Vec::new();
    let mut in_fence = false;
    for (idx, line) in md.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && trimmed.chars().nth(hashes) == Some(' ') {
            let title = trimmed[hashes..].trim().to_string();
            if !title.is_empty() {
                items.push(OutlineItem {
                    level: hashes as u8,
                    title,
                    line: idx + 1,
                });
            }
        }
    }
    items
}

pub fn extract_annotations(md: &str) -> Vec<AnnotationItem> {
    let mut out = Vec::new();
    for (idx, line) in md.lines().enumerate() {
        let ln = idx + 1;
        let trimmed = line.trim();
        if trimmed.starts_with("[^") {
            if let Some(pos) = trimmed.find("]:") {
                out.push(AnnotationItem {
                    kind: "footnote".into(),
                    text: trimmed[pos + 2..].trim().to_string(),
                    line: ln,
                });
            }
        }
        extract_delimited(line, "%%", "comment", ln, &mut out);
        extract_delimited(line, "++", "annotation", ln, &mut out);
    }
    out
}

fn extract_delimited(
    line: &str,
    delim: &str,
    kind: &str,
    ln: usize,
    out: &mut Vec<AnnotationItem>,
) {
    let mut rest = line;
    while let Some(start) = rest.find(delim) {
        let after = &rest[start + delim.len()..];
        if let Some(end) = after.find(delim) {
            let inner = after[..end].trim();
            if !inner.is_empty() {
                out.push(AnnotationItem {
                    kind: kind.into(),
                    text: inner.to_string(),
                    line: ln,
                });
            }
            rest = &after[end + delim.len()..];
        } else {
            break;
        }
    }
}

pub fn extract_wiki_links(md: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut rest = md;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        if let Some(end) = after.find("]]") {
            let target = after[..end].trim();
            if !target.is_empty() && !links.iter().any(|l: &String| l.eq_ignore_ascii_case(target)) {
                links.push(target.to_string());
            }
            rest = &after[end + 2..];
        } else {
            break;
        }
    }
    links
}

pub fn extract_images(md: &str) -> Vec<(String, String)> {
    let mut imgs = Vec::new();
    let mut rest = md;
    while let Some(start) = rest.find("![") {
        let after = &rest[start + 2..];
        if let Some(mid) = after.find("](") {
            let caption = after[..mid].trim().to_string();
            let after_url = &after[mid + 2..];
            if let Some(end) = after_url.find(')') {
                let url = after_url[..end].trim().to_string();
                if !url.is_empty() {
                    imgs.push((caption, url));
                }
                rest = &after_url[end + 1..];
                continue;
            }
        }
        rest = after;
    }
    imgs
}

const TYPO_REPLACEMENTS: &[(&str, &str)] = &[
    ("dont", "don't"),
    ("cant", "can't"),
    ("wont", "won't"),
    ("didnt", "didn't"),
    ("doesnt", "doesn't"),
    ("isnt", "isn't"),
    ("arent", "aren't"),
    ("wasnt", "wasn't"),
    ("recieve", "receive"),
    ("seperate", "separate"),
    ("definately", "definitely"),
    ("alot", "a lot"),
    ("teh", "the"),
    ("becuase", "because"),
    ("occured", "occurred"),
    ("untill", "until"),
    ("wich", "which"),
    ("thier", "their"),
];

const WORDY_PHRASES: &[(&str, &str, &str)] = &[
    ("in order to", "to", "Concise phrasing"),
    ("very unique", "unique", "Redundant modifier"),
    ("due to the fact that", "because", "Wordy connector"),
    ("at this point in time", "now", "Wordy phrase"),
    ("in the event that", "if", "Wordy phrase"),
    ("for the purpose of", "for", "Wordy phrase"),
    ("should of", "should have", "Grammar: use 'have'"),
    ("could of", "could have", "Grammar: use 'have'"),
    ("would of", "would have", "Grammar: use 'have'"),
];

fn has_english_prose(text: &str) -> bool {
    text.split_whitespace()
        .filter(|w| {
            let alpha = w.chars().filter(|c| c.is_ascii_alphabetic()).count();
            alpha >= 2
        })
        .count()
        >= 3
}

pub fn contains_indic_script(text: &str) -> bool {
    text.chars().any(|c| {
        let u = c as u32;
        (0x0900..=0x0D7F).contains(&u) || (0x0600..=0x06FF).contains(&u)
    })
}

pub fn proof_note_text(
    md: &str,
    language_code: &str,
    include_deep_grammar: bool,
) -> NoteWritingAnalysis {
    proof_note_text_with_pool(md, language_code, include_deep_grammar, None)
}

pub fn proof_note_text_with_pool(
    md: &str,
    language_code: &str,
    include_deep_grammar: bool,
    pool: Option<&DbPool>,
) -> NoteWritingAnalysis {
    let stats = compute_note_stats(md);
    let outline = extract_outline(md);
    let annotations = extract_annotations(md);
    let wiki_links = extract_wiki_links(md);
    let images = extract_images(md);

    let mut issues: Vec<ProofingIssue> = Vec::new();
    let mut seq = 1_usize;
    let mut in_fence = false;

    for (idx, line) in md.lines().enumerate() {
        let ln = idx + 1;
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || trimmed.is_empty() || trimmed.starts_with("<!--") {
            continue;
        }

        // Double spaces (outside leading indent)
        let after_indent = line.trim_start();
        if after_indent.contains("  ") {
            issues.push(ProofingIssue {
                id: format!("pr_{seq}"),
                kind: "spacing".into(),
                message: "Multiple consecutive spaces found.".into(),
                line: ln,
                original: "  ".into(),
                suggestion: Some(" ".into()),
                engine: "mcraft-rules".into(),
            });
            seq += 1;
        }

        // Space before punctuation
        for punct in [",", ".", "!", "?"] {
            let pat = format!(" {punct}");
            if after_indent.contains(&pat) {
                issues.push(ProofingIssue {
                    id: format!("pr_{seq}"),
                    kind: "spacing".into(),
                    message: format!("Remove space before '{punct}'."),
                    line: ln,
                    original: pat,
                    suggestion: Some(punct.into()),
                    engine: "mcraft-rules".into(),
                });
                seq += 1;
            }
        }

        // Standalone lowercase "i"
        if line.contains(" i ") {
            issues.push(ProofingIssue {
                id: format!("pr_{seq}"),
                kind: "grammar".into(),
                message: "Capitalize the pronoun 'I'.".into(),
                line: ln,
                original: " i ".into(),
                suggestion: Some(" I ".into()),
                engine: "mcraft-rules".into(),
            });
            seq += 1;
        }

        // Lowercase sentence start after heading/plain line
        if !trimmed.starts_with('#')
            && !trimmed.starts_with('-')
            && !trimmed.starts_with('*')
            && !trimmed.starts_with('>')
            && !trimmed.starts_with('|')
            && !trimmed.starts_with('[')
            && !trimmed.starts_with('%')
            && !trimmed.starts_with('+')
        {
            if let Some(first) = trimmed.chars().next() {
                if first.is_ascii_lowercase() {
                    let cap = first.to_ascii_uppercase();
                    let word: String = trimmed
                        .chars()
                        .take_while(|c| c.is_ascii_alphabetic())
                        .collect();
                    if word.len() >= 2 && !word.starts_with("http") {
                        let fixed = format!("{cap}{}", &word[1..]);
                        issues.push(ProofingIssue {
                            id: format!("pr_{seq}"),
                            kind: "grammar".into(),
                            message: "Sentence should start with a capital letter.".into(),
                            line: ln,
                            original: word,
                            suggestion: Some(fixed),
                            engine: "mcraft-rules".into(),
                        });
                        seq += 1;
                    }
                }
            }
        }

        // Common typos / contractions
        let lower_line = line.to_ascii_lowercase();
        for &(bad, good) in TYPO_REPLACEMENTS {
            if contains_word(&lower_line, bad) {
                issues.push(ProofingIssue {
                    id: format!("pr_{seq}"),
                    kind: "spelling".into(),
                    message: format!("Did you mean \"{good}\"?"),
                    line: ln,
                    original: bad.into(),
                    suggestion: Some(good.into()),
                    engine: "mcraft-rules".into(),
                });
                seq += 1;
            }
        }

        // Wordy phrases / modal "of"
        for &(phrase, rep, msg) in WORDY_PHRASES {
            if lower_line.contains(phrase) {
                issues.push(ProofingIssue {
                    id: format!("pr_{seq}"),
                    kind: if msg.starts_with("Grammar") {
                        "grammar".into()
                    } else {
                        "style".into()
                    },
                    message: format!("{msg}: replace \"{phrase}\" with \"{rep}\"."),
                    line: ln,
                    original: phrase.into(),
                    suggestion: Some(rep.into()),
                    engine: "mcraft-rules".into(),
                });
                seq += 1;
            }
        }

        // Repeated consecutive words
        let toks: Vec<&str> = trimmed.split_whitespace().collect();
        for pair in toks.windows(2) {
            let a = pair[0].trim_matches(|c: char| !c.is_alphabetic());
            let b = pair[1].trim_matches(|c: char| !c.is_alphabetic());
            if a.len() >= 2 && a.eq_ignore_ascii_case(b) {
                issues.push(ProofingIssue {
                    id: format!("pr_{seq}"),
                    kind: "repetition".into(),
                    message: format!("Repeated word \"{a}\"."),
                    line: ln,
                    original: format!("{} {}", pair[0], pair[1]),
                    suggestion: Some(pair[0].to_string()),
                    engine: "mcraft-rules".into(),
                });
                seq += 1;
            }
        }

        // Long paragraph warning (> 38 words)
        if toks.len() > 38 && !trimmed.starts_with('|') {
            issues.push(ProofingIssue {
                id: format!("pr_{seq}"),
                kind: "style".into(),
                message: format!("Long sentence/paragraph ({} words). Consider splitting for readability.", toks.len()),
                line: ln,
                original: String::new(),
                suggestion: None,
                engine: "mcraft-rules".into(),
            });
            seq += 1;
        }

        // Indic proofreading (MIPA + StarDict headwords) on lines containing Indic script
        if contains_indic_script(trimmed) {
            let lang_hint = if language_code.trim().is_empty() || language_code == "en" {
                None
            } else {
                Some(language_code)
            };
            let res = indic_proofread::proofread_plain_text(pool, lang_hint, trimmed);
            let suggested = res.text.trim();
            if !suggested.is_empty()
                && suggested != trimmed
                && (res.viterbi_joins_applied > 0 || res.akshara_repairs_applied > 0)
            {
                let msg = if res.viterbi_joins_applied > 0 {
                    format!(
                        "Indic proofreading suggests rejoining/repairing ({} join(s), {} repair(s)).",
                        res.viterbi_joins_applied, res.akshara_repairs_applied
                    )
                } else {
                    "Indic proofreading detected corrupted/legacy glyph encoding.".into()
                };
                issues.push(ProofingIssue {
                    id: format!("pr_{seq}"),
                    kind: "indic".into(),
                    message: msg,
                    line: ln,
                    original: trimmed.to_string(),
                    suggestion: Some(suggested.to_string()),
                    engine: "indic-stardict".into(),
                });
                seq += 1;
            }
        }
    }

    let mut flesch_reading_ease = None;
    let mut flesch_kincaid_grade = None;
    let mut passive_voice_count = 0;
    let mut style_score = None;

    let cleaned = strip_inline_notes(md);
    if include_deep_grammar && stats.words >= 3 && has_english_prose(&cleaned) {
        if let Ok(report) = analyze_writing_full(&cleaned, "en") {
            flesch_reading_ease = Some(report.flesch_reading_ease as f32);
            flesch_kincaid_grade = Some(report.flesch_kincaid_grade as f32);
            passive_voice_count = report.passive_voice_count;
            style_score = Some(report.style_score as f32);
            for diag in report.diagnostics.into_iter().take(25) {
                let ln = char_offset_to_line(&cleaned, diag.start_char);
                let orig = slice_chars(&cleaned, diag.start_char, diag.end_char);
                let kind = if diag.rule_id.contains("Passive") {
                    "passive"
                } else if diag.severity == "error" {
                    "spelling"
                } else if diag.engine == "harper-core" {
                    "grammar"
                } else {
                    "style"
                };
                if issues
                    .iter()
                    .any(|i| i.line == ln && i.message.eq_ignore_ascii_case(&diag.message))
                {
                    continue;
                }
                issues.push(ProofingIssue {
                    id: format!("pr_{seq}"),
                    kind: kind.into(),
                    message: diag.message,
                    line: ln,
                    original: orig,
                    suggestion: diag.suggestions.into_iter().next(),
                    engine: diag.engine,
                });
                seq += 1;
            }
        }
    }

    NoteWritingAnalysis {
        stats,
        outline,
        annotations,
        wiki_links,
        images,
        issues,
        flesch_reading_ease,
        flesch_kincaid_grade,
        passive_voice_count,
        style_score,
    }
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let before_ok = abs == 0
            || !haystack[..abs]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric());
        let end = abs + needle.len();
        let after_ok = end == haystack.len()
            || !haystack[end..]
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric());
        if before_ok && after_ok {
            return true;
        }
        start = abs + needle.len();
    }
    false
}

fn char_offset_to_line(text: &str, offset: usize) -> usize {
    let mut line = 1;
    for (i, ch) in text.chars().enumerate() {
        if i >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
        }
    }
    line
}

fn slice_chars(text: &str, start: usize, end: usize) -> String {
    text.chars().skip(start).take(end.saturating_sub(start)).collect()
}

pub fn apply_proofing_fix(text: &str, issue: &ProofingIssue) -> String {
    let Some(rep) = issue.suggestion.as_deref() else {
        return text.to_string();
    };
    if issue.original.is_empty() {
        return text.to_string();
    }
    let mut lines: Vec<String> = text.lines().map(|s| s.to_string()).collect();
    if issue.line == 0 || issue.line > lines.len() {
        return text.to_string();
    }
    let idx = issue.line - 1;
    if lines[idx].contains(&issue.original) {
        lines[idx] = lines[idx].replacen(&issue.original, rep, 1);
    } else {
        let lower_line = lines[idx].to_ascii_lowercase();
        let lower_orig = issue.original.to_ascii_lowercase();
        if let Some(pos) = lower_line.find(&lower_orig) {
            lines[idx].replace_range(pos..pos + lower_orig.len(), rep);
        }
    }
    lines.join("\n")
}

pub fn apply_writing_transform(text: &str, kind: &str) -> String {
    match kind {
        "proofread" => {
            let mut out = text.to_string();
            let analysis = proof_note_text(&out, "en", true);
            for issue in analysis.issues {
                if issue.suggestion.is_some() {
                    out = apply_proofing_fix(&out, &issue);
                }
            }
            out
        }
        "tighten" => {
            let mut out = text.to_string();
            for &(phrase, rep, _) in WORDY_PHRASES {
                out = out.replace(phrase, rep);
            }
            while out.contains("  ") {
                out = out.replace("  ", " ");
            }
            out
        }
        "summarize" => {
            let clean = strip_inline_notes(text);
            let mut bullets: Vec<String> = Vec::new();
            for line in clean.lines() {
                let t = line.trim();
                if t.starts_with('#') || t.len() < 12 {
                    continue;
                }
                if let Some(sent) = t.split('.').next() {
                    let s = sent.trim();
                    if s.len() >= 12 {
                        bullets.push(format!("- {s}."));
                    }
                }
                if bullets.len() >= 5 {
                    break;
                }
            }
            if bullets.is_empty() {
                text.to_string()
            } else {
                format!("{text}\n\n## Key Takeaways\n{}\n", bullets.join("\n"))
            }
        }
        _ => text.to_string(),
    }
}

/// Compile clean HTML with one of 4 MCraft style presets: classic | modern | academic | manuscript.
pub fn render_styled_html(
    title: &str,
    md: &str,
    preset: &str,
    custom_css: &str,
    print_ready: bool,
) -> String {
    let clean = strip_inline_notes(md);
    let body = markdown_to_html_body(&clean);
    let preset_css = match preset {
        "modern" => "body{font-family:system-ui,-apple-system,sans-serif;max-width:740px;margin:40px auto;padding:0 24px;line-height:1.65;color:#18181b;} h1{font-size:2rem;border-bottom:2px solid #e4e4e7;padding-bottom:8px;} h2{font-size:1.35rem;margin-top:1.8rem;}",
        "academic" => "body{font-family:Georgia,'Times New Roman',serif;max-width:760px;margin:48px auto;padding:0 28px;line-height:1.75;color:#111827;text-align:justify;} h1{text-align:center;font-size:1.8rem;} h2{font-size:1.2rem;text-transform:uppercase;letter-spacing:0.04em;margin-top:2rem;}",
        "manuscript" => "body{font-family:'Courier New',monospace;max-width:780px;margin:48px auto;padding:0 28px;line-height:2;color:#1f2937;} h1{text-align:center;text-decoration:underline;}",
        _ => "body{font-family:Georgia,serif;max-width:700px;margin:48px auto;padding:0 24px;line-height:1.7;color:#27241d;background:#faf8f5;} h1{font-size:2rem;color:#c45630;} h2{font-size:1.35rem;margin-top:1.8rem;}",
    };
    let print_css = if print_ready {
        "@media print { body { background: #fff; margin: 0; max-width: none; } h1,h2,h3 { page-break-after: avoid; } pre,blockquote,table { page-break-inside: avoid; } }"
    } else {
        ""
    };
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title><style>{preset_css} pre{{background:#f3f4f6;padding:12px;border-radius:6px;overflow-x:auto;}} code{{font-family:ui-monospace,monospace;font-size:0.9em;}} blockquote{{border-left:3px solid #9ca3af;margin:12px 0;padding-left:14px;color:#4b5563;}} table{{border-collapse:collapse;width:100%;margin:16px 0;}} th,td{{border:1px solid #d1d5db;padding:6px 10px;text-align:left;}} {print_css} {custom_css}</style></head><body><h1>{}</h1>{body}</body></html>",
        escape_html(title),
        escape_html(title),
    )
}

pub fn render_epub_xhtml(title: &str, md: &str, custom_css: &str) -> String {
    let clean = strip_inline_notes(md);
    let body = markdown_to_html_body(&clean);
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><!DOCTYPE html><html xmlns=\"http://www.w3.org/1999/xhtml\" lang=\"en\"><head><meta charset=\"utf-8\"/><title>{}</title><style>body{{font-family:serif;line-height:1.65;}} {custom_css}</style></head><body><h1>{}</h1>{body}</body></html>",
        escape_html(title),
        escape_html(title),
    )
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn markdown_to_html_body(md: &str) -> String {
    let mut html = String::new();
    let mut in_code = false;
    let mut in_list = false;
    for line in md.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            if in_code {
                html.push_str("</code></pre>\n");
            } else {
                if in_list {
                    html.push_str("</ul>\n");
                    in_list = false;
                }
                html.push_str("<pre><code>");
            }
            in_code = !in_code;
            continue;
        }
        if in_code {
            html.push_str(&escape_html(line));
            html.push('\n');
            continue;
        }
        if t.is_empty() {
            if in_list {
                html.push_str("</ul>\n");
                in_list = false;
            }
            continue;
        }
        if t == "---" {
            html.push_str("<hr/>\n");
            continue;
        }
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && t.chars().nth(hashes) == Some(' ') {
            if in_list {
                html.push_str("</ul>\n");
                in_list = false;
            }
            let content = escape_html(t[hashes..].trim());
            html.push_str(&format!("<h{hashes}>{content}</h{hashes}>\n"));
        } else if let Some(item) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            if !in_list {
                html.push_str("<ul>\n");
                in_list = true;
            }
            html.push_str(&format!("<li>{}</li>\n", inline_format(item)));
        } else if let Some(q) = t.strip_prefix("> ") {
            html.push_str(&format!("<blockquote>{}</blockquote>\n", inline_format(q)));
        } else {
            html.push_str(&format!("<p>{}</p>\n", inline_format(t)));
        }
    }
    if in_list {
        html.push_str("</ul>\n");
    }
    if in_code {
        html.push_str("</code></pre>\n");
    }
    html
}

fn inline_format(s: &str) -> String {
    let mut out = escape_html(s);
    // Bold **text**
    while let Some(a) = out.find("**") {
        if let Some(b) = out[a + 2..].find("**") {
            let inner = out[a + 2..a + 2 + b].to_string();
            out.replace_range(a..a + 4 + b, &format!("<strong>{inner}</strong>"));
        } else {
            break;
        }
    }
    // Highlight ==text==
    while let Some(a) = out.find("==") {
        if let Some(b) = out[a + 2..].find("==") {
            let inner = out[a + 2..a + 2 + b].to_string();
            out.replace_range(a..a + 4 + b, &format!("<mark>{inner}</mark>"));
        } else {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stats_outline_annotations_and_wikilinks() {
        let md = "# Unit 1\n\nThis is a [[Photosynthesis]] note. %%hidden comment%% ++check rubric++\n\n## Details\n\n[^1]: NCERT Class 10\n![Diagram](https://example.com/d.png)\n";
        let st = compute_note_stats(md);
        assert!(st.words >= 6);
        let outline = extract_outline(md);
        assert_eq!(outline.len(), 2);
        assert_eq!(outline[0].level, 1);
        assert_eq!(outline[1].level, 2);
        let anns = extract_annotations(md);
        assert_eq!(anns.len(), 3);
        assert_eq!(extract_wiki_links(md), vec!["Photosynthesis"]);
        assert_eq!(extract_images(md).len(), 1);
    }

    #[test]
    fn test_proofing_and_fix_in_place() {
        let bad = "this is  a recieve test , and i dont know why why we should of gone.";
        let res = proof_note_text(bad, "en", false);
        assert!(!res.issues.is_empty());
        let fixed = apply_writing_transform(bad, "proofread");
        assert!(fixed.contains("receive"));
        assert!(fixed.contains("don't"));
        assert!(fixed.contains("should have"));
    }

    #[test]
    fn test_harper_runs_on_bilingual_note() {
        let md = "नमस्ते students. This is a recieve test for the lesson.";
        let res = proof_note_text(md, "hi", true);
        assert!(
            res.flesch_reading_ease.is_some(),
            "Expected Harper/Rust_Grammar readability metrics on bilingual note"
        );
        assert!(
            res.issues.iter().any(|i| i.engine == "harper-core"),
            "Expected harper-core diagnostics in {:?}",
            res.issues
        );
    }

    #[test]
    fn test_styled_html_and_epub_strip_annotations() {
        let md = "# Lesson\n\nHello **world** %%secret%% ++review++ ==key==";
        let html = render_styled_html("Lesson", md, "academic", "", true);
        assert!(html.contains("<strong>world</strong>"));
        assert!(html.contains("<mark>key</mark>"));
        assert!(!html.contains("secret"));
        assert!(!html.contains("review"));
        let xhtml = render_epub_xhtml("Lesson", md, "");
        assert!(xhtml.contains("application/xhtml") || xhtml.contains("http://www.w3.org/1999/xhtml"));
        assert!(!xhtml.contains("secret"));
    }
}
