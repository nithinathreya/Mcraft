//! Clean-room Indic Unicode -> readable Romanized / ISO-15919 phonetic guide.

use super::persian_arabic::reverse_non_brahmic;
use super::script_spec::{brahmic_spec, LanguageSpec, ScriptId};

pub fn reverse_transliterate_text(lang: &LanguageSpec, text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let Some(spec) = brahmic_spec(lang.script) else {
        return reverse_non_brahmic(lang.script, text);
    };

    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;

    while i < len {
        let ch = chars[i];
        let next = chars.get(i + 1).copied();

        // Malayalam chillus
        if lang.script == ScriptId::Malayalam {
            let chillu = match ch {
                'ൺ' => Some("n"),
                'ൻ' => Some("n"),
                'ർ' => Some("r"),
                'ൽ' => Some("l"),
                'ൾ' => Some("L"),
                'ൿ' => Some("k"),
                _ => None,
            };
            if let Some(r) = chillu {
                out.push_str(r);
                i += 1;
                continue;
            }
        }

        // Independent vowels
        if ch == spec.v_a {
            out.push('a');
            i += 1;
            continue;
        } else if ch == spec.v_aa {
            out.push_str("aa");
            i += 1;
            continue;
        } else if ch == spec.v_i {
            out.push('i');
            i += 1;
            continue;
        } else if ch == spec.v_ii {
            out.push_str("ee");
            i += 1;
            continue;
        } else if ch == spec.v_u {
            out.push('u');
            i += 1;
            continue;
        } else if ch == spec.v_uu {
            out.push_str("oo");
            i += 1;
            continue;
        } else if Some(ch) == spec.v_ri {
            out.push_str("ri");
            i += 1;
            continue;
        } else if Some(ch) == spec.v_e_short || ch == spec.v_e {
            out.push('e');
            i += 1;
            continue;
        } else if ch == spec.v_ai {
            out.push_str("ai");
            i += 1;
            continue;
        } else if Some(ch) == spec.v_o_short || ch == spec.v_o {
            out.push('o');
            i += 1;
            continue;
        } else if ch == spec.v_au {
            out.push_str("au");
            i += 1;
            continue;
        }

        // Dependent matras (if encountered standalone)
        if let Some(m) = match_matra(spec, ch) {
            out.push_str(m);
            i += 1;
            continue;
        }

        if ch == spec.virama {
            i += 1;
            continue;
        }
        if Some(ch) == spec.nukta {
            i += 1;
            continue;
        }
        if lang.script != ScriptId::Tamil && spec.anusvara.starts_with(ch) {
            out.push('m');
            i += 1;
            continue;
        }
        if Some(ch) == spec.chandrabindu {
            out.push('n');
            i += 1;
            continue;
        }
        if ch == spec.visarga {
            out.push('h');
            i += 1;
            continue;
        }

        // Consonants
        if let Some(cons) = match_consonant(spec, ch) {
            out.push_str(cons);
            let mut consumed = 1;
            // Skip nukta if present
            if next == spec.nukta && spec.nukta.is_some() {
                consumed += 1;
            }
            let after = chars.get(i + consumed).copied();
            if after == Some(spec.virama) {
                // Virama suppresses inherent 'a'
                consumed += 1;
            } else if let Some(a) = after {
                if let Some(matra) = match_matra(spec, a) {
                    out.push_str(matra);
                    consumed += 1;
                } else {
                    // Inherent 'a' (apply schwa deletion at word end for Hindi/Marathi/etc.)
                    let is_word_end = a.is_whitespace() || a.is_ascii_punctuation();
                    if !(lang.schwa_deletion && is_word_end) {
                        out.push('a');
                    }
                }
            } else if !lang.schwa_deletion {
                out.push('a');
            }
            i += consumed;
            continue;
        }

        // Indic digits -> ASCII digits
        let zero = spec.zero_digit as u32;
        let code = ch as u32;
        if code >= zero && code < zero + 10 {
            out.push(char::from(b'0' + (code - zero) as u8));
            i += 1;
            continue;
        }

        // Pass through everything else (spaces, punctuation, Latin, zero-width stripped)
        if !matches!(ch, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}') {
            out.push(ch);
        }
        i += 1;
    }

    out
}

fn match_matra(spec: &super::script_spec::BrahmicSpec, ch: char) -> Option<&'static str> {
    if ch == spec.m_aa {
        Some("aa")
    } else if ch == spec.m_i {
        Some("i")
    } else if ch == spec.m_ii {
        Some("ee")
    } else if ch == spec.m_u {
        Some("u")
    } else if ch == spec.m_uu {
        Some("oo")
    } else if Some(ch) == spec.m_ri {
        Some("ri")
    } else if Some(ch) == spec.m_e_short || ch == spec.m_e {
        Some("e")
    } else if ch == spec.m_ai {
        Some("ai")
    } else if Some(ch) == spec.m_o_short || ch == spec.m_o {
        Some("o")
    } else if ch == spec.m_au {
        Some("au")
    } else {
        None
    }
}

fn match_consonant(spec: &super::script_spec::BrahmicSpec, ch: char) -> Option<&'static str> {
    if ch == spec.ka {
        Some("k")
    } else if Some(ch) == spec.kha {
        Some("kh")
    } else if Some(ch) == spec.ga {
        Some("g")
    } else if Some(ch) == spec.gha {
        Some("gh")
    } else if ch == spec.nga {
        Some("ng")
    } else if ch == spec.ca {
        Some("ch")
    } else if Some(ch) == spec.cha {
        Some("chh")
    } else if ch == spec.ja {
        Some("j")
    } else if Some(ch) == spec.jha {
        Some("jh")
    } else if ch == spec.nya {
        Some("ny")
    } else if ch == spec.tta {
        Some("T")
    } else if Some(ch) == spec.ttha {
        Some("Th")
    } else if Some(ch) == spec.dda {
        Some("D")
    } else if Some(ch) == spec.ddha {
        Some("Dh")
    } else if ch == spec.nna {
        Some("n")
    } else if ch == spec.ta {
        Some("t")
    } else if Some(ch) == spec.tha {
        Some("th")
    } else if Some(ch) == spec.da {
        Some("d")
    } else if Some(ch) == spec.dha {
        Some("dh")
    } else if ch == spec.na || Some(ch) == spec.nnna {
        Some("n")
    } else if ch == spec.pa {
        Some("p")
    } else if Some(ch) == spec.pha {
        Some("ph")
    } else if Some(ch) == spec.ba {
        Some("b")
    } else if Some(ch) == spec.bha {
        Some("bh")
    } else if ch == spec.ma {
        Some("m")
    } else if ch == spec.ya {
        Some("y")
    } else if ch == spec.ra || Some(ch) == spec.rra {
        Some("r")
    } else if ch == spec.la {
        Some("l")
    } else if Some(ch) == spec.lla {
        Some("L")
    } else if Some(ch) == spec.llla {
        Some("zh")
    } else if ch == spec.va {
        Some("v")
    } else if Some(ch) == spec.sha || Some(ch) == spec.ssa {
        Some("sh")
    } else if ch == spec.sa {
        Some("s")
    } else if ch == spec.ha {
        Some("h")
    } else {
        None
    }
}
