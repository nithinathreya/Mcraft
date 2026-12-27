import React, { useCallback, useEffect, useState } from "react";
import { ArrowRight, Plus, RefreshCw, Trash2 } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type { EdgeSticky } from "@/lib/types";
import { useAppStore } from "@/store/appStore";

const COLUMNS: Array<{ id: "todo" | "doing" | "done"; label: string }> = [
  { id: "todo", label: "To Do" },
  { id: "doing", label: "In Progress" },
  { id: "done", label: "Done" },
];

const STICKY_COLORS: Record<string, string> = {
  paper: "bg-[var(--bg-canvas)] border-[var(--border-default)]",
  sage: "bg-[var(--accent-soft)] border-[var(--accent-primary)]/30",
  amber: "bg-[var(--status-warning-bg)] border-[var(--status-warning)]/30",
  slate: "bg-[var(--bg-surface)] border-[var(--border-strong)]",
};

export const StaffStickiesTab: React.FC = () => {
  const activeSession = useAppStore((s) => s.activeSession);
  const transportMode = useAppStore((s) => s.transportMode);
  const lanHostRunning = useAppStore((s) => Boolean(s.lanHost?.running));
  const collabSyncRev = useAppStore((s) => s.lanSyncRevisions.collab ?? 0);
  const isLanClient = transportMode !== "local_tauri";
  const [stickies, setStickies] = useState<EdgeSticky[]>([]);
  const [loading, setLoading] = useState(false);
  const [title, setTitle] = useState("");
  const [notes, setNotes] = useState("");
  const [assignee, setAssignee] = useState("");
  const [color, setColor] = useState("paper");

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const items = await tauriApi.cfSyncStickies();
      setStickies(items.filter((s) => !s.deleted));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    refresh();
  }, [refresh]);

  useEffect(() => {
    if (collabSyncRev === 0) return;
    refresh();
  }, [collabSyncRev, refresh]);

  useEffect(() => {
    if (!lanHostRunning || isLanClient) return;
    const timer = window.setInterval(() => {
      refresh();
    }, 3000);
    return () => window.clearInterval(timer);
  }, [lanHostRunning, isLanClient, refresh]);

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim()) return;
    const sticky: EdgeSticky = {
      id: `stk_${Date.now()}`,
      column_id: "todo",
      title: title.trim(),
      notes: notes.trim(),
      assignee_name: assignee.trim() || null,
      color,
      updated_by: activeSession?.display_name || "Teacher",
      updated_at: new Date().toISOString(),
      deleted: 0,
    };
    const saved = await tauriApi.cfUpsertSticky(sticky);
    setStickies((prev) => [saved, ...prev]);
    setTitle("");
    setNotes("");
    setAssignee("");
  };

  const handleMove = async (item: EdgeSticky, nextCol: "todo" | "doing" | "done") => {
    const updated: EdgeSticky = {
      ...item,
      column_id: nextCol,
      updated_by: activeSession?.display_name || item.updated_by,
      updated_at: new Date().toISOString(),
    };
    setStickies((prev) => prev.map((s) => (s.id === item.id ? updated : s)));
    await tauriApi.cfUpsertSticky(updated);
  };

  const handleDelete = async (item: EdgeSticky) => {
    setStickies((prev) => prev.filter((s) => s.id !== item.id));
    await tauriApi.cfUpsertSticky({
      ...item,
      deleted: 1,
      updated_by: activeSession?.display_name || item.updated_by,
      updated_at: new Date().toISOString(),
    });
  };

  return (
    <div className="space-y-3">
      <SurfaceCard className="p-3">
        <form onSubmit={handleAdd} className="grid grid-cols-1 gap-2 md:grid-cols-12">
          <input
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="New staff sticky (e.g. Arrange Grade 10 Physics invigilator)…"
            className="h-9 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs md:col-span-5"
          />
          <input
            type="text"
            value={notes}
            onChange={(e) => setNotes(e.target.value)}
            placeholder="Optional details…"
            className="h-9 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs md:col-span-3"
          />
          <input
            type="text"
            value={assignee}
            onChange={(e) => setAssignee(e.target.value)}
            placeholder="Assignee"
            className="h-9 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs md:col-span-2"
          />
          <div className="flex items-center gap-1.5 md:col-span-2">
            <select
              value={color}
              onChange={(e) => setColor(e.target.value)}
              className="h-9 flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 text-xs"
              aria-label="Sticky color"
            >
              <option value="paper">Paper</option>
              <option value="sage">Sage</option>
              <option value="amber">Amber</option>
              <option value="slate">Slate</option>
            </select>
            <button
              type="submit"
              disabled={!title.trim()}
              className="touch-target inline-flex h-9 shrink-0 items-center gap-1 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-medium text-[var(--text-on-accent)] disabled:opacity-50"
            >
              <Plus className="h-3.5 w-3.5" />
              Add
            </button>
          </div>
        </form>
      </SurfaceCard>

      <div className="flex items-center justify-end">
        <button
          type="button"
          onClick={refresh}
          className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          Sync Stickies
        </button>
      </div>

      <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
        {COLUMNS.map((col, colIdx) => {
          const colItems = stickies.filter((s) => s.column_id === col.id);
          const nextCol = COLUMNS[colIdx + 1]?.id;
          return (
            <SurfaceCard key={col.id} className="space-y-2.5 p-3">
              <div className="flex items-center justify-between border-b border-[var(--border-subtle)] pb-2">
                <h4 className="text-xs font-semibold text-[var(--text-primary)]">{col.label}</h4>
                <span className="rounded-full bg-[var(--bg-canvas)] px-2 py-0.5 text-[10px] font-medium tabular-nums text-[var(--text-muted)]">
                  {colItems.length}
                </span>
              </div>

              {colItems.length === 0 ? (
                <p className="py-6 text-center text-[11px] text-[var(--text-muted)]">
                  Nothing here yet.
                </p>
              ) : (
                <div className="space-y-2">
                  {colItems.map((item) => (
                    <div
                      key={item.id}
                      className={`rounded-[var(--radius-sm)] border p-2.5 text-xs ${
                        STICKY_COLORS[item.color] || STICKY_COLORS.paper
                      }`}
                    >
                      <div className="flex items-start justify-between gap-2">
                        <p className="font-semibold text-[var(--text-primary)]">{item.title}</p>
                        <button
                          type="button"
                          onClick={() => handleDelete(item)}
                          className="shrink-0 rounded p-0.5 text-[var(--text-muted)] hover:bg-[var(--status-danger-bg)] hover:text-[var(--status-danger)]"
                          title="Delete sticky"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                      {item.notes && (
                        <p className="mt-1 whitespace-pre-wrap text-[11px] text-[var(--text-secondary)]">
                          {item.notes}
                        </p>
                      )}
                      <div className="mt-2 flex flex-wrap items-center justify-between gap-2 text-[10px] text-[var(--text-muted)]">
                        <span>
                          {item.assignee_name ? `For: ${item.assignee_name}` : item.updated_by}
                        </span>
                        {nextCol && (
                          <button
                            type="button"
                            onClick={() => handleMove(item, nextCol)}
                            className="inline-flex items-center gap-1 rounded bg-[var(--bg-surface)] px-1.5 py-0.5 font-medium text-[var(--accent-primary)] hover:bg-[var(--bg-hover)]"
                          >
                            Move to {COLUMNS[colIdx + 1].label}
                            <ArrowRight className="h-3 w-3" />
                          </button>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </SurfaceCard>
          );
        })}
      </div>
    </div>
  );
};
