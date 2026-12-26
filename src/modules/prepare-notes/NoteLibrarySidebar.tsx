import React, { useMemo, useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  FileText,
  Filter,
  Folder,
  FolderOpen,
  FolderPlus,
  HardDrive,
  Plus,
  Star,
  Target,
  Trash2,
} from "lucide-react";
import type {
  NoteFilterRecord,
  NoteFolderRecord,
  NoteWorkspaceRecord,
  PreparedNoteRecord,
} from "@/lib/types";
import { ACCENT_DOT_COLORS, type EditorThemePalette } from "./noteThemes";

export type LibrarySelection =
  | { kind: "smart"; id: "all" | "favorites" | "goals" | "drafts" | "trash" }
  | { kind: "folder"; id: string }
  | { kind: "filter"; id: string };

interface NoteLibrarySidebarProps {
  theme: EditorThemePalette;
  workspaces: NoteWorkspaceRecord[];
  activeWorkspaceId: string;
  folders: NoteFolderRecord[];
  filters: NoteFilterRecord[];
  notes: PreparedNoteRecord[];
  selection: LibrarySelection;
  onSelectWorkspace: (id: string) => void;
  onOpenNewWorkspace: () => void;
  onSelect: (sel: LibrarySelection) => void;
  onCreateFolder: (name: string, parentId: string | null) => void;
  onDeleteFolder: (id: string) => void;
  onCreateFilter: (name: string, keyword: string) => void;
  onDeleteFilter: (id: string) => void;
  onOpenBackupsModal: () => void;
}

export const NoteLibrarySidebar: React.FC<NoteLibrarySidebarProps> = ({
  theme,
  workspaces,
  activeWorkspaceId,
  folders,
  filters,
  notes,
  selection,
  onSelectWorkspace,
  onOpenNewWorkspace,
  onSelect,
  onCreateFolder,
  onDeleteFolder,
  onCreateFilter,
  onDeleteFilter,
  onOpenBackupsModal,
}) => {
  const [newFolderName, setNewFolderName] = useState("");
  const [addingFolderParent, setAddingFolderParent] = useState<string | null | undefined>(undefined);
  const [addingFilter, setAddingFilter] = useState(false);
  const [filterName, setFilterName] = useState("");
  const [filterKeyword, setFilterKeyword] = useState("");
  const [collapsedIds, setCollapsedIds] = useState<Record<string, boolean>>({});

  const wsNotes = useMemo(
    () => notes.filter((n) => (n.payload.workspace_id || "default") === activeWorkspaceId),
    [notes, activeWorkspaceId]
  );

  const nonTrashed = useMemo(() => wsNotes.filter((n) => !n.payload.trashed), [wsNotes]);
  const counts = useMemo(
    () => ({
      all: nonTrashed.length,
      favorites: nonTrashed.filter((n) => n.payload.favorite).length,
      goals: nonTrashed.filter((n) => n.payload.goal?.enabled).length,
      drafts: nonTrashed.filter((n) => (n.payload.status ?? "draft") === "draft").length,
      trash: wsNotes.filter((n) => n.payload.trashed).length,
      totalWords: nonTrashed.reduce((acc, n) => acc + (n.payload.word_count || 0), 0),
    }),
    [nonTrashed, wsNotes]
  );

  const folderStats = useMemo(() => {
    const directNotes: Record<string, number> = {};
    const directWords: Record<string, number> = {};
    for (const n of nonTrashed) {
      const fid = n.payload.folder_id;
      if (fid) {
        directNotes[fid] = (directNotes[fid] || 0) + 1;
        directWords[fid] = (directWords[fid] || 0) + (n.payload.word_count || 0);
      }
    }
    const calc = (id: string): { count: number; words: number } => {
      let count = directNotes[id] || 0;
      let words = directWords[id] || 0;
      for (const f of folders) {
        if (f.payload.parent_id === id) {
          const sub = calc(f.id);
          count += sub.count;
          words += sub.words;
        }
      }
      return { count, words };
    };
    const map: Record<string, { count: number; words: number }> = {};
    for (const f of folders) map[f.id] = calc(f.id);
    return map;
  }, [folders, nonTrashed]);

  const externalFolders = folders.filter((f) => Boolean(f.payload.external_path));
  const internalFolders = folders.filter((f) => !f.payload.external_path);

  const renderFolderTree = (parentId: string | null, depth = 0) => {
    const children = internalFolders.filter((f) => (f.payload.parent_id || null) === parentId);
    return children.map((f) => {
      const hasKids = internalFolders.some((k) => k.payload.parent_id === f.id);
      const isCollapsed = collapsedIds[f.id];
      const active = selection.kind === "folder" && selection.id === f.id;
      const st = folderStats[f.id] || { count: 0, words: 0 };
      const dot = ACCENT_DOT_COLORS[f.payload.color] || ACCENT_DOT_COLORS.neutral;

      return (
        <div key={f.id}>
          <div
            onClick={() => onSelect({ kind: "folder", id: f.id })}
            style={{
              paddingLeft: `${8 + depth * 12}px`,
              backgroundColor: active ? theme.accentSoft : "transparent",
              color: active ? theme.accent : theme.text,
            }}
            className="group flex cursor-pointer items-center justify-between rounded px-2 py-1 text-xs transition hover:opacity-90"
          >
            <div className="flex min-w-0 items-center gap-1.5">
              {hasKids ? (
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    setCollapsedIds((p) => ({ ...p, [f.id]: !p[f.id] }));
                  }}
                  className="opacity-70 hover:opacity-100"
                >
                  {isCollapsed ? <ChevronRight className="h-3 w-3" /> : <ChevronDown className="h-3 w-3" />}
                </button>
              ) : (
                <span className="h-1.5 w-1.5 rounded-full" style={{ backgroundColor: dot }} />
              )}
              {active ? <FolderOpen className="h-3.5 w-3.5 shrink-0" /> : <Folder className="h-3.5 w-3.5 shrink-0 opacity-75" />}
              <span className="truncate font-medium">{f.payload.name}</span>
            </div>
            <div className="flex items-center gap-1">
              <span className="text-[10px] opacity-60" title={`${st.words} words`}>
                {st.count}
              </span>
              <button
                type="button"
                title="Add subfolder"
                onClick={(e) => {
                  e.stopPropagation();
                  setAddingFolderParent(f.id);
                  setNewFolderName("");
                }}
                className="opacity-0 group-hover:opacity-70 hover:!opacity-100"
              >
                <Plus className="h-3 w-3" />
              </button>
              <button
                type="button"
                title="Delete folder"
                onClick={(e) => {
                  e.stopPropagation();
                  onDeleteFolder(f.id);
                }}
                className="text-rose-500 opacity-0 group-hover:opacity-80 hover:!opacity-100"
              >
                <Trash2 className="h-3 w-3" />
              </button>
            </div>
          </div>
          {!isCollapsed && renderFolderTree(f.id, depth + 1)}
        </div>
      );
    });
  };

  const smartRow = (
    id: "all" | "favorites" | "goals" | "drafts" | "trash",
    label: string,
    icon: React.ReactNode,
    count: number
  ) => {
    const active = selection.kind === "smart" && selection.id === id;
    return (
      <button
        key={id}
        type="button"
        onClick={() => onSelect({ kind: "smart", id })}
        style={{
          backgroundColor: active ? theme.accentSoft : "transparent",
          color: active ? theme.accent : theme.text,
        }}
        className="flex w-full items-center justify-between rounded px-2 py-1 text-xs transition hover:opacity-90"
      >
        <span className="flex items-center gap-1.5 font-medium">
          {icon}
          {label}
        </span>
        <span className="text-[10px] opacity-65">{count}</span>
      </button>
    );
  };

  return (
    <aside
      style={{
        backgroundColor: theme.sidebarBg,
        borderColor: theme.border,
        color: theme.text,
      }}
      className="flex h-full min-h-0 flex-col gap-3 border-r p-2.5 overflow-y-auto"
    >
      {/* Workspace Switcher */}
      <div className="space-y-1">
        <div className="flex items-center justify-between px-1 text-[10px] font-semibold uppercase tracking-wider opacity-65">
          <span>Workspace</span>
          <button
            type="button"
            onClick={onOpenNewWorkspace}
            className="inline-flex items-center gap-0.5 hover:opacity-100"
            title="New Workspace / Project"
          >
            <Plus className="h-3 w-3" /> New
          </button>
        </div>
        <select
          value={activeWorkspaceId}
          onChange={(e) => onSelectWorkspace(e.target.value)}
          style={{
            backgroundColor: theme.paneBg,
            borderColor: theme.border,
            color: theme.text,
          }}
          className="w-full rounded border px-2 py-1 text-xs font-medium outline-none"
        >
          {workspaces.map((w) => (
            <option key={w.id} value={w.id}>
              {w.payload.name}
            </option>
          ))}
        </select>
      </div>

      {/* Smart Filters */}
      <div className="space-y-0.5">
        <p className="px-1 text-[10px] font-semibold uppercase tracking-wider opacity-65">Library</p>
        {smartRow("all", "All Notes", <FileText className="h-3.5 w-3.5" />, counts.all)}
        {smartRow("favorites", "Favorites", <Star className="h-3.5 w-3.5" />, counts.favorites)}
        {smartRow("goals", "With Goals", <Target className="h-3.5 w-3.5" />, counts.goals)}
        {smartRow("drafts", "Drafts", <FileText className="h-3.5 w-3.5 opacity-70" />, counts.drafts)}
        {smartRow("trash", "Trash", <Trash2 className="h-3.5 w-3.5" />, counts.trash)}
      </div>

      {/* Nested Folders */}
      <div className="space-y-1">
        <div className="flex items-center justify-between px-1 text-[10px] font-semibold uppercase tracking-wider opacity-65">
          <span>Folders</span>
          <button
            type="button"
            onClick={() => {
              setAddingFolderParent(null);
              setNewFolderName("");
            }}
            title="New Folder"
          >
            <FolderPlus className="h-3.5 w-3.5" />
          </button>
        </div>
        {addingFolderParent !== undefined && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (newFolderName.trim()) {
                onCreateFolder(newFolderName.trim(), addingFolderParent);
              }
              setAddingFolderParent(undefined);
              setNewFolderName("");
            }}
            className="flex gap-1 px-1"
          >
            <input
              autoFocus
              value={newFolderName}
              onChange={(e) => setNewFolderName(e.target.value)}
              placeholder={addingFolderParent ? "Subfolder…" : "Folder name…"}
              style={{
                backgroundColor: theme.paneBg,
                borderColor: theme.border,
                color: theme.text,
              }}
              className="min-w-0 flex-1 rounded border px-1.5 py-0.5 text-[11px] outline-none"
            />
            <button
              type="submit"
              style={{ backgroundColor: theme.accent }}
              className="rounded px-2 py-0.5 text-[10px] font-medium text-white"
            >
              Add
            </button>
          </form>
        )}
        <div className="space-y-0.5">{renderFolderTree(null, 0)}</div>
      </div>

      {/* Custom Smart Filters */}
      <div className="space-y-1">
        <div className="flex items-center justify-between px-1 text-[10px] font-semibold uppercase tracking-wider opacity-65">
          <span>Saved Filters</span>
          <button type="button" onClick={() => setAddingFilter((v) => !v)} title="New Smart Filter">
            <Plus className="h-3 w-3" />
          </button>
        </div>
        {addingFilter && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              if (filterName.trim()) {
                onCreateFilter(filterName.trim(), filterKeyword.trim());
                setFilterName("");
                setFilterKeyword("");
                setAddingFilter(false);
              }
            }}
            className="space-y-1 px-1"
          >
            <input
              value={filterName}
              onChange={(e) => setFilterName(e.target.value)}
              placeholder="Filter name…"
              style={{ backgroundColor: theme.paneBg, borderColor: theme.border, color: theme.text }}
              className="w-full rounded border px-1.5 py-0.5 text-[11px] outline-none"
            />
            <input
              value={filterKeyword}
              onChange={(e) => setFilterKeyword(e.target.value)}
              placeholder="Tag / keyword…"
              style={{ backgroundColor: theme.paneBg, borderColor: theme.border, color: theme.text }}
              className="w-full rounded border px-1.5 py-0.5 text-[11px] outline-none"
            />
            <button
              type="submit"
              style={{ backgroundColor: theme.accent }}
              className="w-full rounded py-0.5 text-[10px] font-medium text-white"
            >
              Save Filter
            </button>
          </form>
        )}
        {filters.map((flt) => {
          const active = selection.kind === "filter" && selection.id === flt.id;
          return (
            <div
              key={flt.id}
              onClick={() => onSelect({ kind: "filter", id: flt.id })}
              style={{
                backgroundColor: active ? theme.accentSoft : "transparent",
                color: active ? theme.accent : theme.text,
              }}
              className="group flex cursor-pointer items-center justify-between rounded px-2 py-1 text-xs"
            >
              <span className="flex items-center gap-1.5 truncate">
                <Filter className="h-3 w-3 shrink-0 opacity-75" />
                {flt.payload.name}
              </span>
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onDeleteFilter(flt.id);
                }}
                className="text-rose-500 opacity-0 group-hover:opacity-80"
              >
                <Trash2 className="h-3 w-3" />
              </button>
            </div>
          );
        })}
      </div>

      {/* External & Sync */}
      <div className="space-y-1">
        <p className="px-1 text-[10px] font-semibold uppercase tracking-wider opacity-65">
          External &amp; Sync
        </p>
        {externalFolders.map((ef) => {
          const active = selection.kind === "folder" && selection.id === ef.id;
          return (
            <button
              key={ef.id}
              type="button"
              onClick={() => onSelect({ kind: "folder", id: ef.id })}
              style={{
                backgroundColor: active ? theme.accentSoft : "transparent",
                color: active ? theme.accent : theme.text,
              }}
              className="flex w-full items-center justify-between rounded px-2 py-1 text-xs"
            >
              <span className="flex min-w-0 items-center gap-1.5 truncate">
                <HardDrive className="h-3.5 w-3.5 shrink-0 opacity-75" />
                {ef.payload.name}
              </span>
              <span className="text-[10px] opacity-60">{folderStats[ef.id]?.count || 0}</span>
            </button>
          );
        })}
        <button
          type="button"
          onClick={onOpenBackupsModal}
          style={{ borderColor: theme.border, color: theme.text }}
          className="w-full rounded border px-2 py-1 text-[11px] font-medium hover:opacity-85"
        >
          Backups &amp; Folders…
        </button>
      </div>

      {/* Total Words Card */}
      <div
        style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
        className="mt-auto rounded border p-2.5 text-xs"
      >
        <div className="flex items-center justify-between text-[10px] uppercase tracking-wider opacity-65">
          <span>Workspace Words</span>
          <span>{counts.all} notes</span>
        </div>
        <p className="mt-1 text-lg font-bold tracking-tight" style={{ color: theme.accent }}>
          {counts.totalWords.toLocaleString()}
        </p>
      </div>
    </aside>
  );
};
