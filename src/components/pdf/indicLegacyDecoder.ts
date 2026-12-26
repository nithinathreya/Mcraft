/**
 * Pure client-side legacy Indian font-encoding decoders for Clean Reading & Text Layout.
 * Converts non-Unicode PDF ToUnicode streams (Nudi/Baraha Kannada, Kruti Dev/DevLys Hindi)
 * into clean NFC Unicode text.
 */

export type LegacyIndicEncoding = "nudi" | "krutidev" | null;

const UNICODE_INDIC_RE = /[\u0600-\u06FF\u0900-\u0DFF]/;
const NUDI_LATIN1_MARKER_RE = /[À-ÿ£¥§¨©ª«®¯±²³µ¶¸¹º»¼½¾¿¢¤¦]/g;

export function detectLegacyIndicEncoding(
  fontHint: string,
  textSample: string,
  bookLanguageCode?: string
): LegacyIndicEncoding {
  if (!textSample || UNICODE_INDIC_RE.test(textSample)) {
    return null;
  }

  const hint = fontHint.toLowerCase();
  if (/nudi|parijatha|lipi|baraha|ka-tt|kaveri|tunga|anu/.test(hint)) {
    return "nudi";
  }
  if (/kruti|devlys|chanakya|walkman|shree.*dev|aps-dv/.test(hint)) {
    return "krutidev";
  }

  // Nudi/Baraha PDFs are full of Latin-1 supplement characters (À-ÿ, £, ¥, §, ¨, ±, µ, ß)
  const latin1Count = textSample.match(NUDI_LATIN1_MARKER_RE)?.length ?? 0;
  if (
    latin1Count >= 1 &&
    (bookLanguageCode === "kn" || latin1Count / Math.max(1, textSample.length) > 0.03)
  ) {
    return "nudi";
  }

  // Kruti Dev Hindi/Sanskrit/Marathi PDFs
  if (bookLanguageCode === "hi" || bookLanguageCode === "sa" || bookLanguageCode === "mr") {
    if (/\b(Hkkjr|d{kk|ikB|fgUnh|esa|gS|gSa|ds|dh|dk|ls|vkSj|iz'u)\b/.test(textSample)) {
      return "krutidev";
    }
  }

  return null;
}

// ============================================================================
// 1. Nudi 4.0 / 5.0 / Baraha (Karnataka KTBS / KSEAB Kannada) -> Unicode
// ============================================================================

const NUDI_COMBO_MAP: [string, string][] = [
  // Independent Vowels + Anusvara/Visarga
  ["C", "ಅ"], ["D", "ಆ"], ["E", "ಇ"], ["F", "ಈ"], ["G", "ಉ"], ["H", "ಊ"],
  ["I", "ಋ"], ["J", "ಎ"], ["K", "ಏ"], ["L", "ಐ"], ["M", "ಒ"], ["N", "ಓ"], ["O", "ಔ"],
  ["A", "ಂ"], ["B", "ಃ"],

  // KaGaPa KannadaNudiEditor edge-case overrides
  ["UÉÀ", "ಗೆ"], ["¸ÀÌø", "ಸ್ಕೃ"],
  ["AiÉÊ", "ಯೈ"], ["AiÀÄÈ", "ಯೃ"], ["AiÀÄø", "ಯೃ"],
  // Base Consonants (Nudi stem + À) & 'i'/'ii' forms
  ["PÀ", "ಕ"], ["PÁ", "ಕಾ"], ["Q", "ಕಿ"], ["QÃ", "ಕೀ"], ["PÀÄ", "ಕು"], ["PÀÆ", "ಕೂ"], ["PÀÈ", "ಕೃ"], ["PÉ", "ಕೆ"], ["PÉÃ", "ಕೇ"], ["PÉÊ", "ಕೈ"], ["PÉÆ", "ಕೊ"], ["PÉÆÃ", "ಕೋ"], ["PË", "ಕೌ"],
  ["SÀ", "ಖ"], ["SÁ", "ಖಾ"], ["T", "ಖಿ"], ["TÃ", "ಖೀ"], ["SÀÄ", "ಖು"], ["SÀÆ", "ಖೂ"], ["SÉ", "ಖೆ"], ["SÉÃ", "ಖೇ"], ["SÉÆ", "ಖೊ"], ["SÉÆÃ", "ಖೋ"],
  ["UÀ", "ಗ"], ["UÁ", "ಗಾ"], ["V", "ಗಿ"], ["VÃ", "ಗೀ"], ["UÀÄ", "ಗು"], ["UÀÆ", "ಗೂ"], ["UÀÈ", "ಗೃ"], ["UÉ", "ಗೆ"], ["UÉÃ", "ಗೇ"], ["UÉÆ", "ಗೊ"], ["UÉÆÃ", "ಗೋ"],
  ["WÀ", "ಘ"], ["WÁ", "ಘಾ"], ["X", "ಘಿ"], ["XÃ", "ಘೀ"], ["WÀÄ", "ಘು"], ["WÉ", "ಘೆ"], ["WÉÃ", "ಘೇ"],
  ["ZÀ", "ಚ"], ["ZÁ", "ಚಾ"], ["a", "ಚಿ"], ["aÃ", "ಚೀ"], ["ZÀÄ", "ಚು"], ["ZÀÆ", "ಚೂ"], ["ZÉ", "ಚೆ"], ["ZÉÃ", "ಚೇ"], ["ZÉÆ", "ಚೊ"], ["ZÉÆÃ", "ಚೋ"],
  ["bÀ", "ಛ"], ["bÁ", "ಛಾ"], ["c", "ಛಿ"], ["cÃ", "ಛೀ"],
  ["dÀ", "ಜ"], ["dÁ", "ಜಾ"], ["eÀ", "ಜ"], ["eÁ", "ಜಾ"], ["f", "ಜಿ"], ["fÃ", "ಜೀ"], ["dÄ", "ಜು"], ["eÀÄ", "ಜು"], ["eÉ", "ಜೆ"], ["eÉÃ", "ಜೇ"], ["eÉÆ", "ಜೊ"], ["eÉÆÃ", "ಜೋ"],
  ["hÀ", "ಝ"], ["hÁ", "ಝಾ"], ["i", "ಝಿ"],
  ["ZÀ", "ಚ"],
  ["lÀ", "ಟ"], ["lÁ", "ಟಾ"], ["mÀ", "ಟ"], ["mÁ", "ಟಾ"], ["n", "ಟಿ"], ["nÃ", "ಟೀ"], ["lÄ", "ಟು"], ["mÀÄ", "ಟು"], ["mÉ", "ಟೆ"], ["mÉÃ", "ಟೇ"],
  ["oÀ", "ಠ"], ["oÁ", "ಠಾ"], ["p", "ಠಿ"], ["pÃ", "ಠೀ"],
  ["qÀ", "ಡ"], ["qÁ", "ಡಾ"], ["r", "ಡಿ"], ["rÃ", "ಡೀ"], ["qÀÄ", "ಡು"], ["qÀÆ", "ಡೂ"], ["qÉ", "ಡೆ"], ["qÉÃ", "ಡೇ"], ["qÉÆ", "ಡೊ"], ["qÉÆÃ", "ಡೋ"],
  ["qsÀ", "ಢ"], ["qsÁ", "ಢಾ"], ["rü", "ಢಿ"],
  ["tÀ", "ಣ"], ["tÁ", "ಣಾ"], ["u", "ಣಿ"], ["uÃ", "ಣೀ"], ["tÄ", "ಣು"], ["tÉ", "ಣೆ"], ["tÉÃ", "ಣೇ"],
  ["vÀ", "ತ"], ["vÁ", "ತಾ"], ["w", "ತಿ"], ["wÃ", "ತೀ"], ["vÀÄ", "ತು"], ["vÀÆ", "ತೂ"], ["vÀÈ", "ತೃ"], ["vÉ", "ತೆ"], ["vÉÃ", "ತೇ"], ["vÉÆ", "ತೊ"], ["vÉÆÃ", "ತೋ"],
  ["xÀ", "ಥ"], ["xÁ", "ಥಾ"], ["y", "ಥಿ"], ["yÃ", "ಥೀ"], ["xÀÄ", "ಥು"], ["xÉ", "ಥೆ"],
  ["zÀ", "ದ"], ["zÁ", "ದಾ"], ["¢", "ದಿ"], ["¢Ã", "ದೀ"], ["zÀÄ", "ದು"], ["zÀÆ", "ದೂ"], ["zÀÈ", "ದೃ"], ["zÉ", "ದೆ"], ["zÉÃ", "ದೇ"], ["zÉÆ", "ದೊ"], ["zÉÆÃ", "ದೋ"],
  ["zsÀ", "ಧ"], ["zsÁ", "ಧಾ"], ["¢ü", "ಧಿ"], ["¢üÃ", "ಧೀ"], ["zsÀÄ", "ಧು"], ["zsÉ", "ಧೆ"], ["zsÉÃ", "ಧೇ"],
  ["£À", "ನ"], ["£Á", "ನಾ"], ["¤", "ನಿ"], ["¤Ã", "ನೀ"], ["£ÀÄ", "ನು"], ["£ÀÆ", "ನೂ"], ["£É", "ನೆ"], ["£ÉÃ", "ನೇ"], ["£ÉÆ", "ನೊ"], ["£ÉÆÃ", "ನೋ"],
  ["¥À", "ಪ"], ["¥Á", "ಪಾ"], ["¦", "ಪಿ"], ["¦Ã", "ಪೀ"], ["¥ÀÄ", "ಪು"], ["¥ÀÅ", "ಪು"], ["¥ÀÆ", "ಪೂ"], ["¥ÀÈ", "ಪೃ"], ["¥É", "ಪೆ"], ["¥ÉÃ", "ಪೇ"], ["¥ÉÆ", "ಪೊ"], ["¥ÉÆÃ", "ಪೋ"],
  ["¥sÀ", "ಫ"], ["¥sÁ", "ಫಾ"], ["¦ü", "ಫಿ"], ["¦üÃ", "ಫೀ"], ["¥sÀÄ", "ಫು"], ["¥sÉ", "ಫೆ"],
  ["¨À", "ಬ"], ["¨Á", "ಬಾ"], ["©", "ಬಿ"], ["©Ã", "ಬೀ"], ["¨ÀÄ", "ಬು"], ["¨ÀÆ", "ಬೂ"], ["¨É", "ಬೆ"], ["¨ÉÃ", "ಬೇ"], ["¨ÉÆ", "ಬೊ"], ["¨ÉÆÃ", "ಬೋ"],
  ["¨sÀ", "ಭ"], ["¨sÁ", "ಭಾ"], ["©ü", "ಭಿ"], ["©üÃ", "ಭೀ"], ["¨sÀÄ", "ಭು"], ["¨sÀÆ", "ಭೂ"], ["¨sÉ", "ಭೆ"], ["¨sÉÃ", "ಭೇ"], ["¨sÉÆ", "ಭೊ"], ["¨sÉÆÃ", "ಭೋ"],
  ["ªÀÄ", "ಮ"], ["ªÀiÁ", "ಮಾ"], ["«Ä", "ಮಿ"], ["«ÄÃ", "ಮೀ"], ["ªÀÄÄ", "ಮು"], ["ªÀÄÆ", "ಮೂ"], ["ªÉÄ", "ಮೆ"], ["ªÉÄÃ", "ಮೇ"], ["ªÉÆ", "ಮೊ"], ["ªÉÆÃ", "ಮೋ"],
  ["AiÀÄ", "ಯ"], ["AiÀ", "ಯ"], ["AiÀiÁ", "ಯಾ"], ["¬Ä", "ಯಿ"], ["¬ÄÃ", "ಯೀ"], ["AiÀÄÄ", "ಯು"], ["AiÀÄÆ", "ಯೂ"], ["AiÉÄ", "ಯೆ"], ["AiÉÄÃ", "ಯೇ"], ["AiÉÆ", "ಯೊ"], ["AiÉÆÃ", "ಯೋ"], ["AiÀiï", "ಯ್"],
  ["ªÀiï", "ಮ್"],
  ["gÀ", "ರ"], ["gÁ", "ರಾ"], ["j", "ರಿ"], ["jÃ", "ರೀ"], ["gÀÄ", "ರು"], ["gÀÆ", "ರೂ"], ["gÉ", "ರೆ"], ["gÉÃ", "ರೇ"], ["gÉÆ", "ರೊ"], ["gÉÆÃ", "ರೋ"],
  ["®", "ಲ"], ["¯Á", "ಲಾ"], ["°", "ಲಿ"], ["°Ã", "ಲೀ"], ["®Ä", "ಲು"], ["®Æ", "ಲೂ"], ["¯É", "ಲೆ"], ["¯ÉÃ", "ಲೇ"], ["¯ÉÆ", "ಲೊ"], ["¯ÉÆÃ", "ಲೋ"],
  ["ªÀ", "ವ"], ["ªÁ", "ವಾ"], ["«", "ವಿ"], ["«Ã", "ವೀ"], ["ªÀÅ", "ವು"], ["ªÀÇ", "ವೂ"], ["ªÉ", "ವೆ"], ["ªÉÃ", "ವೇ"], ["ªÉÇ", "ವೊ"], ["ªÉÇÃ", "ವೋ"],
  ["±À", "ಶ"], ["±Á", "ಶಾ"], ["²", "ಶಿ"], ["²Ã", "ಶೀ"], ["±ÀÄ", "ಶು"], ["±ÀÆ", "ಶೂ"], ["±É", "ಶೆ"], ["±ÉÃ", "ಶೇ"], ["±ÉÆ", "ಶೊ"], ["±ÉÆÃ", "ಶೋ"],
  ["µÀ", "ಷ"], ["µÁ", "ಷಾ"], ["¶", "ಷಿ"], ["¶Ã", "ಷೀ"], ["µÀÄ", "ಷು"], ["µÀÆ", "ಷೂ"], ["µÉ", "ಷೆ"], ["µÉÃ", "ಷೇ"], ["µÉÆ", "ಷೊ"], ["µÉÆÃ", "ಷೋ"],
  ["¸À", "ಸ"], ["¸Á", "ಸಾ"], ["¹", "ಸಿ"], ["¹Ã", "ಸೀ"], ["¸ÀÄ", "ಸು"], ["¸ÀÆ", "ಸೂ"], ["¸É", "ಸೆ"], ["¸ÉÃ", "ಸೇ"], ["¸ÉÆ", "ಸೊ"], ["¸ÉÆÃ", "ಸೋ"],
  ["ºÀ", "ಹ"], ["ºÁ", "ಹಾ"], ["»", "ಹಿ"], ["»Ã", "ಹೀ"], ["ºÀÄ", "ಹು"], ["ºÀÆ", "ಹೂ"], ["ºÉ", "ಹೆ"], ["ºÉÃ", "ಹೇ"], ["ºÉÆ", "ಹೊ"], ["ºÉÆÃ", "ಹೋ"],
  ["¼À", "ಳ"], ["¼Á", "ಳಾ"], ["½", "ಳಿ"], ["½Ã", "ಳೀ"], ["¼ÀÄ", "ಳು"], ["¼ÀÆ", "ಳೂ"], ["¼É", "ಳೆ"], ["¼ÉÃ", "ಳೇ"], ["¼ÉÆ", "ಳೊ"], ["¼ÉÆÃ", "ಳೋ"],
];

const NUDI_SINGLE_MAP: Record<string, string> = {
  // Vowel signs & Virama
  "À": "",
  "Á": "ಾ",
  "Â": "ಿ",
  "Ã": "ೀ",
  "Ä": "ು",
  "Å": "ು",
  "Æ": "ೂ",
  "Ç": "ೂ",
  "È": "ೃ",
  "ø": "ೃ",
  "ù": "ೄ",
  "É": "ೆ",
  "Ê": "ೈ",
  "Ë": "ೌ",
  "ï": "್",
  "s": "",
  "ü": "",
  "ö": "",
  "÷": "",
  "õ": "",
  // Consonants without À
  "P": "ಕ", "R": "ಖ", "S": "ಖ", "U": "ಗ", "W": "ಘ",
  "Z": "ಚ", "b": "ಛ", "d": "ಜ", "e": "ಜ", "h": "ಝ",
  "l": "ಟ", "m": "ಟ", "o": "ಠ", "q": "ಡ", "t": "ಣ",
  "v": "ತ", "x": "ಥ", "z": "ದ", "£": "ನ",
  "¥": "ಪ", "§": "ಬ", "¨": "ಬ", "ª": "ವ", "g": "ರ", "¯": "ಲ",
  "±": "ಶ", "µ": "ಷ", "μ": "ಷ", "¸": "ಸ", "º": "ಹ", "¼": "ಳ",
  // Ottaksharas (subscript conjuncts)
  "Ì": "್ಕ", "Í": "್ಖ", "Î": "್ಗ", "Ï": "್ಘ", "Ð": "್ಙ",
  "Ñ": "್ಚ", "Ò": "್ಛ", "Ó": "್ಜ", "Ô": "್ಝ", "Õ": "್ಞ",
  "Ö": "್ಟ", "×": "್ಠ", "Ø": "್ಡ", "Ù": "್ಢ", "Ú": "್ಣ",
  "Û": "್ತ", "Ü": "್ಥ", "Ý": "್ದ", "Þ": "್ಧ", "ß": "್ನ",
  "à": "್ಪ", "á": "್ಫ", "â": "್ಬ", "ã": "್ಭ", "ä": "್ಮ",
  "å": "್ಯ", "æ": "್ರ", "ç": "್ರ", "è": "್ಲ", "é": "್ವ",
  "ê": "್ಶ", "ë": "್ಷ", "ì": "್ಸ", "í": "್ಹ", "î": "್ಳ",
  "ð": "ರ್",
};

const SORTED_NUDI_COMBOS = [...NUDI_COMBO_MAP].sort((a, b) => b[0].length - a[0].length);

function hasNudiMarker(s: string): boolean {
  NUDI_LATIN1_MARKER_RE.lastIndex = 0;
  const hit = NUDI_LATIN1_MARKER_RE.test(s) || /[\u00A0-\u00FFμµ]/.test(s);
  NUDI_LATIN1_MARKER_RE.lastIndex = 0;
  return hit;
}

export function nudiToUnicode(input: string): string {
  // Never corrupt pure ASCII English text that has no Nudi markers
  if (!hasNudiMarker(input)) {
    return input;
  }

  // Decode per whitespace-separated token so English/ALL-CAPS words on the same line
  // (e.g. `@KTBS NOT TO BE REPUBLISHED`) are never mangled into Nudi `B` -> `ಃ`.
  if (/[ \t]/.test(input)) {
    return input
      .split(/([ \t\r\n]+)/)
      .map((part) => (hasNudiMarker(part) ? decodeNudiToken(part) : part))
      .join("");
  }

  return decodeNudiToken(input);
}

function decodeNudiToken(input: string): string {
  let out = input.replace(/[\u200B\uFEFF\u00AD]/g, "");
  for (const [src, dst] of SORTED_NUDI_COMBOS) {
    if (out.includes(src)) {
      out = out.split(src).join(dst);
    }
  }

  let mapped = "";
  for (const ch of out) {
    if (ch in NUDI_SINGLE_MAP) {
      mapped += NUDI_SINGLE_MAP[ch];
    } else {
      mapped += ch;
    }
  }

  // Reorder Nudi Arkavattu (ರ್ placed after consonant/matra in visual order) -> before base consonant
  mapped = mapped.replace(
    /([\u0C95-\u0CB9](?:\u0CCD[\u0C95-\u0CB9])*[\u0CBE-\u0CCC]?)ರ್/g,
    "ರ್$1"
  );
  // Move vowel sign that came before ottakshara(s) (e.g. ಸಾ್ಕ -> ಸ್ಕಾ, ಸ್ರ್ತೀ -> ಸ್ತ್ರೀ)
  mapped = mapped.replace(/([\u0CBE-\u0CCC])((?:\u0CCD[\u0C95-\u0CB9])+)/g, "$2$1");
  // Combine split Nudi Kannada vowel signs (ೆ + ೀ -> ೇ, ೆ + ೂ/ು -> ೊ, ೊ + ೀ -> ೋ, ಿ + ೀ -> ೀ)
  mapped = mapped
    .replace(/\u0CC6\u0CC0/g, "\u0CC7")
    .replace(/\u0CC6[\u0CC1\u0CC2]/g, "\u0CCA")
    .replace(/\u0CCA\u0CC0/g, "\u0CCB")
    .replace(/\u0CC6\u0CC8/g, "\u0CC8")
    .replace(/\u0CBF\u0CC0/g, "\u0CC0");

  return mapped.normalize("NFC");
}

// ============================================================================
// 2. Kruti Dev 010 / DevLys (NCERT Hindi/Sanskrit) -> Unicode Devanagari
// ============================================================================

const KRUTI_MAP: [string, string][] = [
  ["{k", "क्ष"], ["=", "त्र"], ["K", "ज्ञ"], ["J", "श्र"],
  ["Hkk", "भा"], ["Hk", "भ"], ["vk", "आ"], ["v", "अ"],
  ["bZ", "ई"], ["b", "इ"], ["mQ", "ऊ"], ["m", "उ"],
  ["Å", "ऊ"], ["_", "ऋ"], [",s", "ऐ"], [",", "ए"],
  ["vks", "ओ"], ["vkS", "औ"],
  ["d", "क"], ["[k", "ख"], ["x", "ग"], ["?k", "घ"], ["³", "ङ"],
  ["p", "च"], ["N", "छ"], ["t", "ज"], ["÷", "झ"], ["¥", "ञ"],
  ["V", "ट"], ["B", "ठ"], ["M", "ड"], ["<", "ढ"], [".k", "ण"],
  ["r", "त"], ["Fk", "थ"], ["n", "द"], ["/k", "ध"], ["u", "न"],
  ["i", "प"], ["Q", "फ"], ["c", "ब"], ["H", "भ"], ["e", "म"],
  [";", "य"], ["j", "र"], ["y", "ल"], ["o", "व"],
  ["'k", "श"], ["\"k", "ष"], ["l", "स"], ["g", "ह"],
  ["k", "ा"], ["h", "ी"], ["q", "ु"], ["w", "ू"],
  ["`", "ृ"], ["s", "े"], ["S", "ै"], ["ks", "ो"], ["kS", "ौ"],
  ["a", "ं"], ["¡", "ँ"], ["%", "ः"], ["~", "्"],
  ["A", "।"], ["\\", "?"],
];

const SORTED_KRUTI = [...KRUTI_MAP].sort((a, b) => b[0].length - a[0].length);

export function krutiDevToUnicode(input: string): string {
  let out = input;
  for (const [src, dst] of SORTED_KRUTI) {
    if (out.includes(src)) {
      out = out.split(src).join(dst);
    }
  }
  out = out.replace(/f([\u0915-\u0939](?:\u094D[\u0915-\u0939])*)/g, "$1ि");
  out = out.replace(/([\u0915-\u0939][\u093E-\u094C]?)Z/g, "र्$1");
  return out.normalize("NFC");
}

export function decodeLegacyIndicText(
  text: string,
  encoding: LegacyIndicEncoding
): string {
  if (!text) return text;
  let decoded = text;
  if (encoding === "nudi") decoded = nudiToUnicode(text);
  else if (encoding === "krutidev") decoded = krutiDevToUnicode(text);
  return repairDisjointedIndicAndLatinText(decoded);
}

/**
 * Second-pass "re-read and repair" for Clean Reading, Text Layout, and OCR Grading:
 * - Strips zero-width / soft-hyphen artifacts
 * - Collapses spaces before Indic combining marks, matras, viramas, anusvara, visarga
 * - Rejoins broken virama/halant conjuncts (e.g. "ಸ್ ವತಂತ್ರ" -> "ಸ್ವತಂತ್ರ", "प्र ति" -> "प्रति")
 * - Rejoins orphaned Kannada arkavattu / Devanagari repha ("ರ್ ಕ" -> "ರ್ಕ", "र् क" -> "र्क")
 * - Rejoins split visual pre-base matras ("ि क" -> "कि", "ெ க" -> "கெ")
 * - Rejoins line-break hyphenated words ("edu- cation" -> "education")
 */
const KANNADA_CHAR_RE = /[\u0C80-\u0CFF]/;
const LEAKED_NUDI_SYMBOL_MAP: Record<string, string> = {
  μ: "ಷ",
  µ: "ಷ",
  "¶": "ಷಿ",
  "±": "ಶ",
  "¸": "ಸ",
  º: "ಹ",
  "¼": "ಳ",
  "£": "ನ",
  "¥": "ಪ",
  "§": "ಬ",
  "¨": "ಬ",
  ª: "ವ",
  "¯": "ಲ",
};

/**
 * Repairs hybrid Unicode+Nudi/Symbol leaks inside Kannada words (e.g. `ಭಾμಾವಿಜ್ಞಾನ` -> `ಭಾಷಾವಿಜ್ಞಾನ`)
 * and spaced leaks (`ಭಾ μ ಾವಿಜ್ಞಾನ` -> `ಭಾಷಾವಿಜ್ಞಾನ`), while leaving math (`10 μm`, `a ± b`) untouched.
 */
export function repairHybridKannadaLeaks(input: string): string {
  if (!input || !KANNADA_CHAR_RE.test(input)) return input;
  // Remove phantom Latin-1 ottakshara leaks inside Kannada conjunct chains (e.g. `ವೈಶಿಷ್ಟö್ಯಗಳನ್ನು` -> `ವೈಶಿಷ್ಟ್ಯಗಳನ್ನು`)
  let text = input.replace(
    /([\u0C95-\u0CB9\u0CDE]\u0CCD[\u0C95-\u0CB9\u0CDE])\s*[\u00F6\u00F7\u00F5\u00EF\u00FC]\s*(\u0CCD[\u0C95-\u0CB9\u0CDE])/g,
    "$1$2"
  );
  // Collapse PDF duplicate adjacent identical Kannada vowel matras (e.g. `ಜೂೂಲುು ಬೆಕ್ಕಿಿ ನ` -> `ಜೂಲು ಬೆಕ್ಕಿನ`)
  text = text.replace(/([\u0CBE-\u0CCC])\1+/g, "$1");
  text = text.replace(
    /([\u0C80-\u0CFF])\s+([μµ¶±¸º¼£¥§¨ª¯])\s+([\u0C80-\u0CFF])/g,
    (_, a: string, sym: string, b: string) => `${a}${LEAKED_NUDI_SYMBOL_MAP[sym] ?? sym}${b}`
  );
  const chars = Array.from(text);
  let changed = text !== input;
  for (let i = 0; i < chars.length; i++) {
    const rep = LEAKED_NUDI_SYMBOL_MAP[chars[i]];
    if (!rep) continue;
    const prevKn = i > 0 && KANNADA_CHAR_RE.test(chars[i - 1]);
    const nextKn = i + 1 < chars.length && KANNADA_CHAR_RE.test(chars[i + 1]);
    if (prevKn || nextKn) {
      chars[i] = rep;
      changed = true;
    }
  }
  return changed ? chars.join("") : text;
}

export function repairDisjointedIndicAndLatinText(input: string): string {
  if (!input) return input;
  input = repairHybridKannadaLeaks(input);

  let s = input
    .replace(/[\u200B\uFEFF\u00AD]/g, "")
    .replace(/\u00A0/g, " ");

  // 1. Rejoin line-break hyphenated splits (ASCII & Indic)
  s = s.replace(
    /([A-Za-z\u0900-\u0D7F])-\s+([A-Za-z\u0900-\u0D7F])/g,
    "$1$2"
  );

  // 2. Collapse spaces BEFORE any Indic dependent vowel sign, virama, anusvara, visarga, nukta, or length mark
  s = s.replace(
    /\s+([\u0900-\u0903\u093A-\u094F\u0951-\u0957\u0962-\u0963\u0981-\u0983\u09BC\u09BE-\u09CD\u09D7\u0A01-\u0A03\u0A3C\u0A3E-\u0A4D\u0A70-\u0A71\u0A81-\u0A83\u0ABC\u0ABE-\u0ACD\u0B01-\u0B03\u0B3C\u0B3E-\u0B4D\u0B56-\u0B57\u0B82-\u0B83\u0BBE-\u0BCD\u0BD7\u0C00-\u0C03\u0C3E-\u0C4D\u0C55-\u0C56\u0C81-\u0C83\u0CBC\u0CBE-\u0CCD\u0CD5-\u0CD6\u0D01-\u0D03\u0D3E-\u0D4D\u0D57])/g,
    "$1"
  );

  // 3. Collapse spaces AFTER virama/halant when followed by an Indic consonant (broken conjuncts)
  s = s.replace(
    /([\u094D\u09CD\u0A4D\u0ACD\u0B4D\u0BCD\u0C4D\u0CCD\u0D4D])\s+([\u0915-\u0939\u0958-\u095F\u0995-\u09B9\u09DC-\u09DF\u0A15-\u0A39\u0A59-\u0A5E\u0A95-\u0AB9\u0B15-\u0B39\u0B5C-\u0B5D\u0B95-\u0BB9\u0C15-\u0C39\u0C95-\u0CB9\u0CDE\u0D15-\u0D39])/g,
    "$1$2"
  );

  // 4. Rejoin orphaned Kannada arkavattu ("ರ್ ಕ" -> "ರ್ಕ") and Devanagari repha ("र् क" -> "र्क")
  s = s
    .replace(/(^|\s)ರ್\s+([\u0C95-\u0CB9\u0CDE])/g, "$1ರ್$2")
    .replace(/(^|\s)र्\s+([\u0915-\u0939])/g, "$1र्$2");

  // 5. Rejoin & reorder split visual pre-base matras (Devanagari ि, Bengali ি, Gurmukhi ਿ, Gujarati િ, Tamil ெ/ே/ை, Malayalam െ/േ/ൈ, Odia െ)
  s = s
    .replace(/\u093F\s*([\u0915-\u0939](?:\u094D[\u0915-\u0939])*)/g, "$1\u093F")
    .replace(/\u09BF\s*([\u0995-\u09B9](?:\u09CD[\u0995-\u09B9])*)/g, "$1\u09BF")
    .replace(/\u0A3F\s*([\u0A15-\u0A39](?:\u0A4D[\u0A15-\u0A39])*)/g, "$1\u0A3F")
    .replace(/\u0ABF\s*([\u0A95-\u0AB9](?:\u0ACD[\u0A95-\u0AB9])*)/g, "$1\u0ABF")
    .replace(/([\u0BC6\u0BC7\u0BC8])\s+([\u0B95-\u0BB9])/g, "$2$1")
    .replace(/([\u0D46\u0D47\u0D48])\s+([\u0D15-\u0D39])/g, "$2$1")
    .replace(/\u0B47\s+([\u0B15-\u0B39])/g, "$1\u0B47");

  // 6. Collapse accidental multi-spaces inside lines while preserving newlines
  s = s.replace(/[ \t]{2,}/g, " ");

  return s.normalize("NFC");
}
