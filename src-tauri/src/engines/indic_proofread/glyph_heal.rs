//! Stage 2.5: Mid-Word Foreign-Glyph, Printable-ASCII & Broken-CMap Intrusion Repair (`GlyphHeal`).
//!
//! 3-Tier resolution engine across all 22 Scheduled Indian Languages:
//! 1. Script-specific known PDF CMap & legacy keyboard priors (non-ASCII `μ`→`ಷ`/`ष`/`ష`/`ഷ`,
//!    `ð`→arkavattu/repha prepend, AND printable-ASCII `R`→`ಖ`, `f`→`ि` pre-base reorder,
//!    `[`→`ख`, `o`→`ள`/`ழ`, `I`→`ക`, `K`→`ক`/`ਖ`, etc.).
//! 2. Universal exhaustive single-slot consonant/conjunct search (<= 64 candidates per script)
//!    + compound-word decomposition (`ಮುಖ್ಯ` + `ರಸ್ತೆ`, `ಭಾಷಾ` + `ವಿಜ್ಞಾನ`).
//! 3. Page-wide `(font_name, intruder_char)` consensus voting for OOV/rare words.
//!
//! Theorem 7 invariant: Clean Indic text, English/acronyms, hyphenated bilingual compounds
//! (`AI-ಆಧಾರಿತ`, `USB-ಕೇಬಲ್`, `COVID-19`), and science/math tokens (`5 μm`, `πr²`, `α + β`)
//! pass through strictly unchanged.

use super::akshara::{
    is_indic_combining_mark, is_indic_consonant, is_indic_virama, segment_aksharas, IndicScript,
};
use super::viterbi::IndicLexiconIndex;
use std::collections::HashMap;
use unicode_normalization::UnicodeNormalization;

pub const HEAL_CONFIDENCE_THRESHOLD: f64 = 0.72;
const CONSENSUS_CONFIDENCE_MIN: f64 = 0.80;

/// Non-ASCII intruder codepoint class `I_non_ascii`.
#[inline]
pub fn is_non_ascii_intruder(c: char) -> bool {
    let cp = c as u32;
    matches!(
        cp,
        0x0370..=0x03FF     // Greek (μ, π, α, β, ...)
            | 0x00A0..=0x00FF // Latin-1 Supplement (ð, ß, µ, £, ¥, ±, À–ÿ)
            | 0x2000..=0x2BFF // Symbols / Math
            | 0xE000..=0xF8FF // Private Use Area
            | 0xFFFD          // Replacement character
    ) && !matches!(
        c,
        '\u{200C}'
            | '\u{200D}'
            | '\u{200B}'
            | '\u{2013}'
            | '\u{2014}'
            | '\u{2018}'
            | '\u{2019}'
            | '\u{201C}'
            | '\u{201D}'
            | '\u{2022}'
            | '\u{2026}'
    )
}

/// Printable ASCII intruder codepoint class `I_ascii`.
/// Explicitly excludes `-`, `'`, `/`, `.`, `,`, `:`, `;`, `?`, `!`, `(`, `)`.
#[inline]
pub fn is_ascii_intruder(c: char) -> bool {
    let cp = c as u32;
    (0x0021..=0x007E).contains(&cp)
        && !matches!(
            c,
            '-' | '\'' | '/' | '.' | ',' | ':' | ';' | '?' | '!' | '(' | ')'
        )
}

#[inline]
pub fn is_legacy_ascii_symbol(c: char) -> bool {
    matches!(
        c,
        '[' | ']'
            | '{'
            | '}'
            | '|'
            | '~'
            | '^'
            | '\\'
            | '`'
            | '@'
            | '#'
            | '$'
            | '%'
            | '&'
            | '*'
            | '+'
            | '='
            | '<'
            | '>'
    )
}

/// Combined intruder predicate (used for fast short-circuit checks in `mod.rs`).
#[inline]
pub fn is_intruder_char(c: char) -> bool {
    is_non_ascii_intruder(c) || is_ascii_intruder(c)
}

#[inline]
pub fn is_script_char(c: char, script: IndicScript) -> bool {
    let cp = c as u32;
    match script {
        IndicScript::Kannada => (0x0C80..=0x0CFF).contains(&cp),
        IndicScript::Devanagari => (0x0900..=0x097F).contains(&cp),
        IndicScript::Telugu => (0x0C00..=0x0C7F).contains(&cp),
        IndicScript::Tamil => (0x0B80..=0x0BFF).contains(&cp),
        IndicScript::Malayalam => (0x0D00..=0x0D7F).contains(&cp),
        IndicScript::Bengali => (0x0980..=0x09FF).contains(&cp),
        IndicScript::Gujarati => (0x0A80..=0x0AFF).contains(&cp),
        IndicScript::Gurmukhi => (0x0A00..=0x0A7F).contains(&cp),
        IndicScript::Odia => (0x0B00..=0x0B7F).contains(&cp),
        IndicScript::PersoArabic => {
            (0x0600..=0x06FF).contains(&cp) || (0x0750..=0x077F).contains(&cp)
        }
        IndicScript::OlChiki => (0x1C50..=0x1C7F).contains(&cp),
        IndicScript::MeiteiMayek => (0xABC0..=0xABFF).contains(&cp),
        _ => false,
    }
}

fn has_any_indic_char(text: &str) -> bool {
    text.chars().any(|c| {
        let cp = c as u32;
        (0x0900..=0x0DFF).contains(&cp)
            || (0x0600..=0x06FF).contains(&cp)
            || (0x1C50..=0x1C7F).contains(&cp)
            || (0xABC0..=0xABFF).contains(&cp)
    })
}

fn is_repha_marker(c: char, script: IndicScript) -> bool {
    match script {
        IndicScript::Kannada | IndicScript::Telugu => c == '\u{00F0}',
        IndicScript::Devanagari => c == '\u{00F0}' || c == 'Z',
        _ => false,
    }
}

fn repha_prefix_for(script: IndicScript) -> &'static str {
    match script {
        IndicScript::Kannada => "ರ್",
        IndicScript::Telugu => "ర్",
        IndicScript::Devanagari => "र्",
        _ => "",
    }
}

/// Pre-base matra reorder markers for legacy ASCII encodings (e.g. Kruti Dev `f` -> `ि`, Bamini `n`/`N` -> `ெ`/`ே`).
fn pre_base_matra_marker(script: IndicScript, c: char) -> Option<&'static str> {
    match (script, c) {
        (IndicScript::Devanagari, 'f') => Some("ि"),
        (IndicScript::Tamil, 'n') => Some("ெ"),
        (IndicScript::Tamil, 'N') => Some("ே"),
        _ => None,
    }
}

/// Tier 1: Script-specific known PDF CMap & legacy keyboard priors (non-ASCII + printable ASCII).
pub fn cmap_priors(script: IndicScript, c: char) -> &'static [(&'static str, f64)] {
    match script {
        IndicScript::Kannada => match c {
            // Printable ASCII (Nudi / Baraha / BRH / Tunga)
            'R' => &[("ಖ", 0.96)],
            'P' => &[("ಕ", 0.92)],
            'U' => &[("ಗ", 0.92)],
            'W' => &[("ಘ", 0.92)],
            'Z' => &[("ಚ", 0.90)],
            'b' => &[("ಛ", 0.90)],
            'd' => &[("ಜ", 0.90)],
            'e' => &[("ಝ", 0.90)],
            'l' => &[("ಟ", 0.88)],
            'o' => &[("ಠ", 0.88)],
            'q' => &[("ಡ", 0.88)],
            's' => &[("ಢ", 0.88)],
            't' => &[("ಣ", 0.88)],
            'v' => &[("ತ", 0.90)],
            'x' => &[("ಥ", 0.88)],
            'z' => &[("ದ", 0.90)],
            '|' => &[("ಧ", 0.90)],
            '~' => &[("ನ", 0.90)],
            'g' => &[("ರ", 0.88)],
            // Non-ASCII CMap corruptions
            'μ' | 'µ' => &[("ಷ", 0.96), ("ಶ", 0.35), ("ಸ", 0.25)],
            '¶' => &[("ಷಿ", 0.95)],
            '±' => &[("ಶ", 0.92)],
            '¸' => &[("ಸ", 0.90)],
            'º' => &[("ಹ", 0.90)],
            '¼' => &[("ಳ", 0.90)],
            'ß' => &[("ಷ", 0.75), ("ಸ್ಸ", 0.65), ("ಕ್ಷ", 0.55)],
            'þ' => &[("ಕ್ಷ", 0.85)],
            '£' => &[("ನ", 0.82), ("ಣ", 0.70), ("ಳ", 0.55)],
            '¥' => &[("ಪ", 0.88)],
            '§' | '¨' => &[("ಬ", 0.90)],
            'ª' => &[("ವ", 0.88)],
            '¯' => &[("ಲ", 0.88)],
            '\u{00CC}' => &[("್ಕ", 0.88)],
            '\u{00CD}' => &[("್ಖ", 0.88)],
            '\u{00CE}' => &[("್ಗ", 0.88)],
            '\u{00CF}' => &[("್ಘ", 0.88)],
            '\u{00D0}' => &[("್ಙ", 0.88)],
            '\u{00D1}' => &[("್ಚ", 0.88)],
            '\u{00D2}' => &[("್ಛ", 0.88)],
            '\u{00D3}' => &[("್ಜ", 0.88)],
            '\u{00D4}' => &[("್ಝ", 0.88)],
            '\u{00D5}' => &[("್ಞ", 0.88)],
            '\u{00D6}' => &[("್ಟ", 0.88)],
            '\u{00F6}' => &[("", 0.85), ("್ಟ", 0.72)],
            '\u{00F7}' | '\u{00F5}' => &[("", 0.90)],
            '\u{00C7}' => &[("ೂ", 0.92)],
            '\u{00EE}' => &[("್ಳ", 0.90)],
            '\u{00D7}' => &[("್ಠ", 0.88)],
            '\u{00D8}' => &[("್ಡ", 0.88)],
            '\u{00D9}' => &[("್ಢ", 0.88)],
            '\u{00DA}' => &[("್ಣ", 0.88)],
            '\u{00DB}' => &[("್ತ", 0.88)],
            '\u{00DC}' => &[("್ಥ", 0.88)],
            '\u{00DD}' => &[("್ದ", 0.88)],
            '\u{00DE}' => &[("್ಧ", 0.88)],
            '\u{00E0}' => &[("್ಪ", 0.88)],
            '\u{00E1}' => &[("್ಫ", 0.88)],
            '\u{00E2}' => &[("್ಬ", 0.88)],
            '\u{00E3}' => &[("್ಭ", 0.88)],
            '\u{00E4}' => &[("್ಮ", 0.88)],
            '\u{00E5}' => &[("್ಯ", 0.88)],
            '\u{00E6}' | '\u{00E7}' => &[("್ರ", 0.88)],
            '\u{00E8}' => &[("್ಲ", 0.88)],
            '\u{00E9}' => &[("್ವ", 0.88)],
            '\u{00EA}' => &[("್ಶ", 0.88)],
            '\u{00EB}' => &[("್ಷ", 0.88)],
            '\u{00EC}' => &[("್ಸ", 0.88)],
            '\u{00ED}' => &[("್ಹ", 0.88)],
            '\u{E000}'..='\u{F8FF}' | '\u{FFFD}' => &[
                ("ಷ", 0.55), ("ಕ್ಷ", 0.52), ("ಜ್ಞ", 0.48), ("ಶ್ರ", 0.45),
                ("ತ್ರ", 0.44), ("ತ್ತ", 0.42), ("ನ್ನ", 0.40), ("ಲ್ಲ", 0.40),
                ("ಕ್ರ", 0.38), ("ಪ್ರ", 0.38), ("ಷ್ಟ", 0.38), ("ಳ", 0.35), ("ಣ", 0.35),
            ],
            _ => &[],
        },
        IndicScript::Devanagari => match c {
            // Printable ASCII (Kruti Dev / Chanakya / Shree-Lipi)
            '[' => &[("ख्", 0.94), ("ख", 0.90)],
            'd' => &[("क", 0.92)],
            'x' => &[("ग", 0.92)],
            'p' => &[("च", 0.90)],
            't' => &[("ज", 0.90)],
            'r' => &[("त", 0.90)],
            'n' => &[("द", 0.90)],
            'u' => &[("न", 0.90)],
            'i' => &[("प", 0.90)],
            'c' => &[("ब", 0.90)],
            'e' => &[("म", 0.90)],
            'j' => &[("र", 0.90)],
            'y' => &[("ल", 0.90)],
            'o' => &[("व", 0.90)],
            'l' => &[("स", 0.90)],
            'g' => &[("ह", 0.90)],
            'K' => &[("ज्ञ", 0.92)],
            'Q' => &[("फ", 0.90)],
            'H' => &[("भ्", 0.90), ("भ", 0.85)],
            // Non-ASCII CMap corruptions
            'μ' | 'µ' => &[("ष", 0.94), ("श", 0.35)],
            '×' | '\u{00D9}' | '\u{E000}'..='\u{F8FF}' | '\u{FFFD}' => &[
                ("क्ष", 0.56), ("त्र", 0.52), ("ज्ञ", 0.50), ("श्र", 0.48),
                ("द्य", 0.44), ("द्व", 0.42), ("त्त", 0.42), ("क्त", 0.40),
                ("स्त्र", 0.38), ("ह्म", 0.36), ("ष", 0.55), ("श", 0.35),
            ],
            _ => &[],
        },
        IndicScript::Telugu => match c {
            'R' => &[("ఖ", 0.95)],
            'P' => &[("క", 0.92)],
            'U' => &[("గ", 0.92)],
            'W' => &[("ఘ", 0.90)],
            'Z' => &[("చ", 0.90)],
            'd' => &[("జ", 0.90)],
            'v' => &[("త", 0.90)],
            'z' => &[("ద", 0.90)],
            '~' => &[("న", 0.90)],
            'g' => &[("ర", 0.88)],
            'μ' | 'µ' => &[("ష", 0.95), ("శ", 0.35)],
            '\u{E000}'..='\u{F8FF}' | '\u{FFFD}' => &[
                ("క్ష", 0.55), ("జ్ఞ", 0.50), ("ష", 0.52), ("శ", 0.40), ("ళ", 0.38),
            ],
            _ => &[],
        },
        IndicScript::Tamil => match c {
            'f' => &[("க", 0.92)],
            'r' => &[("ச", 0.90)],
            'l' => &[("ட", 0.90)],
            'j' => &[("த", 0.90)],
            'g' => &[("ப", 0.90)],
            't' => &[("வ", 0.90)],
            'k' => &[("ம", 0.90)],
            'y' => &[("ல", 0.90)],
            'u' => &[("ர", 0.90)],
            'o' => &[("ழ", 0.86), ("ள", 0.84)],
            'μ' | 'µ' | '£' | '¥' | '\u{E000}'..='\u{F8FF}' | '\u{FFFD}' => &[
                ("ஷ", 0.56), ("ஸ", 0.50), ("ஹ", 0.48), ("ஜ", 0.48),
                ("க்ஷ", 0.46), ("ஸ்ரீ", 0.42), ("ழ", 0.40), ("ள", 0.40), ("ண", 0.38),
            ],
            _ => &[],
        },
        IndicScript::Malayalam => match c {
            'I' => &[("ക", 0.94)],
            'J' => &[("ഖ", 0.92)],
            'K' => &[("ഗ", 0.92)],
            'L' => &[("ഘ", 0.90)],
            'R' => &[("ങ", 0.85), ("ഖ", 0.80)],
            'N' => &[("ച", 0.90)],
            'P' => &[("ജ", 0.90)],
            'S' => &[("ട", 0.90)],
            'W' => &[("ണ", 0.90)],
            'X' => &[("ത", 0.90)],
            'Z' => &[("ദ", 0.90)],
            '\\' => &[("ന", 0.90)],
            'μ' | 'µ' => &[("ഷ", 0.94)],
            '\u{E000}'..='\u{F8FF}' | '\u{FFFD}' => &[
                ("ൺ", 0.50), ("ൻ", 0.50), ("ർ", 0.52), ("ൽ", 0.50), ("ൾ", 0.50),
                ("ക്ഷ", 0.55), ("ജ്ഞ", 0.48), ("ണ്ട", 0.44), ("ന്ത", 0.44), ("ങ്ക", 0.42), ("ഷ", 0.54),
            ],
            _ => &[],
        },
        IndicScript::Bengali => match c {
            'K' => &[("ক", 0.94)],
            'L' => &[("খ", 0.92)],
            'M' => &[("গ", 0.92)],
            'N' => &[("ঘ", 0.90)],
            'P' => &[("চ", 0.90)],
            'R' => &[("জ", 0.90)],
            'T' => &[("ট", 0.90)],
            'Z' => &[("ত", 0.90)],
            'b' => &[("ন", 0.90)],
            'c' => &[("প", 0.90)],
            'g' => &[("ম", 0.90)],
            'i' => &[("র", 0.90)],
            'j' => &[("ল", 0.90)],
            'k' => &[("শ", 0.90)],
            'l' => &[("ষ", 0.90)],
            'm' => &[("স", 0.90)],
            'n' => &[("হ", 0.90)],
            'μ' | 'µ' => &[("ষ", 0.92), ("শ", 0.35)],
            '\u{E000}'..='\u{F8FF}' | '\u{FFFD}' => &[
                ("ষ", 0.55), ("ক্ষ", 0.52), ("জ্ঞ", 0.48), ("শ্র", 0.44), ("শ", 0.40),
            ],
            _ => &[],
        },
        IndicScript::Gujarati => match c {
            'μ' | 'µ' => &[("ષ", 0.92), ("શ", 0.35)],
            '\u{E000}'..='\u{F8FF}' | '\u{FFFD}' => &[("ષ", 0.55), ("ક્ષ", 0.52), ("જ્ઞ", 0.48)],
            _ => &[],
        },
        IndicScript::Gurmukhi => match c {
            'k' => &[("ਕ", 0.92)],
            'K' => &[("ਖ", 0.94)],
            'g' => &[("ਗ", 0.92)],
            'R' => &[("ੜ", 0.90)],
            'μ' | 'µ' => &[("ਸ਼", 0.90)],
            '\u{E000}'..='\u{F8FF}' | '\u{FFFD}' => &[("ਸ਼", 0.55), ("ਖ਼", 0.48), ("ਗ਼", 0.48)],
            _ => &[],
        },
        IndicScript::Odia => match c {
            'μ' | 'µ' => &[("ଷ", 0.92), ("ଶ", 0.35)],
            '\u{E000}'..='\u{F8FF}' | '\u{FFFD}' => &[("ଷ", 0.55), ("କ୍ଷ", 0.52), ("ଜ୍ଞ", 0.48)],
            _ => &[],
        },
        _ => &[],
    }
}

/// Tier 2 universal base consonant + conjunct inventory (<= 64 candidates per script).
fn universal_consonants(script: IndicScript) -> &'static [&'static str] {
    match script {
        IndicScript::Kannada => &[
            "ಕ", "ಖ", "ಗ", "ಘ", "ಙ", "ಚ", "ಛ", "ಜ", "ಝ", "ಞ", "ಟ", "ಠ", "ಡ", "ಢ", "ಣ",
            "ತ", "ಥ", "ದ", "ಧ", "ನ", "ಪ", "ಫ", "ಬ", "ಭ", "ಮ", "ಯ", "ರ", "ಲ", "ವ", "ಶ",
            "ಷ", "ಸ", "ಹ", "ಳ", "ಕ್ಷ", "ಜ್ಞ", "ಶ್ರ", "ತ್ರ", "ತ್ತ", "ನ್ನ", "ಲ್ಲ", "ಕ್ರ", "ಪ್ರ",
        ],
        IndicScript::Devanagari => &[
            "क", "ख", "ग", "घ", "ङ", "च", "छ", "ज", "झ", "ञ", "ट", "ठ", "ड", "ढ", "ण",
            "त", "थ", "द", "ध", "न", "प", "फ", "ब", "भ", "म", "य", "र", "ल", "व", "श",
            "ष", "स", "ह", "क्ष", "त्र", "ज्ञ", "श्र", "ख्", "भ्", "द्य", "द्व", "त्त", "क्त",
        ],
        IndicScript::Telugu => &[
            "క", "ఖ", "గ", "ఘ", "ఙ", "చ", "ఛ", "జ", "ఝ", "ఞ", "ట", "ఠ", "డ", "ఢ", "ణ",
            "త", "థ", "ద", "ధ", "న", "ప", "ఫ", "బ", "భ", "మ", "య", "ర", "ల", "వ", "శ",
            "ష", "స", "హ", "ళ", "క్ష", "జ్ఞ",
        ],
        IndicScript::Tamil => &[
            "க", "ங", "ச", "ஞ", "ட", "ண", "த", "ந", "ப", "ம", "ய", "ர", "ல", "வ", "ழ",
            "ள", "ற", "ன", "ஷ", "ஸ", "ஹ", "ஜ", "க்ஷ", "ஸ்ரீ",
        ],
        IndicScript::Malayalam => &[
            "ക", "ഖ", "ഗ", "ഘ", "ങ", "ച", "ഛ", "ജ", "ഝ", "ഞ", "ട", "ഠ", "ഡ", "ഢ", "ണ",
            "ത", "ഥ", "ദ", "ധ", "ന", "പ", "ഫ", "ബ", "ഭ", "മ", "യ", "ര", "ല", "വ", "ശ",
            "ഷ", "സ", "ഹ", "ള", "ഴ", "റ", "ക്ഷ", "ജ്ഞ", "ൺ", "ൻ", "ർ", "ൽ", "ൾ",
        ],
        IndicScript::Bengali => &[
            "ক", "খ", "গ", "ঘ", "ঙ", "চ", "ছ", "জ", "ঝ", "ঞ", "ট", "ঠ", "ড", "ঢ", "ণ",
            "ত", "থ", "দ", "ধ", "ন", "প", "ফ", "ব", "ভ", "ম", "য", "র", "ল", "শ", "ষ",
            "স", "হ", "ক্ষ", "জ্ঞ", "শ্র", "ড়", "ঢ়", "য়",
        ],
        IndicScript::Gujarati => &[
            "ક", "ખ", "ગ", "ઘ", "ચ", "છ", "જ", "ઝ", "ટ", "ઠ", "ડ", "ઢ", "ણ", "ત", "થ",
            "દ", "ધ", "ન", "પ", "ફ", "બ", "ભ", "મ", "ય", "ર", "લ", "વ", "શ", "ષ", "સ",
            "હ", "ળ", "ક્ષ", "જ્ઞ",
        ],
        IndicScript::Gurmukhi => &[
            "ਕ", "ਖ", "ਗ", "ਘ", "ਚ", "ਛ", "ਜ", "ਝ", "ਟ", "ਠ", "ਡ", "ਢ", "ਣ", "ਤ", "ਥ",
            "ਦ", "ਧ", "ਨ", "ਪ", "ਫ", "ਬ", "ਭ", "ਮ", "ਯ", "ਰ", "ਲ", "ਵ", "ੜ", "ਸ਼", "ਸ", "ਹ",
        ],
        IndicScript::Odia => &[
            "କ", "ଖ", "ଗ", "ଘ", "ଚ", "ଛ", "ଜ", "ଝ", "ଟ", "ଠ", "ଡ", "ଢ", "ଣ", "ତ", "ଥ",
            "ଦ", "ଧ", "ନ", "ପ", "ଫ", "ବ", "ଭ", "ମ", "ଯ", "ର", "ଲ", "ଳ", "ଶ", "ଷ", "ସ",
            "ହ", "କ୍ଷ", "ଜ୍ଞ",
        ],
        _ => &[],
    }
}

/// Inserts a repha/arkavattu (`ರ್` / `र्` / `ర్`) immediately BEFORE the preceding Indic akshara.
pub fn apply_repha_prepend(prefix: &str, script: IndicScript) -> String {
    let repha = repha_prefix_for(script);
    if repha.is_empty() || prefix.is_empty() {
        return prefix.to_string();
    }
    let mut aksharas = segment_aksharas(prefix, script);
    if let Some(last) = aksharas.pop() {
        aksharas.push(format!("{repha}{last}"));
        aksharas.join("")
    } else {
        format!("{repha}{prefix}")
    }
}

#[derive(Debug, Default)]
pub struct PageCmapVotes {
    votes: HashMap<(String, char), HashMap<String, f64>>,
}

impl PageCmapVotes {
    pub fn record(&mut self, font_name: &str, intruder: char, replacement: &str, weight: f64) {
        if weight < CONSENSUS_CONFIDENCE_MIN {
            return;
        }
        let key = (font_name.to_string(), intruder);
        *self
            .votes
            .entry(key)
            .or_default()
            .entry(replacement.to_string())
            .or_insert(0.0) += weight;
    }

    pub fn consensus(&self, font_name: &str, intruder: char) -> Option<String> {
        let map = self.votes.get(&(font_name.to_string(), intruder))?;
        let total: f64 = map.values().sum();
        if total < 2.0 * CONSENSUS_CONFIDENCE_MIN {
            return None;
        }
        let (best_rep, best_w) = map.iter().max_by(|a, b| a.1.total_cmp(b.1))?;
        if *best_w >= 0.80 * total {
            Some(best_rep.clone())
        } else {
            None
        }
    }
}

#[derive(Debug, Clone)]
pub struct GlyphHealOutcome {
    pub text: String,
    pub repairs_applied: u32,
    pub unresolved_count: u32,
}

/// Compound-word decomposition checking all akshara splits after the repaired slot
/// (e.g. `ಮುಖ್ಯ` + `ರಸ್ತೆ`, `ಭಾಷಾ` + `ವಿಜ್ಞಾನ`).
fn compound_bonus(
    left: &str,
    candidate: &str,
    right: &str,
    script: IndicScript,
    lexicon: &IndicLexiconIndex,
) -> f64 {
    if lexicon.weights.is_empty() {
        return 0.0;
    }
    let full = format!("{left}{candidate}{right}");
    let aks = segment_aksharas(&full, script);
    if aks.len() < 2 {
        return 0.0;
    }
    for split in 1..aks.len() {
        let l_stem: String = aks[..split].concat();
        let r_stem: String = aks[split..].concat();
        if lexicon.weight(&l_stem).is_some() && lexicon.weight(&r_stem).is_some() {
            return 5.5;
        }
    }
    0.0
}

/// Theorem 7: returns true if `token` is a hyphenated/slash-joined bilingual compound
/// (e.g. `AI-ಆಧಾರಿತ`, `USB-ಕೇಬಲ್`, `B.Sc/ಪದವಿ`).
fn is_bilingual_hyphen_compound(token: &str) -> bool {
    token.contains('-') || token.contains('/')
}

fn is_flagged_non_ascii(chars: &[char], idx: usize, script: IndicScript, prev_healed_sc: bool) -> bool {
    let c = chars[idx];
    if !is_non_ascii_intruder(c) {
        return false;
    }
    let prev_sc = prev_healed_sc || (idx > 0 && is_script_char(chars[idx - 1], script));
    let next_sc = idx + 1 < chars.len() && is_script_char(chars[idx + 1], script);
    let next_matra = idx + 1 < chars.len()
        && is_script_char(chars[idx + 1], script)
        && (is_indic_combining_mark(chars[idx + 1]) || is_indic_virama(chars[idx + 1]));
    let prev_cons_or_mark = prev_healed_sc
        || (idx > 0
            && is_script_char(chars[idx - 1], script)
            && (is_indic_consonant(chars[idx - 1]) || is_indic_combining_mark(chars[idx - 1])));
    (prev_sc && next_sc) || next_matra || prev_cons_or_mark || next_sc
}

fn is_flagged_ascii(
    chars: &[char],
    idx: usize,
    script: IndicScript,
    prev_healed_sc: bool,
    lexicon: &IndicLexiconIndex,
    token: &str,
) -> bool {
    let c = chars[idx];
    if !is_ascii_intruder(c) {
        return false;
    }
    // Only single/double ASCII spans attached directly to Indic chars (never multi-letter English words)
    let prev_ascii = idx > 0 && is_ascii_intruder(chars[idx - 1]);
    let next_ascii = idx + 1 < chars.len() && is_ascii_intruder(chars[idx + 1]);
    if prev_ascii && next_ascii {
        return false;
    }
    // Skip hyphen/slash bilingual compounds like `AI-ಆಧಾರಿತ`, `USB-ಕೇಬಲ್`
    if is_bilingual_hyphen_compound(token) {
        return false;
    }

    let prev_sc = prev_healed_sc || (idx > 0 && is_script_char(chars[idx - 1], script));
    let next_sc = idx + 1 < chars.len() && is_script_char(chars[idx + 1], script);

    // 1. Matra/Virama-bound ASCII (100% certainty: e.g. `R`+`್ಯ` in `ಮುR್ಯರಸ್ತೆ`, `o`+`்` in `தமிo்`)
    let next_matra = next_sc
        && (is_indic_combining_mark(chars[idx + 1]) || is_indic_virama(chars[idx + 1]));
    if next_matra {
        return true;
    }
    // 2. Strictly sandwiched ASCII: `Indic(S) + c + Indic(S)`
    if prev_sc && next_sc {
        return true;
    }
    // 3. Edge-attached legacy symbol (`[`, `]`, `|`, `~`, `^`, etc.)
    if (prev_sc || next_sc) && is_legacy_ascii_symbol(c) {
        return true;
    }
    // 4. Edge-attached single ASCII letter with a known Tier-1 prior or lexicon hit
    if (prev_sc || next_sc)
        && c.is_ascii_alphabetic()
        && !prev_ascii
        && !next_ascii
        && (pre_base_matra_marker(script, c).is_some()
            || !cmap_priors(script, c).is_empty()
            || lexicon.weight(token).is_none())
    {
        return !cmap_priors(script, c).is_empty()
            || pre_base_matra_marker(script, c).is_some();
    }
    false
}

/// Core Stage 2.5 token healer (passes clean Indic, English, hyphenated bilingual, and math tokens verbatim).
pub fn glyph_heal_token(
    token: &str,
    script: IndicScript,
    font_name: &str,
    lexicon: &IndicLexiconIndex,
    votes: &mut PageCmapVotes,
) -> GlyphHealOutcome {
    // Theorem 7: Strict clean-text, bilingual hyphen & science/math identity short-circuit
    if token.is_ascii()
        || !script.is_indic()
        || !has_any_indic_char(token)
        || is_bilingual_hyphen_compound(token)
        || !token.chars().any(is_intruder_char)
    {
        return GlyphHealOutcome {
            text: token.to_string(),
            repairs_applied: 0,
            unresolved_count: 0,
        };
    }

    let chars: Vec<char> = token.chars().collect();
    let mut out = String::with_capacity(token.len());
    let mut repairs = 0u32;
    let mut unresolved = 0u32;

    let mut idx = 0usize;
    while idx < chars.len() {
        let c = chars[idx];
        let prev_healed_sc = out.chars().last().is_some_and(|pc| is_script_char(pc, script));

        let flagged = is_flagged_non_ascii(&chars, idx, script, prev_healed_sc)
            || is_flagged_ascii(&chars, idx, script, prev_healed_sc, lexicon, token);

        if !flagged {
            out.push(c);
            idx += 1;
            continue;
        }

        // Pre-base matra reorder rule (e.g. Kruti Dev `f` + `व` -> `वि`, Tamil `n` + `க` -> `கெ`)
        if let Some(matra) = pre_base_matra_marker(script, c) {
            if idx + 1 < chars.len() && is_script_char(chars[idx + 1], script) {
                out.push(chars[idx + 1]);
                out.push_str(matra);
                repairs += 1;
                votes.record(font_name, c, matra, 0.94);
                idx += 2;
                continue;
            }
        }

        // Repha / Arkavattu prepend rule (e.g. `ವಷ` + `ð` -> `ವರ್ಷ`, `ಧಮ` + `ð` -> `ಧರ್ಮ`)
        if is_repha_marker(c, script) && !out.is_empty() {
            out = apply_repha_prepend(&out, script);
            repairs += 1;
            votes.record(font_name, c, repha_prefix_for(script), 0.92);
            idx += 1;
            continue;
        }

        // Phantom Latin-1 artifact inside an already-valid Indic conjunct chain
        // (e.g. Kannada `ವೈಶಿಷ್ಟö್ಯಗಳನ್ನು` where `ö` U+00F6 leaks between `ಷ್ಟ` and `್ಯ`).
        let prev_is_conjunct = out.chars().rev().nth(1).is_some_and(is_indic_virama)
            && out.chars().last().is_some_and(is_indic_consonant);
        let next_is_virama = idx + 1 < chars.len() && is_indic_virama(chars[idx + 1]);
        if script == IndicScript::Kannada
            && matches!(c, '\u{00F6}' | '\u{00F7}' | '\u{00F5}' | '\u{00EF}' | '\u{00FC}')
            && (prev_is_conjunct || next_is_virama)
            && prev_healed_sc
        {
            let full_dropped = format!("{}{}", out, chars[idx + 1..].iter().collect::<String>());
            let dropped_known = lexicon.weight(&full_dropped).is_some();
            if dropped_known || (prev_is_conjunct && next_is_virama) {
                repairs += 1;
                votes.record(font_name, c, "", 0.90);
                idx += 1;
                continue;
            }
        }

        let left_str = out.clone();
        let right_str: String = chars[idx + 1..].iter().collect();

        // Tier 1: Script-specific priors
        let mut best: Option<(String, f64, f64)> = None; // (replacement, score, conf)
        for &(rep, prior_p) in cmap_priors(script, c) {
            let full = format!("{left_str}{rep}{right_str}");
            let s_lex = lexicon
                .weight(&full)
                .map(|w| (5.5 + 0.85 * (1.0 + w.max(0.0)).ln()).min(10.5))
                .unwrap_or(0.0);
            let s_comp = compound_bonus(&left_str, rep, &right_str, script, lexicon);
            let score = 3.5 * prior_p + s_lex + s_comp;
            let conf = (prior_p + if s_lex > 0.0 || s_comp > 0.0 { 0.4 } else { 0.0 }).min(1.0);
            if best.as_ref().is_none_or(|b| score > b.1) {
                best = Some((rep.to_string(), score, conf));
            }
        }

        // Tier 2: Universal exhaustive single-slot consonant/conjunct search (<= 64 candidates)
        if !lexicon.weights.is_empty()
            && best.as_ref().is_none_or(|b| b.1 < 5.5)
        {
            for &rep in universal_consonants(script) {
                let full = format!("{left_str}{rep}{right_str}");
                let s_lex = lexicon
                    .weight(&full)
                    .map(|w| (5.5 + 0.85 * (1.0 + w.max(0.0)).ln()).min(10.5))
                    .unwrap_or(0.0);
                let s_comp = compound_bonus(&left_str, rep, &right_str, script, lexicon);
                if s_lex > 0.0 || s_comp > 0.0 {
                    let score = s_lex + s_comp;
                    let conf = if s_lex > 0.0 { 0.92 } else { 0.86 };
                    if best.as_ref().is_none_or(|b| score > b.1) {
                        best = Some((rep.to_string(), score, conf));
                    }
                }
            }
        }

        // Tier 3: Page-wide `(font_name, intruder)` consensus fallback for OOV/PUA words
        if best.as_ref().is_none_or(|b| b.2 < HEAL_CONFIDENCE_THRESHOLD) {
            if let Some(cons) = votes.consensus(font_name, c) {
                best = Some((cons, 3.0, 0.85));
            }
        }

        if let Some((rep, _score, conf)) = best {
            if conf >= HEAL_CONFIDENCE_THRESHOLD {
                out.push_str(&rep);
                repairs += 1;
                votes.record(font_name, c, &rep, conf);
                idx += 1;
                continue;
            }
        }

        // Conservative safety: never silently delete unresolved characters
        out.push(c);
        unresolved += 1;
        idx += 1;
    }

    let nfc: String = out.nfc().collect();
    GlyphHealOutcome {
        text: nfc,
        repairs_applied: repairs,
        unresolved_count: unresolved,
    }
}

/// Stateless helper used by `formal_proofs.rs`, `proptests.rs`, and `indic_pdf_decoder`.
pub fn glyph_heal_token_stateless(token: &str, script: IndicScript) -> String {
    let lex = IndicLexiconIndex::default();
    let mut votes = PageCmapVotes::default();
    glyph_heal_token(token, script, "", &lex, &mut votes).text
}
