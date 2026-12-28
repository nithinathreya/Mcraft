/**
 * Extracts a human-readable message from any thrown IPC/JS error, including Tauri's
 * serialized Rust `AppError` payload (`{ code: string, message: string }`).
 */
export function formatIpcError(err: unknown): string {
  if (err instanceof Error && err.message.trim()) return err.message;
  if (typeof err === "string" && err.trim()) return err;
  if (typeof err === "object" && err !== null) {
    const rec = err as Record<string, unknown>;
    if (typeof rec.message === "string" && rec.message.trim()) return rec.message;
    if (typeof rec.error === "string" && rec.error.trim()) return rec.error;
    try {
      const json = JSON.stringify(err);
      if (json && json !== "{}") return json;
    } catch {
      // fall through
    }
  }
  return "Unexpected error";
}

/**
 * Converts a raw Tauri IPC rejection object into a real `Error` instance while
 * preserving the optional Rust error `code`.
 */
export function toIpcError(err: unknown): Error & { code?: string } {
  if (err instanceof Error) return err;
  const wrapped = new Error(formatIpcError(err)) as Error & { code?: string };
  if (
    typeof err === "object" &&
    err !== null &&
    typeof (err as { code?: unknown }).code === "string"
  ) {
    wrapped.code = (err as { code: string }).code;
  }
  return wrapped;
}
