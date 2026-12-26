use super::akshara::{akshara_count, IndicScript};
use super::viterbi::{proofread_indic_run_viterbi, CandidateToken, IndicLexiconIndex};
use super::{proofread_page_layout, proofread_plain_text, ProofreadPageRequest, RawPdfTextItem};
use std::collections::HashSet;

#[test]
fn test_kannada_and_hindi_full_akshara_repair() {
    let kn = proofread_plain_text(None, Some("kn"), "ಭಾ ರ ತ");
    assert_eq!(kn.text, "ಭಾರತ");

    let kn_suffix = proofread_plain_text(None, Some("kn"), "ವಿ ದ್ಯಾ ರ್ಥಿ ಗಳು");
    assert_eq!(kn_suffix.text, "ವಿದ್ಯಾರ್ಥಿಗಳು");

    let hi = proofread_plain_text(None, Some("hi"), "स ं वि धा न");
    assert_eq!(hi.text, "संविधान");

    let hi_vid = proofread_plain_text(None, Some("hi"), "वि द्या ल य");
    assert_eq!(hi_vid.text, "विद्यालय");
}

#[test]
fn test_valid_separate_words_stay_separated() {
    let mut lex = IndicLexiconIndex::default();
    lex.insert_word("ರಾಮ", 50.0);
    lex.insert_word("ಬಂದ", 50.0);
    let toks = vec![
        CandidateToken {
            text: "ರಾಮ".into(),
            left_pct: 10.0,
            right_pct: 16.0,
            top_pct: 10.0,
            height_pct: 2.0,
            font_size_px: 12.0,
            bold: false,
            italic: false,
            script: IndicScript::Kannada,
            was_repaired: false,
        },
        CandidateToken {
            text: "ಬಂದ".into(),
            left_pct: 17.0,
            right_pct: 22.0,
            top_pct: 10.0,
            height_pct: 2.0,
            font_size_px: 12.0,
            bold: false,
            italic: false,
            script: IndicScript::Kannada,
            was_repaired: false,
        },
    ];
    let (groups, joins) =
        proofread_indic_run_viterbi(&toks, &[1.2], IndicScript::Kannada, &lex, &HashSet::new());
    assert_eq!(joins, 0);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].text, "ರಾಮ");
    assert_eq!(groups[1].text, "ಬಂದ");
}

#[test]
fn test_multiscript_and_urdu_rtl() {
    let ta = proofread_plain_text(None, Some("ta"), "த மி ழ் நா டு");
    assert_eq!(ta.text.replace(' ', ""), "தமிழ்நாடு");

    let te = proofread_plain_text(None, Some("te"), "భా ర త దే శ ం");
    assert_eq!(te.text.replace(' ', ""), "భారతదేశం");

    let ml = proofread_plain_text(None, Some("ml"), "കേ ര ള ം");
    assert_eq!(ml.text.replace(' ', ""), "കേരളം");

    let bn = proofread_plain_text(None, Some("bn"), "বা ং লা দে শ");
    assert_eq!(bn.text.replace(' ', ""), "বাংলাদেশ");

    let ur = proofread_plain_text(None, Some("ur"), "ہ ن د و س ت ا ن");
    assert_eq!(ur.text.replace(' ', ""), "ہندوستان");
}

#[test]
fn test_column_gap_prevents_merge() {
    let items = vec![
        RawPdfTextItem {
            raw_text: "ಭಾ".into(),
            font_name: String::new(),
            style_family: String::new(),
            left_pct: 10.0,
            right_pct: 13.0,
            top_pct: 10.0,
            height_pct: 1.8,
            font_size_px: 12.0,
            item_width_px: 22.0,
            rotation_deg: 0.0,
            opacity: 1.0,
        },
        RawPdfTextItem {
            raw_text: "ರತ".into(),
            font_name: String::new(),
            style_family: String::new(),
            left_pct: 35.0, // huge column gap
            right_pct: 40.0,
            top_pct: 10.0,
            height_pct: 1.8,
            font_size_px: 12.0,
            item_width_px: 30.0,
            rotation_deg: 0.0,
            opacity: 1.0,
        },
    ];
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
    assert_eq!(res.layout_spans.len(), 2);
}

#[test]
fn test_mixed_indic_and_english_line() {
    // Two broken Kannada words separated by a wider inter-word gap alongside English & digits
    let items = vec![
        ("Chapter", 2.0, 9.0),
        ("3:", 10.5, 12.5),
        ("ಪ", 14.0, 15.5),
        ("ರಿ", 15.8, 17.3),
        ("ಸ", 17.6, 19.1),
        ("ರ", 19.4, 20.9),
        ("ವಿ", 22.8, 24.3),
        ("ಜ್ಞಾ", 24.6, 26.6),
        ("ನ", 26.9, 28.4),
        ("(Environmental", 30.0, 44.0),
        ("Science)", 45.2, 53.0),
        ("—", 54.0, 55.5),
        ("2026", 56.5, 62.0),
    ]
    .into_iter()
    .map(|(txt, l, r)| RawPdfTextItem {
        raw_text: txt.into(),
        font_name: String::new(),
        style_family: String::new(),
        left_pct: l,
        right_pct: r,
        top_pct: 10.0,
        height_pct: 1.8,
        font_size_px: 12.0,
        item_width_px: (r - l) * 7.6,
        rotation_deg: 0.0,
        opacity: 1.0,
    })
    .collect();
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
    let text = res.flow_paragraphs.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join(" ");
    assert!(text.contains("Chapter"), "got: {text}");
    assert!(text.contains("2026"), "got: {text}");
    assert!(text.contains("ಪರಿಸರ"), "got: {text}");
    assert!(text.contains("ವಿಜ್ಞಾನ"), "got: {text}");
}

#[test]
fn test_akshara_counts_and_400_token_latency() {
    assert_eq!(akshara_count("ಭಾರತ", IndicScript::Kannada), 3);
    assert_eq!(akshara_count("ವಿದ್ಯಾರ್ಥಿ", IndicScript::Kannada), 3);
    assert_eq!(akshara_count("संविधान", IndicScript::Devanagari), 4);

    let mut items = Vec::with_capacity(400);
    let syls = ["ಭಾ", "ರ", "ತ", "ಕ"];
    for row in 0..20 {
        for col in 0..20 {
            let l = 5.0 + (col as f32) * 3.1;
            items.push(RawPdfTextItem {
                raw_text: syls[col % syls.len()].into(),
                font_name: String::new(),
                style_family: String::new(),
                left_pct: l,
                right_pct: l + 2.8,
                top_pct: 5.0 + (row as f32) * 4.0,
                height_pct: 1.8,
                font_size_px: 12.0,
                item_width_px: 20.0,
                rotation_deg: 0.0,
                opacity: 1.0,
            });
        }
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
    assert!(res.telemetry.elapsed_ms < 50.0, "took {} ms", res.telemetry.elapsed_ms);
    assert!(res.telemetry.coalesced_span_count < 400);
}

#[test]
fn test_hybrid_kannada_leaked_nudi_symbol_glyphs() {
    // Greek mu (U+03BC) and micro sign (U+00B5) leaked inside Unicode Kannada words
    let fixed_mu = proofread_plain_text(None, Some("kn"), "ಭಾμಾವಿಜ್ಞಾನ");
    assert_eq!(fixed_mu.text, "ಭಾಷಾವಿಜ್ಞಾನ");

    let fixed_micro = proofread_plain_text(None, Some("kn"), "ಭಾµಾವಿಜ್ಞಾನ");
    assert_eq!(fixed_micro.text, "ಭಾಷಾವಿಜ್ಞಾನ");

    // Split across 3 PDF TextItems: ["ಭಾ", "μ", "ಾವಿಜ್ಞಾನ"]
    let split = proofread_plain_text(None, Some("kn"), "ಭಾ μ ಾವಿಜ್ಞಾನ");
    assert_eq!(split.text, "ಭಾಷಾವಿಜ್ಞಾನ");

    // Math/science guard: μ and ± outside Kannada must remain untouched
    let math = proofread_plain_text(None, Some("en"), "x = 10 μm, a ± b");
    assert!(math.text.contains("μm"));
    assert!(math.text.contains("±"));
}

#[test]
fn test_stage_2_5_glyph_heal_multiscript_and_repha() {
    use super::glyph_heal::{glyph_heal_token_stateless, glyph_heal_token, PageCmapVotes};
    use super::viterbi::IndicLexiconIndex;

    // Kannada μ & ð arkavattu/repha
    assert_eq!(glyph_heal_token_stateless("ಭಾμಾವಿಜ್ಞಾನ", IndicScript::Kannada), "ಭಾಷಾವಿಜ್ಞಾನ");
    assert_eq!(glyph_heal_token_stateless("ವಿμಯ", IndicScript::Kannada), "ವಿಷಯ");
    assert_eq!(glyph_heal_token_stateless("ಭಾμೆ", IndicScript::Kannada), "ಭಾಷೆ");
    assert_eq!(glyph_heal_token_stateless("ಪುರುμ", IndicScript::Kannada), "ಪುರುಷ");
    assert_eq!(glyph_heal_token_stateless("ವμð", IndicScript::Kannada), "ವರ್ಷ");
    assert_eq!(glyph_heal_token_stateless("ಧಮð", IndicScript::Kannada), "ಧರ್ಮ");

    // Devanagari, Telugu, Malayalam
    assert_eq!(glyph_heal_token_stateless("विμय", IndicScript::Devanagari), "विषय");
    assert_eq!(glyph_heal_token_stateless("भाμा", IndicScript::Devanagari), "भाषा");
    assert_eq!(glyph_heal_token_stateless("భాμా", IndicScript::Telugu), "భాషా");
    assert_eq!(glyph_heal_token_stateless("വിμയം", IndicScript::Malayalam), "വിഷയം");

    // Science/Math guard
    assert_eq!(glyph_heal_token_stateless("5 μm", IndicScript::Kannada), "5 μm");
    assert_eq!(glyph_heal_token_stateless("μ = 0.45", IndicScript::Kannada), "μ = 0.45");
    assert_eq!(glyph_heal_token_stateless("πr²", IndicScript::Devanagari), "πr²");
    assert_eq!(glyph_heal_token_stateless("α + β", IndicScript::Kannada), "α + β");

    // Tier 3 page-wide font CMap consensus voting on PUA character
    let mut lex = IndicLexiconIndex::default();
    lex.insert_word("ವಿದ್ಯಾಕ್ಷೇತ್ರ", 20.0);
    let mut votes = PageCmapVotes::default();
    let pua = '\u{E001}';
    // Seed 2 high-confidence votes via known lexicon matches
    votes.record("F1", pua, "ಕ್ಷ", 0.92);
    votes.record("F1", pua, "ಕ್ಷ", 0.92);
    let oov = glyph_heal_token(&format!("ಅ{pua}ರ"), IndicScript::Kannada, "F1", &lex, &mut votes);
    assert_eq!(oov.text, "ಅಕ್ಷರ");
    assert_eq!(oov.repairs_applied, 1);

    // Printable ASCII legacy single-glyph leaks across scripts
    assert_eq!(glyph_heal_token_stateless("ಮುR್ಯರಸ್ತೆ", IndicScript::Kannada), "ಮುಖ್ಯರಸ್ತೆ");
    assert_eq!(glyph_heal_token_stateless("ಸಂR್ಯೆ", IndicScript::Kannada), "ಸಂಖ್ಯೆ");
    assert_eq!(glyph_heal_token_stateless("ಮುR್ಯ", IndicScript::Kannada), "ಮುಖ್ಯ");
    assert_eq!(glyph_heal_token_stateless("ಉಲ್ಲೇR", IndicScript::Kannada), "ಉಲ್ಲೇಖ");
    assert_eq!(glyph_heal_token_stateless("Rಂಡ", IndicScript::Kannada), "ಖಂಡ");
    assert_eq!(glyph_heal_token_stateless("fवज्ञान", IndicScript::Devanagari), "विज्ञान");
    assert_eq!(glyph_heal_token_stateless("सं[या", IndicScript::Devanagari), "संख्या");
    assert_eq!(glyph_heal_token_stateless("தமிo்", IndicScript::Tamil), "தமிழ்");
    assert_eq!(glyph_heal_token_stateless("ముR్య", IndicScript::Telugu), "ముఖ్య");
    assert_eq!(glyph_heal_token_stateless("Iേരളം", IndicScript::Malayalam), "കേരളം");
    assert_eq!(glyph_heal_token_stateless("Kলম", IndicScript::Bengali), "কলম");
    assert_eq!(glyph_heal_token_stateless("Kਬਰ", IndicScript::Gurmukhi), "ਖਬਰ");

    // Tier 2 universal exhaustive single-slot consonant search (unknown ASCII char '@')
    let mut kn_lex = IndicLexiconIndex::default();
    kn_lex.insert_word("ಮುಖ್ಯ", 30.0);
    kn_lex.insert_word("ರಸ್ತೆ", 30.0);
    let mut kn_votes = PageCmapVotes::default();
    let tier2 = glyph_heal_token("ಮು@್ಯರಸ್ತೆ", IndicScript::Kannada, "UNK", &kn_lex, &mut kn_votes);
    assert_eq!(tier2.text, "ಮುಖ್ಯರಸ್ತೆ");

    // Bilingual / hyphenated / acronym guards
    assert_eq!(glyph_heal_token_stateless("AI-ಆಧಾರಿತ", IndicScript::Kannada), "AI-ಆಧಾರಿತ");
    assert_eq!(glyph_heal_token_stateless("USB-ಕೇಬಲ್", IndicScript::Kannada), "USB-ಕೇಬಲ್");
    assert_eq!(glyph_heal_token_stateless("COVID-19", IndicScript::Kannada), "COVID-19");
    assert_eq!(glyph_heal_token_stateless("NCERT", IndicScript::Kannada), "NCERT");

    // Phantom Latin-1 ottakshara leak inside Kannada conjunct chain (`ವೈಶಿಷ್ಟö್ಯಗಳನ್ನು` -> `ವೈಶಿಷ್ಟ್ಯಗಳನ್ನು`)
    assert_eq!(
        glyph_heal_token_stateless("ವೈಶಿಷ್ಟö್ಯಗಳನ್ನು", IndicScript::Kannada),
        "ವೈಶಿಷ್ಟ್ಯಗಳನ್ನು"
    );
    let plain_res = proofread_plain_text(None, Some("kn"), "ವೈಶಿಷ್ಟö್ಯಗಳನ್ನು");
    assert_eq!(plain_res.text.trim(), "ವೈಶಿಷ್ಟ್ಯಗಳನ್ನು");
    let mut kn_lex2 = IndicLexiconIndex::default();
    kn_lex2.insert_word("ವೈಶಿಷ್ಟ್ಯಗಳನ್ನು", 20.0);
    let mut kn_votes2 = PageCmapVotes::default();
    let missing_ott =
        glyph_heal_token("ವೈಶಿಷö್ಯಗಳನ್ನು", IndicScript::Kannada, "NUDI", &kn_lex2, &mut kn_votes2);
    assert_eq!(missing_ott.text, "ವೈಶಿಷ್ಟ್ಯಗಳನ್ನು");

    // Real Nudi tokens extracted from Karnataka KTBS textbooks in local vault
    use crate::engines::indic_pdf_decoder::decode_nudi_kannada;
    assert_eq!(decode_nudi_kannada("ªÉÊ²μÀÖöåUÀ¼À£ÀÄß"), "ವೈಶಿಷ್ಟ್ಯಗಳನ್ನು");
    assert_eq!(decode_nudi_kannada("¸ÁévÀAvÀæöåªÀ£ÀÄß"), "ಸ್ವಾತಂತ್ರ್ಯವನ್ನು");
    assert_eq!(decode_nudi_kannada("¸ÁPÀë÷åUÀ¼À£ÀÄß"), "ಸಾಕ್ಷ್ಯಗಳನ್ನು");
    assert_eq!(decode_nudi_kannada("¸ÀÆPÀë÷äªÁV"), "ಸೂಕ್ಷ್ಮವಾಗಿ");
    assert_eq!(decode_nudi_kannada("ªÀÄºÀvÀÛ÷é"), "ಮಹತ್ತ್ವ");
    assert_eq!(decode_nudi_kannada("¥ÀÇtðUÉÆ¼ÀÄîªÀ"), "ಪೂರ್ಣಗೊಳ್ಳುವ");
    assert_eq!(decode_nudi_kannada("¨sÁμÁ«eÁÕ£À"), "ಭಾಷಾವಿಜ್ಞಾನ");
    assert_eq!(decode_nudi_kannada("«μÀÄÚ"), "ವಿಷ್ಣು");
    assert_eq!(decode_nudi_kannada("gÁ¶ÖçÃAiÀÄ"), "ರಾಷ್ಟ್ರೀಯ");
    assert_eq!(decode_nudi_kannada("¸ÀA§A¢ü¹zÀAvÉ"), "ಸಂಬಂಧಿಸಿದಂತೆ");
    assert_eq!(decode_nudi_kannada("§¼ÀPÉ"), "ಬಳಕೆ");
    assert_eq!(decode_nudi_kannada("¨ÉA§®"), "ಬೆಂಬಲ");
    assert_eq!(decode_nudi_kannada("M§âgÁV"), "ಒಬ್ಬರಾಗಿ");

    // Genuine Kannada visarga (`B` -> `ಃ`) vs English watermark (`@KTBS NOT TO BE REPUBLISHED`)
    assert_eq!(decode_nudi_kannada("zÀÄBR"), "ದುಃಖ");
    assert_eq!(decode_nudi_kannada("¥ÀÄ£ÀB"), "ಪುನಃ");
    let mixed = decode_nudi_kannada("¨ÉAUÀ¼ÀÆgÀÄ-560 003. @KTBS NOT TO BE REPUBLISHED");
    assert!(mixed.contains("ಬೆಂಗಳೂರು-560"));
    assert!(mixed.contains("@KTBS NOT TO BE REPUBLISHED"));
    assert!(!mixed.contains('ಃ'));
}
