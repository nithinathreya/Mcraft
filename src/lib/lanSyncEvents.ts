//! Real-time School LAN SSE Sync Listener (Browser EventSource & Desktop Tauri event bridge).

import { clearAllQueryCache, invalidateCache } from "./queryCache";
import { useAppStore } from "@/store/appStore";
import type { LanSyncEvent } from "./types";

const SCOPE_CACHE_PREFIXES: Record<string, string[]> = {
  attendance: ["attendance", "dashboard_bootstrap"],
  classes: ["classes", "students", "teachers", "dashboard_bootstrap"],
  timetable: ["timetable", "rooms", "dashboard_bootstrap"],
  notices: ["calendar", "holidays", "dashboard_bootstrap"],
  tests: ["tests", "questions", "submissions"],
  notes: ["notes", "study_plans", "mind_maps", "slides"],
  collab: ["collab"],
  all: [""],
};

function handleIncomingLanEvent(evt: LanSyncEvent) {
  const store = useAppStore.getState();
  if (evt.type === "session_revoked") {
    clearAllQueryCache();
    store.disconnectLanClient(
      "Your School LAN session was ended by the administrator. Please sign in again."
    );
    return;
  }
  if (evt.type === "invalidate") {
    const prefixes = SCOPE_CACHE_PREFIXES[evt.scope] ?? [""];
    for (const p of prefixes) {
      invalidateCache(p);
    }
    store.bumpLanSyncRevision(evt.scope);
  }
}

export function startLanSyncListener(): () => void {
  const mode = useAppStore.getState().transportMode;

  if (mode === "lan_browser_client") {
    if (typeof EventSource === "undefined") return () => {};
    const es = new EventSource("/api/lan/events", { withCredentials: true });
    es.onmessage = (msg) => {
      try {
        const parsed = JSON.parse(msg.data) as LanSyncEvent;
        handleIncomingLanEvent(parsed);
      } catch {
        // Ignore heartbeat or malformed frame
      }
    };
    return () => {
      es.close();
    };
  }

  if (mode === "lan_desktop_client") {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<LanSyncEvent>("lan-sync-event", (event) => {
          handleIncomingLanEvent(event.payload);
        })
      )
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }

  return () => {};
}
