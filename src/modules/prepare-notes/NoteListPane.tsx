import React from "react";
import {
  ChevronLeft,
  ChevronRight,
  Copy,
  GitMerge,
  Plus,
  RotateCcw,
  Search,
  Star,
  Trash2,
} from "lucide-react";
import type { PreparedNoteRecord } from "@/lib/types";
import type { EditorThemePalette } from "./noteThemes";

export type NoteSortKey = "manual" | "title" | "words" | "updated";

interface NoteListPaneProps {
  theme: EditorThemePalette;
  title: string;
  notes: PreparedNoteRecord[];
  activeNoteId: string | null;
  searchQuery: string;
  sortBy: NoteSortKey;
  previewLines: number;
  canGoBack: boolean;
  canGoForward: boolean;
  isTrashView: boolean;
  onBack: () => void;
  onForward: () => void;
  onSearchChange: (q: string) => void;
  onSortChange: (s: NoteSortKey) => void;
  onSelectNote: (id: string) => void;
  onNewNote: () => void;
  onToggleFavorite: (note: PreparedNoteRecord) => void;
  onDuplicate: (id: string) => void;
  onGlueNext: (primaryId: string, secondaryId: string) => void;
  onTrashOrRestore: (note: PreparedNoteRecord) => void;
  onDeleteForever: (note: PreparedNoteRecord) => void;
}

const STATUS_BADGE: Record<string, string> = {
  draft: "bg-amber-500/15 text-amber-700 dark:text-amber-300",
  revised: "bg-sky-500/15 text-sky-700 dark:text-sky-300",
  final: "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300",
  reference: "bg-slate-500/15 text-slate-700 dark:text-slate-300",
};

export const NoteListPane: React.FC<NoteListPaneProps> = ({
  theme,
  title,
  notes,
  activeNoteId,
  searchQuery,
  sortBy,
  previewLines,
  canGoBack,
  canGoForward,
  isTrashView,
  onBack,
  onForward,
  onSearchChange,
  onSortChange,
  onSelectNote,
  onNewNote,
  onToggleFavorite,
  onDuplicate,
  onGlueNext,
  onTrashOrRestore,
  onDeleteForever,
}) => {
  return (
    <section
      style={{
        backgroundColor: theme.paneBg,
        borderColor: theme.border,
        color: theme.text,
      }}
      className="flex h-full min-h-0 flex-col border-r"
    >
      {/* Header + Nav History */}
      <div style={{ borderColor: theme.border }} className="space-y-2 border-b p-2.5">
        <div className="flex items-center justify-between gap-1">
          <div className="flex min-w-0 items-center gap-1">
            <button
              type="button"
              disabled={!canGoBack}
              onClick={onBack}
              className="rounded p-0.5 disabled:opacity-30 hover:bg-black/5"
              title="Back"
            >
              <ChevronLeft className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              disabled={!canGoForward}
              onClick={onForward}
              className="rounded p-0.5 disabled:opacity-30 hover:bg-black/5"
              title="Forward"
            >
              <ChevronRight className="h-3.5 w-3.5" />
            </button>
            <span className="truncate text-xs font-semibold">{title}</span>
            <span className="text-[10px] opacity-60">({notes.length})</span>
          </div>
          {!isTrashView && (
            <button
              type="button"
              onClick={onNewNote}
              style={{ backgroundColor: theme.accent }}
              className="inline-flex shrink-0 items-center gap-0.5 rounded px-2 py-1 text-[10px] font-medium text-white"
            >
              <Plus className="h-3 w-3" /> New
            </button>
          )}
        </div>

        <div className="flex items-center gap-1.5">
          <div
            style={{ backgroundColor: theme.canvasBg, borderColor: theme.border }}
            className="flex min-w-0 flex-1 items-center gap-1 rounded border px-2 py-1"
          >
            <Search className="h-3 w-3 shrink-0 opacity-55" />
            <input
              value={searchQuery}
              onChange={(e) => onSearchChange(e.target.value)}
              placeholder="Filter notes…"
              className="w-full bg-transparent text-[11px] outline-none"
            />
          </div>
          <select
            value={sortBy}
            onChange={(e) => onSortChange(e.target.value as NoteSortKey)}
            style={{ backgroundColor: theme.canvasBg, borderColor: theme.border, color: theme.text }}
            className="rounded border px-1.5 py-1 text-[10px] outline-none"
            title="Sort notes"
          >
            <option value="updated">Updated</option>
            <option value="manual">Manual</option>
            <option value="title">Title A–Z</option>
            <option value="words">Words</option>
          </select>
        </div>
      </div>

      {/* Cards List */}
      <div className="flex-1 space-y-1.5 overflow-y-auto p-2">
        {notes.length === 0 ? (
          <div
            style={{ borderColor: theme.border }}
            className="rounded border border-dashed p-5 text-center text-xs opacity-65"
          >
            {isTrashView ? "Trash is empty." : "No notes match this view."}
          </div>
        ) : (
          notes.map((n, idx) => {
            const active = n.id === activeNoteId;
            const status = n.payload.status ?? "draft";
            const goal = n.payload.goal;
            const goalPct =
              goal?.enabled && goal.target > 0
                ? Math.min(100, Math.round(((n.payload.word_count || 0) / goal.target) * 100))
                : null;
            const nextNote = notes[idx + 1];

            return (
              <div
                key={n.id}
                onClick={() => onSelectNote(n.id)}
                style={{
                  backgroundColor: active ? theme.accentSoft : theme.canvasBg,
                  borderColor: active ? theme.accent : theme.border,
                }}
                className="group cursor-pointer rounded-md border p-2.5 text-xs transition"
              >
                <div className="flex items-start justify-between gap-1.5">
                  <p className="truncate font-semibold leading-snug">{n.payload.title}</p>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onToggleFavorite(n);
                    }}
                    className={`shrink-0 ${
                      n.payload.favorite ? "text-amber-500" : "opacity-25 hover:opacity-80"
                    }`}
                    title="Toggle Favorite"
                  >
                    <Star className="h-3.5 w-3.5" fill={n.payload.favorite ? "currentColor" : "none"} />
                  </button>
                </div>

                {n.payload.preview_snippet && (
                  <p
                    className="mt-1 text-[11px] leading-snug opacity-70"
                    style={{
                      display: "-webkit-box",
                      WebkitLineClamp: Math.max(1, Math.min(6, previewLines)),
                      WebkitBoxOrient: "vertical",
                      overflow: "hidden",
                    }}
                  >
                    {n.payload.preview_snippet}
                  </p>
                )}

                <div className="mt-2 flex flex-wrap items-center gap-1.5 text-[10px]">
                  <span className={`rounded px-1.5 py-0.5 font-medium capitalize ${STATUS_BADGE[status] || ""}`}>
                    {status}
                  </span>
                  {n.payload.is_material && (
                    <span className="rounded bg-[var(--accent-subtle)] px-1.5 py-0.5 font-medium text-[var(--accent-primary)]">
                      Material
                    </span>
                  )}
                  <span className="opacity-65">{n.payload.language_code.toUpperCase()}</span>
                  <span className="ml-auto font-mono opacity-65">{n.payload.word_count || 0}w</span>
                </div>

                {goalPct !== null && (
                  <div className="mt-1.5 h-1 w-full overflow-hidden rounded-full bg-black/10">
                    <div
                      className="h-full rounded-full transition-all"
                      style={{
                        width: `${goalPct}%`,
                        backgroundColor: goalPct >= 100 ? "#10B981" : theme.accent,
                      }}
                    />
                  </div>
                )}

                {/* Hover Action Strip */}
                <div className="mt-1.5 hidden items-center justify-end gap-1.5 pt-1 text-[10px] group-hover:flex border-t border-black/5">
                  {isTrashView ? (
                    <>
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onTrashOrRestore(n);
                        }}
                        className="inline-flex items-center gap-0.5 text-emerald-600 hover:underline"
                      >
                        <RotateCcw className="h-3 w-3" /> Restore
                      </button>
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onDeleteForever(n);
                        }}
                        className="inline-flex items-center gap-0.5 text-rose-600 hover:underline"
                      >
                        <Trash2 className="h-3 w-3" /> Delete Forever
                      </button>
                    </>
                  ) : (
                    <>
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onDuplicate(n.id);
                        }}
                        className="opacity-70 hover:opacity-100"
                        title="Duplicate note"
                      >
                        <Copy className="h-3 w-3" />
                      </button>
                      {nextNote && (
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            onGlueNext(n.id, nextNote.id);
                          }}
                          className="opacity-70 hover:opacity-100"
                          title={`Glue with "${nextNote.payload.title}"`}
                        >
                          <GitMerge className="h-3 w-3" />
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={(e) => {
                          e.stopPropagation();
                          onTrashOrRestore(n);
                        }}
                        className="text-rose-500 opacity-75 hover:opacity-100"
                        title="Move to Trash"
                      >
                        <Trash2 className="h-3 w-3" />
                      </button>
                    </>
                  )}
                </div>
              </div>
            );
          })
        )}
      </div>
    </section>
  );
};
