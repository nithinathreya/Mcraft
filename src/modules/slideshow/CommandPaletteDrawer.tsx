import React, { useEffect, useState } from "react";
import { Loader2, Play, Search, Terminal, X } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";
import { formatSlideError, type SlideIrEnvelope } from "./slideBridge";
import type { SlideEngineCommandSpec } from "@/lib/types";

interface CommandPaletteDrawerProps {
  deckId: string;
  onClose: () => void;
  onExecuted: (commandId: string, output: string[], env?: SlideIrEnvelope) => void;
}

export const CommandPaletteDrawer: React.FC<CommandPaletteDrawerProps> = ({
  deckId,
  onClose,
  onExecuted,
}) => {
  const [filter, setFilter] = useState("");
  const [commands, setCommands] = useState<SlideEngineCommandSpec[]>([]);
  const [selected, setSelected] = useState<SlideEngineCommandSpec | null>(null);
  const [paramsJson, setParamsJson] = useState("{}");
  const [loading, setLoading] = useState(false);
  const [running, setRunning] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setLoading(true);
    const timer = setTimeout(() => {
      tauriApi
        .listSlideEngineCommands(filter || undefined)
        .then((res) => setCommands(res.commands))
        .catch((err) => setError(formatSlideError(err)))
        .finally(() => setLoading(false));
    }, 150);
    return () => clearTimeout(timer);
  }, [filter]);

  const handleRun = async () => {
    if (!selected) return;
    setError(null);
    setRunning(true);
    try {
      const parsed = JSON.parse(paramsJson || "{}") as Record<string, unknown>;
      const res = (await tauriApi.executeSlideCommands(deckId, [
        { command: selected.id, params: parsed },
      ])) as { output: string[]; ir?: SlideIrEnvelope["ir"]; can_undo?: boolean; can_redo?: boolean };
      const env = res.ir
        ? { ir: res.ir, can_undo: Boolean(res.can_undo), can_redo: Boolean(res.can_redo) }
        : undefined;
      onExecuted(selected.id, res.output, env);
    } catch (err) {
      setError(formatSlideError(err));
    } finally {
      setRunning(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/40">
      <div className="flex h-full w-full max-w-md flex-col border-l border-[var(--border-default)] bg-[var(--bg-surface)] shadow-2xl">
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
          <div className="flex items-center gap-2">
            <Terminal className="h-4 w-4 text-[var(--accent-primary)]" />
            <div>
              <h2 className="text-sm font-semibold">Engine Command Palette</h2>
              <p className="text-[10px] text-[var(--text-muted)]">
                All {commands.length} scriptable commands (⌘⇧P)
              </p>
            </div>
          </div>
          <button type="button" onClick={onClose} className="rounded p-1 hover:bg-[var(--bg-hover)]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="border-b border-[var(--border-subtle)] p-3">
          <div className="flex items-center gap-2 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5">
            <Search className="h-3.5 w-3.5 text-[var(--text-muted)]" />
            <input
              autoFocus
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder="Search slide., shape., format., animation., chart.…"
              className="flex-1 bg-transparent text-xs outline-none"
            />
            {loading && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
          </div>
        </div>

        <div className="flex-1 overflow-y-auto divide-y divide-[var(--border-subtle)]">
          {commands.map((c) => {
            const active = selected?.id === c.id;
            return (
              <button
                key={c.id}
                type="button"
                onClick={() => {
                  setSelected(c);
                  setParamsJson("{}");
                  setError(null);
                }}
                className={`w-full px-4 py-2 text-left transition ${
                  active ? "bg-[var(--accent-subtle)]" : "hover:bg-[var(--bg-hover)]"
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="font-mono text-[11px] font-semibold text-[var(--accent-primary)]">
                    {c.id}
                  </span>
                  <span className="text-[10px] text-[var(--text-muted)]">{c.label}</span>
                </div>
                {c.params && (
                  <p className="mt-0.5 truncate font-mono text-[10px] text-[var(--text-secondary)]">
                    {c.params}
                  </p>
                )}
              </button>
            );
          })}
        </div>

        {selected && (
          <div className="space-y-2 border-t border-[var(--border-default)] bg-[var(--bg-canvas)] p-3 text-xs">
            <div className="flex items-center justify-between">
              <span className="font-mono text-[11px] font-semibold">{selected.id}</span>
              <span className="text-[10px] text-[var(--text-muted)]">{selected.label}</span>
            </div>
            <textarea
              rows={3}
              value={paramsJson}
              onChange={(e) => setParamsJson(e.target.value)}
              placeholder='{"preset": "roundRect", "rect": [80, 140, 320, 120]}'
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] p-2 font-mono text-[11px]"
            />
            {error && <p className="text-[11px] text-rose-600">{error}</p>}
            <button
              type="button"
              disabled={running}
              onClick={handleRun}
              className="inline-flex w-full items-center justify-center gap-1.5 rounded bg-[var(--accent-primary)] px-3 py-1.5 font-medium text-[var(--text-on-accent)] disabled:opacity-60"
            >
              {running ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Play className="h-3.5 w-3.5" />}
              Execute Command
            </button>
          </div>
        )}
      </div>
    </div>
  );
};
