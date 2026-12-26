use super::akshara::{is_indic_independent_vowel, is_indic_virama, IndicScript};

/// Valid monosyllabic standalone function words per script that must NOT be penalized as orphans.
pub fn is_valid_monosyllable(word: &str, script: IndicScript) -> bool {
    let list: &[&str] = match script {
        IndicScript::Devanagari => &[
            "न", "नः", "वे", "ये", "वह", "यह", "तो", "ही", "भी", "में", "से", "को", "पर",
            "का", "की", "के", "है", "हैं", "था", "थी", "थे", "हो", "हूँ", "या", "व", "कि",
            "जो", "सो", "जा", "आ", "दे", "ले", "दो", "सौ", "नौ", "छः", "छह", "एक", "मैं",
            "तू", "हम", "सब", "कब", "जब", "तब", "अब", "क्यों", "श्री", "डॉ", "प्रो",
        ],
        IndicScript::Kannada => &[
            "ಆ", "ಈ", "ಓ", "ಉ", "ಏ", "ನಾ", "ನೀ", "ತಾ", "ಬಾ", "ಪೋ", "ಹೂ", "ಮೈ", "ಕೈ",
            "ಬೈ", "ಶ್ರೀ", "ಡಾ",
        ],
        IndicScript::Tamil => &[
            "ஆ", "இ", "உ", "எ", "ஏ", "ஐ", "ஒ", "ஓ", "தீ", "பூ", "கை", "தை", "வா", "போ",
            "நீ", "நா", "மா", "கோ", "வே", "மை", "வை", "செய்", "ஸ்ரீ",
        ],
        IndicScript::Telugu => &[
            "ఆ", "ఈ", "ఓ", "ఏ", "నా", "నీ", "మీ", "మా", "రా", "పో", "శ్రీ", "డా",
        ],
        IndicScript::Malayalam => &["ആ", "ഈ", "ഓ", "നീ", "തീ", "പൂ", "കൈ", "ശ്രീ", "ഡോ"],
        IndicScript::Bengali => &[
            "এ", "ও", "বা", "না", "যে", "সে", "তো", "কী", "কি", "যা", "তা", "মা", "পা",
            "গা", "চা", "কে", "হে", "নৈ", "শ্রী", "ড",
        ],
        IndicScript::Gujarati => &[
            "આ", "એ", "તે", "જે", "કે", "ને", "તો", "જ", "ન", "ના", "માં", "થી", "નો",
            "ની", "નું", "છે", "છો", "છું", "બે", "છ", "નવ", "સૌ", "શ્રી",
        ],
        IndicScript::Gurmukhi => &[
            "ਆ", "ਏ", "ਓ", "ਤੇ", "ਜੇ", "ਕੇ", "ਨੇ", "ਤੋਂ", "ਨੂੰ", "ਦਾ", "ਦੀ", "ਦੇ", "ਹੈ",
            "ਹਨ", "ਸੀ", "ਹੋ", "ਨਾ", "ਨ", "ਵੀ", "ਹੀ", "ਦੋ", "ਛੇ", "ਨੌਂ", "ਸੌ", "ਸ਼੍ਰੀ",
        ],
        IndicScript::Odia => &[
            "ଏ", "ଓ", "ବା", "ନା", "ଯେ", "ସେ", "ତ", "କି", "କୀ", "ଯା", "ତା", "ମା", "ପା",
            "କେ", "ରେ", "ରୁ", "କୁ", "ର", "ଶ୍ରୀ",
        ],
        IndicScript::PersoArabic => &[
            "و", "یا", "نہ", "بہ", "در", "پر", "سے", "کو", "کا", "کی", "کے", "میں", "ہے",
            "ہیں", "تھا", "تھی", "تھے", "ہو", "تو", "جو", "سو", "یہ", "وہ", "بھی", "ہی",
            "دو", "چھ", "نو",
        ],
        _ => &[],
    };
    list.contains(&word)
}

/// Bound agglutinative suffixes / vibhakti markers that frequently detach in PDF text extraction.
pub fn is_bound_suffix(token: &str, script: IndicScript) -> bool {
    let list: &[&str] = match script {
        IndicScript::Kannada => &[
            "ಗಳು", "ಗಳನ್ನು", "ಗಳಿಗೆ", "ಗಳಿಂದ", "ಗಳ", "ಅಲ್ಲಿ", "ಯಲ್ಲಿ", "ವಲ್ಲಿ", "ನಲ್ಲಿ",
            "ಇಂದ", "ಯಿಂದ", "ದಿಂದ", "ಗೆ", "ಕ್ಕೆ", "ಇಗೆ", "ನ್ನು", "ಅನ್ನು", "ದ", "ಯ", "ವ",
            "ಗಳೇ", "ಗಳೂ", "ಆಗಿ", "ವಾಗಿ", "ತ್ತದೆ", "ತ್ತವೆ", "ದ್ದಾರೆ", "ದ್ದು",
        ],
        IndicScript::Tamil => &[
            "கள்", "களை", "களுக்கு", "களால்", "களில்", "இல்", "க்கு", "உக்கு", "ஐ", "ஆல்",
            "உடன்", "ஓடு", "இன்", "இருந்து", "பட்ட", "பட்டு", "கிறது", "கின்றன", "ஆன",
        ],
        IndicScript::Telugu => &[
            "లు", "లను", "లకు", "లలో", "లో", "కు", "కి", "ని", "ను", "తో", "యొక్క",
            "నుండి", "నుంచి", "గా", "స్తుంది", "స్తున్నాయి",
        ],
        IndicScript::Malayalam => &[
            "കൾ", "കളെ", "കൾക്ക്", "കളിൽ", "ഇൽ", "ക്ക്", "ഉക്ക്", "നെ", "നോട്", "ഓടെ",
            "ഉടെ", "നിന്ന്", "ആയി", "ക്കുന്നു",
        ],
        IndicScript::Devanagari => &[
            "ता", "त्व", "पन", "वाला", "वाली", "वाले", "कर", "ते", "ती", "या", "ये", "यी",
            "ओं", "एं", "याँ", "ने", "ची", "चा", "चे", "ला", "च्या", "मध्ये", "तून",
        ],
        IndicScript::Bengali => &[
            "রা", "এরা", "গুলো", "গুলি", "দের", "কে", "তে", "য়", "র", "এর", "থেকে", "দিয়ে",
        ],
        IndicScript::Gujarati => &["ઓ", "માં", "થી", "ને", "નો", "ની", "નું", "ના", "એ", "પણું"],
        IndicScript::Gurmukhi => &["ਆਂ", "ਨੂੰ", "ਤੋਂ", "ਵਿੱਚ", "ਦਾ", "ਦੀ", "ਦੇ", "ਨਾਲ"],
        IndicScript::Odia => &["ମାନେ", "ମାନଙ୍କୁ", "ରେ", "ରୁ", "କୁ", "ର", "ଠାରୁ"],
        _ => &[],
    };
    list.contains(&token)
}

/// Checks basic Indic phonotactic validity across a join boundary.
/// Returns `false` if merging would create an impossible sequence (e.g. virama + independent vowel).
pub fn is_valid_join_boundary(left: &str, right: &str) -> bool {
    if let (Some(lc), Some(rc)) = (left.chars().last(), right.chars().next()) {
        if is_indic_virama(lc) && is_indic_independent_vowel(rc) {
            return false;
        }
        if lc.is_ascii_punctuation() || rc.is_ascii_punctuation() {
            return false;
        }
    }
    true
}
