//! Dependency-free deterministic property-based verification suite (500+ randomized cases
//! per invariant) so `cargo test` runs completely offline with zero external crate downloads.
use super::akshara::{classify_token_script, IndicScript};
use super::geometry::{compute_adaptive_word_threshold, union_sanitized_bboxes};
use super::viterbi::{
    proofread_indic_run_viterbi, viterbi_partition_with_scorer, CandidateToken, IndicLexiconIndex,
    HARD_GAP_BARRIER, MAX_VITERBI_WINDOW,
};
use super::{proofread_page_layout, ProofreadPageRequest, RawPdfTextItem};
use std::collections::HashSet;

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn gen_range(&mut self, max: usize) -> usize {
        if max == 0 {
            0
        } else {
            (self.next_u64() as usize) % max
        }
    }
    fn gen_f32(&mut self, lo: f32, hi: f32) -> f32 {
        let u = (self.next_u64() as f64) / (u64::MAX as f64);
        lo + (hi - lo) * (u as f32)
    }
}

fn strip_ws(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn make_tok(text: &str, left: f32, width: f32, script: IndicScript) -> CandidateToken {
    CandidateToken {
        text: text.to_string(),
        left_pct: left,
        right_pct: (left + width).min(100.0),
        top_pct: 10.0,
        height_pct: 2.0,
        font_size_px: 12.0,
        bold: false,
        italic: false,
        script,
        was_repaired: false,
    }
}

const SCRIPT_POOLS: &[(IndicScript, &[&str])] = &[
    (IndicScript::Kannada, &["ಭಾ", "ರ", "ತ", "ವಿ", "ದ್ಯಾ", "ರ್ಥಿ", "ಗಳು", "ಕ", "ನ್ನ", "ಡ"]),
    (IndicScript::Devanagari, &["सं", "वि", "धा", "न", "वि", "द्या", "ल", "य", "प्र", "शा"]),
    (IndicScript::Tamil, &["த", "மி", "ழ்", "நா", "டு", "மா", "ண", "வ", "ர்", "கள்"]),
    (IndicScript::Telugu, &["భా", "ర", "త", "దే", "శ", "ం", "వి", "ద్యా", "ర్థు", "లు"]),
    (IndicScript::Malayalam, &["കേ", "ര", "ള", "ം", "വി", "ദ്യാ", "ർ", "ത്ഥി", "കൾ"]),
    (IndicScript::Bengali, &["বা", "ং", "লা", "দে", "শ", "বি", "দ্যা", "ল", "য়"]),
    (IndicScript::PersoArabic, &["ہ", "ن", "د", "و", "س", "ت", "ا", "ن"]),
];

#[test]
fn prop_content_conservation_all_scripts() {
    let mut rng = Rng(0xC0FFEE_1234_5678);
    let lex = IndicLexiconIndex::default();
    let corpus = HashSet::new();

    for _ in 0..600 {
        let (script, pool) = SCRIPT_POOLS[rng.gen_range(SCRIPT_POOLS.len())];
        let n = 1 + rng.gen_range(24);
        let mut tokens = Vec::with_capacity(n);
        let mut gaps = Vec::with_capacity(n.saturating_sub(1));
        let mut left = 5.0_f32;
        for i in 0..n {
            let text = pool[rng.gen_range(pool.len())];
            tokens.push(make_tok(text, left, 2.0, script));
            if i + 1 < n {
                let g = rng.gen_f32(0.0, 3.0);
                gaps.push(g);
                left = (left + 2.0 + g * 0.4).min(97.0);
            }
        }
        let expected: String = tokens.iter().map(|t| t.text.as_str()).collect();
        let (groups, _) = proofread_indic_run_viterbi(&tokens, &gaps, script, &lex, &corpus);
        let actual: String = groups.iter().map(|g| g.text.as_str()).collect();
        assert_eq!(strip_ws(&actual), strip_ws(&expected));
        assert!(groups.len() <= tokens.len());
    }
}

#[test]
fn prop_hard_column_barrier_never_crossed() {
    let mut rng = Rng(0xBAD_BEEF_9988);
    for _ in 0..600 {
        let n = 2 + rng.gen_range(20);
        let mut gaps: Vec<f32> = (0..n - 1).map(|_| rng.gen_f32(0.0, 3.5)).collect();
        let barrier_idx = rng.gen_range(n - 1);
        gaps[barrier_idx] = rng.gen_f32(HARD_GAP_BARRIER + 0.05, 15.0);

        let ranges = viterbi_partition_with_scorer(n, &gaps, |_s, _e| rng.gen_f32(-20.0, 20.0) as f64);
        let mut cursor = 0usize;
        for (start, end) in ranges {
            assert_eq!(start, cursor);
            assert!(end > start && end - start <= MAX_VITERBI_WINDOW);
            for idx in start..end.saturating_sub(1) {
                assert!(
                    gaps[idx] <= HARD_GAP_BARRIER,
                    "crossed barrier at {idx} with gap {}",
                    gaps[idx]
                );
            }
            cursor = end;
        }
        assert_eq!(cursor, n);
    }
}

#[test]
fn prop_mixed_script_isolation() {
    let mut rng = Rng(0xA1B2_C3D4_E5F6);
    let indic = ["ಕ", "ನ್ನ", "ಡ", "ಭಾ", "ರ", "ತ"];
    let latin = ["Chapter", "Science", "Unit"];
    let digits = ["2026", "10", "3"];

    for _ in 0..500 {
        let mut items = Vec::new();
        let mut left = 4.0_f32;
        let count = 3 + rng.gen_range(12);
        for _ in 0..count {
            let pick = rng.gen_range(3);
            let txt = match pick {
                0 => indic[rng.gen_range(indic.len())],
                1 => latin[rng.gen_range(latin.len())],
                _ => digits[rng.gen_range(digits.len())],
            };
            items.push(RawPdfTextItem {
                raw_text: txt.to_string(),
                font_name: String::new(),
                style_family: String::new(),
                left_pct: left,
                right_pct: (left + 3.0).min(99.0),
                top_pct: 10.0,
                height_pct: 1.8,
                font_size_px: 12.0,
                item_width_px: 22.0,
                rotation_deg: 0.0,
                opacity: 1.0,
            });
            left = (left + 4.2).min(95.0);
        }
        let res = proofread_page_layout(
            None,
            &ProofreadPageRequest {
                lang_hint: Some("kn".into()),
                force_encoding: Some("unicode".into()),
                viewport_width_px: 760.0,
                viewport_height_px: 1000.0,
                zoom: 1.0,
                enable_viterbi: true,
                strip_watermarks: true,
                repeated_watermarks: Vec::new(),
                items,
            },
        );
        for sp in &res.layout_spans {
            let sc = classify_token_script(&sp.text);
            assert_ne!(
                sc,
                IndicScript::Mixed,
                "unexpected mixed-script span: {}",
                sp.text
            );
        }
    }
}

#[test]
fn prop_geometry_enclosure_and_no_nan() {
    let mut rng = Rng(0x7777_8888_9999);
    for _ in 0..500 {
        let n = 1 + rng.gen_range(8);
        let mut boxes = Vec::with_capacity(n);
        for i in 0..n {
            if i == 0 && rng.gen_range(4) == 0 {
                boxes.push((f32::NAN, f32::INFINITY, -10.0, f32::NAN));
            } else {
                let l = rng.gen_f32(-5.0, 105.0);
                let r = l + rng.gen_f32(-2.0, 15.0);
                let t = rng.gen_f32(-5.0, 105.0);
                let h = rng.gen_f32(-1.0, 20.0);
                boxes.push((l, r, t, h));
            }
        }
        let (ul, ur, ut, uh) = union_sanitized_bboxes(&boxes);
        assert!(ul.is_finite() && ur.is_finite() && ut.is_finite() && uh.is_finite());
        assert!((0.0..=100.0).contains(&ul));
        assert!(ul <= ur && ur <= 100.0);
        assert!((0.0..=100.0).contains(&ut));
        assert!(uh >= 0.1 && uh <= 100.0);

        let em = rng.gen_f32(0.2, 20.0);
        let gaps: Vec<f32> = (0..n).map(|_| rng.gen_f32(-2.0, 10.0)).collect();
        let tau = compute_adaptive_word_threshold(&gaps, em);
        assert!(tau.is_finite() && tau > 0.0);
        assert!(tau >= 0.18 * em - 1e-4 && tau <= 0.58 * em + 1e-4);
    }
}

#[test]
fn prop_idempotence_on_resolved_output() {
    let mut rng = Rng(0x4242_4242_1337);
    let words = ["ಭಾರತ", "ವಿದ್ಯಾರ್ಥಿಗಳು", "ಪರಿಸರ", "ವಿಜ್ಞಾನ", "ನಮ್ಮ", "ದೇಶ"];
    for _ in 0..500 {
        let count = 2 + rng.gen_range(6);
        let mut left = 5.0_f32;
        let mut items = Vec::new();
        for _ in 0..count {
            let w = words[rng.gen_range(words.len())];
            let width = 4.0_f32;
            items.push(RawPdfTextItem {
                raw_text: w.to_string(),
                font_name: String::new(),
                style_family: String::new(),
                left_pct: left,
                right_pct: (left + width).min(98.0),
                top_pct: 12.0,
                height_pct: 1.8,
                font_size_px: 12.0,
                item_width_px: 30.0,
                rotation_deg: 0.0,
                opacity: 1.0,
            });
            left = (left + width + 1.2).min(95.0);
        }
        let req1 = ProofreadPageRequest {
            lang_hint: Some("kn".into()),
            force_encoding: Some("unicode".into()),
            viewport_width_px: 760.0,
            viewport_height_px: 1000.0,
            zoom: 1.0,
            enable_viterbi: true,
            strip_watermarks: true,
            repeated_watermarks: Vec::new(),
            items,
        };
        let res1 = proofread_page_layout(None, &req1);
        let second_items: Vec<RawPdfTextItem> = res1
            .layout_spans
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let l = 5.0 + (i as f32) * 8.0;
                RawPdfTextItem {
                    raw_text: s.text.clone(),
                    font_name: String::new(),
                    style_family: String::new(),
                    left_pct: l.min(94.0),
                    right_pct: (l + 4.0).min(98.0),
                    top_pct: 12.0,
                    height_pct: 1.8,
                    font_size_px: 12.0,
                    item_width_px: 30.0,
                    rotation_deg: 0.0,
                    opacity: 1.0,
                }
            })
            .collect();
        let req2 = ProofreadPageRequest {
            lang_hint: Some("kn".into()),
            force_encoding: Some("unicode".into()),
            viewport_width_px: 760.0,
            viewport_height_px: 1000.0,
            zoom: 1.0,
            enable_viterbi: true,
            strip_watermarks: true,
            repeated_watermarks: Vec::new(),
            items: second_items,
        };
        let res2 = proofread_page_layout(None, &req2);
        let t1: Vec<&str> = res1.layout_spans.iter().map(|s| s.text.as_str()).collect();
        let t2: Vec<&str> = res2.layout_spans.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(t1, t2);
    }
}

#[test]
fn prop_glyph_heal_never_corrupts_math_or_clean_indic() {
    use super::glyph_heal::glyph_heal_token_stateless;
    let mut rng = Rng(0x5555_AAAA_1111);
    let math_syms = ["μm", "πr²", "α + β", "± 0.5", "100°C", "×", "÷", "μ = 0.45"];
    let clean_indic = [
        ("ಭಾರತ", IndicScript::Kannada),
        ("ವಿದ್ಯಾರ್ಥಿಗಳು", IndicScript::Kannada),
        ("संविधान", IndicScript::Devanagari),
        ("தமிழ்நாடு", IndicScript::Tamil),
        ("భారతదేశం", IndicScript::Telugu),
        ("കേരളം", IndicScript::Malayalam),
    ];

    for _ in 0..500 {
        let m = math_syms[rng.gen_range(math_syms.len())];
        let num = rng.gen_range(999);
        let expr = format!("{num} {m}");
        assert_eq!(glyph_heal_token_stateless(&expr, IndicScript::Kannada), expr);
        assert_eq!(glyph_heal_token_stateless(&expr, IndicScript::Devanagari), expr);

        let (word, sc) = clean_indic[rng.gen_range(clean_indic.len())];
        assert_eq!(glyph_heal_token_stateless(word, sc), word);
    }

    // Bilingual English / acronym / hyphenated compounds must never be corrupted
    let bilingual = [
        ("AI-ಆಧಾರಿತ", IndicScript::Kannada),
        ("USB-ಕೇಬಲ್", IndicScript::Kannada),
        ("NCERT", IndicScript::Kannada),
        ("COVID-19", IndicScript::Kannada),
        ("H2O", IndicScript::Devanagari),
        ("pH", IndicScript::Kannada),
        ("B.Sc/ಪದವಿ", IndicScript::Kannada),
    ];
    for (tok, sc) in bilingual {
        assert_eq!(glyph_heal_token_stateless(tok, sc), tok);
    }
}
