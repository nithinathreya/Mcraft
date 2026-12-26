use super::manager::index_pack_into_db;
use super::reader::{format_entry_payload, parse_ifo_str, DictZipReader};
use super::{lookup_word, suggest_headwords, toggle_pack};
use crate::engines::indic_proofread;
use crate::storage::db::init_pool;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::io::Write;
use std::path::Path;
use std::time::Instant;
use uuid::Uuid;

fn build_synthetic_dictzip(chunks: &[&[u8]], chunk_len: u16) -> Vec<u8> {
    let mut comp_chunks: Vec<Vec<u8>> = Vec::new();
    for ch in chunks {
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        enc.write_all(ch).unwrap();
        comp_chunks.push(enc.finish().unwrap());
    }

    // Build RA extra subfield: ver(u16=1), chlen(u16), chcnt(u16), sizes[chcnt](u16)
    let mut ra = Vec::new();
    ra.extend_from_slice(&1u16.to_le_bytes());
    ra.extend_from_slice(&chunk_len.to_le_bytes());
    ra.extend_from_slice(&(comp_chunks.len() as u16).to_le_bytes());
    for cc in &comp_chunks {
        ra.extend_from_slice(&(cc.len() as u16).to_le_bytes());
    }

    let mut extra = Vec::new();
    extra.extend_from_slice(b"RA");
    extra.extend_from_slice(&(ra.len() as u16).to_le_bytes());
    extra.extend_from_slice(&ra);

    let mut out = Vec::new();
    // RFC 1952 gzip header with FEXTRA (0x04)
    out.extend_from_slice(&[0x1F, 0x8B, 0x08, 0x04, 0, 0, 0, 0, 0, 0x03]);
    out.extend_from_slice(&(extra.len() as u16).to_le_bytes());
    out.extend_from_slice(&extra);
    for cc in comp_chunks {
        out.extend_from_slice(&cc);
    }
    // Dummy CRC32 + ISIZE trailer
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out
}

fn write_synthetic_stardict(
    dir: &Path,
    stem: &str,
    entries: &[(&str, &str)],
    synonyms: &[(&str, u32)],
) -> std::path::PathBuf {
    std::fs::create_dir_all(dir).unwrap();

    let mut dict_raw = Vec::new();
    let mut idx_raw = Vec::new();
    for (word, def) in entries {
        let off = dict_raw.len() as u32;
        dict_raw.extend_from_slice(def.as_bytes());
        let sz = def.len() as u32;
        idx_raw.extend_from_slice(word.as_bytes());
        idx_raw.push(0);
        idx_raw.extend_from_slice(&off.to_be_bytes());
        idx_raw.extend_from_slice(&sz.to_be_bytes());
    }

    let mut syn_raw = Vec::new();
    for (syn, idx) in synonyms {
        syn_raw.extend_from_slice(syn.as_bytes());
        syn_raw.push(0);
        syn_raw.extend_from_slice(&idx.to_be_bytes());
    }

    // Split dict_raw into small dictzip chunks to test cross-chunk random access
    let chunk_len = 64usize;
    let chunks: Vec<&[u8]> = dict_raw.chunks(chunk_len).collect();
    let dz = build_synthetic_dictzip(&chunks, chunk_len as u16);

    let ifo_path = dir.join(format!("{stem}.ifo"));
    let ifo_text = format!(
        "StarDict's dict ifo file\nversion=2.4.2\nbookname=Test Kannada Dict\nwordcount={}\nsynwordcount={}\nidxfilesize={}\nsametypesequence=h\n",
        entries.len(),
        synonyms.len(),
        idx_raw.len()
    );
    std::fs::write(&ifo_path, ifo_text).unwrap();
    std::fs::write(dir.join(format!("{stem}.idx")), &idx_raw).unwrap();
    std::fs::write(dir.join(format!("{stem}.dict.dz")), &dz).unwrap();
    if !syn_raw.is_empty() {
        std::fs::write(dir.join(format!("{stem}.syn")), &syn_raw).unwrap();
    }
    ifo_path
}

fn temp_test_dir(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("mcraft_stardict_{tag}_{}", Uuid::new_v4().simple()))
}

#[test]
fn test_ifo_and_ammonia_sanitization() {
    let info = parse_ifo_str(
        "StarDict's dict ifo file\nversion=3.0.0\nbookname=Alar Test\nwordcount=42\nidxoffsetbits=64\nsametypesequence=h\n",
    )
    .unwrap();
    assert_eq!(info.version, "3.0.0");
    assert_eq!(info.idxoffsetbits, 64);
    assert_eq!(info.wordcount, 42);

    let dirty = b"<b>Meaning:</b> student<script>alert('xss')</script><img src=x onerror=alert(1)>";
    let formatted = format_entry_payload(dirty, "h");
    assert!(formatted.plain_text.contains("student"));
    assert!(!formatted.safe_html.contains("<script"));
    assert!(!formatted.safe_html.contains("onerror"));
}

#[test]
fn test_dictzip_random_access_synonym_stem_and_proofread_bridge() {
    let dir = temp_test_dir("bridge");
    let db_path = dir.join("test.db");
    let pool = init_pool(
        &db_path,
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string(),
    )
    .unwrap();

    let entries = [
        (
            "ಭಾಷಾವಿಜ್ಞಾನ",
            "<b>Linguistics</b> — scientific study of language.",
        ),
        (
            "ವಿದ್ಯಾರ್ಥಿ",
            "<b>Student</b> — a learner enrolled in a school or college.",
        ),
        (
            "ಮುಖ್ಯರಸ್ತೆ",
            "<b>Main road</b> — primary thoroughfare in a city.",
        ),
        ("ಭಾರತ", "<b>India</b> — country in South Asia."),
    ];
    let synonyms = [("ಶಿಷ್ಯ", 1u32)];
    let ifo_path = write_synthetic_stardict(&dir.join("pack"), "kn_test", &entries, &synonyms);

    // Direct DictZip random-access speed check
    let dz_reader = DictZipReader::open(&dir.join("pack/kn_test.dict.dz"), "h".into()).unwrap();
    let t0 = Instant::now();
    let first = dz_reader.read_formatted_entry(0, entries[0].1.len() as u32).unwrap();
    let elapsed_ms = t0.elapsed().as_secs_f32() * 1000.0;
    assert!(first.plain_text.contains("Linguistics"));
    assert!(elapsed_ms < 25.0, "Expected fast dictzip read, got {elapsed_ms} ms");

    // Index into SQLCipher in a single transaction
    let pack = index_pack_into_db(
        &pool,
        "kn_test_pack",
        "kn",
        "en",
        "unit_test",
        "",
        "MIT Test",
        &ifo_path,
    )
    .unwrap();
    assert_eq!(pack.word_count, 4);

    // Exact lookup
    let exact = lookup_word(&pool, "ಭಾಷಾವಿಜ್ಞಾನ", Some("kn"), Some(5)).unwrap();
    assert_eq!(exact.len(), 1);
    assert_eq!(exact[0].matched_via, "exact");
    assert!(exact[0].plain_text.contains("Linguistics"));
    assert!(exact[0].phonetic_guide.is_some());

    // Synonym lookup
    let syn_hits = lookup_word(&pool, "ಶಿಷ್ಯ", Some("kn"), Some(5)).unwrap();
    assert_eq!(syn_hits.len(), 1);
    assert_eq!(syn_hits[0].matched_via, "synonym");
    assert!(syn_hits[0].plain_text.contains("Student"));

    // Indic agglutinative stem fallback (`ವಿದ್ಯಾರ್ಥಿಗಳಿಗೆ` -> `ವಿದ್ಯಾರ್ಥಿ`)
    let stem_hits = lookup_word(&pool, "ವಿದ್ಯಾರ್ಥಿಗಳಿಗೆ", Some("kn"), Some(5)).unwrap();
    assert_eq!(stem_hits.len(), 1);
    assert_eq!(stem_hits[0].matched_via, "stem_fallback");
    assert_eq!(stem_hits[0].headword, "ವಿದ್ಯಾರ್ಥಿ");

    // Prefix autocomplete suggestions
    let sugg = suggest_headwords(&pool, "ಭಾ", Some("kn"), Some(10)).unwrap();
    assert!(sugg.iter().any(|s| s.headword == "ಭಾರತ"));
    assert!(sugg.iter().any(|s| s.headword == "ಭಾಷಾವಿಜ್ಞಾನ"));

    // Proofreading bridge: lexicon hydration picks up StarDict headwords immediately
    indic_proofread::invalidate_lexicon_cache(Some("kn"));
    let lex = indic_proofread::load_lexicon_for_lang(Some(&pool), "kn");
    assert!(lex.contains("ಭಾಷಾವಿಜ್ಞಾನ"));
    assert!(lex.contains("ವಿದ್ಯಾರ್ಥಿ"));
    assert!(lex.contains("ಮುಖ್ಯರಸ್ತೆ"));

    let proofed = indic_proofread::proofread_plain_text(Some(&pool), Some("kn"), "ಭಾμಾವಿಜ್ಞಾನ");
    assert_eq!(proofed.text.trim(), "ಭಾಷಾವಿಜ್ಞಾನ");

    // Disabling proofread_enabled removes it after cache invalidation
    toggle_pack(&pool, "kn_test_pack", true, false).unwrap();
    let lex_after = indic_proofread::load_lexicon_for_lang(Some(&pool), "kn");
    assert!(!lex_after.contains("ಭಾಷಾವಿಜ್ಞಾನ"));

    let _ = std::fs::remove_dir_all(&dir);
}
