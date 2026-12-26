//! Indian-Language PDF Decoding, 22-Script Normalization & Legacy Font Engine
//!
//! Ported from `Codegres-com/Bhasini` (`Bhasini.Core` 22-language script engine)
//! plus legacy PDF font decoders (Kannada Nudi/Baraha, Hindi Kruti Dev, Tamil Bamini),
//! visual-to-logical matra repair, Perso-Arabic presentation-form normalization, and
//! Indic text quality scoring.

use regex::Regex;
use std::collections::HashSet;
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

/// Detect font encodings embedded in a PDF by inspecting `/Font` -> `/BaseFont` entries.
pub fn inspect_pdf_font_encodings(pdf_path: &Path) -> Vec<String> {
    let Ok(doc) = lopdf::Document::load(pdf_path) else {
        return Vec::new();
    };
    let mut fonts = HashSet::new();
    for obj in doc.objects.values() {
        if let Ok(dict) = obj.as_dict() {
            if let Ok(base_font) = dict.get(b"BaseFont") {
                if let Ok(name_bytes) = base_font.as_name() {
                    let name = String::from_utf8_lossy(name_bytes).to_string();
                    fonts.insert(name);
                }
            }
        }
    }
    let mut list: Vec<String> = fonts.into_iter().collect();
    list.sort();
    list
}

/// Detect whether font names or text sample match a known legacy non-Unicode Indian font.
pub fn detect_legacy_font_signature(font_names: &[String], text_sample: &str, expected_lang: &str) -> &'static str {
    let joined_fonts = font_names.join(" ").to_lowercase();
    if joined_fonts.contains("nudi")
        || joined_fonts.contains("parijatha")
        || joined_fonts.contains("lipi")
        || joined_fonts.contains("baraha")
        || joined_fonts.contains("ka-tt")
    {
        return "nudi_kannada";
    }
    if joined_fonts.contains("kruti")
        || joined_fonts.contains("devlys")
        || joined_fonts.contains("chanakya")
        || joined_fonts.contains("walkman")
        || joined_fonts.contains("aps-dv")
    {
        return "kruti_dev";
    }
    if joined_fonts.contains("bamini") || joined_fonts.contains("vanavil") || joined_fonts.contains("tm-tt") {
        return "bamini_tamil";
    }

    let has_unicode_indic = text_sample.chars().any(is_indic_or_rtl_char);
    if !has_unicode_indic {
        let latin1_markers = text_sample
            .chars()
            .filter(|c| matches!(c, '\u{00C0}'..='\u{00FF}' | '£' | '¥' | '§' | '¨' | '±' | 'µ' | '¢' | '¤' | '¦'))
            .count();
        if latin1_markers >= 2 && (expected_lang == "kn" || (latin1_markers as f64 / text_sample.len().max(1) as f64) > 0.04) {
            return "nudi_kannada";
        }
        if matches!(expected_lang, "hi" | "sa" | "mr")
            && (text_sample.contains("Hkkjr") || text_sample.contains("d{kk") || text_sample.contains("ikB") || text_sample.contains("esa "))
        {
            return "kruti_dev";
        }
    }

    "unicode"
}

pub fn is_indic_or_rtl_char(c: char) -> bool {
    matches!(
        c,
        '\u{0600}'..='\u{06FF}'   // Arabic / Urdu / Kashmiri / Sindhi
        | '\u{0900}'..='\u{0DFF}' // Devanagari through Malayalam
        | '\u{1C50}'..='\u{1C7F}' // Santali Ol Chiki
        | '\u{ABC0}'..='\u{ABFF}' // Manipuri Meetei Mayek
    )
}

pub fn is_rtl_language(lang_code: &str) -> bool {
    matches!(lang_code, "ur" | "urd" | "ks" | "sd" | "ar")
}

/// Score extracted PDF text quality (0.0 .. 1.0) to detect mojibake, PUA, or legacy garbage.
/// Any score < 0.55 triggers legacy decoding or hybrid Indic OCR fallback.
pub fn score_indic_text_quality(text: &str, expected_lang: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }

    let mut total = 0usize;
    let mut bad_chars = 0usize;
    let mut latin1_gibberish = 0usize;
    let mut indic_chars = 0usize;
    let mut ascii_alpha = 0usize;

    for ch in trimmed.chars() {
        if ch.is_whitespace() {
            continue;
        }
        total += 1;
        if ch == '\u{FFFD}' || ('\u{E000}'..='\u{F8FF}').contains(&ch) || (ch.is_control() && ch != '\n' && ch != '\t') {
            bad_chars += 1;
        } else if ('\u{00C0}'..='\u{00FF}').contains(&ch) {
            latin1_gibberish += 1;
        } else if is_indic_or_rtl_char(ch) {
            indic_chars += 1;
        } else if ch.is_ascii_alphabetic() {
            ascii_alpha += 1;
        }
    }

    if total == 0 {
        return 0.0;
    }

    let bad_ratio = (bad_chars + latin1_gibberish) as f64 / total as f64;
    if bad_ratio > 0.12 {
        return (0.45 - bad_ratio).max(0.05);
    }

    let expects_indic = !expected_lang.is_empty() && !matches!(expected_lang, "en" | "eng" | "auto");
    if expects_indic && indic_chars == 0 && ascii_alpha > 10 {
        // Non-English Indic textbook that extracted only ASCII (likely Kruti Dev or broken encoding)
        return 0.40;
    }

    let mut score = 1.0 - (bad_ratio * 2.5);
    if indic_chars > 0 {
        score = score.max(0.88);
    }
    score.clamp(0.0, 1.0)
}

// ============================================================================
// 1. Legacy Font Decoders (Nudi Kannada, Kruti Dev Hindi, Bamini Tamil)
// ============================================================================

const NUDI_COMBOS: &[(&str, &str)] = &[
  ("UÉÀ", "ಗೆ"), ("¸ÀÌø", "ಸ್ಕೃ"),
  ("AiÀÄÈ", "ಯೃ"), ("AiÀÄø", "ಯೃ"), ("AiÉÊ", "ಯೈ"),
  ("AiÀiÁ", "ಯಾ"), ("AiÀÄÄ", "ಯು"), ("AiÀÄÆ", "ಯೂ"), ("AiÉÄÃ", "ಯೇ"), ("AiÉÆÃ", "ಯೋ"),
  ("AiÀÄ", "ಯ"), ("AiÉÄ", "ಯೆ"), ("AiÉÆ", "ಯೊ"), ("AiÀiï", "ಯ್"), ("AiÀ", "ಯ"), ("¬ÄÃ", "ಯೀ"), ("¬Ä", "ಯಿ"),
  ("ªÀiÁ", "ಮಾ"), ("ªÀÄÄ", "ಮು"), ("ªÀÄÆ", "ಮೂ"), ("ªÉÄÃ", "ಮೇ"), ("ªÉÆÃ", "ಮೋ"), ("ªÀiï", "ಮ್"),
  ("ªÀÄ", "ಮ"), ("ªÉÄ", "ಮೆ"), ("ªÉÆ", "ಮೊ"), ("«ÄÃ", "ಮೀ"), ("«Ä", "ಮಿ"),
  ("PÉÆÃ", "ಕೋ"), ("PÉÆ", "ಕೊ"), ("PÉÃ", "ಕೇ"), ("PÉÊ", "ಕೈ"), ("PÀÄ", "ಕು"), ("PÀÆ", "ಕೂ"), ("PÀÈ", "ಕೃ"), ("PÀ", "ಕ"), ("PÁ", "ಕಾ"), ("PÉ", "ಕೆ"), ("PË", "ಕೌ"), ("QÃ", "ಕೀ"), ("Q", "ಕಿ"),
  ("SÉÆÃ", "ಖೋ"), ("SÉÆ", "ಖೊ"), ("SÉÃ", "ಖೇ"), ("SÀÄ", "ಖು"), ("SÀÆ", "ಖೂ"), ("SÀ", "ಖ"), ("SÁ", "ಖಾ"), ("SÉ", "ಖೆ"), ("TÃ", "ಖೀ"), ("T", "ಖಿ"),
  ("UÉÆÃ", "ಗೋ"), ("UÉÆ", "ಗೊ"), ("UÉÃ", "ಗೇ"), ("UÀÄ", "ಗು"), ("UÀÆ", "ಗೂ"), ("UÀÈ", "ಗೃ"), ("UÀ", "ಗ"), ("UÁ", "ಗಾ"), ("UÉ", "ಗೆ"), ("VÃ", "ಗೀ"), ("V", "ಗಿ"),
  ("WÉÃ", "ಘೇ"), ("WÀÄ", "ಘು"), ("WÀ", "ಘ"), ("WÁ", "ಘಾ"), ("WÉ", "ಘೆ"), ("XÃ", "ಘೀ"), ("X", "ಘಿ"),
  ("ZÉÆÃ", "ಚೋ"), ("ZÉÆ", "ಚೊ"), ("ZÉÃ", "ಚೇ"), ("ZÀÄ", "ಚು"), ("ZÀÆ", "ಚೂ"), ("ZÀ", "ಚ"), ("ZÁ", "ಚಾ"), ("ZÉ", "ಚೆ"), ("aÃ", "ಚೀ"), ("a", "ಚಿ"),
  ("bÀ", "ಛ"), ("bÁ", "ಛಾ"), ("cÃ", "ಛೀ"), ("c", "ಛಿ"),
  ("eÉÆÃ", "ಜೋ"), ("eÉÆ", "ಜೊ"), ("eÉÃ", "ಜೇ"), ("eÀÄ", "ಜು"), ("eÀ", "ಜ"), ("eÁ", "ಜಾ"), ("eÉ", "ಜೆ"), ("dÄ", "ಜು"), ("dÀ", "ಜ"), ("dÁ", "ಜಾ"), ("fÃ", "ಜೀ"), ("f", "ಜಿ"),
  ("hÀ", "ಝ"), ("hÁ", "ಝಾ"), ("i", "ಝಿ"),
  ("mÉÃ", "ಟೇ"), ("mÀÄ", "ಟು"), ("mÀ", "ಟ"), ("mÁ", "ಟಾ"), ("mÉ", "ಟೆ"), ("lÄ", "ಟು"), ("lÀ", "ಟ"), ("lÁ", "ಟಾ"), ("nÃ", "ಟೀ"), ("n", "ಟಿ"),
  ("oÀ", "ಠ"), ("oÁ", "ಠಾ"), ("pÃ", "ಠೀ"), ("p", "ಠಿ"),
  ("qÉÆÃ", "ಡೋ"), ("qÉÆ", "ಡೊ"), ("qÉÃ", "ಡೇ"), ("qÀÄ", "ಡು"), ("qÀÆ", "ಡೂ"), ("qÀ", "ಡ"), ("qÁ", "ಡಾ"), ("qÉ", "ಡೆ"), ("rÃ", "ಡೀ"), ("r", "ಡಿ"),
  ("qsÀ", "ಢ"), ("qsÁ", "ಢಾ"), ("rü", "ಢಿ"),
  ("tÉÃ", "ಣೇ"), ("tÄ", "ಣು"), ("tÀ", "ಣ"), ("tÁ", "ಣಾ"), ("tÉ", "ಣೆ"), ("uÃ", "ಣೀ"), ("u", "ಣಿ"),
  ("vÉÆÃ", "ತೋ"), ("vÉÆ", "ತೊ"), ("vÉÃ", "ತೇ"), ("vÀÄ", "ತು"), ("vÀÆ", "ತೂ"), ("vÀÈ", "ತೃ"), ("vÀ", "ತ"), ("vÁ", "ತಾ"), ("vÉ", "ತೆ"), ("wÃ", "ತೀ"), ("w", "ತಿ"),
  ("xÀ", "ಥ"), ("xÁ", "ಥಾ"), ("xÀÄ", "ಥು"), ("xÉ", "ಥೆ"), ("yÃ", "ಥೀ"), ("y", "ಥಿ"),
  ("zsÉÃ", "ಧೇ"), ("zsÀÄ", "ಧು"), ("zsÀ", "ಧ"), ("zsÁ", "ಧಾ"), ("zsÉ", "ಧೆ"), ("¢üÃ", "ಧೀ"), ("¢ü", "ಧಿ"),
  ("zÉÆÃ", "ದೋ"), ("zÉÆ", "ದೊ"), ("zÉÃ", "ದೇ"), ("zÀÄ", "ದು"), ("zÀÆ", "ದೂ"), ("zÀÈ", "ದೃ"), ("zÀ", "ದ"), ("zÁ", "ದಾ"), ("zÉ", "ದೆ"), ("¢Ã", "ದೀ"), ("¢", "ದಿ"),
  ("£ÉÆÃ", "ನೋ"), ("£ÉÆ", "ನೊ"), ("£ÉÃ", "ನೇ"), ("£ÀÄ", "ನು"), ("£ÀÆ", "ನೂ"), ("£À", "ನ"), ("£Á", "ನಾ"), ("£É", "ನೆ"), ("¤Ã", "ನೀ"), ("¤", "ನಿ"),
  ("¥sÀÄ", "ಫು"), ("¥sÀ", "ಫ"), ("¥sÁ", "ಫಾ"), ("¥sÉ", "ಫೆ"), ("¦üÃ", "ಫೀ"), ("¦ü", "ಫಿ"),
  ("¥ÉÆÃ", "ಪೋ"), ("¥ÉÆ", "ಪೊ"), ("¥ÉÃ", "ಪೇ"), ("¥ÀÄ", "ಪು"), ("¥ÀÅ", "ಪು"), ("¥ÀÆ", "ಪೂ"), ("¥ÀÈ", "ಪೃ"), ("¥À", "ಪ"), ("¥Á", "ಪಾ"), ("¥É", "ಪೆ"), ("¦Ã", "ಪೀ"), ("¦", "ಪಿ"),
  ("¨sÉÆÃ", "ಭೋ"), ("¨sÉÆ", "ಭೊ"), ("¨sÉÃ", "ಭೇ"), ("¨sÀÄ", "ಭು"), ("¨sÀÆ", "ಭೂ"), ("¨sÀ", "ಭ"), ("¨sÁ", "ಭಾ"), ("¨sÉ", "ಭೆ"), ("©üÃ", "ಭೀ"), ("©ü", "ಭಿ"),
  ("¨ÉÆÃ", "ಬೋ"), ("¨ÉÆ", "ಬೊ"), ("¨ÉÃ", "ಬೇ"), ("¨ÀÄ", "ಬು"), ("¨ÀÆ", "ಬೂ"), ("¨À", "ಬ"), ("¨Á", "ಬಾ"), ("¨É", "ಬೆ"), ("©Ã", "ಬೀ"), ("©", "ಬಿ"),
  ("gÉÆÃ", "ರೋ"), ("gÉÆ", "ರೊ"), ("gÉÃ", "ರೇ"), ("gÀÄ", "ರು"), ("gÀÆ", "ರೂ"), ("gÀ", "ರ"), ("gÁ", "ರಾ"), ("gÉ", "ರೆ"), ("jÃ", "ರೀ"), ("j", "ರಿ"),
  ("¯ÉÆÃ", "ಲೋ"), ("¯ÉÆ", "ಲೊ"), ("¯ÉÃ", "ಲೇ"), ("®Ä", "ಲು"), ("®Æ", "ಲೂ"), ("®", "ಲ"), ("¯Á", "ಲಾ"), ("¯É", "ಲೆ"), ("°Ã", "ಲೀ"), ("°", "ಲಿ"),
  ("ªÉÇÃ", "ವೋ"), ("ªÉÇ", "ವೊ"), ("ªÉÃ", "ವೇ"), ("ªÀÅ", "ವು"), ("ªÀÇ", "ವೂ"), ("ªÀ", "ವ"), ("ªÁ", "ವಾ"), ("ªÉ", "ವೆ"), ("«Ã", "ವೀ"), ("«", "ವಿ"),
  ("±ÉÆÃ", "ಶೋ"), ("±ÉÆ", "ಶೊ"), ("±ÉÃ", "ಶೇ"), ("±ÀÄ", "ಶು"), ("±ÀÆ", "ಶೂ"), ("±À", "ಶ"), ("±Á", "ಶಾ"), ("±É", "ಶೆ"), ("²Ã", "ಶೀ"), ("²", "ಶಿ"),
  ("µÉÆÃ", "ಷೋ"), ("µÉÆ", "ಷೊ"), ("µÉÃ", "ಷೇ"), ("µÀÄ", "ಷು"), ("µÀÆ", "ಷೂ"), ("µÀ", "ಷ"), ("µÁ", "ಷಾ"), ("µÉ", "ಷೆ"), ("¶Ã", "ಷೀ"), ("¶", "ಷಿ"),
  ("¸ÉÆÃ", "ಸೋ"), ("¸ÉÆ", "ಸೊ"), ("¸ÉÃ", "ಸೇ"), ("¸ÀÄ", "ಸು"), ("¸ÀÆ", "ಸೂ"), ("¸À", "ಸ"), ("¸Á", "ಸಾ"), ("¸É", "ಸೆ"), ("¹Ã", "ಸೀ"), ("¹", "ಸಿ"),
  ("ºÉÆÃ", "ಹೋ"), ("ºÉÆ", "ಹೊ"), ("ºÉÃ", "ಹೇ"), ("ºÀÄ", "ಹು"), ("ºÀÆ", "ಹೂ"), ("ºÀ", "ಹ"), ("ºÁ", "ಹಾ"), ("ºÉ", "ಹೆ"), ("»Ã", "ಹೀ"), ("»", "ಹಿ"),
  ("¼ÉÆÃ", "ಳೋ"), ("¼ÉÆ", "ಳೊ"), ("¼ÉÃ", "ಳೇ"), ("¼ÀÄ", "ಳು"), ("¼ÀÆ", "ಳೂ"), ("¼À", "ಳ"), ("¼Á", "ಳಾ"), ("¼É", "ಳೆ"), ("½Ã", "ಳೀ"), ("½", "ಳಿ"),
];

fn has_nudi_non_ascii_marker(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(
            c,
            '\u{00A0}'..='\u{00FF}' | 'μ'
        )
    })
}

pub fn decode_nudi_kannada(input: &str) -> String {
    if !has_nudi_non_ascii_marker(input) {
        return input.to_string();
    }

    // Decode per whitespace-separated token so English/ALL-CAPS words on the same line
    // (e.g. `@KTBS NOT TO BE REPUBLISHED`) are never mangled into Nudi `B` -> `ಃ`.
    if input.contains(' ') || input.contains('\t') {
        let mut result = String::with_capacity(input.len());
        let mut cur = String::new();
        for ch in input.chars() {
            if ch.is_whitespace() {
                if !cur.is_empty() {
                    result.push_str(&decode_nudi_token(&cur));
                    cur.clear();
                }
                result.push(ch);
            } else {
                cur.push(ch);
            }
        }
        if !cur.is_empty() {
            result.push_str(&decode_nudi_token(&cur));
        }
        return result;
    }

    decode_nudi_token(input)
}

fn decode_nudi_token(input: &str) -> String {
    if !has_nudi_non_ascii_marker(input) {
        return input.to_string();
    }

    let mut out = input.replace(['\u{200B}', '\u{FEFF}', '\u{00AD}'], "");
    for (src, dst) in NUDI_COMBOS {
        if out.contains(src) {
            out = out.replace(src, dst);
        }
    }

    let mut mapped = String::with_capacity(out.len());
    for ch in out.chars() {
        let rep = match ch {
            'C' => "ಅ", 'D' => "ಆ", 'E' => "ಇ", 'F' => "ಈ", 'G' => "ಉ", 'H' => "ಊ",
            'I' => "ಋ", 'J' => "ಎ", 'K' => "ಏ", 'L' => "ಐ", 'M' => "ಒ", 'N' => "ಓ", 'O' => "ಔ",
            'A' => "ಂ", 'B' => "ಃ",
            'À' | 's' | 'ü' | 'ö' | '÷' | 'õ' => "",
            'Á' => "ಾ", 'Â' => "ಿ", 'Ã' => "ೀ", 'Ä' | 'Å' => "ು", 'Æ' | 'Ç' => "ೂ",
            'È' | 'ø' => "ೃ", 'ù' => "ೄ", 'É' => "ೆ", 'Ê' => "ೈ", 'Ë' => "ೌ", 'ï' => "್",
            'P' => "ಕ", 'R' | 'S' => "ಖ", 'U' => "ಗ", 'W' => "ಘ",
            'Z' => "ಚ", 'b' => "ಛ", 'd' | 'e' => "ಜ", 'h' => "ಝ",
            'l' | 'm' => "ಟ", 'o' => "ಠ", 'q' => "ಡ", 't' => "ಣ",
            'v' => "ತ", 'x' => "ಥ", 'z' => "ದ", '£' => "ನ",
            '¥' => "ಪ", '§' | '¨' => "ಬ", 'ª' => "ವ", 'g' => "ರ", '¯' => "ಲ",
            '±' => "ಶ", 'µ' | 'μ' => "ಷ", '¸' => "ಸ", 'º' => "ಹ", '¼' => "ಳ",
            'Ì' => "್ಕ", 'Í' => "್ಖ", 'Î' => "್ಗ", 'Ï' => "್ಘ", 'Ð' => "್ಙ",
            'Ñ' => "್ಚ", 'Ò' => "್ಛ", 'Ó' => "್ಜ", 'Ô' => "್ಝ", 'Õ' => "್ಞ",
            'Ö' => "್ಟ", '×' => "್ಠ", 'Ø' => "್ಡ", 'Ù' => "್ಢ", 'Ú' => "್ಣ",
            'Û' => "್ತ", 'Ü' => "್ಥ", 'Ý' => "್ದ", 'Þ' => "್ಧ", 'ß' => "್ನ",
            'à' => "್ಪ", 'á' => "್ಫ", 'â' => "್ಬ", 'ã' => "್ಭ", 'ä' => "್ಮ",
            'å' => "್ಯ", 'æ' | 'ç' => "್ರ", 'è' => "್ಲ", 'é' => "್ವ",
            'ê' => "್ಶ", 'ë' => "್ಷ", 'ì' => "್ಸ", 'í' => "್ಹ", 'î' => "್ಳ",
            'ð' => "ರ್",
            _ => {
                mapped.push(ch);
                continue;
            }
        };
        mapped.push_str(rep);
    }

    // Reorder Nudi arkavattu (ರ್) before base consonant
    if let Ok(re_arka) = Regex::new(r"([\u{0C95}-\u{0CB9}](?:\u{0CCD}[\u{0C95}-\u{0CB9}])*[\u{0CBE}-\u{0CCC}]?)ರ್") {
        mapped = re_arka.replace_all(&mapped, "ರ್$1").into_owned();
    }
    // Move vowel sign that preceded ottakshara(s) after the conjunct
    if let Ok(re_vow) = Regex::new(r"([\u{0CBE}-\u{0CCC}])((?:\u{0CCD}[\u{0C95}-\u{0CB9}])+)") {
        mapped = re_vow.replace_all(&mapped, "$2$1").into_owned();
    }
    mapped = mapped
        .replace("\u{0CC6}\u{0CC0}", "\u{0CC7}")
        .replace("\u{0CC6}\u{0CC1}", "\u{0CCA}")
        .replace("\u{0CC6}\u{0CC2}", "\u{0CCA}")
        .replace("\u{0CCA}\u{0CC0}", "\u{0CCB}")
        .replace("\u{0CC6}\u{0CC8}", "\u{0CC8}")
        .replace("\u{0CBF}\u{0CC0}", "\u{0CC0}");

    mapped.nfc().collect()
}

pub fn decode_kruti_dev(input: &str) -> String {
    const KRUTI: &[(&str, &str)] = &[
        ("{k", "क्ष"), ("=k", "त्र"), ("=", "त्र"), ("K", "ज्ञ"), ("J", "श्र"),
        ("Hkk", "भा"), ("Hk", "भ"), ("vk", "आ"), ("v", "अ"),
        ("bZ", "ई"), ("b", "इ"), ("mQ", "ऊ"), ("m", "उ"), ("Å", "ऊ"),
        ("_", "ऋ"), (",s", "ऐ"), (",", "ए"), ("vks", "ओ"), ("vkS", "औ"),
        ("d", "क"), ("[k", "ख"), ("x", "ग"), ("?k", "घ"), ("³", "ङ"),
        ("p", "च"), ("N", "छ"), ("t", "ज"), ("÷", "झ"), ("¥", "ञ"),
        ("V", "ट"), ("B", "ठ"), ("M", "ड"), ("<", "ढ"), (".k", "ण"),
        ("r", "त"), ("Fk", "थ"), ("n", "द"), ("/k", "ध"), ("u", "न"),
        ("i", "प"), ("Q", "फ"), ("c", "ब"), ("H", "भ"), ("e", "म"),
        (";", "य"), ("j", "र"), ("y", "ल"), ("o", "व"),
        ("'k", "श"), ("\"k", "ष"), ("l", "स"), ("g", "ह"),
        ("k", "ा"), ("h", "ी"), ("q", "ु"), ("w", "ू"), ("`", "ृ"),
        ("s", "े"), ("S", "ै"), ("ks", "ो"), ("kS", "ौ"),
        ("a", "ं"), ("¡", "ँ"), ("%", "ः"), ("~", "्"), ("A", "।"),
    ];
    let mut out = input.to_string();
    for (src, dst) in KRUTI {
        if out.contains(src) {
            out = out.replace(src, dst);
        }
    }
    if let Ok(re_i) = Regex::new(r"f([\u{0915}-\u{0939}](?:\u{094D}[\u{0915}-\u{0939}])*)") {
        out = re_i.replace_all(&out, "$1ि").into_owned();
    }
    if let Ok(re_r) = Regex::new(r"([\u{0915}-\u{0939}][\u{093E}-\u{094C}]?)Z") {
        out = re_r.replace_all(&out, "र्$1").into_owned();
    }
    out.nfc().collect()
}

pub fn decode_bamini_tamil(input: &str) -> String {
    const BAMINI: &[(&str, &str)] = &[
        ("f;", "க்"), ("q;", "ங்"), ("r;", "ச்"), ("Q;", "ஞ்"), ("l;", "ட்"),
        ("z;", "ண்"), ("j;", "த்"), ("e;", "ந்"), ("g;", "ப்"), ("k;", "ம்"),
        ("a;", "ய்"), ("u;", "ர்"), ("y;", "ல்"), ("t;", "வ்"), ("o;", "ழ்"),
        ("s;", "ள்"), ("w;", "ற்"), ("d;", "ன்"),
        ("f", "க"), ("q", "ங"), ("r", "ச"), ("Q", "ஞ"), ("l", "ட"),
        ("z", "ண"), ("j", "த"), ("e", "ந"), ("g", "ப"), ("k", "ம"),
        ("a", "ய"), ("u", "ர"), ("y", "ல"), ("t", "வ"), ("o", "ழ"),
        ("s", "ள"), ("w", "ற"), ("d", "ன"),
        ("m", "அ"), ("M", "ஆ"), (",", "இ"), ("<", "ஈ"), ("c", "உ"),
        ("C", "ஊ"), ("v", "எ"), ("V", "ஏ"), ("I", "ஐ"), ("x", "ஒ"), ("X", "ஓ"),
        ("h", "ா"), ("p", "ி"), ("P", "ீ"), ("n", "ெ"), ("N", "ே"), ("i", "ை"),
        (";", "்"),
    ];
    let mut out = input.to_string();
    for (src, dst) in BAMINI {
        if out.contains(src) {
            out = out.replace(src, dst);
        }
    }
    // Reorder pre-base Tamil vowel signs (ெ, ே, ை) after consonant
    if let Ok(re_tam) = Regex::new(r"([\u{0BC6}\u{0BC7}\u{0BC8}])([\u{0B95}-\u{0BB9}])") {
        out = re_tam.replace_all(&out, "$2$1").into_owned();
    }
    out.nfc().collect()
}

// ============================================================================
// 2. Visual-to-Logical Unicode Repair & Bhasini 22-Script Engine
// ============================================================================

/// Repair PDF visual-order pre-base matras, stray virama spaces, and Arabic Presentation Forms.
pub fn repair_visual_indic_order(input: &str) -> String {
    use std::sync::OnceLock;
    static RE_VIR: OnceLock<Regex> = OnceLock::new();
    static RE_PRE: OnceLock<Regex> = OnceLock::new();
    static RE_BN: OnceLock<Regex> = OnceLock::new();
    static RE_PA: OnceLock<Regex> = OnceLock::new();
    static RE_GU: OnceLock<Regex> = OnceLock::new();
    static RE_TA: OnceLock<Regex> = OnceLock::new();
    static RE_ML: OnceLock<Regex> = OnceLock::new();
    static RE_OR: OnceLock<Regex> = OnceLock::new();

    if input.is_ascii() {
        return input.to_string();
    }

    let mut s = normalize_arabic_presentation_forms(input);

    // Collapse stray spaces right before/after virama/halant across Brahmic scripts
    let re_vir = RE_VIR.get_or_init(|| {
        Regex::new(r"\s*([\u{094D}\u{09CD}\u{0A4D}\u{0ACD}\u{0B4D}\u{0BCD}\u{0C4D}\u{0CCD}\u{0D4D}])\s*")
            .expect("valid RE_VIR")
    });
    if s.contains(' ') || s.contains('\t') {
        s = re_vir.replace_all(&s, "$1").into_owned();
    }

    // Reorder visual pre-base matras stored BEFORE consonant -> logical AFTER consonant
    if s.contains('\u{093F}') {
        let re = RE_PRE.get_or_init(|| {
            Regex::new(r"\u{093F}([\u{0915}-\u{0939}](?:\u{094D}[\u{0915}-\u{0939}])*)").expect("valid RE_PRE")
        });
        s = re.replace_all(&s, "$1\u{093F}").into_owned();
    }
    if s.contains('\u{09BF}') {
        let re = RE_BN.get_or_init(|| {
            Regex::new(r"\u{09BF}([\u{0995}-\u{09B9}](?:\u{09CD}[\u{0995}-\u{09B9}])*)").expect("valid RE_BN")
        });
        s = re.replace_all(&s, "$1\u{09BF}").into_owned();
    }
    if s.contains('\u{0A3F}') {
        let re = RE_PA.get_or_init(|| {
            Regex::new(r"\u{0A3F}([\u{0A15}-\u{0A39}](?:\u{0A4D}[\u{0A15}-\u{0A39}])*)").expect("valid RE_PA")
        });
        s = re.replace_all(&s, "$1\u{0A3F}").into_owned();
    }
    if s.contains('\u{0ABF}') {
        let re = RE_GU.get_or_init(|| {
            Regex::new(r"\u{0ABF}([\u{0A95}-\u{0AB9}](?:\u{0ACD}[\u{0A95}-\u{0AB9}])*)").expect("valid RE_GU")
        });
        s = re.replace_all(&s, "$1\u{0ABF}").into_owned();
    }
    if s.contains('\u{0BC6}') || s.contains('\u{0BC7}') || s.contains('\u{0BC8}') {
        let re = RE_TA.get_or_init(|| {
            Regex::new(r"([\u{0BC6}\u{0BC7}\u{0BC8}])([\u{0B95}-\u{0BB9}])").expect("valid RE_TA")
        });
        s = re.replace_all(&s, "$2$1").into_owned();
    }
    if s.contains('\u{0D46}') || s.contains('\u{0D47}') || s.contains('\u{0D48}') {
        let re = RE_ML.get_or_init(|| {
            Regex::new(r"([\u{0D46}\u{0D47}\u{0D48}])([\u{0D15}-\u{0D39}])").expect("valid RE_ML")
        });
        s = re.replace_all(&s, "$2$1").into_owned();
    }
    if s.contains('\u{0B47}') {
        let re = RE_OR.get_or_init(|| {
            Regex::new(r"\u{0B47}([\u{0B15}-\u{0B39}])").expect("valid RE_OR")
        });
        s = re.replace_all(&s, "$1\u{0B47}").into_owned();
    }

    s
}

/// Normalize Arabic Presentation Forms-A/B (U+FB50..U+FEFF) from PDFs to canonical Urdu/Kashmiri/Sindhi Unicode.
pub fn normalize_arabic_presentation_forms(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = match ch {
            '\u{FB50}'..='\u{FB51}' => 'ٱ',
            '\u{FB56}'..='\u{FB59}' => 'پ',
            '\u{FB66}'..='\u{FB69}' => 'ٹ',
            '\u{FB7A}'..='\u{FB7D}' => 'چ',
            '\u{FB88}'..='\u{FB89}' => 'ڈ',
            '\u{FB8C}'..='\u{FB8D}' => 'ڑ',
            '\u{FB8A}'..='\u{FB8B}' => 'ژ',
            '\u{FB92}'..='\u{FB95}' => 'گ',
            '\u{FB9E}'..='\u{FB9F}' => 'ں',
            '\u{FBA6}'..='\u{FBA9}' => 'ہ',
            '\u{FBAA}'..='\u{FBAD}' => 'ھ',
            '\u{FBAE}'..='\u{FBAF}' => 'ے',
            '\u{FBFC}'..='\u{FBFF}' => 'ی',
            '\u{FE8D}'..='\u{FE8E}' => 'ا',
            '\u{FE8F}'..='\u{FE92}' => 'ب',
            '\u{FE95}'..='\u{FE98}' => 'ت',
            '\u{FE99}'..='\u{FE9C}' => 'ث',
            '\u{FE9D}'..='\u{FEA0}' => 'ج',
            '\u{FEA1}'..='\u{FEA4}' => 'ح',
            '\u{FEA5}'..='\u{FEA8}' => 'خ',
            '\u{FEA9}'..='\u{FEAA}' => 'د',
            '\u{FEAB}'..='\u{FEAC}' => 'ذ',
            '\u{FEAD}'..='\u{FEAE}' => 'ر',
            '\u{FEAF}'..='\u{FEB0}' => 'ز',
            '\u{FEB1}'..='\u{FEB4}' => 'س',
            '\u{FEB5}'..='\u{FEB8}' => 'ش',
            '\u{FEB9}'..='\u{FEBC}' => 'ص',
            '\u{FEBD}'..='\u{FEC0}' => 'ض',
            '\u{FEC1}'..='\u{FEC4}' => 'ط',
            '\u{FEC5}'..='\u{FEC8}' => 'ظ',
            '\u{FEC9}'..='\u{FECC}' => 'ع',
            '\u{FECD}'..='\u{FED0}' => 'غ',
            '\u{FED1}'..='\u{FED4}' => 'ف',
            '\u{FED5}'..='\u{FED8}' => 'ق',
            '\u{FED9}'..='\u{FEDC}' => 'ک',
            '\u{FEDD}'..='\u{FEE0}' => 'ل',
            '\u{FEE1}'..='\u{FEE4}' => 'م',
            '\u{FEE5}'..='\u{FEE8}' => 'ن',
            '\u{FEED}'..='\u{FEEE}' => 'و',
            '\u{FEF1}'..='\u{FEF4}' => 'ی',
            '\u{FEF5}'..='\u{FEF6}' => { out.push_str("لآ"); continue; }
            '\u{FEF7}'..='\u{FEF8}' => { out.push_str("لأ"); continue; }
            '\u{FEFB}'..='\u{FEFC}' => { out.push_str("لا"); continue; }
            _ => ch,
        };
        out.push(mapped);
    }
    out
}

/// Apply Bhasini script-specific Unicode post-processing rules (Malayalam chillus, Bengali nukta, Gurmukhi, etc.).
pub fn post_process_indic_script(text: &str, lang_code: &str) -> String {
    let mut s = text.to_string();

    // Malayalam atomic chillu normalization (Unicode 5.1+)
    s = s
        .replace("\u{0D23}\u{0D4D}\u{200D}", "ൺ")
        .replace("\u{0D28}\u{0D4D}\u{200D}", "ൻ")
        .replace("\u{0D30}\u{0D4D}\u{200D}", "ർ")
        .replace("\u{0D32}\u{0D4D}\u{200D}", "ൽ")
        .replace("\u{0D33}\u{0D4D}\u{200D}", "ൾ");

    // Bengali & Assamese nukta normalization
    s = s
        .replace("\u{09AF}\u{09BC}", "\u{09DF}")
        .replace("\u{09A1}\u{09BC}", "\u{09DC}")
        .replace("\u{09A2}\u{09BC}", "\u{09DD}");

    if lang_code == "as" {
        // Assamese preserves ৰ (U+09F0) and ৱ (U+09F1)
        s = s.replace('\u{09B0}', "\u{09F0}");
    }

    s.nfc().collect()
}

/// Second-pass repair for disjointed Indic & Latin words from PDF extraction or OCR:
/// - Strips zero-width / soft-hyphen artifacts
/// - Rejoins hyphenated line-breaks ("edu- cation" -> "education")
/// - Collapses stray spaces before Indic matras/virama/anusvara/visarga
/// - Rejoins broken virama conjuncts ("ಸ್ ವತಂತ್ರ" -> "ಸ್ವತಂತ್ರ") & orphaned arkavattu/repha ("ರ್ ಕ" -> "ರ್ಕ")
pub fn repair_disjointed_words(input: &str) -> String {
    let mut s = input
        .replace(['\u{200B}', '\u{FEFF}', '\u{00AD}'], "")
        .replace('\u{00A0}', " ");

    // 1. Rejoin line-break hyphenated splits
    if let Ok(re_hyph) = Regex::new(r"([A-Za-z\u{0900}-\u{0D7F}])-\s+([A-Za-z\u{0900}-\u{0D7F}])") {
        s = re_hyph.replace_all(&s, "$1$2").into_owned();
    }

    // 2. Collapse spaces BEFORE Indic dependent vowel signs, virama, anusvara, visarga, nukta
    if let Ok(re_pre_mark) = Regex::new(
        r"\s+([\u{0900}-\u{0903}\u{093A}-\u{094F}\u{0951}-\u{0957}\u{0962}-\u{0963}\u{0981}-\u{0983}\u{09BC}\u{09BE}-\u{09CD}\u{09D7}\u{0A01}-\u{0A03}\u{0A3C}\u{0A3E}-\u{0A4D}\u{0A70}-\u{0A71}\u{0A81}-\u{0A83}\u{0ABC}\u{0ABE}-\u{0ACD}\u{0B01}-\u{0B03}\u{0B3C}\u{0B3E}-\u{0B4D}\u{0B56}-\u{0B57}\u{0B82}-\u{0B83}\u{0BBE}-\u{0BCD}\u{0BD7}\u{0C00}-\u{0C03}\u{0C3E}-\u{0C4D}\u{0C55}-\u{0C56}\u{0C81}-\u{0C83}\u{0CBC}\u{0CBE}-\u{0CCD}\u{0CD5}-\u{0CD6}\u{0D01}-\u{0D03}\u{0D3E}-\u{0D4D}\u{0D57}])",
    ) {
        s = re_pre_mark.replace_all(&s, "$1").into_owned();
    }

    // 3. Collapse spaces AFTER virama/halant when followed by an Indic consonant
    if let Ok(re_vir_next) = Regex::new(
        r"([\u{094D}\u{09CD}\u{0A4D}\u{0ACD}\u{0B4D}\u{0BCD}\u{0C4D}\u{0CCD}\u{0D4D}])\s+([\u{0915}-\u{0939}\u{0958}-\u{095F}\u{0995}-\u{09B9}\u{09DC}-\u{09DF}\u{0A15}-\u{0A39}\u{0A59}-\u{0A5E}\u{0A95}-\u{0AB9}\u{0B15}-\u{0B39}\u{0B5C}-\u{0B5D}\u{0B95}-\u{0BB9}\u{0C15}-\u{0C39}\u{0C95}-\u{0CB9}\u{0CDE}\u{0D15}-\u{0D39}])",
    ) {
        s = re_vir_next.replace_all(&s, "$1$2").into_owned();
    }

    // 4. Rejoin orphaned Kannada arkavattu ("ರ್ ಕ" -> "ರ್ಕ") and Devanagari repha ("र् क" -> "र्क")
    if let Ok(re_arka) = Regex::new(r"(^|\s)ರ್\s+([\u{0C95}-\u{0CB9}\u{0CDE}])") {
        s = re_arka.replace_all(&s, "${1}ರ್$2").into_owned();
    }
    if let Ok(re_repha) = Regex::new(r"(^|\s)र्\s+([\u{0915}-\u{0939}])") {
        s = re_repha.replace_all(&s, "${1}र्$2").into_owned();
    }

    // 5. Collapse multi-spaces while keeping line breaks
    if let Ok(re_ws) = Regex::new(r"[ \t]{2,}") {
        s = re_ws.replace_all(&s, " ").into_owned();
    }

    s.nfc().collect()
}

/// Full Indic normalization pipeline used by PDF extraction, OCR, and test grading.
pub fn normalize_indic_unicode(text: &str, lang_code: &str) -> String {
    let repaired = repair_visual_indic_order(text);
    let post = post_process_indic_script(&repaired, lang_code);
    repair_disjointed_words(&post)
}

fn brahmic_block_base(lang_code: &str) -> Option<u32> {
    match lang_code {
        "hi" | "mr" | "sa" | "ne" | "mai" | "kok" | "brx" | "doi" => Some(0x0900),
        "bn" | "as" => Some(0x0980),
        "pa" => Some(0x0A00),
        "gu" => Some(0x0A80),
        "or" => Some(0x0B00),
        "ta" => Some(0x0B80),
        "te" => Some(0x0C00),
        "kn" => Some(0x0C80),
        "ml" => Some(0x0D00),
        _ => None,
    }
}

/// Ported Bhasini `OffsetScriptMapper`: cross-script Brahmic transliteration across all ISCII-aligned blocks.
pub fn convert_indic_script_bhasini(
    text: &str,
    source_script: Option<&str>,
    target_lang: &str,
    use_native_digits: bool,
) -> String {
    let Some(target_base) = brahmic_block_base(target_lang) else {
        return if use_native_digits {
            ascii_to_native_digits(text, target_lang)
        } else {
            text.to_string()
        };
    };

    let src_base_opt = source_script.and_then(brahmic_block_base);
    let mut out = String::with_capacity(text.len());

    for ch in text.chars() {
        let cp = ch as u32;
        let detected_src_base = src_base_opt.or_else(|| {
            if (0x0900..=0x0D7F).contains(&cp) {
                Some(((cp - 0x0900) / 0x80) * 0x80 + 0x0900)
            } else {
                None
            }
        });

        if let Some(sb) = detected_src_base {
            if cp >= sb && cp < sb + 0x80 {
                let mut offset = cp - sb;
                // Tamil lacks aspirated/voiced stops (map kh/g/gh -> k, etc.)
                if target_base == 0x0B80 {
                    offset = match offset {
                        0x16..=0x18 => 0x15, // ख ग घ -> க
                        0x1B..=0x1D => 0x1A, // छ ज झ -> ச
                        0x20..=0x22 => 0x1F, // ठ ड ढ -> ட
                        0x25..=0x27 => 0x24, // थ द ध -> த
                        0x2B..=0x2D => 0x2A, // फ ब भ -> ப
                        _ => offset,
                    };
                }
                if let Some(mapped) = char::from_u32(target_base + offset) {
                    out.push(mapped);
                    continue;
                }
            }
        }
        out.push(ch);
    }

    let post = post_process_indic_script(&out, target_lang);
    if use_native_digits {
        ascii_to_native_digits(&post, target_lang)
    } else {
        post
    }
}

/// Convert native Indian & Perso-Arabic digits (०-९, ೦-೯, ௦-௯, ۰-۹, etc.) to ASCII 0-9.
pub fn native_digits_to_ascii(text: &str) -> String {
    text.chars()
        .map(|ch| {
            let cp = ch as u32;
            let digit_val = match cp {
                0x0966..=0x096F => Some(cp - 0x0966), // Devanagari
                0x09E6..=0x09EF => Some(cp - 0x09E6), // Bengali / Assamese
                0x0A66..=0x0A6F => Some(cp - 0x0A66), // Gurmukhi
                0x0AE6..=0x0AEF => Some(cp - 0x0AE6), // Gujarati
                0x0B66..=0x0B6F => Some(cp - 0x0B66), // Odia
                0x0BE6..=0x0BEF => Some(cp - 0x0BE6), // Tamil
                0x0C66..=0x0C6F => Some(cp - 0x0C66), // Telugu
                0x0CE6..=0x0CEF => Some(cp - 0x0CE6), // Kannada
                0x0D66..=0x0D6F => Some(cp - 0x0D66), // Malayalam
                0x06F0..=0x06F9 => Some(cp - 0x06F0), // Urdu / Perso-Arabic
                0x1C50..=0x1C59 => Some(cp - 0x1C50), // Santali Ol Chiki
                0xABF0..=0xABF9 => Some(cp - 0xABF0), // Manipuri Meetei Mayek
                _ => None,
            };
            if let Some(d) = digit_val {
                char::from_u32('0' as u32 + d).unwrap_or(ch)
            } else {
                ch
            }
        })
        .collect()
}

/// Convert ASCII digits 0-9 to the target Indian language's native numerals.
pub fn ascii_to_native_digits(text: &str, lang_code: &str) -> String {
    let zero_cp: Option<u32> = match lang_code {
        "hi" | "mr" | "sa" | "ne" | "mai" | "kok" | "brx" | "doi" => Some(0x0966),
        "bn" | "as" => Some(0x09E6),
        "pa" => Some(0x0A66),
        "gu" => Some(0x0AE6),
        "or" => Some(0x0B66),
        "ta" => Some(0x0BE6),
        "te" => Some(0x0C66),
        "kn" => Some(0x0CE6),
        "ml" => Some(0x0D66),
        "ur" | "ks" | "sd" => Some(0x06F0),
        "sat" => Some(0x1C50),
        "mni" => Some(0xABF0),
        _ => None,
    };
    let Some(base) = zero_cp else {
        return text.to_string();
    };
    text.chars()
        .map(|ch| {
            if ch.is_ascii_digit() {
                char::from_u32(base + (ch as u32 - '0' as u32)).unwrap_or(ch)
            } else {
                ch
            }
        })
        .collect()
}

pub fn lang_to_indic_photo_ocr_name(lang_code: &str) -> Option<&'static str> {
    match lang_code {
        "as" | "asm" => Some("assamese"),
        "bn" | "ben" => Some("bengali"),
        "gu" | "guj" => Some("gujarati"),
        "hi" | "hin" | "sa" | "san" | "ne" | "mai" | "brx" | "doi" => Some("hindi"),
        "kn" | "kan" => Some("kannada"),
        "ml" | "mal" => Some("malayalam"),
        "mr" | "mar" | "kok" => Some("marathi"),
        "or" | "ori" => Some("odia"),
        "pa" | "pan" => Some("punjabi"),
        "ta" | "tam" => Some("tamil"),
        "te" | "tel" => Some("telugu"),
        "en" | "eng" => Some("english"),
        "auto" => Some("auto"),
        _ => None,
    }
}

pub fn lang_to_tesseract_codes(lang_code: &str) -> Vec<String> {
    match lang_code {
        "hi" | "hin" => vec!["hin".into(), "eng".into()],
        "kn" | "kan" => vec!["kan".into(), "eng".into()],
        "ta" | "tam" => vec!["tam".into(), "eng".into()],
        "te" | "tel" => vec!["tel".into(), "eng".into()],
        "ml" | "mal" => vec!["mal".into(), "eng".into()],
        "mr" | "mar" | "kok" | "mai" | "ne" | "brx" | "doi" => {
            vec!["mar".into(), "hin".into(), "eng".into()]
        }
        "sa" | "san" => vec!["san".into(), "hin".into(), "eng".into()],
        "bn" | "ben" => vec!["ben".into(), "eng".into()],
        "as" | "asm" => vec!["asm".into(), "ben".into(), "eng".into()],
        "gu" | "guj" => vec!["guj".into(), "eng".into()],
        "pa" | "pan" => vec!["pan".into(), "eng".into()],
        "or" | "ori" => vec!["ori".into(), "eng".into()],
        "ur" | "urd" | "ks" | "sd" => vec!["urd".into(), "eng".into()],
        "auto" => vec!["hin".into(), "kan".into(), "tam".into(), "eng".into()],
        _ => vec!["eng".into()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_visual_matra_reordering_and_chillu() {
        // Visual 'िक' -> logical 'कि'
        assert_eq!(repair_visual_indic_order("िकताब"), "किताब");
        // Malayalam legacy chillu -> atomic chillu
        assert_eq!(
            post_process_indic_script("അവ\u{0D28}\u{0D4D}\u{200D}", "ml"),
            "അവൻ"
        );
    }

    #[test]
    fn test_legacy_nudi_kruti_and_bamini_decoders() {
        assert_eq!(decode_nudi_kannada("PÀ£ÀßqÀ"), "ಕನ್ನಡ");
        assert_eq!(decode_nudi_kannada("¨sÁgÀvÀ"), "ಭಾರತ");
        assert_eq!(decode_kruti_dev("Hkkjr"), "भारत");
        assert_eq!(decode_bamini_tamil("nfh"), "கொ");
    }

    #[test]
    fn test_arabic_presentation_forms_and_bhasini_conversion() {
        // Isolated/initial Arabic Presentation Forms -> logical Urdu Unicode
        let norm = normalize_arabic_presentation_forms("\u{FEAD}\u{FE8E}\u{FE9D}");
        assert_eq!(norm, "راج");
        // Bhasini cross-script Devanagari -> Kannada
        let kn = convert_indic_script_bhasini("कमल 123", Some("hi"), "kn", true);
        assert_eq!(kn, "ಕಮಲ ೧೨೩");
        assert_eq!(native_digits_to_ascii("ಪ್ರ. ೧೨೩", ), "ಪ್ರ. 123");
    }

    #[test]
    fn test_mojibake_quality_scoring() {
        assert!(score_indic_text_quality("PÀ£ÀßqÀ ¨sÁgÀvÀ", "kn") < 0.55);
        assert!(score_indic_text_quality("\u{FFFD}\u{E001}\u{E002}", "hi") < 0.55);
        assert!(score_indic_text_quality("भारत का संविधान", "hi") >= 0.85);
    }

    #[test]
    fn test_repair_disjointed_words() {
        assert_eq!(repair_disjointed_words("ಸ್ ವತಂತ್ರ"), "ಸ್ವತಂತ್ರ");
        assert_eq!(repair_disjointed_words("ಕನ ನ ಾ ಡ"), "ಕನ ನಾ ಡ");
        assert_eq!(repair_disjointed_words("ರ್ ಕ"), "ರ್ಕ");
        assert_eq!(repair_disjointed_words("edu-\ncation"), "education");
    }
}
