//! Clean-room longest-match phonetic transliterator + bounded beam search
//! over Unicode Brahmic script specifications. 100% original MIT code.

use super::script_spec::{brahmic_spec, BrahmicSpec, LanguageSpec, ScriptId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VowelKey {
    A,
    Aa,
    I,
    Ii,
    U,
    Uu,
    Ri,
    EShort,
    E,
    Ai,
    OShort,
    O,
    Au,
}

#[derive(Debug, Clone)]
enum Token {
    /// Primary consonant + weighted alternatives (cost = 0 for primary).
    Consonant(Vec<(String, u16)>),
    /// Vowel with optional weighted alternative (e.g. short 'a' -> long 'aa' variant in beam).
    Vowel(Vec<(VowelKey, u16)>),
    /// Standalone sign/symbol (anusvara, visarga, explicit virama, ZWNJ, ZWJ, etc.).
    Symbol(String),
    /// Pass-through punctuation/digits.
    Raw(char),
}

fn c(ch: char) -> String {
    ch.to_string()
}

fn push_unique(list: &mut Vec<(String, u16)>, val: String, penalty: u16) {
    if !list.iter().any(|(s, _)| s == &val) {
        list.push((val, penalty));
    }
}

fn cons_with_nukta(spec: &BrahmicSpec, base: char) -> String {
    if let Some(n) = spec.nukta {
        let mut s = String::with_capacity(6);
        s.push(base);
        s.push(n);
        s
    } else {
        base.to_string()
    }
}

fn pick_cons(opt: Option<char>, fallback: char) -> char {
    opt.unwrap_or(fallback)
}

fn independent_vowel(spec: &BrahmicSpec, v: VowelKey) -> char {
    match v {
        VowelKey::A => spec.v_a,
        VowelKey::Aa => spec.v_aa,
        VowelKey::I => spec.v_i,
        VowelKey::Ii => spec.v_ii,
        VowelKey::U => spec.v_u,
        VowelKey::Uu => spec.v_uu,
        VowelKey::Ri => spec.v_ri.unwrap_or(spec.v_i),
        VowelKey::EShort => spec.v_e_short.unwrap_or(spec.v_e),
        VowelKey::E => spec.v_e,
        VowelKey::Ai => spec.v_ai,
        VowelKey::OShort => spec.v_o_short.unwrap_or(spec.v_o),
        VowelKey::O => spec.v_o,
        VowelKey::Au => spec.v_au,
    }
}

fn dependent_matra(spec: &BrahmicSpec, v: VowelKey) -> Option<char> {
    match v {
        VowelKey::A => None, // inherent vowel
        VowelKey::Aa => Some(spec.m_aa),
        VowelKey::I => Some(spec.m_i),
        VowelKey::Ii => Some(spec.m_ii),
        VowelKey::U => Some(spec.m_u),
        VowelKey::Uu => Some(spec.m_uu),
        VowelKey::Ri => spec.m_ri.or(Some(spec.m_i)),
        VowelKey::EShort => spec.m_e_short.or(Some(spec.m_e)),
        VowelKey::E => Some(spec.m_e),
        VowelKey::Ai => Some(spec.m_ai),
        VowelKey::OShort => spec.m_o_short.or(Some(spec.m_o)),
        VowelKey::O => Some(spec.m_o),
        VowelKey::Au => Some(spec.m_au),
    }
}

fn ksha_cluster(spec: &BrahmicSpec) -> String {
    let mut s = String::new();
    s.push(spec.ka);
    s.push(spec.virama);
    s.push(pick_cons(spec.ssa, spec.sa));
    s
}

fn jnya_cluster(spec: &BrahmicSpec) -> String {
    let mut s = String::new();
    s.push(spec.ja);
    s.push(spec.virama);
    s.push(spec.nya);
    s
}

/// Tokenize a single ASCII Latin word using longest-match phonetic rules.
fn tokenize(lang: &LanguageSpec, spec: &BrahmicSpec, word: &str) -> Vec<Token> {
    let mut tokens = Vec::with_capacity(word.len());
    let chars: Vec<char> = word.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let is_dravidian_short_eo = matches!(
        lang.script,
        ScriptId::Kannada | ScriptId::Malayalam | ScriptId::Tamil | ScriptId::Telugu
    );

    while i < len {
        let ch = chars[i];
        let next = chars.get(i + 1).copied();
        let next2 = chars.get(i + 2).copied();

        // Explicit controls
        if ch == '~' {
            tokens.push(Token::Symbol(c(spec.virama)));
            i += 1;
            continue;
        }
        if ch == '_' {
            tokens.push(Token::Symbol("\u{200C}".to_string()));
            i += 1;
            continue;
        }
        if ch == '^' {
            tokens.push(Token::Symbol("\u{200D}".to_string()));
            i += 1;
            continue;
        }

        // 3-char clusters
        if let (Some(n1), Some(n2)) = (next, next2) {
            let tri = [ch.to_ascii_lowercase(), n1.to_ascii_lowercase(), n2.to_ascii_lowercase()];
            match tri {
                ['k', 's', 'h'] => {
                    tokens.push(Token::Consonant(vec![(ksha_cluster(spec), 0)]));
                    i += 3;
                    continue;
                }
                ['c', 'h', 'h'] => {
                    let mut alts = vec![(c(pick_cons(spec.cha, spec.ca)), 0)];
                    push_unique(&mut alts, c(spec.ca), 3);
                    tokens.push(Token::Consonant(alts));
                    i += 3;
                    continue;
                }
                ['s', 'h', 'h'] => {
                    let mut alts = vec![(c(pick_cons(spec.ssa, spec.sa)), 0)];
                    push_unique(&mut alts, c(pick_cons(spec.sha, spec.sa)), 2);
                    tokens.push(Token::Consonant(alts));
                    i += 3;
                    continue;
                }
                ['n', 't', 'a'] if lang.script == ScriptId::Malayalam => {
                    // Malayalam native alveolar `ന്റ`
                    tokens.push(Token::Consonant(vec![("ന്റ".to_string(), 0), ("ന്ത".to_string(), 3)]));
                    tokens.push(Token::Vowel(vec![(VowelKey::A, 0)]));
                    i += 3;
                    continue;
                }
                ['n', 't', 'h'] if lang.script == ScriptId::Malayalam => {
                    // Malayalam everyday Manglish `nth` -> `ന്ത` (e.g. enthaanu -> എന്താണ്)
                    tokens.push(Token::Consonant(vec![
                        (format!("{}{}{}", spec.na, spec.virama, spec.ta), 0),
                        (format!("{}{}{}", spec.na, spec.virama, pick_cons(spec.tha, spec.ta)), 3),
                    ]));
                    i += 3;
                    continue;
                }
                _ => {}
            }
        }

        // 2-char clusters
        if let Some(n) = next {
            let c0 = ch;
            let c1 = n;
            let l0 = c0.to_ascii_lowercase();
            let l1 = c1.to_ascii_lowercase();

            // Multi-char vowels
            match (l0, l1) {
                ('a', 'a') => {
                    tokens.push(Token::Vowel(vec![(VowelKey::Aa, 0)]));
                    i += 2;
                    continue;
                }
                ('e', 'e') | ('i', 'i') => {
                    tokens.push(Token::Vowel(vec![(VowelKey::Ii, 0)]));
                    i += 2;
                    continue;
                }
                ('o', 'o') | ('u', 'u') => {
                    tokens.push(Token::Vowel(vec![(VowelKey::Uu, 0)]));
                    i += 2;
                    continue;
                }
                ('a', 'i') => {
                    tokens.push(Token::Vowel(vec![(VowelKey::Ai, 0)]));
                    i += 2;
                    continue;
                }
                ('a', 'u') | ('o', 'u') => {
                    tokens.push(Token::Vowel(vec![(VowelKey::Au, 0)]));
                    i += 2;
                    continue;
                }
                ('r', 'i')
                    if i == 0
                        && matches!(chars.get(i + 2), Some('s' | 'k' | 't' | 'g' | 'v' | 'n')) =>
                {
                    tokens.push(Token::Vowel(vec![(VowelKey::Ri, 0)]));
                    i += 2;
                    continue;
                }
                _ => {}
            }

            // Multi-char consonants
            match (c0, c1) {
                ('k', 'h') | ('K', 'h') | ('K', 'H') => {
                    let mut alts = vec![(c(pick_cons(spec.kha, spec.ka)), 0)];
                    if let Some(nk) = spec.nukta {
                        if lang.script == ScriptId::Devanagari {
                            push_unique(&mut alts, format!("{}{nk}", pick_cons(spec.kha, spec.ka)), 3);
                        }
                    }
                    tokens.push(Token::Consonant(alts));
                    i += 2;
                    continue;
                }
                ('g', 'h') | ('G', 'h') | ('G', 'H') => {
                    tokens.push(Token::Consonant(vec![(c(pick_cons(spec.gha, spec.ka)), 0)]));
                    i += 2;
                    continue;
                }
                ('n', 'g') if !matches!(chars.get(i + 2), Some('a' | 'e' | 'i' | 'o' | 'u' | 'A' | 'E' | 'I' | 'O' | 'U')) => {
                    let mut alts = vec![(c(spec.nga), 0)];
                    push_unique(&mut alts, spec.anusvara.to_string(), 2);
                    tokens.push(Token::Consonant(alts));
                    i += 2;
                    continue;
                }
                ('n', 'g') if lang.script == ScriptId::Malayalam => {
                    // Malayalam `ങ്ങ` geminate/cluster
                    tokens.push(Token::Consonant(vec![
                        (format!("{}{}{}", spec.nga, spec.virama, spec.nga), 0),
                        (format!("{}{}{}", spec.nga, spec.virama, pick_cons(spec.ga, spec.ka)), 2),
                    ]));
                    i += 2;
                    continue;
                }
                ('c', 'h') | ('C', 'h') | ('C', 'H') => {
                    let mut alts = vec![(c(spec.ca), 0)];
                    push_unique(&mut alts, c(pick_cons(spec.cha, spec.ca)), 2);
                    tokens.push(Token::Consonant(alts));
                    i += 2;
                    continue;
                }
                ('j', 'h') | ('J', 'h') | ('J', 'H') => {
                    tokens.push(Token::Consonant(vec![(c(pick_cons(spec.jha, spec.ja)), 0)]));
                    i += 2;
                    continue;
                }
                ('n', 'y') | ('N', 'y') | ('n', 'j') if l1 == 'y' => {
                    tokens.push(Token::Consonant(vec![(c(spec.nya), 0)]));
                    i += 2;
                    continue;
                }
                ('j', 'n') | ('g', 'y') if l0 == 'j' => {
                    tokens.push(Token::Consonant(vec![(jnya_cluster(spec), 0)]));
                    i += 2;
                    continue;
                }
                ('T', 'h') | ('T', 'H') => {
                    tokens.push(Token::Consonant(vec![(c(pick_cons(spec.ttha, spec.tta)), 0)]));
                    i += 2;
                    continue;
                }
                ('D', 'h') | ('D', 'H') => {
                    tokens.push(Token::Consonant(vec![(c(pick_cons(spec.ddha, spec.tta)), 0)]));
                    i += 2;
                    continue;
                }
                ('t', 'h') => {
                    let mut alts = vec![(c(pick_cons(spec.tha, spec.ta)), 0)];
                    push_unique(&mut alts, c(spec.ta), 2);
                    push_unique(&mut alts, c(pick_cons(spec.dha, spec.ta)), 3);
                    tokens.push(Token::Consonant(alts));
                    i += 2;
                    continue;
                }
                ('d', 'h') => {
                    let mut alts = vec![(c(pick_cons(spec.dha, spec.ta)), 0)];
                    push_unique(&mut alts, c(pick_cons(spec.ddha, spec.tta)), 3);
                    tokens.push(Token::Consonant(alts));
                    i += 2;
                    continue;
                }
                ('p', 'h') | ('P', 'h') | ('P', 'H') => {
                    let mut alts = vec![(c(pick_cons(spec.pha, spec.pa)), 0)];
                    if lang.script == ScriptId::Devanagari {
                        push_unique(&mut alts, cons_with_nukta(spec, pick_cons(spec.pha, spec.pa)), 2);
                    }
                    tokens.push(Token::Consonant(alts));
                    i += 2;
                    continue;
                }
                ('b', 'h') | ('B', 'h') | ('B', 'H') => {
                    tokens.push(Token::Consonant(vec![(c(pick_cons(spec.bha, spec.pa)), 0)]));
                    i += 2;
                    continue;
                }
                ('s', 'h') | ('S', 'h') => {
                    let mut alts = vec![(c(pick_cons(spec.sha, spec.sa)), 0)];
                    push_unique(&mut alts, c(pick_cons(spec.ssa, spec.sa)), 1);
                    tokens.push(Token::Consonant(alts));
                    i += 2;
                    continue;
                }
                ('S', 'H') => {
                    tokens.push(Token::Consonant(vec![(c(pick_cons(spec.ssa, spec.sa)), 0)]));
                    i += 2;
                    continue;
                }
                ('z', 'h') | ('Z', 'h') => {
                    let ch_zh = spec
                        .llla
                        .or(spec.lla)
                        .unwrap_or(spec.la);
                    tokens.push(Token::Consonant(vec![(c(ch_zh), 0)]));
                    i += 2;
                    continue;
                }
                ('n', 'n') if lang.script == ScriptId::Tamil => {
                    tokens.push(Token::Consonant(vec![
                        (c(spec.nnna.unwrap_or(spec.na)), 0),
                        (c(spec.nna), 2),
                    ]));
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }

        // Single-char vowels
        match ch {
            'a' => {
                // Allow long 'aa' as a phonetic beam alternative mid-word (e.g. namaskara -> ನಮಸ್ಕಾರ)
                let mut v = vec![(VowelKey::A, 0)];
                if i > 0 && i + 1 < len {
                    v.push((VowelKey::Aa, 2));
                }
                tokens.push(Token::Vowel(v));
            }
            'A' => tokens.push(Token::Vowel(vec![(VowelKey::Aa, 0)])),
            'i' => {
                let mut v = vec![(VowelKey::I, 0)];
                if i + 1 == len {
                    v.push((VowelKey::Ii, 3));
                }
                tokens.push(Token::Vowel(v));
            }
            'I' => tokens.push(Token::Vowel(vec![(VowelKey::Ii, 0)])),
            'u' => tokens.push(Token::Vowel(vec![(VowelKey::U, 0)])),
            'U' => tokens.push(Token::Vowel(vec![(VowelKey::Uu, 0)])),
            'e' => {
                if is_dravidian_short_eo && i + 1 < len {
                    tokens.push(Token::Vowel(vec![(VowelKey::EShort, 0), (VowelKey::E, 2)]));
                } else {
                    tokens.push(Token::Vowel(vec![(VowelKey::E, 0)]));
                }
            }
            'E' => tokens.push(Token::Vowel(vec![(VowelKey::E, 0)])),
            'o' => {
                if is_dravidian_short_eo && i + 1 < len {
                    tokens.push(Token::Vowel(vec![(VowelKey::OShort, 0), (VowelKey::O, 2)]));
                } else {
                    tokens.push(Token::Vowel(vec![(VowelKey::O, 0)]));
                }
            }
            'O' => tokens.push(Token::Vowel(vec![(VowelKey::O, 0)])),
            'H' => tokens.push(Token::Symbol(c(spec.visarga))),
            'M' => tokens.push(Token::Symbol(spec.anusvara.to_string())),
            'k' | 'K' | 'q' | 'Q' => {
                let mut alts = vec![(c(spec.ka), 0)];
                if (ch == 'q' || ch == 'Q') && lang.script == ScriptId::Devanagari {
                    alts = vec![(cons_with_nukta(spec, spec.ka), 0), (c(spec.ka), 1)];
                }
                tokens.push(Token::Consonant(alts));
            }
            'g' | 'G' => {
                tokens.push(Token::Consonant(vec![(c(pick_cons(spec.ga, spec.ka)), 0)]));
            }
            'c' | 'C' => {
                let mut alts = vec![(c(spec.ca), 0)];
                push_unique(&mut alts, c(spec.ka), 3);
                tokens.push(Token::Consonant(alts));
            }
            'j' | 'J' => {
                tokens.push(Token::Consonant(vec![(c(spec.ja), 0)]));
            }
            'z' | 'Z' => {
                if lang.script == ScriptId::Devanagari {
                    tokens.push(Token::Consonant(vec![
                        (cons_with_nukta(spec, spec.ja), 0),
                        (c(spec.ja), 2),
                    ]));
                } else {
                    tokens.push(Token::Consonant(vec![(c(spec.ja), 0)]));
                }
            }
            'f' | 'F' => {
                let p = pick_cons(spec.pha, spec.pa);
                if lang.script == ScriptId::Devanagari {
                    tokens.push(Token::Consonant(vec![
                        (cons_with_nukta(spec, p), 0),
                        (c(p), 2),
                    ]));
                } else {
                    tokens.push(Token::Consonant(vec![(c(p), 0)]));
                }
            }
            'T' => {
                tokens.push(Token::Consonant(vec![(c(spec.tta), 0)]));
            }
            't' => {
                // Dental `त`/`ತ`/`ത`/`த`/`త` primary; retroflex `ट`/etc. secondary variant
                let mut alts = vec![(c(spec.ta), 0)];
                push_unique(&mut alts, c(spec.tta), 3);
                tokens.push(Token::Consonant(alts));
            }
            'D' => {
                tokens.push(Token::Consonant(vec![(c(pick_cons(spec.dda, spec.tta)), 0)]));
            }
            'd' => {
                let mut alts = vec![(c(pick_cons(spec.da, spec.ta)), 0)];
                push_unique(&mut alts, c(pick_cons(spec.dda, spec.tta)), 3);
                tokens.push(Token::Consonant(alts));
            }
            'N' => {
                let mut alts = vec![(c(spec.nna), 0)];
                if let Some(nnna) = spec.nnna {
                    push_unique(&mut alts, c(nnna), 2);
                }
                tokens.push(Token::Consonant(alts));
            }
            'n' => {
                let mut alts = vec![(c(spec.na), 0)];
                // In Tamil, Tamil `ண` (retroflex) and `ன` (alveolar) are common mid-word.
                if lang.script == ScriptId::Tamil {
                    if i > 0 {
                        push_unique(&mut alts, c(spec.nna), 1);
                        if let Some(nnna) = spec.nnna {
                            push_unique(&mut alts, c(nnna), 2);
                        }
                    }
                } else if i > 0 {
                    // Retroflex `ण`/`ಣ`/`ണ`/`ణ` as phonetic variant
                    push_unique(&mut alts, c(spec.nna), 3);
                    // Anusvara before consonant is extremely common (e.g. hindi -> हिंदी)
                    if next.is_some_and(|x| x.is_ascii_alphabetic() && !matches!(x.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u')) {
                        push_unique(&mut alts, spec.anusvara.to_string(), 1);
                    }
                }
                tokens.push(Token::Consonant(alts));
            }
            'p' | 'P' => {
                tokens.push(Token::Consonant(vec![(c(spec.pa), 0)]));
            }
            'b' | 'B' => {
                tokens.push(Token::Consonant(vec![(c(pick_cons(spec.ba, spec.pa)), 0)]));
            }
            'm' => {
                let mut alts = vec![(c(spec.ma), 0)];
                // Word-final `m` in Kannada/Telugu/Malayalam often maps to anusvara (`ಂ`/`ం`/`ം`)
                if i + 1 == len
                    && matches!(
                        lang.script,
                        ScriptId::Kannada | ScriptId::Telugu | ScriptId::Malayalam | ScriptId::Devanagari
                    )
                {
                    alts = vec![(spec.anusvara.to_string(), 0), (c(spec.ma), 2)];
                }
                tokens.push(Token::Consonant(alts));
            }
            'y' | 'Y' => {
                tokens.push(Token::Consonant(vec![(c(spec.ya), 0)]));
            }
            'r' => {
                let mut alts = vec![(c(spec.ra), 0)];
                if let Some(rra) = spec.rra {
                    if i > 0 {
                        push_unique(&mut alts, c(rra), 3);
                    }
                }
                tokens.push(Token::Consonant(alts));
            }
            'R' => {
                let ch_r = spec.rra.unwrap_or(spec.ra);
                let mut alts = vec![(c(ch_r), 0)];
                if let Some(vr) = spec.v_ri {
                    if i == 0 {
                        push_unique(&mut alts, c(vr), 1);
                    }
                }
                tokens.push(Token::Consonant(alts));
            }
            'l' => {
                let mut alts = vec![(c(spec.la), 0)];
                if let Some(lla) = spec.lla {
                    if i > 0 {
                        push_unique(&mut alts, c(lla), 3);
                    }
                }
                tokens.push(Token::Consonant(alts));
            }
            'L' => {
                tokens.push(Token::Consonant(vec![(c(spec.lla.unwrap_or(spec.la)), 0)]));
            }
            'v' | 'V' | 'w' | 'W' => {
                tokens.push(Token::Consonant(vec![(c(spec.va), 0)]));
            }
            's' => {
                let mut alts = vec![(c(spec.sa), 0)];
                push_unique(&mut alts, c(pick_cons(spec.sha, spec.sa)), 3);
                tokens.push(Token::Consonant(alts));
            }
            'S' => {
                let mut alts = vec![(c(pick_cons(spec.sha, spec.sa)), 0)];
                push_unique(&mut alts, c(pick_cons(spec.ssa, spec.sa)), 2);
                tokens.push(Token::Consonant(alts));
            }
            'h' => {
                tokens.push(Token::Consonant(vec![(c(spec.ha), 0)]));
            }
            'x' | 'X' => {
                tokens.push(Token::Consonant(vec![(ksha_cluster(spec), 0)]));
            }
            _ => tokens.push(Token::Raw(ch)),
        }
        i += 1;
    }

    tokens
}

#[derive(Debug, Clone)]
struct BeamState {
    text: String,
    /// True if the last emitted element was a bare consonant expecting either a vowel or a virama.
    pending_consonant: bool,
    score: u16,
}

fn malayalam_chillu(base: &str) -> Option<&'static str> {
    match base {
        "ന" => Some("ൻ"),
        "ണ" => Some("ൺ"),
        "ര" => Some("ർ"),
        "ല" => Some("ൽ"),
        "ള" => Some("ൾ"),
        "ക" => Some("ൿ"),
        _ => None,
    }
}

fn finalize_state(
    mut st: BeamState,
    lang: &LanguageSpec,
    spec: &BrahmicSpec,
) -> String {
    if st.pending_consonant {
        // Languages without schwa deletion (Kannada, Telugu, Malayalam, Tamil, Sanskrit)
        // explicitly attach virama/pulli/chandrakkala on a trailing vowelless consonant.
        if !lang.schwa_deletion {
            if lang.script == ScriptId::Malayalam {
                if let Some(last) = st.text.chars().last() {
                    let s = last.to_string();
                    if let Some(chillu) = malayalam_chillu(&s) {
                        st.text.pop();
                        st.text.push_str(chillu);
                        return st.text;
                    }
                }
            }
            st.text.push(spec.virama);
        }
    }
    st.text
}

/// Generates ranked transliterations for a single word using bounded beam search (width = 8).
/// Returns `(word, is_greedy_primary)` deduplicated in ranked order.
pub fn transliterate_word_brahmic(lang: &LanguageSpec, word: &str, max_results: usize) -> Vec<(String, bool)> {
    let Some(spec) = brahmic_spec(lang.script) else {
        return Vec::new();
    };
    let trimmed = word.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }

    let tokens = tokenize(lang, spec, trimmed);
    const BEAM_WIDTH: usize = 10;

    let mut beam = vec![BeamState {
        text: String::with_capacity(trimmed.len() * 4),
        pending_consonant: false,
        score: 0,
    }];

    for (ti, tok) in tokens.iter().enumerate() {
        let is_last = ti + 1 == tokens.len();
        let mut next_beam: Vec<BeamState> = Vec::with_capacity(beam.len() * 3);

        for st in &beam {
            match tok {
                Token::Consonant(alts) => {
                    for (cons, pen) in alts {
                        let is_anusvara = cons == spec.anusvara;
                        let mut text = st.text.clone();
                        if st.pending_consonant && !is_anusvara && needs_virama(lang, spec, cons) {
                            text.push(spec.virama);
                        }
                        // Anusvara on a pending consonant suppresses virama (inherent 'a' + anusvara).
                        text.push_str(cons);
                        next_beam.push(BeamState {
                            text,
                            pending_consonant: !is_anusvara,
                            score: st.score.saturating_add(*pen),
                        });
                    }
                }
                Token::Vowel(alts) => {
                    for (vk, pen) in alts {
                        let mut text = st.text.clone();
                        if st.pending_consonant {
                            // Malayalam word-final 'u' after consonant often denotes samvruthokaram (്)
                            if lang.script == ScriptId::Malayalam
                                && is_last
                                && *vk == VowelKey::U
                            {
                                let mut ch_text = text.clone();
                                ch_text.push(spec.virama);
                                next_beam.push(BeamState {
                                    text: ch_text,
                                    pending_consonant: false,
                                    score: st.score.saturating_add(*pen),
                                });
                            }
                            if let Some(matra) = dependent_matra(spec, *vk) {
                                text.push(matra);
                            }
                            next_beam.push(BeamState {
                                text,
                                pending_consonant: false,
                                score: st.score.saturating_add(
                                    if lang.script == ScriptId::Malayalam && is_last && *vk == VowelKey::U {
                                        pen.saturating_add(2)
                                    } else {
                                        *pen
                                    },
                                ),
                            });
                        } else {
                            text.push(independent_vowel(spec, *vk));
                            next_beam.push(BeamState {
                                text,
                                pending_consonant: false,
                                score: st.score.saturating_add(*pen),
                            });
                        }
                    }
                }
                Token::Symbol(sym) => {
                    let mut text = st.text.clone();
                    text.push_str(sym);
                    next_beam.push(BeamState {
                        text,
                        pending_consonant: false,
                        score: st.score,
                    });
                }
                Token::Raw(ch) => {
                    let mut text = st.text.clone();
                    if st.pending_consonant && !lang.schwa_deletion {
                        text.push(spec.virama);
                    }
                    text.push(*ch);
                    next_beam.push(BeamState {
                        text,
                        pending_consonant: false,
                        score: st.score,
                    });
                }
            }
        }

        // Prune beam by score, preserving exact greedy candidate at score == 0.
        next_beam.sort_by_key(|b| (b.score, b.text.len()));
        next_beam.dedup_by(|a, b| a.text == b.text && a.pending_consonant == b.pending_consonant);
        next_beam.truncate(BEAM_WIDTH);
        beam = next_beam;
    }

    // Compute strict greedy (always taking index 0 of each token) so it is guaranteed included.
    let greedy = greedy_only(lang, spec, &tokens);

    let mut out: Vec<(String, bool)> = Vec::with_capacity(max_results);
    if !greedy.is_empty() {
        out.push((greedy.clone(), true));
    }
    for st in beam {
        if out.len() >= max_results {
            break;
        }
        let finished = finalize_state(st, lang, spec);
        if !finished.is_empty() && !out.iter().any(|(w, _)| w == &finished) {
            out.push((finished, false));
        }
    }
    out
}

fn needs_virama(lang: &LanguageSpec, spec: &BrahmicSpec, next_cons: &str) -> bool {
    if lang.script == ScriptId::Gurmukhi {
        // Gurmukhi normally writes bare consonants without halant except subjoined r/h/v/y.
        let ch = next_cons.chars().next();
        return ch == Some(spec.ra) || ch == Some(spec.ha) || ch == Some(spec.va) || ch == Some(spec.ya);
    }
    true
}

fn greedy_only(lang: &LanguageSpec, spec: &BrahmicSpec, tokens: &[Token]) -> String {
    let mut text = String::new();
    let mut pending = false;
    for (ti, tok) in tokens.iter().enumerate() {
        let is_last = ti + 1 == tokens.len();
        match tok {
            Token::Consonant(alts) => {
                if let Some((cons, _)) = alts.first() {
                    let is_anusvara = cons == spec.anusvara;
                    if pending && !is_anusvara && needs_virama(lang, spec, cons) {
                        text.push(spec.virama);
                    }
                    text.push_str(cons);
                    pending = !is_anusvara;
                }
            }
            Token::Vowel(alts) => {
                if let Some((vk, _)) = alts.first() {
                    if pending {
                        if lang.script == ScriptId::Malayalam && is_last && *vk == VowelKey::U {
                            text.push(spec.virama);
                        } else if let Some(matra) = dependent_matra(spec, *vk) {
                            text.push(matra);
                        }
                    } else {
                        text.push(independent_vowel(spec, *vk));
                    }
                    pending = false;
                }
            }
            Token::Symbol(sym) => {
                text.push_str(sym);
                pending = false;
            }
            Token::Raw(ch) => {
                if pending && !lang.schwa_deletion {
                    text.push(spec.virama);
                }
                text.push(*ch);
                pending = false;
            }
        }
    }
    if pending && !lang.schwa_deletion {
        if lang.script == ScriptId::Malayalam {
            if let Some(last) = text.chars().last() {
                if let Some(chillu) = malayalam_chillu(&last.to_string()) {
                    text.pop();
                    text.push_str(chillu);
                    return text;
                }
            }
        }
        text.push(spec.virama);
    }
    text
}
