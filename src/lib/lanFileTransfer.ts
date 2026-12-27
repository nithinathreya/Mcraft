//! LAN-aware file upload and download helpers across all 3 transport modes:
//! - local_tauri: native path pass-through
//! - lan_desktop_client: local Rust reqwest upload/download (`lan_client_upload_file` / `lan_client_download_file`)
//! - lan_browser_client: same-origin fetch `/api/lan/upload` and `<a download>` `/api/lan/download/:ticket`

import { invoke } from "@tauri-apps/api/core";
import { useAppStore } from "@/store/appStore";
import type { LanDownloadTicket, LanUploadResult } from "./types";

function arrayBufferToBase64(buffer: ArrayBuffer): string {
  const bytes = new Uint8Array(buffer);
  let binary = "";
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
  }
  return btoa(binary);
}

/**
 * Uploads a local file path (desktop client) or browser File object (browser client)
 * to the School LAN Host and returns a safe `lan-upload:<uuid>` handle.
 */
export async function uploadFileForLan(source: File | string): Promise<LanUploadResult> {
  const mode = useAppStore.getState().transportMode;

  if (mode === "lan_desktop_client") {
    if (typeof source !== "string") {
      throw new Error("Desktop LAN upload expects a local file path.");
    }
    return invoke<LanUploadResult>("lan_client_upload_file", { localPath: source });
  }

  if (mode === "lan_browser_client") {
    if (typeof source === "string") {
      throw new Error("Browser LAN upload expects a File object from <input type='file'>.");
    }
    if (source.size > 25 * 1024 * 1024) {
      throw new Error("File exceeds the 25 MB School LAN upload limit.");
    }
    const base64 = arrayBufferToBase64(await source.arrayBuffer());
    const res = await fetch("/api/lan/upload", {
      method: "POST",
      credentials: "include",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        filename: source.name,
        content_base64: base64,
      }),
    });
    const body = (await res.json()) as {
      ok?: boolean;
      error?: string;
      file_ref?: string;
      filename?: string;
      size_bytes?: number;
    };
    if (!res.ok || !body.ok || !body.file_ref) {
      throw new Error(body.error || "Upload failed.");
    }
    return {
      file_ref: body.file_ref,
      filename: body.filename || source.name,
      size_bytes: body.size_bytes ?? source.size,
    };
  }

  // Local standalone mode returns the path directly
  if (typeof source === "string") {
    return {
      file_ref: source,
      filename: source.split(/[\\/]/).pop() || source,
      size_bytes: 0,
    };
  }
  throw new Error("Unsupported upload source in local mode.");
}

/**
 * Downloads a single-use, session-bound LAN export ticket returned by `/api/lan/rpc`.
 */
export async function downloadTicketForCurrentMode(
  ticket: LanDownloadTicket,
  savePath?: string
): Promise<void> {
  const mode = useAppStore.getState().transportMode;

  if (mode === "lan_desktop_client") {
    let dest = savePath;
    if (!dest) {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const chosen = await save({ defaultPath: ticket.filename });
      if (!chosen) return;
      dest = chosen;
    }
    await invoke<string>("lan_client_download_file", {
      ticket: ticket.download_ticket,
      savePath: dest,
    });
    return;
  }

  // Browser LAN client: trigger native download using the session cookie
  const link = document.createElement("a");
  link.href = `/api/lan/download/${encodeURIComponent(ticket.download_ticket)}`;
  link.download = ticket.filename;
  link.rel = "noopener";
  document.body.appendChild(link);
  link.click();
  document.body.removeChild(link);
}
