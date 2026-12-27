import { shouldUseRemoteOrTauri, tauriApi } from "@/lib/tauriApi";
import type { IndicCandidate } from "@/lib/types";

export interface NoteThemeOption {
  id: string;
  label: string;
}

export const NOTE_THEMES: NoteThemeOption[] = [
  { id: "Craft", label: "MCraft Classic" },
  { id: "Studio", label: "Studio" },
  { id: "Gallery", label: "Gallery" },
  { id: "Atelier", label: "Atelier" },
  { id: "Darkroom", label: "Darkroom" },
  { id: "Sketchbook", label: "Sketchbook" },
];

export const INDIC_NATIVE_LANGUAGES = [
  { id: "en", label: "English (Off)", native: "EN", rtl: false },
  { id: "hi", label: "Hindi", native: "हिन्दी", rtl: false },
  { id: "kn", label: "Kannada", native: "ಕನ್ನಡ", rtl: false },
  { id: "ml", label: "Malayalam", native: "മലയാളം", rtl: false },
  { id: "ta", label: "Tamil", native: "தமிழ்", rtl: false },
  { id: "te", label: "Telugu", native: "తెలుగు", rtl: false },
  { id: "mr", label: "Marathi", native: "मराठी", rtl: false },
  { id: "bn", label: "Bengali", native: "বাংলা", rtl: false },
  { id: "as", label: "Assamese", native: "অসমীয়া", rtl: false },
  { id: "gu", label: "Gujarati", native: "ગુજરાતી", rtl: false },
  { id: "pa", label: "Punjabi", native: "ਪੰਜਾਬੀ", rtl: false },
  { id: "or", label: "Odia", native: "ଓଡ଼ିଆ", rtl: false },
  { id: "sa", label: "Sanskrit", native: "संस्कृतम्", rtl: false },
  { id: "ne", label: "Nepali", native: "नेपाली", rtl: false },
  { id: "ur", label: "Urdu (RTL)", native: "اردو", rtl: true },
  { id: "kok", label: "Konkani", native: "कोंकणी", rtl: false },
  { id: "mai", label: "Maithili", native: "मैथिली", rtl: false },
  { id: "doi", label: "Dogri", native: "डोगरी", rtl: false },
  { id: "brx", label: "Bodo", native: "बड़ो", rtl: false },
  { id: "ks", label: "Kashmiri (RTL)", native: "کٲشُر", rtl: true },
  { id: "sd", label: "Sindhi (RTL)", native: "سنڌي", rtl: true },
  { id: "sat", label: "Santali", native: "ᱥᱟᱱᱛᱟᱲᱤ", rtl: false },
  { id: "mni", label: "Manipuri", native: "ꯃꯩꯇꯩꯂꯣꯟ", rtl: false },
];

export const NOTE_EXPORT_FORMATS = [
  { id: "docx", label: "Word Document (.docx)", ext: "docx", note: "Primary lossless editable format (supports optional password)" },
  { id: "pdf", label: "PDF Document (.pdf)", ext: "pdf", note: "Clean selectable-text PDF with optional Print Markup" },
  { id: "png", label: "Page Image (.png)", ext: "png", note: "High-DPI raster render of page 1" },
  { id: "md", label: "Markdown (.md)", ext: "md", note: "CommonMark + GFM tables (great for Slide Show)" },
  { id: "tex", label: "LaTeX (.tex)", ext: "tex", note: "Academic LaTeX source with equations" },
  { id: "odt", label: "OpenDocument (.odt)", ext: "odt", note: "LibreOffice Writer compatible" },
  { id: "rtf", label: "Rich Text (.rtf)", ext: "rtf", note: "Universal rich text document" },
  { id: "html", label: "HTML (.html)", ext: "html", note: "Web-ready HTML with tables & MathML" },
  { id: "txt", label: "Plain Text (.txt)", ext: "txt", note: "UTF-8 plain text" },
  { id: "json", label: "Structured JSON (.json)", ext: "json", note: "Lossless document model for automation" },
  { id: "xml", label: "Word Flat OPC XML (.xml)", ext: "xml", note: "Single-file XML Word format" },
];

export function formatNoteError(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "string") return err;
  if (typeof err === "object" && err !== null && "message" in err) {
    return String((err as { message: unknown }).message);
  }
  return String(err);
}

export function isRtlLanguage(code: string): boolean {
  return ["ur", "ks", "sd", "ar"].includes(code.toLowerCase());
}

/**
 * Optional permissive fallback transliteration via @indic-transliteration/sanscript
 * used only when running outside Tauri or if native Rust returns no match.
 */
export async function fallbackTransliterate(
  input: string,
  langCode: string
): Promise<IndicCandidate[]> {
  if (!input.trim()) return [];
  const schemeMap: Record<string, string> = {
    hi: "devanagari",
    mr: "devanagari",
    sa: "devanagari",
    ne: "devanagari",
    kok: "devanagari",
    mai: "devanagari",
    doi: "devanagari",
    brx: "devanagari",
    kn: "kannada",
    ml: "malayalam",
    ta: "tamil",
    te: "telugu",
    bn: "bengali",
    as: "bengali",
    gu: "gujarati",
    pa: "gurmukhi",
    or: "oriya",
  };
  const target = schemeMap[langCode];
  if (!target) return [];
  if (!shouldUseRemoteOrTauri()) return [];
  try {
    const out = await tauriApi.convertIndicScriptBhasini(input, langCode, undefined, false);
    return out ? [{ word: out, weight: 10, source: "greedy" }] : [];
  } catch {
    return [];
  }
}
