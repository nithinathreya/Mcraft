use super::*;
use crate::storage::db::init_pool;
use std::time::Instant;

fn temp_db(name: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("mcraft_indic_ime_{name}_{}.db", uuid::Uuid::new_v4()));
    let _ = std::fs::remove_file(&p);
    p
}

fn cand_words(lang: &str, input: &str) -> Vec<String> {
    transliterate_pure(lang, input, 10)
        .into_iter()
        .map(|(w, _)| w)
        .collect()
}

#[test]
fn test_all_22_scheduled_languages_present() {
    let langs = list_languages(None).unwrap();
    assert_eq!(langs.len(), 22, "Expected all 22 Scheduled Languages");
    for code in ["hi", "kn", "ml", "ta", "te", "bn", "as", "gu", "pa", "or", "mr", "sa", "ne", "ur", "ks", "sd", "kok", "mai", "doi", "brx", "sat", "mni"] {
        assert!(langs.iter().any(|l| l.code == code), "Missing language {code}");
    }
    assert!(langs.iter().find(|l| l.code == "ur").unwrap().rtl);
    assert!(langs.iter().find(|l| l.code == "ks").unwrap().rtl);
    assert!(langs.iter().find(|l| l.code == "sd").unwrap().rtl);
    assert!(!langs.iter().find(|l| l.code == "hi").unwrap().rtl);
}

#[test]
fn test_primary_indic_and_rtl_transliteration() {
    let hi = cand_words("hi", "namaste");
    assert_eq!(hi[0], "नमस्ते", "hi namaste candidates: {hi:?}");

    let hi_prakash = cand_words("hi", "prakash");
    assert!(hi_prakash.contains(&"प्रकाश".to_string()), "hi prakash: {hi_prakash:?}");

    let kn = cand_words("kn", "namaskara");
    assert!(kn.contains(&"ನಮಸ್ಕಾರ".to_string()), "kn namaskara: {kn:?}");

    let ml = cand_words("ml", "enthaanu");
    assert!(ml.contains(&"എന്താണ്".to_string()), "ml enthaanu: {ml:?}");

    let ta = cand_words("ta", "vanakkam");
    assert!(ta.contains(&"வணக்கம்".to_string()), "ta vanakkam: {ta:?}");

    let te = cand_words("te", "namaskaram");
    assert!(te.contains(&"నమస్కారం".to_string()), "te namaskaram: {te:?}");

    let bn = cand_words("bn", "namaskar");
    assert!(bn.iter().any(|w| w.starts_with("নম")), "bn namaskar: {bn:?}");

    let gu = cand_words("gu", "namaste");
    assert_eq!(gu[0], "નમસ્તે", "gu namaste: {gu:?}");

    let mr = cand_words("mr", "namaskar");
    assert!(mr.contains(&"नमस्कार".to_string()), "mr namaskar: {mr:?}");

    let pa = cand_words("pa", "namaste");
    assert_eq!(pa[0], "ਨਮਸਤੇ", "pa namaste: {pa:?}");

    let or = cand_words("or", "namaskara");
    assert!(or.iter().any(|w| w.starts_with("ନମ")), "or namaskara: {or:?}");

    let sa = cand_words("sa", "namaskaram");
    assert!(sa.iter().any(|w| w.contains("नमस्")), "sa namaskaram: {sa:?}");

    let ur = cand_words("ur", "salam");
    assert!(!ur.is_empty() && ur[0].contains('س') && ur[0].contains('م'), "ur salam: {ur:?}");

    let sat = cand_words("sat", "johar");
    assert!(!sat.is_empty());

    let mni = cand_words("mni", "khurumjari");
    assert!(!mni.is_empty());
}

#[test]
fn test_sqlcipher_learning_boost_unlearn_and_glossary_roundtrip() {
    let db = temp_db("learn");
    let pool = init_pool(&db, "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string()).unwrap();

    // Learn custom NCERT term for Hindi and boost weight
    let custom = "प्रकाशसंश्लेषण";
    learn_word(&pool, "hi", "prakash", custom, "user").unwrap();
    learn_word(&pool, "hi", "prakash", custom, "user").unwrap();

    let ranked = transliterate(&pool, "hi", "prakash", Some(9)).unwrap();
    assert_eq!(ranked[0].word, custom, "Learned word must be Position #1");
    assert_eq!(ranked[0].source, "dictionary");
    assert_eq!(ranked[0].weight, 2);
    assert_eq!(ranked[1].source, "greedy");

    // Reverse transliteration
    let rev_hi = reverse_transliterate("hi", "नमस्ते").unwrap();
    assert_eq!(rev_hi, "namaste");
    let rev_kn = reverse_transliterate("kn", "ಕನ್ನಡ").unwrap();
    assert!(rev_kn.contains("kanna"), "kn reverse: {rev_kn}");

    // Train from NCERT-style bilingual text corpus
    let trained = train_from_text(&pool, "kn", "ನಮಸ್ಕಾರ ವಿದ್ಯಾರ್ಥಿಗಳೇ ವಿಜ್ಞಾನ ಪಾಠ ನಮಸ್ಕಾರ").unwrap();
    assert_eq!(trained, 4);

    // Export TSV & JSON roundtrip
    let tsv = std::env::temp_dir().join(format!("mcraft_gloss_{}.tsv", uuid::Uuid::new_v4()));
    let exp_n = export_glossary(&pool, "kn", &tsv).unwrap();
    assert_eq!(exp_n, 4);
    let imp_n = import_glossary(&pool, "kn", &tsv).unwrap();
    assert_eq!(imp_n, 4);
    let _ = std::fs::remove_file(&tsv);

    // Unlearn
    unlearn_word(&pool, "hi", custom).unwrap();
    let after = transliterate(&pool, "hi", "prakash", Some(9)).unwrap();
    assert_ne!(after[0].word, custom, "Unlearned word must be removed");

    let _ = std::fs::remove_file(&db);
}

#[test]
fn test_transliteration_latency_under_2ms() {
    let words = ["namaste", "namaskara", "enthaanu", "vanakkam", "namaskaram", "prakash", "vidyarthi"];
    let t0 = Instant::now();
    for _ in 0..10 {
        for w in words {
            let _ = transliterate_pure("kn", w, 9);
            let _ = transliterate_pure("hi", w, 9);
        }
    }
    let avg_us = t0.elapsed().as_micros() / (10 * words.len() as u128 * 2);
    assert!(avg_us < 2000, "Avg transliteration latency {avg_us} µs exceeded 2 ms");
}
