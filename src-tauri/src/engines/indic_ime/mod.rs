//! MCraft Clean-Room Pure-Rust Indic IME Engine (100% MIT, zero copyleft).
//! Supports all 22 Scheduled Indian Languages (including RTL Urdu/Kashmiri/Sindhi,
//! Ol Chiki Santali, and Meitei Mayek Manipuri) with SQLCipher adaptive learning.

pub mod candidate_ranker;
pub mod persian_arabic;
pub mod phonetic_rules;
pub mod reverse_engine;
pub mod script_spec;

#[cfg(test)]
mod tests;

use crate::domain::indic_ime::{IndicCandidate, IndicLanguageInfo};
use crate::error::AppError;
use crate::storage::db::DbPool;
use candidate_ranker::{query_lexicon, rank_candidates};
use chrono::Utc;
use persian_arabic::transliterate_non_brahmic;
use phonetic_rules::transliterate_word_brahmic;
use reverse_engine::reverse_transliterate_text;
use rusqlite::params;
use script_spec::{lookup_language, SUPPORTED_LANGUAGES};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub fn language_count() -> usize {
    SUPPORTED_LANGUAGES.len()
}

pub fn list_languages(pool: Option<&DbPool>) -> Result<Vec<IndicLanguageInfo>, AppError> {
    let mut counts: HashMap<String, u64> = HashMap::new();
    if let Some(p) = pool {
        if let Ok(conn) = p.get() {
            if let Ok(mut stmt) =
                conn.prepare("SELECT lang_code, COUNT(*) FROM indic_lexicon GROUP BY lang_code")
            {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                }) {
                    for row in rows.flatten() {
                        counts.insert(row.0, row.1.max(0) as u64);
                    }
                }
            }
        }
    }
    Ok(SUPPORTED_LANGUAGES
        .iter()
        .map(|l| IndicLanguageInfo {
            code: l.code.to_string(),
            name: l.name.to_string(),
            native_name: l.native_name.to_string(),
            script: l.script_name.to_string(),
            rtl: l.rtl,
            learned_count: *counts.get(l.code).unwrap_or(&0),
        })
        .collect())
}

/// Pure algorithmic transliteration (without DB), useful for testing and fallback.
pub fn transliterate_pure(lang_code: &str, input: &str, limit: usize) -> Vec<(String, bool)> {
    let Some(lang) = lookup_language(lang_code) else {
        return Vec::new();
    };
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    // Handle multi-word phrases word-by-word using each word's top algorithmic pick.
    if trimmed.contains(char::is_whitespace) {
        let joined: Vec<String> = trimmed
            .split_whitespace()
            .map(|tok| {
                if let Some((w, _)) = transliterate_single_pure(lang, tok, 1).into_iter().next() {
                    w
                } else {
                    tok.to_string()
                }
            })
            .collect();
        return vec![(joined.join(" "), true)];
    }

    transliterate_single_pure(lang, trimmed, limit)
}

fn transliterate_single_pure(
    lang: &script_spec::LanguageSpec,
    word: &str,
    limit: usize,
) -> Vec<(String, bool)> {
    match lang.script {
        script_spec::ScriptId::PersoArabic
        | script_spec::ScriptId::OlChiki
        | script_spec::ScriptId::MeiteiMayek => transliterate_non_brahmic(lang.script, word)
            .into_iter()
            .enumerate()
            .map(|(i, w)| (w, i == 0))
            .collect(),
        _ => transliterate_word_brahmic(lang, word, limit),
    }
}

pub fn transliterate(
    pool: &DbPool,
    lang_code: &str,
    input: &str,
    limit: Option<u32>,
) -> Result<Vec<IndicCandidate>, AppError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let norm_code = lookup_language(lang_code)
        .map(|l| l.code)
        .unwrap_or("hi");
    let cap = limit.unwrap_or(9).clamp(1, 20) as usize;
    let dict_hits = query_lexicon(pool, norm_code, trimmed, cap).unwrap_or_default();
    let algo = transliterate_pure(norm_code, trimmed, cap);
    Ok(rank_candidates(dict_hits, algo, cap))
}

pub fn reverse_transliterate(lang_code: &str, indic_text: &str) -> Result<String, AppError> {
    let lang = lookup_language(lang_code).ok_or_else(|| {
        AppError::Validation(format!("Unsupported Indic language code: {lang_code}"))
    })?;
    Ok(reverse_transliterate_text(lang, indic_text))
}

pub fn learn_word(
    pool: &DbPool,
    lang_code: &str,
    roman_key: &str,
    indic_word: &str,
    source: &str,
) -> Result<(), AppError> {
    let lang = lookup_language(lang_code).ok_or_else(|| {
        AppError::Validation(format!("Unsupported Indic language code: {lang_code}"))
    })?;
    let word = indic_word.trim();
    if word.is_empty() {
        return Ok(());
    }
    let key = if roman_key.trim().is_empty() {
        reverse_transliterate_text(lang, word).to_ascii_lowercase()
    } else {
        roman_key.trim().to_ascii_lowercase()
    };
    if key.is_empty() {
        return Ok(());
    }
    let now = Utc::now().to_rfc3339();
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    conn.execute(
        "INSERT INTO indic_lexicon (lang_code, roman_key, indic_word, weight, source, updated_at)
         VALUES (?1, ?2, ?3, 1, ?4, ?5)
         ON CONFLICT(lang_code, roman_key, indic_word)
         DO UPDATE SET weight = weight + 1, updated_at = excluded.updated_at",
        params![lang.code, key, word, source, now],
    )?;
    Ok(())
}

pub fn unlearn_word(pool: &DbPool, lang_code: &str, indic_word: &str) -> Result<(), AppError> {
    let norm_code = lookup_language(lang_code)
        .map(|l| l.code)
        .unwrap_or(lang_code);
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    conn.execute(
        "DELETE FROM indic_lexicon WHERE lang_code = ?1 AND indic_word = ?2",
        params![norm_code, indic_word.trim()],
    )?;
    Ok(())
}

pub fn recent_learned(
    pool: &DbPool,
    lang_code: &str,
    page: u32,
    page_size: u32,
) -> Result<Vec<IndicCandidate>, AppError> {
    let norm_code = lookup_language(lang_code)
        .map(|l| l.code)
        .unwrap_or(lang_code);
    let ps = page_size.clamp(1, 200) as i64;
    let offset = page.saturating_sub(1) as i64 * ps;
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let mut stmt = conn.prepare(
        "SELECT indic_word, weight, source
         FROM indic_lexicon
         WHERE lang_code = ?1
         ORDER BY updated_at DESC, weight DESC
         LIMIT ?2 OFFSET ?3",
    )?;
    let rows = stmt.query_map(params![norm_code, ps, offset], |r| {
        Ok(IndicCandidate {
            word: r.get(0)?,
            weight: r.get(1)?,
            source: r.get(2)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn has_indic_or_rtl_char(word: &str) -> bool {
    word.chars().any(|c| {
        let cp = c as u32;
        (0x0900..=0x0D7F).contains(&cp)
            || (0x0600..=0x06FF).contains(&cp)
            || (0x1C50..=0x1C7F).contains(&cp)
            || (0xABC0..=0xABFF).contains(&cp)
    })
}

/// Bulk-extract unique Indic/RTL words from a textbook corpus and upsert into `indic_lexicon`
/// inside a single SQLite transaction.
pub fn train_from_text(pool: &DbPool, lang_code: &str, corpus: &str) -> Result<u64, AppError> {
    let lang = lookup_language(lang_code).ok_or_else(|| {
        AppError::Validation(format!("Unsupported Indic language code: {lang_code}"))
    })?;
    let mut freqs: HashMap<String, i64> = HashMap::new();
    for raw in corpus.split(|c: char| c.is_whitespace() || c.is_ascii_punctuation() || c == '।') {
        let w = raw.trim();
        if w.chars().count() >= 2 && has_indic_or_rtl_char(w) {
            *freqs.entry(w.to_string()).or_insert(0) += 1;
        }
    }
    if freqs.is_empty() {
        return Ok(0);
    }
    let now = Utc::now().to_rfc3339();
    let mut conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let tx = conn.transaction()?;
    let mut inserted = 0_u64;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO indic_lexicon (lang_code, roman_key, indic_word, weight, source, updated_at)
             VALUES (?1, ?2, ?3, ?4, 'ncert', ?5)
             ON CONFLICT(lang_code, roman_key, indic_word)
             DO UPDATE SET weight = weight + excluded.weight, updated_at = excluded.updated_at",
        )?;
        for (word, count) in freqs {
            let key = reverse_transliterate_text(lang, &word).to_ascii_lowercase();
            if key.is_empty() {
                continue;
            }
            stmt.execute(params![lang.code, key, word, count, now])?;
            inserted += 1;
        }
    }
    tx.commit()?;
    Ok(inserted)
}

/// Export learned dictionary for a language to a portable MIT `.tsv` or `.json` file.
pub fn export_glossary(pool: &DbPool, lang_code: &str, dest_path: &Path) -> Result<u64, AppError> {
    let norm_code = lookup_language(lang_code)
        .map(|l| l.code)
        .unwrap_or(lang_code);
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let mut stmt = conn.prepare(
        "SELECT roman_key, indic_word, weight, source
         FROM indic_lexicon
         WHERE lang_code = ?1
         ORDER BY weight DESC, indic_word ASC",
    )?;
    let rows: Vec<(String, String, i64, String)> = stmt
        .query_map(params![norm_code], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    if let Some(parent) = dest_path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let is_json = dest_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));

    let count = rows.len() as u64;
    if is_json {
        let payload: Vec<serde_json::Value> = rows
            .into_iter()
            .map(|(k, w, wt, src)| {
                serde_json::json!({
                    "lang_code": norm_code,
                    "roman_key": k,
                    "indic_word": w,
                    "weight": wt,
                    "source": src
                })
            })
            .collect();
        let text = serde_json::to_string_pretty(&payload)?;
        fs::write(dest_path, text)?;
    } else {
        let mut buf = String::from("roman_key\tindic_word\tweight\tsource\n");
        for (k, w, wt, src) in rows {
            buf.push_str(&format!("{k}\t{w}\t{wt}\t{src}\n"));
        }
        fs::write(dest_path, buf)?;
    }
    Ok(count)
}

/// Import a portable `.tsv` or `.json` vocabulary pack into SQLCipher `indic_lexicon`.
pub fn import_glossary(
    pool: &DbPool,
    lang_code: &str,
    source_path: &Path,
) -> Result<u64, AppError> {
    let lang = lookup_language(lang_code).ok_or_else(|| {
        AppError::Validation(format!("Unsupported Indic language code: {lang_code}"))
    })?;
    let content = fs::read_to_string(source_path)?;
    let now = Utc::now().to_rfc3339();
    let mut entries: Vec<(String, String, i64, String)> = Vec::new();

    if content.trim_start().starts_with('[') {
        let arr: Vec<serde_json::Value> = serde_json::from_str(&content)?;
        for item in arr {
            let word = item
                .get("indic_word")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if word.is_empty() {
                continue;
            }
            let key = item
                .get("roman_key")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| reverse_transliterate_text(lang, word).to_ascii_lowercase());
            let wt = item
                .get("weight")
                .and_then(|v| v.as_i64())
                .unwrap_or(1)
                .max(1);
            let src = item
                .get("source")
                .and_then(|v| v.as_str())
                .unwrap_or("pack")
                .to_string();
            entries.push((key, word.to_string(), wt, src));
        }
    } else {
        for (idx, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() || (idx == 0 && trimmed.starts_with("roman_key\t")) {
                continue;
            }
            let parts: Vec<&str> = trimmed.split('\t').collect();
            if parts.len() >= 2 {
                let key = parts[0].trim().to_ascii_lowercase();
                let word = parts[1].trim();
                let wt = parts
                    .get(2)
                    .and_then(|s| s.trim().parse::<i64>().ok())
                    .unwrap_or(1)
                    .max(1);
                let src = parts
                    .get(3)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "pack".to_string());
                if !key.is_empty() && !word.is_empty() {
                    entries.push((key, word.to_string(), wt, src));
                }
            }
        }
    }

    if entries.is_empty() {
        return Ok(0);
    }

    let mut conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let tx = conn.transaction()?;
    let mut imported = 0_u64;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO indic_lexicon (lang_code, roman_key, indic_word, weight, source, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(lang_code, roman_key, indic_word)
             DO UPDATE SET weight = weight + excluded.weight, updated_at = excluded.updated_at",
        )?;
        for (k, w, wt, src) in entries {
            stmt.execute(params![lang.code, k, w, wt, src, now])?;
            imported += 1;
        }
    }
    tx.commit()?;
    Ok(imported)
}
