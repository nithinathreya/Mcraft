import React, { useEffect, useState } from "react";
import { Cloud, FileCheck2, MessageSquare, StickyNote } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";
import { useAppStore } from "@/store/appStore";
import { StaffChatTab } from "./StaffChatTab";
import { StaffStickiesTab } from "./StaffStickiesTab";
import { ReviewQueueTab } from "./ReviewQueueTab";

export const StaffCollabView: React.FC = () => {
  const setActiveModule = useAppStore((s) => s.setActiveModule);
  const transportMode = useAppStore((s) => s.transportMode);
  const lanHostRunning = useAppStore((s) => Boolean(s.lanHost?.running));
  const isLanMode = transportMode !== "local_tauri" || lanHostRunning;
  const [tab, setTab] = useState<"chat" | "stickies" | "review">("chat");
  const [edgeConfigured, setEdgeConfigured] = useState(false);

  useEffect(() => {
    tauriApi
      .cfGetEdgeStatus()
      .then((st) => setEdgeConfigured(Boolean(st.configured && st.config)))
      .catch(() => setEdgeConfigured(false));
  }, []);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-bold tracking-tight text-[var(--text-primary)]">
            Staff Chat &amp; Stickies Board
          </h1>
          <p className="text-xs text-[var(--text-secondary)]">
            Real-time staff coordination synced over School LAN Wi-Fi and/or Cloudflare Edge (with offline SQLCipher cache).
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setActiveModule("settings")}
            className={`inline-flex h-8 items-center gap-1.5 rounded-full border px-2.5 text-[11px] font-medium ${
              edgeConfigured || isLanMode
                ? "border-[var(--status-success)]/30 bg-[var(--status-success-bg)] text-[var(--status-success)]"
                : "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
            }`}
          >
            <Cloud className="h-3.5 w-3.5" />
            {edgeConfigured && isLanMode
              ? "LAN + Edge Live"
              : edgeConfigured
              ? "Cloudflare Edge Live"
              : isLanMode
              ? "School LAN Live"
              : "Local Mode · Configure Edge"}
          </button>

          <div className="inline-flex rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-0.5 text-xs">
            <button
              type="button"
              onClick={() => setTab("chat")}
              className={`inline-flex h-7 items-center gap-1.5 rounded-[calc(var(--radius-sm)-2px)] px-3 font-medium ${
                tab === "chat"
                  ? "bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                  : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              <MessageSquare className="h-3.5 w-3.5" />
              Staff Chat
            </button>
            <button
              type="button"
              onClick={() => setTab("stickies")}
              className={`inline-flex h-7 items-center gap-1.5 rounded-[calc(var(--radius-sm)-2px)] px-3 font-medium ${
                tab === "stickies"
                  ? "bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                  : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              <StickyNote className="h-3.5 w-3.5" />
              Stickies Board
            </button>
            <button
              type="button"
              onClick={() => setTab("review")}
              className={`inline-flex h-7 items-center gap-1.5 rounded-[calc(var(--radius-sm)-2px)] px-3 font-medium ${
                tab === "review"
                  ? "bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                  : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              <FileCheck2 className="h-3.5 w-3.5" />
              Content Review
            </button>
          </div>
        </div>
      </div>

      {tab === "chat" ? (
        <StaffChatTab edgeConfigured={edgeConfigured} />
      ) : tab === "stickies" ? (
        <StaffStickiesTab />
      ) : (
        <ReviewQueueTab />
      )}
    </div>
  );
};
