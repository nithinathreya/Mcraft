pub mod akshara;
pub mod geometry;
pub mod glyph_heal;
pub mod morph_rules;
pub mod viterbi;

#[cfg(kani)]
mod formal_proofs;
#[cfg(test)]
mod proptests;
#[cfg(test)]
mod tests;

use crate::error::AppError;
use crate::storage::db::DbPool;
use akshara::{
    akshara_count, classify_token_script, decode_and_normalize_run,
    ends_with_virama_or_joiner, lang_to_script, map_leaked_nudi_symbol_for_kannada,
    starts_with_combining_or_virama, IndicScript,
};
use geometry::{
    cluster_items_into_lines, compute_adaptive_word_threshold, normalize_gap, sanitize_finite,
    should_pre_coalesce, PositionedItem,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Instant;
use unicode_normalization::UnicodeNormalization;
use viterbi::{
    proofread_indic_run_viterbi, CandidateToken, IndicLexiconIndex, MergedTokenGroup,
};

fn default_opacity() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawPdfTextItem {
    pub raw_text: String,
    pub font_name: String,
    pub style_family: String,
    pub left_pct: f32,
    pub right_pct: f32,
    pub top_pct: f32,
    pub height_pct: f32,
    pub font_size_px: f32,
    pub item_width_px: f32,
    #[serde(default)]
    pub rotation_deg: f32,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofreadPageRequest {
    pub lang_hint: Option<String>,
    pub force_encoding: Option<String>,
    pub viewport_width_px: f32,
    pub viewport_height_px: f32,
    pub zoom: f32,
    pub enable_viterbi: bool,
    #[serde(default = "default_true")]
    pub strip_watermarks: bool,
    #[serde(default)]
    pub repeated_watermarks: Vec<String>,
    pub items: Vec<RawPdfTextItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofreadSpan {
    pub text: String,
    pub left_pct: f32,
    pub right_pct: f32,
    pub top_pct: f32,
    pub height_pct: f32,
    pub font_size_px: f32,
    pub bold: bool,
    pub italic: bool,
    pub script: String,
    pub rtl: bool,
    pub was_repaired: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofreadParagraph {
    pub text: String,
    pub is_heading: bool,
    pub font_size_px: f32,
    pub bold: bool,
    pub italic: bool,
    pub script: String,
    pub rtl: bool,
    pub repaired_word_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofreadTelemetry {
    pub detected_script: String,
    pub detected_encoding: String,
    pub adaptive_tau_pct: f32,
    pub raw_item_count: u32,
    pub coalesced_span_count: u32,
    pub viterbi_joins_applied: u32,
    pub akshara_repairs_applied: u32,
    pub glyph_repairs_applied: u32,
    pub unresolved_glyph_count: u32,
    #[serde(default)]
    pub watermarks_removed: u32,
    pub quality_score: f32,
    pub elapsed_ms: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofreadPageResult {
    pub layout_spans: Vec<ProofreadSpan>,
    pub flow_paragraphs: Vec<ProofreadParagraph>,
    pub telemetry: ProofreadTelemetry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofreadTextResult {
    pub text: String,
    pub detected_script: String,
    pub viterbi_joins_applied: u32,
    pub akshara_repairs_applied: u32,
}

// ============================================================================
// Lazy Lexicon Cache (zero startup cost)
// ============================================================================

type CacheMap = HashMap<String, Arc<IndicLexiconIndex>>;
static LEXICON_CACHE: OnceLock<RwLock<CacheMap>> = OnceLock::new();

fn lexicon_cache() -> &'static RwLock<CacheMap> {
    LEXICON_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn invalidate_lexicon_cache(lang_code: Option<&str>) {
    if let Ok(mut guard) = lexicon_cache().write() {
        if let Some(lc) = lang_code {
            guard.remove(&lc.to_ascii_lowercase());
        } else {
            guard.clear();
        }
    }
}

pub fn load_lexicon_for_lang(pool: Option<&DbPool>, lang_code: &str) -> Arc<IndicLexiconIndex> {
    let key = lang_code.to_ascii_lowercase();
    if let Ok(guard) = lexicon_cache().read() {
        if let Some(cached) = guard.get(&key) {
            return Arc::clone(cached);
        }
    }

    let mut index = IndicLexiconIndex::default();
    if let Some(db_pool) = pool {
        if let Ok(conn) = db_pool.get() {
            if let Ok(mut stmt) = conn.prepare_cached(
                "SELECT indic_word, weight FROM indic_lexicon WHERE lang_code = ?1",
            ) {
                if let Ok(rows) = stmt.query_map([key.as_str()], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1).unwrap_or(1)))
                }) {
                    for r in rows.flatten() {
                        index.insert_word(&r.0, r.1.max(0) as f64);
                    }
                }
            }
            // Hydrate from installed & enabled StarDict packs (baseline weight 3.0)
            if let Ok(mut stmt) = conn.prepare_cached(
                "SELECT DISTINCT h.headword
                 FROM stardict_headwords h
                 INNER JOIN stardict_packs p ON p.id = h.pack_id
                 WHERE h.lang_code = ?1
                   AND p.enabled = 1
                   AND p.proofread_enabled = 1
                   AND instr(h.headword, ' ') = 0",
            ) {
                if let Ok(rows) = stmt.query_map([key.as_str()], |row| row.get::<_, String>(0)) {
                    for word in rows.flatten() {
                        index.insert_word(&word, 3.0);
                    }
                }
            }
            if let Ok(mut stmt) = conn.prepare_cached(
                "SELECT surface_form, resolved_form, action FROM indic_proofread_overrides WHERE lang_code = ?1",
            ) {
                if let Ok(rows) = stmt.query_map([key.as_str()], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                }) {
                    for (surface, resolved, action) in rows.flatten() {
                        if action == "join" {
                            index.force_join.insert(surface);
                            index.force_join.insert(resolved);
                        } else if action == "split" {
                            index.force_split.insert(surface);
                        }
                    }
                }
            }
        }
    }

    let arc = Arc::new(index);
    if let Ok(mut guard) = lexicon_cache().write() {
        guard.insert(key, Arc::clone(&arc));
    }
    arc
}

// ============================================================================
// Stage 2 + 3 + 4 Unified Page Proofreading Pipeline
// ============================================================================

fn is_bold_font(font_name: &str, style_family: &str) -> bool {
    let f = font_name.to_ascii_lowercase();
    let s = style_family.to_ascii_lowercase();
    f.contains("bold") || f.contains("black") || f.contains("heavy") || s.contains("bold")
}

fn is_italic_font(font_name: &str, style_family: &str) -> bool {
    let f = font_name.to_ascii_lowercase();
    let s = style_family.to_ascii_lowercase();
    f.contains("italic") || f.contains("oblique") || s.contains("italic")
}

fn is_sentence_terminator(text: &str) -> bool {
    text.trim_end()
        .chars()
        .last()
        .is_some_and(|c| matches!(c, '.' | '!' | '?' | ':' | '।' | '॥' | '۔' | '؟'))
}

fn is_list_prefix(text: &str) -> bool {
    let t = text.trim_start();
    t.starts_with("• ")
        || t.starts_with("- ")
        || t.starts_with("* ")
        || (t.len() >= 2
            && t.chars().next().is_some_and(|c| c.is_ascii_digit())
            && (t.chars().nth(1) == Some('.') || t.chars().nth(1) == Some(')')))
}

fn median_f32(vals: &mut [f32], fallback: f32) -> f32 {
    if vals.is_empty() {
        return fallback;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    vals[vals.len() / 2]
}

fn join_line_groups_text(groups: &[MergedTokenGroup], _rtl: bool) -> String {
    let mut out = String::new();
    for (idx, g) in groups.iter().enumerate() {
        let t = g.text.trim();
        if t.is_empty() {
            continue;
        }
        if idx > 0 {
            let no_space_before = matches!(
                t.chars().next(),
                Some('.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '।' | '॥' | '۔' | '؟')
            );
            let no_space_after = matches!(
                out.chars().last(),
                Some('(' | '[' | '{' | '—' | '–')
            );
            if !no_space_before && !no_space_after {
                out.push(' ');
            }
        }
        out.push_str(t);
    }
    out
}

pub fn proofread_page_layout(
    pool: Option<&DbPool>,
    req: &ProofreadPageRequest,
) -> ProofreadPageResult {
    let started = Instant::now();
    let raw_item_count = req.items.len() as u32;
    let vp_w = sanitize_finite(req.viewport_width_px, 760.0).max(100.0);
    let zoom = sanitize_finite(req.zoom, 1.0).max(0.25);

    // Stage 0B: Strip diagonal/translucent/oversized-overlapping/repeated watermarks before Stage 1
    let (effective_items, watermarks_removed) = if req.strip_watermarks {
        let filtered = crate::engines::pdf_watermark::filter_watermark_text_items(
            &req.items,
            &req.repeated_watermarks,
        );
        (filtered.kept, filtered.removed_count)
    } else {
        (req.items.clone(), 0u32)
    };

    let positioned: Vec<PositionedItem> = effective_items
        .iter()
        .map(|it| PositionedItem {
            raw_text: it.raw_text.clone(),
            font_name: it.font_name.clone(),
            style_family: it.style_family.clone(),
            left_pct: it.left_pct,
            right_pct: it.right_pct,
            top_pct: it.top_pct,
            height_pct: it.height_pct,
            font_size_px: it.font_size_px,
            item_width_px: it.item_width_px,
        })
        .collect();

    let lines = cluster_items_into_lines(positioned);
    let mut font_sizes: Vec<f32> = lines
        .iter()
        .flat_map(|l| l.items.iter().map(|it| it.font_size_px))
        .collect();
    let median_font_px = median_f32(&mut font_sizes, 12.0).clamp(6.0, 72.0);
    let em_pct = (median_font_px / vp_w) * 100.0;

    // Collect page-level positive gaps as fallback for short lines
    let mut page_gaps = Vec::new();
    for line in &lines {
        for pair in line.items.windows(2) {
            page_gaps.push(pair[1].left_pct - pair[0].right_pct);
        }
    }
    let page_tau = compute_adaptive_word_threshold(&page_gaps, em_pct);

    // Stage 0C: Detect page-level legacy encoding once from full page sample when auto
    let page_force_enc: Option<String> = match req.force_encoding.as_deref() {
        Some("auto") | None => {
            let sample: String = effective_items
                .iter()
                .take(120)
                .map(|i| i.raw_text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let font_hints: Vec<String> = effective_items
                .iter()
                .take(60)
                .flat_map(|i| [i.font_name.clone(), i.style_family.clone()])
                .collect();
            let det = crate::engines::indic_pdf_decoder::detect_legacy_font_signature(
                &font_hints,
                &sample,
                req.lang_hint.as_deref().unwrap_or("en"),
            );
            Some(det.to_string())
        }
        Some(other) => Some(other.to_string()),
    };

    // Stage 1 pre-coalescing + Stage 2 decode & akshara repair
    let mut pre_lines: Vec<(f32, f32, Vec<CandidateToken>, Vec<f32>)> = Vec::with_capacity(lines.len());
    let mut script_counts: HashMap<IndicScript, usize> = HashMap::new();
    let mut detected_encoding: &'static str = "unicode";
    let mut akshara_repairs: u32 = 0;

    for line in lines {
        let mut line_raw_gaps = Vec::new();
        for pair in line.items.windows(2) {
            line_raw_gaps.push(pair[1].left_pct - pair[0].right_pct);
        }
        let tau = if line_raw_gaps.iter().filter(|g| g.is_finite() && **g > 0.0).count() >= 6 {
            compute_adaptive_word_threshold(&line_raw_gaps, em_pct)
        } else {
            page_tau
        };

        let mut merged_pre: Vec<PositionedItem> = Vec::new();
        let mut pre_gaps: Vec<f32> = Vec::new();

        for item in line.items {
            if let Some(prev) = merged_pre.last_mut() {
                let raw_gap = item.left_pct - prev.right_pct;
                let prev_trimmed = prev.raw_text.trim_end();
                let cur_trimmed = item.raw_text.trim_start();
                let hard_merge = should_pre_coalesce(prev_trimmed, cur_trimmed, raw_gap, tau);
                if hard_merge {
                    prev.raw_text = format!("{}{}", prev.raw_text.trim_end(), item.raw_text.trim_start());
                    prev.right_pct = prev.right_pct.max(item.right_pct);
                    prev.top_pct = prev.top_pct.min(item.top_pct);
                    prev.height_pct = prev.height_pct.max(item.height_pct);
                    prev.font_size_px = prev.font_size_px.max(item.font_size_px);
                    akshara_repairs += 1;
                    continue;
                }
                pre_gaps.push(normalize_gap(raw_gap, tau));
            }
            merged_pre.push(item);
        }

        // Decode + normalize each pre-coalesced token
        let mut cands: Vec<CandidateToken> = Vec::with_capacity(merged_pre.len());
        let mut cand_gaps: Vec<f32> = Vec::new();

        for (idx, it) in merged_pre.iter().enumerate() {
            let (norm, enc) = decode_and_normalize_run(
                it.raw_text.trim(),
                &it.font_name,
                &it.style_family,
                page_force_enc.as_deref(),
                req.lang_hint.as_deref(),
                req.enable_viterbi,
            );
            if enc != "unicode" {
                detected_encoding = enc;
            }
            let text = norm.trim().to_string();
            if text.is_empty() {
                continue;
            }
            let script = classify_token_script(&text);
            if script.is_indic() {
                *script_counts.entry(script).or_insert(0) += 1;
            }
            let was_rep = text != it.raw_text.trim();
            if was_rep {
                akshara_repairs += 1;
            }

            let cur_tok = CandidateToken {
                text,
                left_pct: it.left_pct,
                right_pct: it.right_pct,
                top_pct: it.top_pct,
                height_pct: it.height_pct,
                font_size_px: it.font_size_px,
                bold: is_bold_font(&it.font_name, &it.style_family),
                italic: is_italic_font(&it.font_name, &it.style_family),
                script,
                was_repaired: was_rep,
            };

            // Deterministic sub-akshara repair across adjacent tokens
            let sub_akshara_attach = cands.last().is_some_and(|prev| {
                ends_with_virama_or_joiner(&prev.text)
                    || starts_with_combining_or_virama(&cur_tok.text)
            });

            if sub_akshara_attach {
                if let Some(prev) = cands.last_mut() {
                    prev.text.push_str(&cur_tok.text);
                    prev.right_pct = prev.right_pct.max(cur_tok.right_pct);
                    prev.top_pct = prev.top_pct.min(cur_tok.top_pct);
                    prev.height_pct = prev.height_pct.max(cur_tok.height_pct);
                    prev.font_size_px = prev.font_size_px.max(cur_tok.font_size_px);
                    prev.script = classify_token_script(&prev.text);
                    prev.was_repaired = true;
                    akshara_repairs += 1;
                    continue;
                }
            }

            if !cands.is_empty() {
                let g = if idx > 0 && idx - 1 < pre_gaps.len() {
                    pre_gaps[idx - 1]
                } else {
                    1.0
                };
                cand_gaps.push(g);
            }
            cands.push(cur_tok);
        }

        if !cands.is_empty() {
            // Cross-token hybrid leak repair: e.g. ["ಭಾ", "μ", "ಾವಿಜ್ಞಾನ"] → ["ಭಾ", "ಷ", "ಾವಿಜ್ಞಾನ"] → ["ಭಾಷಾವಿಜ್ಞಾನ"]
            if req.enable_viterbi {
                let len_c = cands.len();
                for ci in 0..len_c {
                    if cands[ci].text.chars().count() == 1 {
                        let ch = cands[ci].text.chars().next().unwrap();
                        if let Some(rep) = map_leaked_nudi_symbol_for_kannada(ch) {
                            let prev_kn = ci > 0 && cands[ci - 1].script == IndicScript::Kannada;
                            let next_kn = ci + 1 < len_c && cands[ci + 1].script == IndicScript::Kannada;
                            let close_prev = ci > 0 && (ci > cand_gaps.len() || cand_gaps[ci - 1] <= 1.45);
                            let close_next = ci + 1 < len_c && (ci >= cand_gaps.len() || cand_gaps[ci] <= 1.45);
                            if (prev_kn && close_prev) || (next_kn && close_next) {
                                cands[ci].text = rep.to_string();
                                cands[ci].script = IndicScript::Kannada;
                                cands[ci].was_repaired = true;
                                akshara_repairs += 1;
                            }
                        }
                    }
                }
            }
            // Collapse any newly adjacent combining-mark tokens after cross-token leak repair
            let mut folded: Vec<CandidateToken> = Vec::with_capacity(cands.len());
            let mut folded_gaps: Vec<f32> = Vec::with_capacity(cand_gaps.len());
            for (ci, tok) in cands.into_iter().enumerate() {
                let attach = folded.last().is_some_and(|prev| {
                    ends_with_virama_or_joiner(&prev.text)
                        || starts_with_combining_or_virama(&tok.text)
                });
                if attach {
                    if let Some(prev) = folded.last_mut() {
                        prev.text.push_str(&tok.text);
                        prev.right_pct = prev.right_pct.max(tok.right_pct);
                        prev.top_pct = prev.top_pct.min(tok.top_pct);
                        prev.height_pct = prev.height_pct.max(tok.height_pct);
                        prev.font_size_px = prev.font_size_px.max(tok.font_size_px);
                        prev.script = classify_token_script(&prev.text);
                        prev.was_repaired = true;
                        akshara_repairs += 1;
                        continue;
                    }
                }
                if !folded.is_empty() && ci > 0 && ci - 1 < cand_gaps.len() {
                    folded_gaps.push(cand_gaps[ci - 1]);
                }
                folded.push(tok);
            }
            pre_lines.push((line.anchor_top_pct, line.avg_height_pct, folded, folded_gaps));
        }
    }

    // Dominant script & lazy lexicon loading
    let dominant_script = script_counts
        .into_iter()
        .max_by_key(|(_, c)| *c)
        .map(|(s, _)| s)
        .or_else(|| req.lang_hint.as_deref().and_then(lang_to_script))
        .unwrap_or(IndicScript::Latin);

    let active_lang = req
        .lang_hint
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| dominant_script.default_lang_code());

    let lexicon = if req.enable_viterbi && dominant_script.is_indic() {
        load_lexicon_for_lang(pool, active_lang)
    } else {
        Arc::new(IndicLexiconIndex::default())
    };

    // Stage 2.5: Mid-Word Foreign-Glyph & Broken-CMap Intrusion Repair (GlyphHeal)
    let mut glyph_repairs_applied: u32 = 0;
    let mut unresolved_glyph_count: u32 = 0;
    let mut cmap_votes = glyph_heal::PageCmapVotes::default();

    // Pass A: heal each Indic/mixed token containing intruder glyphs (`μ`, `ð`, `PUA`, `U+FFFD`)
    if req.enable_viterbi {
        for (_, _, cands, _) in &mut pre_lines {
            for tok in cands.iter_mut() {
                if tok.text.chars().any(glyph_heal::is_intruder_char) {
                    let target_script = if tok.script.is_indic() {
                        tok.script
                    } else {
                        dominant_script
                    };
                    if target_script.is_indic() {
                        let healed = glyph_heal::glyph_heal_token(
                            &tok.text,
                            target_script,
                            "",
                            &lexicon,
                            &mut cmap_votes,
                        );
                        if healed.repairs_applied > 0 {
                            tok.text = healed.text;
                            tok.script = classify_token_script(&tok.text);
                            tok.was_repaired = true;
                            glyph_repairs_applied += healed.repairs_applied;
                        }
                        unresolved_glyph_count += healed.unresolved_count;
                    }
                }
            }
        }
    }

    // Pass B: page-wide consensus voting on any remaining unresolved intruder tokens
    if req.enable_viterbi && unresolved_glyph_count > 0 {
        for (_, _, cands, _) in &mut pre_lines {
            for tok in cands.iter_mut() {
                if tok.text.chars().any(glyph_heal::is_intruder_char) && dominant_script.is_indic() {
                    let healed = glyph_heal::glyph_heal_token(
                        &tok.text,
                        dominant_script,
                        "",
                        &lexicon,
                        &mut cmap_votes,
                    );
                    if healed.repairs_applied > 0 {
                        tok.text = healed.text;
                        tok.script = classify_token_script(&tok.text);
                        tok.was_repaired = true;
                        glyph_repairs_applied += healed.repairs_applied;
                        unresolved_glyph_count =
                            unresolved_glyph_count.saturating_sub(healed.repairs_applied);
                    }
                }
            }
        }
    }

    // Page self-corpus warming: words appearing intact >= 2 times on this page
    let mut page_word_freq: HashMap<String, usize> = HashMap::new();
    for (_, _, cands, _) in &pre_lines {
        for c in cands {
            if c.script.is_indic() && akshara_count(&c.text, c.script) >= 2 {
                *page_word_freq.entry(c.text.clone()).or_insert(0) += 1;
            }
        }
    }
    let page_corpus: HashSet<String> = page_word_freq
        .into_iter()
        .filter(|(_, freq)| *freq >= 2)
        .map(|(w, _)| w)
        .collect();

    // Stage 3: Viterbi DP on each maximal contiguous same-script Indic run
    let mut resolved_lines: Vec<(f32, f32, Vec<MergedTokenGroup>)> =
        Vec::with_capacity(pre_lines.len());
    let mut layout_spans: Vec<ProofreadSpan> = Vec::new();
    let mut viterbi_joins: u32 = 0;

    for (top_pct, height_pct, cands, cand_gaps) in pre_lines {
        let mut line_groups: Vec<MergedTokenGroup> = Vec::new();
        let mut i = 0usize;
        while i < cands.len() {
            let script = cands[i].script;
            if req.enable_viterbi && script.is_indic() {
                let mut end = i + 1;
                while end < cands.len() && cands[end].script == script {
                    end += 1;
                }
                let run_gaps = if end - i > 1 && i < cand_gaps.len() {
                    &cand_gaps[i..(end - 1).min(cand_gaps.len())]
                } else {
                    &[]
                };
                let (groups, joins) = proofread_indic_run_viterbi(
                    &cands[i..end],
                    run_gaps,
                    script,
                    &lexicon,
                    &page_corpus,
                );
                viterbi_joins += joins;
                line_groups.extend(groups);
                i = end;
            } else {
                let g = MergedTokenGroup::from_slice(
                    &cands[i..i + 1],
                    cands[i].text.clone(),
                    false,
                );
                line_groups.push(g);
                i += 1;
            }
        }

        // Coalesce adjacent same-line groups into clean positioned line-segment spans
        // (breaking only at true column/table gaps > 3.0 * em_pct) so decoded Indic words
        // render with natural OpenType spacing instead of colliding/overlapping.
        let col_break_pct = (em_pct * 3.0).max(2.6);
        let mut seg_start = 0usize;
        for gi in 1..=line_groups.len() {
            let break_here = if gi == line_groups.len() {
                true
            } else {
                let prev = &line_groups[gi - 1];
                let cur = &line_groups[gi];
                let gap = cur.left_pct - prev.right_pct;
                gap > col_break_pct
                    || cur.script != prev.script
                    || (cur.bold != prev.bold && gap > em_pct * 1.1)
                    || (cur.font_size_px - prev.font_size_px).abs() > 3.5
            };
            if break_here && seg_start < gi {
                let slice = &line_groups[seg_start..gi];
                let line_rtl = slice.iter().filter(|g| g.script.is_rtl()).count() > slice.len() / 2;
                let text = join_line_groups_text(slice, line_rtl);
                if !text.trim().is_empty() {
                    let first = &slice[0];
                    let right_pct = slice.iter().map(|g| g.right_pct).fold(first.right_pct, f32::max);
                    let top_p = slice.iter().map(|g| g.top_pct).fold(first.top_pct, f32::min);
                    let height_p = slice.iter().map(|g| g.height_pct).fold(first.height_pct, f32::max);
                    let font_px = slice.iter().map(|g| g.font_size_px).fold(first.font_size_px, f32::max);
                    let bold = slice.iter().all(|g| g.bold);
                    let italic = slice.iter().any(|g| g.italic);
                    let was_rep = slice.iter().any(|g| g.was_repaired);
                    let dom_sc = slice
                        .iter()
                        .find(|g| g.script.is_indic())
                        .map(|g| g.script)
                        .unwrap_or(first.script);
                    layout_spans.push(ProofreadSpan {
                        text,
                        left_pct: first.left_pct,
                        right_pct,
                        top_pct: top_p,
                        height_pct: height_p,
                        font_size_px: font_px,
                        bold,
                        italic,
                        script: dom_sc.as_str().to_string(),
                        rtl: line_rtl,
                        was_repaired: was_rep,
                    });
                }
                seg_start = gi;
            }
        }
        resolved_lines.push((top_pct, height_pct, line_groups));
    }

    // Stage 4: Flow paragraph reflow with cross-line de-hyphenation & Indic sentence joining
    let mut flow_paragraphs: Vec<ProofreadParagraph> = Vec::new();
    let mut line_steps: Vec<f32> = Vec::new();
    for pair in resolved_lines.windows(2) {
        let dy = pair[1].0 - pair[0].0;
        if dy > 0.3 {
            line_steps.push(dy);
        }
    }
    let median_line_step = median_f32(&mut line_steps, 2.6);

    let mut body_font_sizes: Vec<f32> = resolved_lines
        .iter()
        .flat_map(|(_, _, gs)| gs.iter().map(|g| g.font_size_px / zoom))
        .collect();
    let body_font_px = median_f32(&mut body_font_sizes, 12.0).max(8.0);

    let mut cur_para_text = String::new();
    let mut cur_para_font = body_font_px;
    let mut cur_para_bold = false;
    let mut cur_para_italic = false;
    let mut cur_para_heading = false;
    let mut cur_para_repairs = 0u32;
    let mut prev_top: Option<f32> = None;
    let mut prev_ended_sentence = true;

    let flush_para = |text: &mut String,
                      font_px: f32,
                      bold: bool,
                      italic: bool,
                      is_heading: bool,
                      repairs: u32,
                      out: &mut Vec<ProofreadParagraph>| {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            let script = classify_token_script(trimmed);
            out.push(ProofreadParagraph {
                text: trimmed.to_string(),
                is_heading,
                font_size_px: font_px,
                bold,
                italic,
                script: script.as_str().to_string(),
                rtl: script.is_rtl() || dominant_script.is_rtl(),
                repaired_word_count: repairs,
            });
        }
        text.clear();
    };

    for (top_pct, _, groups) in &resolved_lines {
        if groups.is_empty() {
            continue;
        }
        let line_rtl = groups.iter().filter(|g| g.script.is_rtl()).count() > groups.len() / 2;
        let line_text = join_line_groups_text(groups, line_rtl);
        if line_text.is_empty() {
            continue;
        }
        let line_font = groups
            .iter()
            .map(|g| g.font_size_px / zoom)
            .fold(0.0_f32, f32::max);
        let line_bold = groups.iter().all(|g| g.bold);
        let line_italic = groups.iter().any(|g| g.italic);
        let line_heading = line_font >= body_font_px * 1.22
            || (line_bold && line_text.chars().count() < 80);
        let line_repairs = groups.iter().filter(|g| g.was_repaired).count() as u32;

        let vertical_break = prev_top.is_some_and(|pt| (*top_pct - pt) > median_line_step * 1.45);
        let start_new = cur_para_text.is_empty()
            || vertical_break
            || line_heading != cur_para_heading
            || is_list_prefix(&line_text)
            || (prev_ended_sentence && line_heading);

        if start_new && !cur_para_text.is_empty() {
            flush_para(
                &mut cur_para_text,
                cur_para_font,
                cur_para_bold,
                cur_para_italic,
                cur_para_heading,
                cur_para_repairs,
                &mut flow_paragraphs,
            );
            cur_para_repairs = 0;
        }

        if cur_para_text.is_empty() {
            cur_para_text = line_text.clone();
            cur_para_font = line_font;
            cur_para_bold = line_bold;
            cur_para_italic = line_italic;
            cur_para_heading = line_heading;
        } else if cur_para_text.ends_with('-') || cur_para_text.ends_with('\u{00AD}') {
            cur_para_text.pop();
            cur_para_text.push_str(&line_text);
        } else if ends_with_virama_or_joiner(&cur_para_text)
            || starts_with_combining_or_virama(&line_text)
        {
            cur_para_text.push_str(&line_text);
            cur_para_repairs += 1;
        } else {
            cur_para_text.push(' ');
            cur_para_text.push_str(&line_text);
        }

        cur_para_repairs += line_repairs;
        prev_top = Some(*top_pct);
        prev_ended_sentence = is_sentence_terminator(&line_text);
    }

    flush_para(
        &mut cur_para_text,
        cur_para_font,
        cur_para_bold,
        cur_para_italic,
        cur_para_heading,
        cur_para_repairs,
        &mut flow_paragraphs,
    );

    // Simple quality score: penalize residual orphan single-akshara non-whitelist fragments
    let total_indic = layout_spans
        .iter()
        .filter(|s| classify_token_script(&s.text).is_indic())
        .count();
    let orphan_indic = layout_spans
        .iter()
        .filter(|s| {
            let sc = classify_token_script(&s.text);
            sc.is_indic()
                && akshara_count(&s.text, sc) == 1
                && !morph_rules::is_valid_monosyllable(&s.text, sc)
        })
        .count();
    let quality_score = if total_indic == 0 {
        1.0
    } else {
        (1.0 - (orphan_indic as f32 / total_indic as f32)).clamp(0.0, 1.0)
    };

    let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
    ProofreadPageResult {
        telemetry: ProofreadTelemetry {
            detected_script: dominant_script.as_str().to_string(),
            detected_encoding: detected_encoding.to_string(),
            adaptive_tau_pct: page_tau,
            raw_item_count,
            coalesced_span_count: layout_spans.len() as u32,
            viterbi_joins_applied: viterbi_joins,
            akshara_repairs_applied: akshara_repairs,
            glyph_repairs_applied,
            unresolved_glyph_count,
            watermarks_removed,
            quality_score,
            elapsed_ms,
        },
        layout_spans,
        flow_paragraphs,
    }
}

/// Proofreads plain text (for backend PDF extraction, OCR post-processing, and unit tests).
pub fn proofread_plain_text(
    pool: Option<&DbPool>,
    lang_code: Option<&str>,
    input: &str,
) -> ProofreadTextResult {
    let nfc: String = input.nfc().collect();
    if nfc.trim().is_empty() {
        return ProofreadTextResult {
            text: String::new(),
            detected_script: "latin".to_string(),
            viterbi_joins_applied: 0,
            akshara_repairs_applied: 0,
        };
    }

    let mut items: Vec<RawPdfTextItem> = Vec::new();
    let mut dominant = lang_code.and_then(lang_to_script).unwrap_or(IndicScript::Latin);
    let mut top = 5.0_f32;

    for line in nfc.lines() {
        let mut left = 5.0_f32;
        for word in line.split_whitespace() {
            let sc = classify_token_script(word);
            if sc.is_indic() && dominant == IndicScript::Latin {
                dominant = sc;
            }
            let width = (word.chars().count() as f32 * 0.9).max(0.8);
            items.push(RawPdfTextItem {
                raw_text: word.to_string(),
                font_name: String::new(),
                style_family: String::new(),
                left_pct: left,
                right_pct: (left + width).min(100.0),
                top_pct: top,
                height_pct: 1.8,
                font_size_px: 12.0,
                item_width_px: width * 7.6,
                rotation_deg: 0.0,
                opacity: 1.0,
            });
            // Synthetic gap in the ambiguous zone (~0.70 * tau_word) so Viterbi decides merge vs split
            left = (left + width + 0.30).min(98.0);
        }
        top = (top + 3.0).min(98.0);
    }

    let res = proofread_page_layout(
        pool,
        &ProofreadPageRequest {
            lang_hint: lang_code.map(String::from),
            force_encoding: Some("unicode".to_string()),
            viewport_width_px: 760.0,
            viewport_height_px: 1000.0,
            zoom: 1.0,
            enable_viterbi: true,
            strip_watermarks: true,
            repeated_watermarks: Vec::new(),
            items,
        },
    );

    let joined = res
        .flow_paragraphs
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    ProofreadTextResult {
        text: joined,
        detected_script: res.telemetry.detected_script,
        viterbi_joins_applied: res.telemetry.viterbi_joins_applied,
        akshara_repairs_applied: res.telemetry.akshara_repairs_applied,
    }
}

/// Stateless shortcut used by `indic_pdf_decoder::repair_disjointed_words`.
pub fn repair_text_stateless(input: &str) -> String {
    proofread_plain_text(None, None, input).text
}

pub fn save_override(
    pool: &DbPool,
    lang_code: &str,
    surface_form: &str,
    resolved_form: &str,
    action: &str,
) -> Result<(), AppError> {
    if action != "join" && action != "split" {
        return Err(AppError::Validation(
            "Override action must be 'join' or 'split'.".into(),
        ));
    }
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();
    let lc = lang_code.to_ascii_lowercase();
    conn.execute(
        "INSERT INTO indic_proofread_overrides (id, lang_code, surface_form, resolved_form, action, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(lang_code, surface_form) DO UPDATE SET
           resolved_form = excluded.resolved_form,
           action = excluded.action,
           updated_at = excluded.updated_at",
        rusqlite::params![id, lc, surface_form.trim(), resolved_form.trim(), action, now],
    )?;
    invalidate_lexicon_cache(Some(&lc));
    Ok(())
}
