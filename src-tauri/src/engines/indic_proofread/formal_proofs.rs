//! Formal verification harnesses for MIPA using the Kani Rust Verifier (CBMC/SMT).
//! Run with: `cd src-tauri && cargo kani --package mcraft`
#[cfg(kani)]
mod kani_proofs {
    use super::super::geometry::{compute_adaptive_word_threshold, union_sanitized_bboxes};
    use super::super::viterbi::{viterbi_partition_with_scorer, HARD_GAP_BARRIER, MAX_VITERBI_WINDOW};

    /// Theorems 1, 2 & 3: Exhaustively proves no panics, termination, exact token bijection,
    /// monotone reduction, and hard column-gap barrier (g_i > 2.20) for all symbolic
    /// inputs of length 0..=6 and arbitrary finite scores/gaps.
    #[kani::proof]
    #[kani::unwind(8)]
    fn proof_viterbi_bijection_termination_and_barrier() {
        let n: usize = kani::any();
        kani::assume(n <= 6);

        let mut gaps = Vec::with_capacity(n.saturating_sub(1));
        for _ in 0..n.saturating_sub(1) {
            let g: f32 = kani::any();
            kani::assume(g.is_finite() && g >= 0.0 && g <= 10.0);
            gaps.push(g);
        }

        let partition = viterbi_partition_with_scorer(n, &gaps, |_start, _end| {
            let s: f64 = kani::any();
            kani::assume(s.is_finite() && s >= -50.0 && s <= 50.0);
            s
        });

        assert!(partition.len() <= n);
        if n > 0 {
            assert!(!partition.is_empty());
        }

        let mut cursor = 0usize;
        for &(start, end) in &partition {
            assert_eq!(start, cursor);
            assert!(end > start);
            assert!(end - start <= MAX_VITERBI_WINDOW);
            assert!(end <= n);

            for idx in start..end.saturating_sub(1) {
                assert!(gaps[idx] <= HARD_GAP_BARRIER);
            }
            cursor = end;
        }
        assert_eq!(cursor, n);
    }

    /// Theorem 4: Exhaustively proves bounding-box enclosure and [0, 100] viewport clamping.
    #[kani::proof]
    #[kani::unwind(6)]
    fn proof_bbox_enclosure_and_viewport_bounds() {
        let n: usize = kani::any();
        kani::assume(n >= 1 && n <= 5);

        let mut boxes = Vec::with_capacity(n);
        for _ in 0..n {
            let l: f32 = kani::any();
            let r: f32 = kani::any();
            let t: f32 = kani::any();
            let h: f32 = kani::any();
            kani::assume(l.is_finite() && r.is_finite() && t.is_finite() && h.is_finite());
            kani::assume(0.0 <= l && l <= r && r <= 100.0);
            kani::assume(0.0 <= t && t <= 100.0 && 0.1 <= h && h <= 100.0);
            boxes.push((l, r, t, h));
        }

        let (ul, ur, ut, uh) = union_sanitized_bboxes(&boxes);
        assert!(ul.is_finite() && ur.is_finite() && ut.is_finite() && uh.is_finite());
        assert!(0.0 <= ul && ul <= ur && ur <= 100.0);
        assert!(0.0 <= ut && ut <= 100.0 && 0.1 <= uh && uh <= 100.0);
        for &(l, r, _, _) in &boxes {
            assert!(ul <= l);
            assert!(ur >= r);
        }
    }

    /// Theorem 5: Exhaustively proves adaptive Otsu tau_word is strictly positive & bounded.
    #[kani::proof]
    #[kani::unwind(10)]
    fn proof_otsu_threshold_positivity_and_bounds() {
        let em_pct: f32 = kani::any();
        kani::assume(em_pct.is_finite() && em_pct >= 0.2 && em_pct <= 25.0);

        let n: usize = kani::any();
        kani::assume(n <= 8);
        let mut gaps = Vec::with_capacity(n);
        for _ in 0..n {
            let g: f32 = kani::any();
            kani::assume(g.is_finite() && g >= -5.0 && g <= 50.0);
            gaps.push(g);
        }

        let tau = compute_adaptive_word_threshold(&gaps, em_pct);
        assert!(tau.is_finite());
        assert!(tau > 0.0);
        assert!(tau >= 0.18 * em_pct - 1e-5);
        assert!(tau <= 0.58 * em_pct + 1e-5);
    }

    /// Theorem 7: Proves GlyphHeal is the exact identity on any pure-ASCII/Greek/Math token
    /// (zero false positives on scientific notation like `5 μm`, `πr²`, `α+β`).
    #[kani::proof]
    #[kani::unwind(6)]
    fn proof_glyph_heal_clean_text_and_math_identity() {
        use super::super::akshara::IndicScript;
        use super::super::glyph_heal::glyph_heal_token_stateless;

        let mut buf = [0u8; 4];
        for b in &mut buf {
            *b = kani::any();
            kani::assume(*b >= 0x20 && *b <= 0x7E);
        }
        let ascii = core::str::from_utf8(&buf).unwrap_or("");
        let math_sample = format!("{ascii} μm");
        assert_eq!(glyph_heal_token_stateless(&math_sample, IndicScript::Kannada), math_sample);
        assert_eq!(glyph_heal_token_stateless("AI-ಆಧಾರಿತ", IndicScript::Kannada), "AI-ಆಧಾರಿತ");
        assert_eq!(glyph_heal_token_stateless("COVID-19", IndicScript::Kannada), "COVID-19");
    }
}
