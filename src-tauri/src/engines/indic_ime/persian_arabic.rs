//! Clean-room phonetic transliteration for Perso-Arabic RTL (Urdu, Kashmiri, Sindhi),
//! Ol Chiki (Santali), and Meitei Mayek (Manipuri).

use super::script_spec::ScriptId;

/// Longest-match phonetic rules for Urdu/Kashmiri/Sindhi Perso-Arabic (RTL).
const PERSO_ARABIC_MULTI: &[(&str, &str)] = &[
    ("khh", "خ"),
    ("ksh", "کش"),
    ("chh", "چھ"),
    ("bhh", "بھ"),
    ("phh", "پھ"),
    ("thh", "تھ"),
    ("dhh", "دھ"),
    ("kgh", "غ"),
    ("kh", "خ"),
    ("gh", "غ"),
    ("ch", "چ"),
    ("sh", "ش"),
    ("zh", "ژ"),
    ("ph", "ف"),
    ("bh", "بھ"),
    ("th", "تھ"),
    ("dh", "دھ"),
    ("jh", "جھ"),
    ("ng", "نگ"),
    ("aa", "ا"),
    ("ee", "ی"),
    ("ii", "ی"),
    ("oo", "و"),
    ("uu", "و"),
    ("ai", "ے"),
    ("ay", "ے"),
    ("au", "ؤ"),
];

fn map_pa_char(c: char, is_start: bool, is_end: bool) -> &'static str {
    match c {
        'a' if is_start => "ا",
        'a' => "",
        'A' => "آ",
        'i' | 'I' if is_start => "ا",
        'i' | 'I' if is_end => "ی",
        'i' | 'I' => "ی",
        'e' | 'E' if is_end => "ے",
        'e' | 'E' => "ی",
        'u' | 'U' | 'o' | 'O' => "و",
        'b' | 'B' => "ب",
        'p' | 'P' => "پ",
        't' => "ت",
        'T' => "ٹ",
        'j' | 'J' => "ج",
        'c' | 'C' => "چ",
        'h' => "ہ",
        'H' => "ح",
        'd' => "د",
        'D' => "ڈ",
        'r' => "ر",
        'R' => "ڑ",
        'z' => "ز",
        'Z' => "ذ",
        's' => "س",
        'S' => "ص",
        'f' | 'F' => "ف",
        'q' | 'Q' => "ق",
        'k' | 'K' => "ک",
        'g' | 'G' => "گ",
        'l' | 'L' => "ل",
        'm' | 'M' => "م",
        'n' => "ن",
        'N' => "ں",
        'w' | 'v' | 'W' | 'V' => "و",
        'y' | 'Y' => "ی",
        'x' | 'X' => "خ",
        '~' => "",
        _ => "",
    }
}

/// Clean-room phonetic rules for Santali (Ol Chiki U+1C50..U+1C7F).
fn map_ol_chiki_char(c: char) -> char {
    match c {
        'a' | 'A' => 'ᱟ',
        't' => 'ᱛ',
        'T' => 'ᱴ',
        'g' | 'G' => 'ᱜ',
        'N' => 'ᱝ',
        'l' | 'L' => 'ᱞ',
        'k' | 'K' => 'ᱠ',
        'j' | 'J' => 'ᱡ',
        'm' | 'M' => 'ᱢ',
        'w' | 'v' | 'V' => 'ᱣ',
        'i' | 'I' => 'ᱤ',
        's' | 'S' => 'ᱥ',
        'h' | 'H' => 'ᱦ',
        'n' => 'ᱱ',
        'r' => 'ᱨ',
        'R' => 'ᱲ',
        'u' | 'U' => 'ᱩ',
        'c' | 'C' => 'ᱪ',
        'd' | 'D' => 'ᱫ',
        'e' | 'E' => 'ᱮ',
        'p' | 'P' => 'ᱯ',
        'y' | 'Y' => 'ᱭ',
        'o' | 'O' => 'ᱚ',
        'b' | 'B' => 'ᱵ',
        _ => c,
    }
}

/// Clean-room phonetic rules for Manipuri (Meitei Mayek U+ABC0..U+ABFF).
fn map_meitei_char(c: char) -> char {
    match c {
        'k' | 'K' => 'ꯀ',
        's' | 'S' => 'ꯁ',
        'l' | 'L' => 'ꯂ',
        'm' | 'M' => 'ꯃ',
        'p' | 'P' => 'ꯄ',
        'n' | 'N' => 'ꯅ',
        'c' | 'C' => 'ꯆ',
        't' | 'T' => 'ꯇ',
        'h' | 'H' => 'ꯍ',
        'g' | 'G' => 'ꯒ',
        'j' | 'J' => 'ꯖ',
        'd' | 'D' => 'ꯗ',
        'b' | 'B' => 'ꯕ',
        'r' | 'R' => 'ꯔ',
        'y' | 'Y' => 'ꯌ',
        'w' | 'v' | 'V' => 'ꯋ',
        'a' => 'ꯥ',
        'A' => 'ꯑ',
        'i' | 'I' => 'ꯤ',
        'u' | 'U' => 'ꯨ',
        'e' | 'E' => 'ꯦ',
        'o' | 'O' => 'ꯣ',
        _ => c,
    }
}

pub fn transliterate_non_brahmic(script: ScriptId, input: &str) -> Vec<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    match script {
        ScriptId::PersoArabic => {
            let mut out = String::with_capacity(trimmed.len() * 3);
            let bytes = trimmed.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                let slice = &trimmed[i..];
                let lower = slice.to_ascii_lowercase();
                let mut matched = false;
                for &(pat, val) in PERSO_ARABIC_MULTI {
                    if lower.starts_with(pat) {
                        out.push_str(val);
                        i += pat.len();
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    let Some(ch) = slice.chars().next() else {
                        break;
                    };
                    let is_start = i == 0;
                    let is_end = i + ch.len_utf8() >= trimmed.len();
                    let mapped = map_pa_char(ch, is_start, is_end);
                    if !mapped.is_empty() {
                        out.push_str(mapped);
                    } else if !ch.is_ascii_alphabetic() {
                        out.push(ch);
                    }
                    i += ch.len_utf8();
                }
            }
            let mut variants = Vec::new();
            if !out.is_empty() {
                variants.push(out.clone());
            }
            // Common Urdu phonetic variant: swap `ت` <-> `ط` or final `ہ`/`ا` or `س`/`ص`
            if let Some(alt) = out.strip_suffix('ا') {
                let v = format!("{alt}ہ");
                if !variants.contains(&v) {
                    variants.push(v);
                }
            }
            if out.contains('ت') {
                let v = out.replacen('ت', "ط", 1);
                if !variants.contains(&v) {
                    variants.push(v);
                }
            }
            variants
        }
        ScriptId::OlChiki => {
            vec![trimmed.chars().map(map_ol_chiki_char).collect()]
        }
        ScriptId::MeiteiMayek => {
            vec![trimmed.chars().map(map_meitei_char).collect()]
        }
        _ => Vec::new(),
    }
}

pub fn reverse_non_brahmic(script: ScriptId, text: &str) -> String {
    match script {
        ScriptId::PersoArabic => text
            .chars()
            .map(|c| match c {
                'ا' | 'آ' => "a",
                'ب' => "b",
                'پ' => "p",
                'ت' | 'ط' => "t",
                'ٹ' => "T",
                'ث' | 'س' | 'ص' => "s",
                'ج' => "j",
                'چ' => "ch",
                'ح' | 'ہ' | 'ھ' => "h",
                'خ' => "kh",
                'د' => "d",
                'ڈ' => "D",
                'ذ' | 'ز' | 'ض' | 'ظ' => "z",
                'ر' => "r",
                'ڑ' => "R",
                'ژ' => "zh",
                'ش' => "sh",
                'ع' => "a",
                'غ' => "gh",
                'ف' => "f",
                'ق' => "q",
                'ک' => "k",
                'گ' => "g",
                'ل' => "l",
                'م' => "m",
                'ن' => "n",
                'ں' => "N",
                'و' => "o",
                'ی' => "i",
                'ے' => "e",
                _ => "",
            })
            .collect(),
        ScriptId::OlChiki => text
            .chars()
            .map(|c| match c {
                'ᱟ' => 'a',
                'ᱛ' => 't',
                'ᱴ' => 'T',
                'ᱜ' => 'g',
                'ᱝ' => 'n',
                'ᱞ' => 'l',
                'ᱠ' => 'k',
                'ᱡ' => 'j',
                'ᱢ' => 'm',
                'ᱣ' => 'w',
                'ᱤ' => 'i',
                'ᱥ' => 's',
                'ᱦ' => 'h',
                'ᱱ' => 'n',
                'ᱨ' => 'r',
                'ᱲ' => 'R',
                'ᱩ' => 'u',
                'ᱪ' => 'c',
                'ᱫ' => 'd',
                'ᱮ' => 'e',
                'ᱯ' => 'p',
                'ᱭ' => 'y',
                'ᱚ' => 'o',
                'ᱵ' => 'b',
                _ => c,
            })
            .collect(),
        ScriptId::MeiteiMayek => text
            .chars()
            .map(|c| match c {
                'ꯀ' => 'k',
                'ꯁ' => 's',
                'ꯂ' => 'l',
                'ꯃ' => 'm',
                'ꯄ' => 'p',
                'ꯅ' => 'n',
                'ꯆ' => 'c',
                'ꯇ' => 't',
                'ꯍ' => 'h',
                'ꯒ' => 'g',
                'ꯖ' => 'j',
                'ꯗ' => 'd',
                'ꯕ' => 'b',
                'ꯔ' => 'r',
                'ꯌ' => 'y',
                'ꯋ' => 'w',
                'ꯥ' | 'ꯑ' => 'a',
                'ꯤ' => 'i',
                'ꯨ' => 'u',
                'ꯦ' => 'e',
                'ꯣ' => 'o',
                _ => c,
            })
            .collect(),
        _ => text.to_string(),
    }
}
