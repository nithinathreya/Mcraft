import React, { useCallback, useEffect, useState } from "react";
import { CheckCircle2, Download, FileText, Loader2, Presentation, RefreshCw } from "lucide-react";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type { CompanionEnginesStatus } from "@/lib/types";

interface CompanionEnginesCardProps {
  compact?: boolean;
}

export const CompanionEnginesCard: React.FC<CompanionEnginesCardProps> = ({
  compact = false,
}) => {
  const [status, setStatus] = useState<CompanionEnginesStatus | null>(null);
  const [busyEngine, setBusyEngine] = useState<null | "deckcraft" | "wordcraft" | "both">(null);
  const [progress, setProgress] = useState<{ message: string; percent: number } | null>(null);
  const [error, setError] = useState<string | null>(null);

  const isDesktop = isTauriRuntime();

  const refresh = useCallback(async () => {
    if (!isDesktop) return;
    try {
      const s = await tauriApi.getCompanionEnginesStatus();
      setStatus(s);
    } catch {
      // ignore initial status fetch error
    }
  }, [isDesktop]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  useEffect(() => {
    if (!isDesktop) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<{ engine: string; stage: string; message: string; percent: number }>(
          "companion-engine:progress",
          (ev) => {
            setProgress({
              message: ev.payload.message,
              percent: ev.payload.percent,
            });
          }
        )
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
  }, [isDesktop]);

  if (!isDesktop) return null;

  const installOne = async (engine: "deckcraft" | "wordcraft") => {
    setError(null);
    setBusyEngine(engine);
    setProgress({ message: `Preparing ${engine === "deckcraft" ? "DeckCraft" : "WordCraft"} download…`, percent: 5 });
    try {
      const next = await tauriApi.installCompanionEngine(engine);
      setStatus(next);
      setProgress(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setProgress(null);
    } finally {
      setBusyEngine(null);
    }
  };

  const installBoth = async () => {
    setError(null);
    setBusyEngine("both");
    try {
      let latest = status;
      if (!latest?.deckcraft.installed) {
        setProgress({ message: "Preparing DeckCraft CLI download…", percent: 5 });
        latest = await tauriApi.installCompanionEngine("deckcraft");
        setStatus(latest);
      }
      if (!latest?.wordcraft.installed) {
        setProgress({ message: "Preparing WordCraft CLI download…", percent: 5 });
        latest = await tauriApi.installCompanionEngine("wordcraft");
        setStatus(latest);
      }
      setProgress(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setProgress(null);
    } finally {
      setBusyEngine(null);
    }
  };

  const bothInstalled = Boolean(status?.deckcraft.installed && status?.wordcraft.installed);

  const items: Array<{
    id: "deckcraft" | "wordcraft";
    label: string;
    desc: string;
    repo: string;
    installed: boolean;
    icon: React.ComponentType<{ className?: string }>;
  }> = [
    {
      id: "deckcraft",
      label: "DeckCraft CLI",
      desc: "PPTX/PDF/GIF slide export & import",
      repo: "storytold/deckcraft",
      installed: Boolean(status?.deckcraft.installed),
      icon: Presentation,
    },
    {
      id: "wordcraft",
      label: "WordCraft CLI",
      desc: "Prepare Notes DOCX editing & export",
      repo: "storytold/wordcraft",
      installed: Boolean(status?.wordcraft.installed),
      icon: FileText,
    },
  ];

  return (
    <div
      className={`rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] ${
        compact ? "p-3 space-y-2.5" : "p-4 space-y-3"
      }`}
    >
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="flex items-center gap-2">
            <Download className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
            <h3 className="text-xs font-semibold text-[var(--text-primary)]">
              Slide &amp; Notes Companion Engines (Optional)
            </h3>
            {bothInstalled && (
              <span className="rounded-full bg-[var(--status-success-bg)] px-2 py-0.5 text-[10px] font-semibold text-[var(--status-success)]">
                Ready
              </span>
            )}
          </div>
          <p className="mt-0.5 text-[11px] text-[var(--text-muted)]">
            Downloads the official CLI binaries directly from GitHub releases (no admin/sudo needed).
            {compact ? " You can skip now and install anytime in Settings." : ""}
          </p>
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          {!bothInstalled && (
            <button
              type="button"
              disabled={busyEngine !== null}
              onClick={installBoth}
              className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-2.5 text-[11px] font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
            >
              {busyEngine === "both" ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Download className="h-3.5 w-3.5" />
              )}
              {busyEngine === "both" ? "Downloading…" : "Download Both"}
            </button>
          )}
          <button
            type="button"
            disabled={busyEngine !== null}
            onClick={refresh}
            title="Recheck installed engines"
            className="inline-flex h-8 w-8 items-center justify-center rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] disabled:opacity-60"
          >
            <RefreshCw className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
        {items.map((item) => {
          const Icon = item.icon;
          const isThisBusy = busyEngine === item.id;
          return (
            <div
              key={item.id}
              className="flex items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-2 text-xs"
            >
              <div className="min-w-0">
                <div className="flex items-center gap-1.5 font-semibold">
                  <Icon className="h-3.5 w-3.5 shrink-0 text-[var(--accent-primary)]" />
                  <span className="truncate">{item.label}</span>
                </div>
                <p className="mt-0.5 truncate text-[10px] text-[var(--text-muted)]">{item.desc}</p>
              </div>
              {item.installed ? (
                <span className="inline-flex shrink-0 items-center gap-1 text-[10px] font-semibold text-[var(--status-success)]">
                  <CheckCircle2 className="h-3.5 w-3.5" /> Installed
                </span>
              ) : (
                <button
                  type="button"
                  disabled={busyEngine !== null}
                  onClick={() => installOne(item.id)}
                  className="inline-flex h-7 shrink-0 items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-[11px] font-medium hover:bg-[var(--bg-hover)] disabled:opacity-50"
                >
                  {isThisBusy ? <Loader2 className="h-3 w-3 animate-spin" /> : <Download className="h-3 w-3" />}
                  Install
                </button>
              )}
            </div>
          );
        })}
      </div>

      {progress && (
        <div className="space-y-1 text-[11px]">
          <div className="flex items-center justify-between gap-2">
            <span className="truncate text-[var(--text-secondary)]">{progress.message}</span>
            <span className="shrink-0 font-mono text-[var(--text-muted)]">{progress.percent}%</span>
          </div>
          <div className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-hover)]">
            <div
              className="h-full rounded-full bg-[var(--accent-primary)] transition-all duration-300"
              style={{ width: `${Math.max(5, Math.min(100, progress.percent))}%` }}
            />
          </div>
        </div>
      )}

      {error && (
        <div className="rounded-[var(--radius-sm)] bg-[var(--status-danger-bg)] px-2.5 py-1.5 text-[11px] text-[var(--status-danger)]">
          {error}
        </div>
      )}
    </div>
  );
};
