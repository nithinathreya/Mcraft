use super::akshara::{ends_with_virama_or_joiner, starts_with_combining_or_virama};

#[derive(Debug, Clone)]
pub struct PositionedItem {
    pub raw_text: String,
    pub font_name: String,
    pub style_family: String,
    pub left_pct: f32,
    pub right_pct: f32,
    pub top_pct: f32,
    pub height_pct: f32,
    pub font_size_px: f32,
    pub item_width_px: f32,
}

#[derive(Debug, Clone)]
pub struct LineCluster {
    pub anchor_top_pct: f32,
    pub avg_height_pct: f32,
    pub min_left_pct: f32,
    pub max_right_pct: f32,
    pub items: Vec<PositionedItem>,
}

#[inline]
pub fn sanitize_finite(val: f32, fallback: f32) -> f32 {
    if val.is_finite() {
        val
    } else {
        fallback
    }
}

/// Theorem 4: Computes the union of sanitized bounding boxes guaranteed to lie in `[0, 100]`
/// with `left <= right` and `height >= 0.1`, enclosing every constituent box.
pub fn union_sanitized_bboxes(boxes: &[(f32, f32, f32, f32)]) -> (f32, f32, f32, f32) {
    if boxes.is_empty() {
        return (0.0, 0.0, 0.0, 0.1);
    }
    let mut min_l = f32::INFINITY;
    let mut max_r = f32::NEG_INFINITY;
    let mut min_t = f32::INFINITY;
    let mut max_h = 0.1_f32;

    for &(l, r, t, h) in boxes {
        let sl = sanitize_finite(l, 0.0).clamp(0.0, 100.0);
        let sr = sanitize_finite(r, sl).clamp(sl, 100.0);
        let st = sanitize_finite(t, 0.0).clamp(0.0, 100.0);
        let sh = sanitize_finite(h, 0.1).clamp(0.1, 100.0);
        if sl < min_l {
            min_l = sl;
        }
        if sr > max_r {
            max_r = sr;
        }
        if st < min_t {
            min_t = st;
        }
        if sh > max_h {
            max_h = sh;
        }
    }

    if !min_l.is_finite() {
        min_l = 0.0;
    }
    if !max_r.is_finite() || max_r < min_l {
        max_r = min_l;
    }
    if !min_t.is_finite() {
        min_t = 0.0;
    }
    (
        min_l.clamp(0.0, 100.0),
        max_r.clamp(min_l.clamp(0.0, 100.0), 100.0),
        min_t.clamp(0.0, 100.0),
        max_h.clamp(0.1, 100.0),
    )
}

/// Clusters raw PDF text items into visual horizontal lines with Indic subscript/superscript
/// ottakshara & matra rescue.
pub fn cluster_items_into_lines(mut items: Vec<PositionedItem>) -> Vec<LineCluster> {
    items.retain(|it| !it.raw_text.trim().is_empty());
    for it in &mut items {
        it.left_pct = sanitize_finite(it.left_pct, 0.0).clamp(0.0, 100.0);
        it.right_pct = sanitize_finite(it.right_pct, it.left_pct).clamp(it.left_pct, 100.0);
        it.top_pct = sanitize_finite(it.top_pct, 0.0).clamp(0.0, 100.0);
        it.height_pct = sanitize_finite(it.height_pct, 1.0).clamp(0.1, 100.0);
        it.font_size_px = sanitize_finite(it.font_size_px, 12.0).clamp(4.0, 200.0);
    }

    items.sort_by(|a, b| {
        a.top_pct
            .total_cmp(&b.top_pct)
            .then_with(|| a.left_pct.total_cmp(&b.left_pct))
    });

    let mut buckets: Vec<LineCluster> = Vec::new();
    for cur in items {
        let is_stacked_indic = starts_with_combining_or_virama(&cur.raw_text)
            || cur
                .raw_text
                .chars()
                .next()
                .is_some_and(|c| matches!(c, '\u{00C0}'..='\u{00FF}'));

        let mut target_idx: Option<usize> = None;
        let start_scan = buckets.len().saturating_sub(4);
        for bi in (start_scan..buckets.len()).rev() {
            let b = &buckets[bi];
            let dy = (cur.top_pct - b.anchor_top_pct).abs();
            let normal_tol = (b.avg_height_pct * 0.68).max(0.85);
            let horiz_overlap =
                cur.left_pct <= b.max_right_pct + 1.2 && cur.right_pct >= b.min_left_pct - 1.2;
            if dy <= normal_tol || (is_stacked_indic && horiz_overlap && dy <= b.avg_height_pct * 1.65)
            {
                target_idx = Some(bi);
                break;
            }
        }

        if let Some(bi) = target_idx {
            let b = &mut buckets[bi];
            let n = b.items.len() as f32;
            b.avg_height_pct = ((b.avg_height_pct * n) + cur.height_pct) / (n + 1.0);
            b.min_left_pct = b.min_left_pct.min(cur.left_pct);
            b.max_right_pct = b.max_right_pct.max(cur.right_pct);
            b.items.push(cur);
        } else {
            buckets.push(LineCluster {
                anchor_top_pct: cur.top_pct,
                avg_height_pct: cur.height_pct,
                min_left_pct: cur.left_pct,
                max_right_pct: cur.right_pct,
                items: vec![cur],
            });
        }
    }

    for b in &mut buckets {
        b.items.sort_by(|a, c| a.left_pct.total_cmp(&c.left_pct));
    }
    buckets
}

/// Theorem 5: 1D 2-Means / exact Otsu variance-maximizing gap threshold classifier.
/// Strictly guarantees `0 < 0.18 * em_pct <= tau_word <= 0.58 * em_pct < +inf`.
pub fn compute_adaptive_word_threshold(raw_gaps: &[f32], em_pct: f32) -> f32 {
    let safe_em = sanitize_finite(em_pct, 1.5).clamp(0.2, 25.0);
    let min_tau = 0.18 * safe_em;
    let max_tau = 0.58 * safe_em;
    let tau_base = 0.28 * safe_em;

    let mut pos: Vec<f32> = raw_gaps
        .iter()
        .copied()
        .filter(|g| g.is_finite() && *g > 0.0 && *g < 3.5 * safe_em)
        .collect();

    if pos.len() < 6 {
        return tau_base.clamp(min_tau, max_tau);
    }

    pos.sort_by(|a, b| a.total_cmp(b));
    let n = pos.len();
    let total_sum: f64 = pos.iter().map(|&v| v as f64).sum();

    let mut best_between = -1.0_f64;
    let mut best_mu1 = 0.0_f64;
    let mut best_mu2 = 0.0_f64;
    let mut prefix_sum = 0.0_f64;

    for (idx, &val) in pos.iter().enumerate().take(n - 1) {
        prefix_sum += val as f64;
        let w1 = (idx + 1) as f64;
        let w2 = (n - idx - 1) as f64;
        let mu1 = prefix_sum / w1;
        let mu2 = (total_sum - prefix_sum) / w2;
        let diff = mu2 - mu1;
        let between = w1 * w2 * diff * diff;
        if between > best_between {
            best_between = between;
            best_mu1 = mu1;
            best_mu2 = mu2;
        }
    }

    if best_mu1 > 0.0 && best_mu2 >= 1.75 * best_mu1 {
        let mid = ((best_mu1 + best_mu2) * 0.5) as f32;
        sanitize_finite(mid, tau_base).clamp(min_tau, max_tau)
    } else {
        tau_base.clamp(min_tau, max_tau)
    }
}

/// Checks if two adjacent items on a line should be hard-merged prior to Viterbi.
pub fn should_pre_coalesce(prev_text: &str, cur_text: &str, gap_pct: f32, tau_word: f32) -> bool {
    let g = sanitize_finite(gap_pct, 999.0);
    if g <= 0.35 * tau_word {
        return true;
    }
    if g <= 1.45 * tau_word
        && (ends_with_virama_or_joiner(prev_text) || starts_with_combining_or_virama(cur_text))
    {
        return true;
    }
    false
}

/// Computes the normalized gap ratio `g_i = max(0, delta_x) / max(0.05, tau_word)`.
#[inline]
pub fn normalize_gap(delta_x: f32, tau_word: f32) -> f32 {
    let dx = sanitize_finite(delta_x, 0.0).max(0.0);
    let denom = sanitize_finite(tau_word, 0.28).max(0.05);
    dx / denom
}
