import { shouldUseRemoteOrTauri, tauriApi } from "./tauriApi";

export const SARVAM_API_KEY_SETTING = "sarvam_api_key";

const SARVAM_LANG_MAP: Record<string, string> = {
  en: "en-IN",
  hi: "hi-IN",
  kn: "kn-IN",
  ta: "ta-IN",
  te: "te-IN",
  mr: "mr-IN",
  bn: "bn-IN",
  gu: "gu-IN",
  ml: "ml-IN",
  pa: "pa-IN",
  or: "od-IN",
  as: "as-IN",
  ur: "ur-IN",
  sa: "sa-IN",
  ks: "ks-IN",
  sd: "sd-IN",
};

export function toSarvamLanguageCode(shortCode: string): string {
  return SARVAM_LANG_MAP[shortCode] ?? "hi-IN";
}

/**
 * Pure-Rust Sarvam AI translation bridge.
 * In Tauri desktop runtime, `sarvam_api_key` is read directly from SQLCipher inside Rust.
 */
export async function translateTextWithSarvam(
  text: string,
  targetLangShortCode: string,
  apiSubscriptionKey?: string
): Promise<string> {
  const trimmed = text.trim();
  if (!trimmed) return text;
  if (!shouldUseRemoteOrTauri()) {
    throw new Error("Sarvam AI translation requires a connected MCraft backend.");
  }

  const target = toSarvamLanguageCode(targetLangShortCode);
  const response = await tauriApi.translateTextSarvam({
    input: trimmed,
    source_language_code: "auto",
    target_language_code: target,
    api_key_override: apiSubscriptionKey?.trim() || null,
  });

  return response.translated_text || text;
}
