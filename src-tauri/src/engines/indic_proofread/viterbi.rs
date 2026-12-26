use super::akshara::{
    akshara_count, ends_with_virama_or_joiner, starts_with_combining_or_virama, IndicScript,
};
use super::geometry::{sanitize_finite, union_sanitized_bboxes};
use super::morph_rules::{is_bound_suffix, is_valid_join_boundary, is_valid_monosyllable};
use std::collections::{HashMap, HashSet};

pub const MAX_VITERBI_WINDOW: usize = 5;
pub const HARD_GAP_BARRIER: f32 = 2.20;

#[derive(Debug, Clone)]
pub struct CandidateToken {
    pub text: String,
    pub left_pct: f32,
    pub right_pct: f32,
    pub top_pct: f32,
    pub height_pct: f32,
    pub font_size_px: f32,
    pub bold: bool,
    pub italic: bool,
    pub script: IndicScript,
    pub was_repaired: bool,
}

#[derive(Debug, Clone)]
pub struct MergedTokenGroup {
    pub text: String,
    pub left_pct: f32,
    pub right_pct: f32,
    pub top_pct: f32,
    pub height_pct: f32,
    pub font_size_px: f32,
    pub bold: bool,
    pub italic: bool,
    pub script: IndicScript,
    pub was_repaired: bool,
}

impl MergedTokenGroup {
    pub fn from_slice(slice: &[CandidateToken], text: String, joined: bool) -> Self {
        let boxes: Vec<(f32, f32, f32, f32)> = slice
            .iter()
            .map(|t| (t.left_pct, t.right_pct, t.top_pct, t.height_pct))
            .collect();
        let (left_pct, right_pct, top_pct, height_pct) = union_sanitized_bboxes(&boxes);
        let font_size_px = slice
            .iter()
            .map(|t| sanitize_finite(t.font_size_px, 12.0))
            .fold(4.0_f32, f32::max);
        let bold = slice.iter().any(|t| t.bold);
        let italic = slice.iter().any(|t| t.italic);
        let script = slice[0].script;
        let was_repaired = joined || slice.iter().any(|t| t.was_repaired);
        Self {
            text,
            left_pct,
            right_pct,
            top_pct,
            height_pct,
            font_size_px,
            bold,
            italic,
            script,
            was_repaired,
        }
    }
}

/// Read-only view of an Indic lexicon (SQLCipher-backed `indic_lexicon` + optional teacher overrides).
#[derive(Debug, Default, Clone)]
pub struct IndicLexiconIndex {
    pub weights: HashMap<String, f64>,
    pub prefixes: HashSet<String>,
    pub force_join: HashSet<String>,
    pub force_split: HashSet<String>,
}

impl IndicLexiconIndex {
    pub fn contains(&self, word: &str) -> bool {
        self.weights.contains_key(word)
    }

    pub fn insert_word(&mut self, word: &str, weight: f64) {
        let w = word.trim();
        if w.is_empty() {
            return;
        }
        let entry = self.weights.entry(w.to_string()).or_insert(0.0);
        if weight > *entry {
            *entry = weight;
        }
        let mut prefix = String::new();
        for ch in w.chars() {
            prefix.push(ch);
            if prefix.len() < w.len() {
                self.prefixes.insert(prefix.clone());
            }
        }
    }

    pub fn weight(&self, word: &str) -> Option<f64> {
        self.weights.get(word).copied()
    }

    pub fn is_prefix(&self, word: &str) -> bool {
        self.prefixes.contains(word)
    }
}

/// Pure, generic O(n * K) Viterbi partitioner verified directly by Kani formal proofs.
/// Guarantees exact contiguous bijection over `[0, n)`, termination, NaN-freedom, and
/// hard column-gap isolation (`gap > HARD_GAP_BARRIER`).
pub fn viterbi_partition_with_scorer<F>(n: usize, gaps: &[f32], mut scorer: F) -> Vec<(usize, usize)>
where
    F: FnMut(usize, usize) -> f64,
{
    if n == 0 {
        return Vec::new();
    }
    let mut dp = vec![f64::NEG_INFINITY; n + 1];
    let mut backptr = vec![0usize; n + 1];
    dp[0] = 0.0;

    for j in 1..=n {
        let max_k = j.min(MAX_VITERBI_WINDOW);
        for k in 1..=max_k {
            let start = j - k;
            // Theorem 3: hard column-gap barrier
            if k > 1
                && start < gaps.len()
                && gaps[start..(j - 1).min(gaps.len())]
                    .iter()
                    .any(|&g| !g.is_finite() || g > HARD_GAP_BARRIER)
            {
                continue;
            }
            let score = scorer(start, j);
            if !score.is_finite() {
                continue;
            }
            let cand_total = dp[start] + score;
            if cand_total.is_finite() && cand_total > dp[j] {
                dp[j] = cand_total;
                backptr[j] = start;
            }
        }
        // Totality fallback ensures dp[j] is always finite and backptr[j] < j
        if !dp[j].is_finite() {
            dp[j] = dp[j - 1] - 5.0;
            backptr[j] = j - 1;
        }
    }

    let mut ranges = Vec::new();
    let mut cur = n;
    while cur > 0 {
        let prev = backptr[cur];
        ranges.push((prev, cur));
        cur = prev;
    }
    ranges.reverse();
    ranges
}

pub fn concat_indic_tokens(slice: &[CandidateToken]) -> String {
    let mut out = String::new();
    for t in slice {
        out.push_str(t.text.trim());
    }
    out
}

/// Piecewise geometric gap continuity cost `psi(g)`.
fn gap_cost(g: f32) -> f64 {
    if !g.is_finite() || g > HARD_GAP_BARRIER {
        return f64::INFINITY;
    }
    let gv = g.max(0.0) as f64;
    if gv < 0.65 {
        -1.8 * (0.65 - gv)
    } else if gv <= 1.35 {
        2.2 * (gv - 0.65)
    } else {
        1.54 + 6.5 * (gv - 1.35)
    }
}

/// Composite candidate word utility function `Phi(w, g_{a..b-1})`.
#[allow(clippy::too_many_arguments)]
pub fn score_candidate_word(
    merged: &str,
    slice: &[CandidateToken],
    internal_gaps: &[f32],
    script: IndicScript,
    lexicon: &IndicLexiconIndex,
    page_corpus: &HashSet<String>,
) -> f64 {
    let k = slice.len();

    // Teacher explicit overrides
    if k > 1 {
        let spaced = slice
            .iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        if lexicon.force_split.contains(&spaced) {
            return f64::NEG_INFINITY;
        }
        if lexicon.force_join.contains(merged) || lexicon.force_join.contains(&spaced) {
            return 25.0;
        }
    }

    // Hard gap barrier & phonotactics
    let mut c_gap = 0.0_f64;
    for &g in internal_gaps {
        let gc = gap_cost(g);
        if !gc.is_finite() {
            return f64::NEG_INFINITY;
        }
        c_gap += gc;
    }

    if k > 1 {
        for pair in slice.windows(2) {
            if !is_valid_join_boundary(&pair[0].text, &pair[1].text) {
                return f64::NEG_INFINITY;
            }
        }
    }

    let ak_count = akshara_count(merged, script);
    let in_lex = lexicon.weight(merged);
    if ak_count > 18 && in_lex.is_none() {
        return f64::NEG_INFINITY;
    }

    let all_orphan_fragments = k >= 2
        && slice.iter().all(|t| {
            let ac = akshara_count(&t.text, script);
            ac == 1 && !is_valid_monosyllable(&t.text, script)
        });
    let trailing_tight_orphan_chain = k >= 2
        && internal_gaps.last().is_some_and(|&g| g < 0.75)
        && slice[..k - 1]
            .iter()
            .all(|t| akshara_count(&t.text, script) == 1 && !is_valid_monosyllable(&t.text, script))
        && akshara_count(&slice[k - 1].text, script) == 1;
    let has_trailing_suffix = k >= 2 && is_bound_suffix(slice[k - 1].text.as_str(), script);
    let prefix_has_orphans = k >= 2
        && slice[..k - 1]
            .iter()
            .any(|t| akshara_count(&t.text, script) == 1 && !is_valid_monosyllable(&t.text, script));

    // 1. Lexicon & Page Self-Corpus score
    let mut s_lex = if let Some(w) = in_lex {
        (5.5 + 0.85 * (1.0 + w.max(0.0)).ln()).min(10.5)
    } else if page_corpus.contains(merged) && (k == 1 || ak_count >= 2) {
        6.0
    } else if k == 1 {
        if lexicon.is_prefix(merged) {
            0.4
        } else {
            0.0
        }
    } else if lexicon.is_prefix(merged) {
        0.8
    } else if all_orphan_fragments
        || trailing_tight_orphan_chain
        || (has_trailing_suffix && prefix_has_orphans)
    {
        // Rejoining orphan single-akshara syllables (e.g. `ಪ ರಿ ಸ ರ`, `ವಿ ದ್ಯಾ ರ್ಥಿ ಗಳು`, `स ं वि धा न`)
        // prefers a single coherent word over splitting into broken halves.
        1.1 * ((k - 1) as f64)
    } else {
        -1.2 * ((k - 1) as f64)
    };

    // 2. Agglutinative suffix / vibhakti attachment bonus
    let mut s_morph = 0.0_f64;
    if k >= 2 {
        let tail = slice[k - 1].text.as_str();
        if is_bound_suffix(tail, script) {
            let stem = concat_indic_tokens(&slice[..k - 1]);
            if akshara_count(&stem, script) >= 1 {
                if let Some(stem_w) = lexicon.weight(&stem) {
                    s_morph = 5.0;
                    if in_lex.is_none() {
                        s_lex = (4.2 + 0.5 * (1.0 + stem_w.max(0.0)).ln()).max(s_lex);
                    }
                } else if page_corpus.contains(&stem) {
                    s_morph = 4.6;
                } else {
                    s_morph = 5.0;
                }
            }
        }
    }

    // 3. Orphan Akshara Guard
    let s_orphan = if ak_count == 1 {
        if is_valid_monosyllable(merged, script) {
            0.5
        } else {
            -4.2
        }
    } else {
        0.0
    };

    // 4. Soft penalty preventing falsely gluing two high-frequency standalone words
    let mut s_phono = 0.0_f64;
    if k >= 2 && in_lex.is_none() && !page_corpus.contains(merged) {
        let all_strong_words = slice
            .iter()
            .all(|t| lexicon.weight(&t.text).is_some_and(|w| w >= 5.0));
        if all_strong_words {
            s_phono = -2.0;
        }
    }

    // Deterministic sub-akshara bonus: strongly prefer attaching dangling matras / viramas
    let mut s_sub_akshara = 0.0_f64;
    if k >= 2 {
        for pair in slice.windows(2) {
            if ends_with_virama_or_joiner(&pair[0].text)
                || starts_with_combining_or_virama(&pair[1].text)
            {
                s_sub_akshara += 6.0;
            }
        }
    }

    // 5. Merge complexity parsimony prior
    let c_merge = 0.25 * ((k - 1) as f64);

    s_lex + s_morph + s_orphan + s_phono + s_sub_akshara - c_gap - c_merge
}

/// Core O(n * K) Viterbi word-boundary proofreader for a contiguous same-script Indic token run.
pub fn proofread_indic_run_viterbi(
    tokens: &[CandidateToken],
    gaps: &[f32],
    script: IndicScript,
    lexicon: &IndicLexiconIndex,
    page_corpus: &HashSet<String>,
) -> (Vec<MergedTokenGroup>, u32) {
    let n = tokens.len();
    if n == 0 {
        return (Vec::new(), 0);
    }

    let ranges = viterbi_partition_with_scorer(n, gaps, |start, end| {
        let slice = &tokens[start..end];
        let merged = concat_indic_tokens(slice);
        let internal_gaps = if end - start > 1 && start < gaps.len() {
            &gaps[start..(end - 1).min(gaps.len())]
        } else {
            &[]
        };
        score_candidate_word(&merged, slice, internal_gaps, script, lexicon, page_corpus)
    });

    let mut joins = 0u32;
    let mut groups = Vec::with_capacity(ranges.len());
    for (start, end) in ranges {
        let joined = end - start > 1;
        if joined {
            joins += (end - start - 1) as u32;
        }
        let text = concat_indic_tokens(&tokens[start..end]);
        groups.push(MergedTokenGroup::from_slice(&tokens[start..end], text, joined));
    }
    (groups, joins)
}
