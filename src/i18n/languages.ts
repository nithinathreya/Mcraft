export interface IndianLanguageMeta {
  code: string;
  name: string;
  nativeName: string;
  script: string;
  rtl: boolean;
}

export const SUPPORTED_LANGUAGES: IndianLanguageMeta[] = [
  { code: "en", name: "English", nativeName: "English", script: "Latin", rtl: false },
  { code: "hi", name: "Hindi", nativeName: "हिन्दी", script: "Devanagari", rtl: false },
  { code: "kn", name: "Kannada", nativeName: "ಕನ್ನಡ", script: "Kannada", rtl: false },
  { code: "ta", name: "Tamil", nativeName: "தமிழ்", script: "Tamil", rtl: false },
  { code: "te", name: "Telugu", nativeName: "తెలుగు", script: "Telugu", rtl: false },
  { code: "ml", name: "Malayalam", nativeName: "മലയാളം", script: "Malayalam", rtl: false },
  { code: "mr", name: "Marathi", nativeName: "मराठी", script: "Devanagari", rtl: false },
  { code: "gu", name: "Gujarati", nativeName: "ગુજરાતી", script: "Gujarati", rtl: false },
  { code: "bn", name: "Bengali", nativeName: "বাংলা", script: "Bengali", rtl: false },
  { code: "pa", name: "Punjabi", nativeName: "ਪੰਜਾਬੀ", script: "Gurmukhi", rtl: false },
  { code: "or", name: "Odia", nativeName: "ଓଡ଼ିଆ", script: "Odia", rtl: false },
  { code: "as", name: "Assamese", nativeName: "অসমীয়া", script: "Bengali-Assamese", rtl: false },
  { code: "ur", name: "Urdu", nativeName: "اردو", script: "Perso-Arabic (Nastaliq)", rtl: true },
  { code: "ks", name: "Kashmiri", nativeName: "کٲشُر / कॉशुर", script: "Perso-Arabic", rtl: true },
  { code: "sd", name: "Sindhi", nativeName: "سنڌي / सिन्धी", script: "Perso-Arabic", rtl: true },
  { code: "sa", name: "Sanskrit", nativeName: "संस्कृतम्", script: "Devanagari", rtl: false },
  { code: "ne", name: "Nepali", nativeName: "नेपाली", script: "Devanagari", rtl: false },
  { code: "kok", name: "Konkani", nativeName: "कोंकणी", script: "Devanagari", rtl: false },
  { code: "mai", name: "Maithili", nativeName: "मैथिली", script: "Devanagari", rtl: false },
  { code: "mni", name: "Manipuri (Meitei)", nativeName: "ꯃꯩꯇꯩꯂꯣꯟ", script: "Meetei Mayek", rtl: false },
  { code: "brx", name: "Bodo", nativeName: "बड़ो", script: "Devanagari", rtl: false },
  { code: "doi", name: "Dogri", nativeName: "डोगरी", script: "Devanagari", rtl: false },
  { code: "sat", name: "Santali", nativeName: "ᱥᱟᱱᱛᱟᱲᱤ", script: "Ol Chiki", rtl: false },
];

export function isRtlLanguage(code: string): boolean {
  return SUPPORTED_LANGUAGES.find((l) => l.code === code)?.rtl ?? false;
}
