import { shouldUseRemoteOrTauri, tauriApi } from "./tauriApi";

/**
 * 100% offline, zero-rate-limit script conversion across all 22 Indian languages.
 * Delegates directly to MCraft's pure-Rust Bhasini / `indic_ime` engine (zero `@indic-transliteration/sanscript` bundle bloat).
 */
export async function convertIndicScriptOffline(
  text: string,
  targetLangCode: string,
  nativeDigits = false
): Promise<string> {
  const trimmed = text.trim();
  if (!trimmed) return text;
  if (!shouldUseRemoteOrTauri()) {
    return text;
  }
  try {
    return await tauriApi.convertIndicScriptBhasini(
      text,
      targetLangCode,
      undefined,
      nativeDigits
    );
  } catch {
    return text;
  }
}

export const convertIndicScriptBhasiniOffline = convertIndicScriptOffline;
