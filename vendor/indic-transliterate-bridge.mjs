import { IndicTransliterator } from "@cloudrumbles/indic-transliterate";

const [, , targetLang = "hi", ...words] = process.argv;
const input = words.join(" ").trim();

if (!input) {
  process.stdout.write("");
  process.exit(0);
}

const SUPPORTED = new Set([
  "as", "bn", "brx", "gom", "gu", "hi", "kn", "ks", "mai", "ml",
  "mni", "mr", "ne", "or", "pa", "sa", "sd", "si", "ta", "te", "ur",
]);

if (!SUPPORTED.has(targetLang)) {
  process.stdout.write(input);
  process.exit(0);
}

const transliterator = new IndicTransliterator();
const tokens = input.split(/(\s+)/);
const out = [];

for (const tok of tokens) {
  if (/^[A-Za-z]{2,}$/.test(tok)) {
    try {
      const candidates = await transliterator.transliterate(tok.toLowerCase(), targetLang, 1);
      out.push(candidates?.[0] || tok);
    } catch {
      out.push(tok);
    }
  } else {
    out.push(tok);
  }
}

process.stdout.write(out.join(""));
