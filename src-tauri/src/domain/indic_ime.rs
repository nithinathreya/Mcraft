use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IndicCandidate {
    pub word: String,
    pub weight: i64,
    /// "dictionary" | "greedy" | "phonetic_variant"
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndicLanguageInfo {
    /// ISO-like language code ("hi", "kn", "ml", "ta", "te", "ur", ...)
    pub code: String,
    /// English name ("Kannada")
    pub name: String,
    /// Native script name ("ಕನ್ನಡ")
    pub native_name: String,
    /// Script family name ("Kannada", "Devanagari", "Perso-Arabic", ...)
    pub script: String,
    pub rtl: bool,
    pub learned_count: u64,
}
