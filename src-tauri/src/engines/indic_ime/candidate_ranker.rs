//! Ranks SQLCipher `indic_lexicon` hits + greedy algorithmic output + phonetic variants.

use crate::domain::indic_ime::IndicCandidate;
use crate::error::AppError;
use crate::storage::db::DbPool;
use rusqlite::params;

/// Fetch exact and prefix learned words from SQLCipher `indic_lexicon`.
pub fn query_lexicon(
    pool: &DbPool,
    lang_code: &str,
    roman_key: &str,
    limit: usize,
) -> Result<Vec<IndicCandidate>, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let key = roman_key.trim().to_ascii_lowercase();
    if key.is_empty() {
        return Ok(Vec::new());
    }
    let prefix_pat = format!("{key}%");
    let mut stmt = conn.prepare(
        "SELECT indic_word, weight, CASE WHEN roman_key = ?2 THEN 0 ELSE 1 END AS exact_rank
         FROM indic_lexicon
         WHERE lang_code = ?1 AND (roman_key = ?2 OR roman_key LIKE ?3)
         ORDER BY exact_rank ASC, weight DESC, updated_at DESC
         LIMIT ?4",
    )?;
    let rows = stmt.query_map(params![lang_code, key, prefix_pat, limit as i64], |r| {
        Ok(IndicCandidate {
            word: r.get(0)?,
            weight: r.get(1)?,
            source: "dictionary".to_string(),
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Merge dictionary hits, greedy primary transliteration, and phonetic variants:
/// - Position 1: Top frequency-weighted SQLCipher dictionary match (if any)
/// - Position 2 (or 1 if no dictionary match): Primary greedy algorithmic output
/// - Positions 3..limit: Remaining dictionary matches + phonetic beam variants (deduplicated)
pub fn rank_candidates(
    dict_hits: Vec<IndicCandidate>,
    algorithmic: Vec<(String, bool)>,
    limit: usize,
) -> Vec<IndicCandidate> {
    let cap = limit.clamp(1, 20);
    let mut out: Vec<IndicCandidate> = Vec::with_capacity(cap);

    let mut push_unique = |cand: IndicCandidate| {
        if out.len() < cap && !cand.word.is_empty() && !out.iter().any(|c| c.word == cand.word) {
            out.push(cand);
        }
    };

    // Position 1: top dictionary match
    let mut dict_iter = dict_hits.into_iter();
    if let Some(top_dict) = dict_iter.next() {
        push_unique(top_dict);
    }

    // Position 2 (or 1): guaranteed primary greedy algorithmic result
    if let Some((greedy_word, _)) = algorithmic.iter().find(|(_, is_g)| *is_g) {
        push_unique(IndicCandidate {
            word: greedy_word.clone(),
            weight: 100,
            source: "greedy".to_string(),
        });
    }

    // Remaining dictionary prefix/exact completions
    for d in dict_iter {
        push_unique(d);
    }

    // Remaining phonetic beam variants
    for (i, (w, is_g)) in algorithmic.into_iter().enumerate() {
        if !is_g {
            push_unique(IndicCandidate {
                word: w,
                weight: (80_i64).saturating_sub(i as i64 * 5).max(1),
                source: "phonetic_variant".to_string(),
            });
        }
    }

    out
}
