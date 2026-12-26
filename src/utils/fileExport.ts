import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";

function triggerBrowserBlobDownload(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.style.display = "none";
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/**
 * Reliably saves binary bytes (PDF, PNG, etc.) in both Tauri desktop (native Save dialog + Rust write)
 * and standard browsers (Blob download). Returns the saved path/filename, or null if cancelled.
 */
export async function saveBinaryExport(
  bytes: Uint8Array,
  defaultFilename: string,
  filterName: string,
  extension: string,
  mimeType: string
): Promise<string | null> {
  if (isTauriRuntime()) {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const dest = await save({
      defaultPath: defaultFilename,
      filters: [{ name: filterName, extensions: [extension] }],
    });
    if (!dest) return null;
    await tauriApi.writeBinaryExport(dest, Array.from(bytes));
    return dest;
  }
  const copy = new Uint8Array(bytes.byteLength);
  copy.set(bytes);
  triggerBrowserBlobDownload(new Blob([copy], { type: mimeType }), defaultFilename);
  return defaultFilename;
}

/**
 * Reliably saves UTF-8 text files (.ics, .csv, .md, .json) in both Tauri desktop and browsers.
 * Returns the saved path/filename, or null if cancelled.
 */
export async function saveTextExport(
  content: string,
  defaultFilename: string,
  filterName: string,
  extension: string,
  mimeType = "text/plain;charset=utf-8"
): Promise<string | null> {
  const bytes = new TextEncoder().encode(content);
  return saveBinaryExport(bytes, defaultFilename, filterName, extension, mimeType);
}
