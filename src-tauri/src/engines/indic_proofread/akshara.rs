use crate::engines::indic_pdf_decoder::{
    decode_bamini_tamil, decode_kruti_dev, decode_nudi_kannada, detect_legacy_font_signature,
    normalize_arabic_presentation_forms, post_process_indic_script, repair_visual_indic_order,
};
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IndicScript {
    Devanagari,
    Kannada,
    Telugu,
    Tamil,
    Malayalam,
    Bengali,
    Gujarati,
    Gurmukhi,
    Odia,
    PersoArabic,
    OlChiki,
    MeiteiMayek,
    Latin,
    Digit,
    Punctuation,
    Mixed,
}

impl IndicScript {
    pub fn as_str(self) -> &'static str {
        match self {
            IndicScript::Devanagari => "devanagari",
            IndicScript::Kannada => "kannada",
            IndicScript::Telugu => "telugu",
            IndicScript::Tamil => "tamil",
            IndicScript::Malayalam => "malayalam",
            IndicScript::Bengali => "bengali",
            IndicScript::Gujarati => "gujarati",
            IndicScript::Gurmukhi => "gurmukhi",
            IndicScript::Odia => "odia",
            IndicScript::PersoArabic => "perso_arabic",
            IndicScript::OlChiki => "ol_chiki",
            IndicScript::MeiteiMayek => "meitei_mayek",
            IndicScript::Latin => "latin",
            IndicScript::Digit => "digit",
            IndicScript::Punctuation => "punctuation",
            IndicScript::Mixed => "mixed",
        }
    }

    pub fn is_indic(self) -> bool {
        matches!(
            self,
            IndicScript::Devanagari
                | IndicScript::Kannada
                | IndicScript::Telugu
                | IndicScript::Tamil
                | IndicScript::Malayalam
                | IndicScript::Bengali
                | IndicScript::Gujarati
                | IndicScript::Gurmukhi
                | IndicScript::Odia
                | IndicScript::PersoArabic
                | IndicScript::OlChiki
                | IndicScript::MeiteiMayek
        )
    }

    pub fn is_rtl(self) -> bool {
        matches!(self, IndicScript::PersoArabic)
    }

    pub fn default_lang_code(self) -> &'static str {
        match self {
            IndicScript::Devanagari => "hi",
            IndicScript::Kannada => "kn",
            IndicScript::Telugu => "te",
            IndicScript::Tamil => "ta",
            IndicScript::Malayalam => "ml",
            IndicScript::Bengali => "bn",
            IndicScript::Gujarati => "gu",
            IndicScript::Gurmukhi => "pa",
            IndicScript::Odia => "or",
            IndicScript::PersoArabic => "ur",
            IndicScript::OlChiki => "sat",
            IndicScript::MeiteiMayek => "mni",
            _ => "en",
        }
    }
}

pub fn lang_to_script(lang_code: &str) -> Option<IndicScript> {
    match lang_code.to_ascii_lowercase().as_str() {
        "hi" | "mr" | "sa" | "ne" | "kok" | "mai" | "brx" | "doi" => Some(IndicScript::Devanagari),
        "kn" => Some(IndicScript::Kannada),
        "te" => Some(IndicScript::Telugu),
        "ta" => Some(IndicScript::Tamil),
        "ml" => Some(IndicScript::Malayalam),
        "bn" | "as" => Some(IndicScript::Bengali),
        "gu" => Some(IndicScript::Gujarati),
        "pa" => Some(IndicScript::Gurmukhi),
        "or" => Some(IndicScript::Odia),
        "ur" | "ks" | "sd" => Some(IndicScript::PersoArabic),
        "sat" => Some(IndicScript::OlChiki),
        "mni" => Some(IndicScript::MeiteiMayek),
        _ => None,
    }
}

pub fn classify_char_script(c: char) -> IndicScript {
    let cp = c as u32;
    match cp {
        0x0900..=0x097F | 0xA8E0..=0xA8FF => {
            if cp == 0x0964 || cp == 0x0965 {
                IndicScript::Punctuation
            } else if (0x0966..=0x096F).contains(&cp) {
                IndicScript::Digit
            } else {
                IndicScript::Devanagari
            }
        }
        0x0C80..=0x0CFF => {
            if (0x0CE6..=0x0CEF).contains(&cp) {
                IndicScript::Digit
            } else {
                IndicScript::Kannada
            }
        }
        0x0C00..=0x0C7F => {
            if (0x0C66..=0x0C6F).contains(&cp) {
                IndicScript::Digit
            } else {
                IndicScript::Telugu
            }
        }
        0x0B80..=0x0BFF => {
            if (0x0BE6..=0x0BEF).contains(&cp) {
                IndicScript::Digit
            } else {
                IndicScript::Tamil
            }
        }
        0x0D00..=0x0D7F => {
            if (0x0D66..=0x0D6F).contains(&cp) {
                IndicScript::Digit
            } else {
                IndicScript::Malayalam
            }
        }
        0x0980..=0x09FF => {
            if (0x09E6..=0x09EF).contains(&cp) {
                IndicScript::Digit
            } else {
                IndicScript::Bengali
            }
        }
        0x0A80..=0x0AFF => {
            if (0x0AE6..=0x0AEF).contains(&cp) {
                IndicScript::Digit
            } else {
                IndicScript::Gujarati
            }
        }
        0x0A00..=0x0A7F => {
            if (0x0A66..=0x0A6F).contains(&cp) {
                IndicScript::Digit
            } else {
                IndicScript::Gurmukhi
            }
        }
        0x0B00..=0x0B7F => {
            if (0x0B66..=0x0B6F).contains(&cp) {
                IndicScript::Digit
            } else {
                IndicScript::Odia
            }
        }
        0x0600..=0x06FF | 0x0750..=0x077F | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => {
            if cp == 0x06D4 || cp == 0x061F || cp == 0x060C || cp == 0x061B {
                IndicScript::Punctuation
            } else if (0x0660..=0x0669).contains(&cp) || (0x06F0..=0x06F9).contains(&cp) {
                IndicScript::Digit
            } else {
                IndicScript::PersoArabic
            }
        }
        0x1C50..=0x1C7F => {
            if (0x1C50..=0x1C59).contains(&cp) {
                IndicScript::Digit
            } else {
                IndicScript::OlChiki
            }
        }
        0xABC0..=0xABFF => {
            if (0xABF0..=0xABF9).contains(&cp) {
                IndicScript::Digit
            } else {
                IndicScript::MeiteiMayek
            }
        }
        0x0030..=0x0039 => IndicScript::Digit,
        _ if c.is_ascii_alphabetic() => IndicScript::Latin,
        _ if c.is_ascii_punctuation()
            || matches!(
                c,
                '—' | '–' | '•' | '…' | '“' | '”' | '‘' | '’' | '«' | '»' | '·'
            ) =>
        {
            IndicScript::Punctuation
        }
        _ => IndicScript::Mixed,
    }
}

pub fn classify_token_script(text: &str) -> IndicScript {
    let mut indic_script: Option<IndicScript> = None;
    let mut has_latin = false;
    let mut has_digit = false;
    let mut has_punct = false;

    for c in text.chars() {
        if c.is_whitespace() || c == '\u{200C}' || c == '\u{200D}' {
            continue;
        }
        let s = classify_char_script(c);
        if s.is_indic() {
            match indic_script {
                None => indic_script = Some(s),
                Some(prev) if prev == s => {}
                Some(_) => return IndicScript::Mixed,
            }
        } else {
            match s {
                IndicScript::Latin => has_latin = true,
                IndicScript::Digit => has_digit = true,
                IndicScript::Punctuation => has_punct = true,
                _ => {}
            }
        }
    }

    if let Some(is) = indic_script {
        if has_latin || has_digit {
            IndicScript::Mixed
        } else {
            is
        }
    } else if has_latin {
        IndicScript::Latin
    } else if has_digit {
        IndicScript::Digit
    } else if has_punct {
        IndicScript::Punctuation
    } else {
        IndicScript::Mixed
    }
}

/// Checks if a character is a Brahmic/Indic virama (halant).
pub fn is_indic_virama(c: char) -> bool {
    matches!(
        c,
        '\u{094D}' // Devanagari
            | '\u{09CD}' // Bengali
            | '\u{0A4D}' // Gurmukhi
            | '\u{0ACD}' // Gujarati
            | '\u{0B4D}' // Odia
            | '\u{0BCD}' // Tamil
            | '\u{0C4D}' // Telugu
            | '\u{0CCD}' // Kannada
            | '\u{0D4D}' // Malayalam
            | '\u{ABED}' // Meitei Mayek
    )
}

/// Checks if a character is a dependent vowel matra, nukta, anusvara, candrabindu, visarga, or Arabic harakat.
pub fn is_indic_combining_mark(c: char) -> bool {
    let cp = c as u32;
    matches!(
        cp,
        // Devanagari combining & modifiers
        0x0900..=0x0903 | 0x093A..=0x094F | 0x0951..=0x0957 | 0x0962..=0x0963
        // Bengali / Assamese
        | 0x0981..=0x0983 | 0x09BC | 0x09BE..=0x09CD | 0x09D7 | 0x09E2..=0x09E3
        // Gurmukhi
        | 0x0A01..=0x0A03 | 0x0A3C | 0x0A3E..=0x0A4D | 0x0A51 | 0x0A70..=0x0A71
        // Gujarati
        | 0x0A81..=0x0A83 | 0x0ABC | 0x0ABE..=0x0ACD | 0x0AE2..=0x0AE3
        // Odia
        | 0x0B01..=0x0B03 | 0x0B3C | 0x0B3E..=0x0B4D | 0x0B55..=0x0B57 | 0x0B62..=0x0B63
        // Tamil
        | 0x0B82 | 0x0BBE..=0x0BCD | 0x0BD7
        // Telugu
        | 0x0C00..=0x0C04 | 0x0C3C | 0x0C3E..=0x0C4D | 0x0C55..=0x0C56 | 0x0C62..=0x0C63
        // Kannada
        | 0x0C81..=0x0C83 | 0x0CBC | 0x0CBE..=0x0CCD | 0x0CD5..=0x0CD6 | 0x0CE2..=0x0CE3
        // Malayalam
        | 0x0D00..=0x0D03 | 0x0D3B..=0x0D3C | 0x0D3E..=0x0D4D | 0x0D57 | 0x0D62..=0x0D63
        // Meitei Mayek
        | 0xABE3..=0xABED
        // Perso-Arabic harakat / diacritics
        | 0x064B..=0x065F | 0x0670
    )
}

pub fn is_indic_nukta(c: char) -> bool {
    matches!(
        c,
        '\u{093C}' | '\u{09BC}' | '\u{0A3C}' | '\u{0ABC}' | '\u{0B3C}' | '\u{0C3C}' | '\u{0CBC}' | '\u{0D3C}'
    )
}

pub fn is_indic_consonant(c: char) -> bool {
    let cp = c as u32;
    matches!(
        cp,
        0x0915..=0x0939 | 0x0958..=0x095F // Devanagari
        | 0x0995..=0x09B9 | 0x09DC..=0x09DF | 0x09F0..=0x09F1 // Bengali/Assamese
        | 0x0A15..=0x0A39 | 0x0A59..=0x0A5E // Gurmukhi
        | 0x0A95..=0x0AB9 // Gujarati
        | 0x0B15..=0x0B39 | 0x0B5C..=0x0B5D | 0x0B5F // Odia
        | 0x0B95..=0x0BB9 // Tamil
        | 0x0C15..=0x0C39 | 0x0C58..=0x0C5A // Telugu
        | 0x0C95..=0x0CB9 | 0x0CDE // Kannada
        | 0x0D15..=0x0D3A // Malayalam
        | 0xABC0..=0xABCE | 0xABD0 | 0xABD2..=0xABE2 // Meitei Mayek
    )
}

pub fn is_indic_independent_vowel(c: char) -> bool {
    let cp = c as u32;
    matches!(
        cp,
        0x0904..=0x0914 | 0x0960..=0x0961 | 0x0972..=0x0977
        | 0x0985..=0x0994 | 0x09E0..=0x09E1
        | 0x0A05..=0x0A14
        | 0x0A85..=0x0A94 | 0x0AE0..=0x0AE1
        | 0x0B05..=0x0B14 | 0x0B60..=0x0B61
        | 0x0B85..=0x0B94
        | 0x0C05..=0x0C14 | 0x0C60..=0x0C61
        | 0x0C85..=0x0C94 | 0x0CE0..=0x0CE1
        | 0x0D05..=0x0D14 | 0x0D60..=0x0D61
    )
}

pub fn is_indic_modifier(c: char) -> bool {
    let cp = c as u32;
    matches!(
        cp,
        0x0900..=0x0903 | 0x0951..=0x0954
        | 0x0981..=0x0983
        | 0x0A01..=0x0A03 | 0x0A70..=0x0A71
        | 0x0A81..=0x0A83
        | 0x0B01..=0x0B03
        | 0x0B82
        | 0x0C00..=0x0C04
        | 0x0C81..=0x0C83
        | 0x0D00..=0x0D03
        | 0x064B..=0x065F | 0x0670
    )
}

pub fn starts_with_combining_or_virama(text: &str) -> bool {
    text.chars()
        .next()
        .is_some_and(|c| is_indic_combining_mark(c) || is_indic_virama(c) || c == '\u{200D}')
}

pub fn ends_with_virama_or_joiner(text: &str) -> bool {
    text.chars()
        .last()
        .is_some_and(|c| is_indic_virama(c) || c == '\u{200D}')
}

/// Counts orthographic aksharas (Indic syllable units) in a word.
pub fn segment_aksharas(word: &str, script: IndicScript) -> Vec<String> {
    let chars: Vec<char> = word
        .chars()
        .filter(|c| !matches!(c, '\u{200B}' | '\u{00AD}' | '\u{FEFF}'))
        .collect();
    if chars.is_empty() {
        return Vec::new();
    }

    if script == IndicScript::PersoArabic {
        let mut units = Vec::new();
        let mut cur = String::new();
        for ch in chars {
            if is_indic_combining_mark(ch) && !cur.is_empty() {
                cur.push(ch);
            } else if ch.is_whitespace() {
                if !cur.is_empty() {
                    units.push(std::mem::take(&mut cur));
                }
            } else {
                if !cur.is_empty() {
                    units.push(std::mem::take(&mut cur));
                }
                cur.push(ch);
            }
        }
        if !cur.is_empty() {
            units.push(cur);
        }
        return units;
    }

    // Brahmic finite-state akshara segmenter
    let mut units = Vec::new();
    let mut i = 0usize;
    let n = chars.len();
    while i < n {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        let mut unit = String::new();
        let c = chars[i];
        if is_indic_consonant(c) {
            unit.push(c);
            i += 1;
            // Optional nukta
            if i < n && is_indic_nukta(chars[i]) {
                unit.push(chars[i]);
                i += 1;
            }
            // Conjunct chain: (Virama Joiner? Consonant Nukta?)*
            while i < n && is_indic_virama(chars[i]) {
                unit.push(chars[i]);
                i += 1;
                if i < n && matches!(chars[i], '\u{200D}' | '\u{200C}') {
                    unit.push(chars[i]);
                    i += 1;
                }
                if i < n && is_indic_consonant(chars[i]) {
                    unit.push(chars[i]);
                    i += 1;
                    if i < n && is_indic_nukta(chars[i]) {
                        unit.push(chars[i]);
                        i += 1;
                    }
                } else {
                    break;
                }
            }
            // Dependent matras & modifiers
            while i < n && (is_indic_combining_mark(chars[i]) || is_indic_modifier(chars[i])) {
                unit.push(chars[i]);
                i += 1;
            }
        } else if is_indic_independent_vowel(c) {
            unit.push(c);
            i += 1;
            while i < n && is_indic_modifier(chars[i]) {
                unit.push(chars[i]);
                i += 1;
            }
        } else {
            unit.push(c);
            i += 1;
            while i < n && (is_indic_combining_mark(chars[i]) || is_indic_virama(chars[i])) {
                unit.push(chars[i]);
                i += 1;
            }
        }
        if !unit.is_empty() {
            units.push(unit);
        }
    }
    units
}

pub fn akshara_count(word: &str, script: IndicScript) -> usize {
    segment_aksharas(word, script).len()
}

/// Strips zero-width spaces / soft hyphens / BOM while preserving ZWJ & ZWNJ inside Indic/RTL words.
pub fn strip_invisible_noise(text: &str) -> String {
    text.chars()
        .filter(|&c| !matches!(c, '\u{200B}' | '\u{00AD}' | '\u{FEFF}' | '\u{2060}'))
        .collect()
}

/// Maps a single leaked Nudi/Baraha/Symbol codepoint (e.g. Greek `μ` U+03BC or Micro `µ` U+00B5)
/// to its canonical Kannada Unicode sequence when adjacent to Kannada characters.
pub fn map_leaked_nudi_symbol_for_kannada(c: char) -> Option<&'static str> {
    match c {
        'μ' | 'µ' => Some("ಷ"),
        '¶' => Some("ಷಿ"),
        '±' => Some("ಶ"),
        '¸' => Some("ಸ"),
        'º' => Some("ಹ"),
        '¼' => Some("ಳ"),
        '£' => Some("ನ"),
        '¥' => Some("ಪ"),
        '§' | '¨' => Some("ಬ"),
        'ª' => Some("ವ"),
        '¯' => Some("ಲ"),
        'Ì' => Some("್ಕ"),
        'Í' => Some("್ಖ"),
        'Î' => Some("್ಗ"),
        'Ï' => Some("್ಘ"),
        'Ð' => Some("್ಙ"),
        'Ñ' => Some("್ಚ"),
        'Ò' => Some("್ಛ"),
        'Ó' => Some("್ಜ"),
        'Ô' => Some("್ಝ"),
        'Õ' => Some("್ಞ"),
        'Ö' => Some("್ಟ"),
        '×' => Some("್ಠ"),
        'Ø' => Some("್ಡ"),
        'Ù' => Some("್ಢ"),
        'Ú' => Some("್ಣ"),
        'Û' => Some("್ತ"),
        'Ü' => Some("್ಥ"),
        'Ý' => Some("್ದ"),
        'Þ' => Some("್ಧ"),
        'ß' => Some("್ನ"),
        'à' => Some("್ಪ"),
        'á' => Some("್ಫ"),
        'â' => Some("್ಬ"),
        'ã' => Some("್ಭ"),
        'ä' => Some("್ಮ"),
        'å' => Some("್ಯ"),
        'æ' => Some("್ರ"),
        'ç' => Some("್ಲ"),
        'è' => Some("್ವ"),
        'é' => Some("್ಶ"),
        'ê' => Some("್ಷ"),
        'ë' => Some("್ಸ"),
        'ì' => Some("್ಹ"),
        'í' => Some("್ಳ"),
        _ => None,
    }
}

#[inline]
fn is_kannada_char(c: char) -> bool {
    matches!(c as u32, 0x0C80..=0x0CFF)
}

/// Repairs hybrid Unicode+Nudi/Symbol PDF leaks inside Kannada words (e.g. `ಭಾμಾವಿಜ್ಞಾನ` → `ಭಾಷಾವಿಜ್ಞಾನ`)
/// while leaving pure math/science text (e.g. `μ = 0.5`, `10 μm`, `x ± 2`) strictly untouched.
pub fn repair_hybrid_indic_leaks(text: &str) -> String {
    if text.is_ascii() {
        return text.to_string();
    }
    let has_kn = text.chars().any(is_kannada_char);
    if !has_kn {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut changed = false;

    for (i, &c) in chars.iter().enumerate() {
        if let Some(rep) = map_leaked_nudi_symbol_for_kannada(c) {
            let prev_kn = i > 0 && is_kannada_char(chars[i - 1]);
            let next_kn = i + 1 < chars.len() && is_kannada_char(chars[i + 1]);
            if prev_kn || next_kn {
                out.push_str(rep);
                changed = true;
                continue;
            }
        }
        out.push(c);
    }

    if changed {
        out
    } else {
        text.to_string()
    }
}

/// Bridges Stage 1 coalesced runs into the existing legacy font decoders + NFC + visual reorder.
pub fn decode_and_normalize_run(
    raw_text: &str,
    font_name: &str,
    style_family: &str,
    force_encoding: Option<&str>,
    lang_hint: Option<&str>,
    enable_glyph_heal: bool,
) -> (String, &'static str) {
    let hint_lang = lang_hint.unwrap_or("en");
    let enc = match force_encoding.unwrap_or("auto") {
        "unicode" => "unicode",
        "nudi_kannada" => "nudi_kannada",
        "kruti_dev" => "kruti_dev",
        "bamini_tamil" => "bamini_tamil",
        _ => {
            let font_hints = vec![font_name.to_string(), style_family.to_string()];
            detect_legacy_font_signature(&font_hints, raw_text, hint_lang)
        }
    };

    let decoded = match enc {
        "nudi_kannada" => decode_nudi_kannada(raw_text),
        "kruti_dev" => decode_kruti_dev(raw_text),
        "bamini_tamil" => decode_bamini_tamil(raw_text),
        _ => raw_text.to_string(),
    };

    let stripped = strip_invisible_noise(&decoded);
    let hybrid_fixed = if enable_glyph_heal {
        repair_hybrid_indic_leaks(&stripped)
    } else {
        stripped
    };
    let arabic_norm = normalize_arabic_presentation_forms(&hybrid_fixed);
    let reordered = repair_visual_indic_order(&arabic_norm);
    let post = post_process_indic_script(&reordered, hint_lang);
    let nfc: String = post.nfc().collect();
    (nfc, enc)
}
