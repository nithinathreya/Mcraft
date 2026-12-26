import React, { useEffect, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  Archive,
  ClipboardPaste,
  FolderOpen,
  Search,
  Table2,
  X,
} from "lucide-react";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type { BackupEntry, PreparedNoteRecord } from "@/lib/types";
import { WORKSPACE_TEMPLATES } from "./noteThemes";
import { formatNoteError } from "./notesBridge";

// 1. Quick Open (Cmd/Ctrl + O)
export const QuickOpenModal: React.FC<{
  notes: PreparedNoteRecord[];
  onPick: (id: string) => void;
  onClose: () => void;
}> = ({ notes, onPick, onClose }) => {
  const [q, setQ] = useState("");
  const filtered = notes
    .filter((n) => !n.payload.trashed)
    .filter((n) => {
      const s = q.trim().toLowerCase();
      if (!s) return true;
      return (
        n.payload.title.toLowerCase().includes(s) ||
        (n.payload.tags || []).some((t) => t.toLowerCase().includes(s)) ||
        (n.payload.preview_snippet || "").toLowerCase().includes(s)
      );
    })
    .slice(0, 20);

  return (
    <div className="fixed inset-0 z-50 flex items-start justify-center bg-black/50 pt-20 p-4" onClick={onClose}>
      <div
        className="w-full max-w-lg rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-3 shadow-2xl space-y-2"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2 border-b border-[var(--border-subtle)] pb-2">
          <Search className="h-4 w-4 text-[var(--text-muted)]" />
          <input
            autoFocus
            value={q}
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") onClose();
              if (e.key === "Enter" && filtered[0]) {
                onPick(filtered[0].id);
                onClose();
              }
            }}
            placeholder="Quick open note by title, tag, or content…"
            className="flex-1 bg-transparent text-sm outline-none"
          />
          <button type="button" onClick={onClose}>
            <X className="h-4 w-4" />
          </button>
        </div>
        <div className="max-h-72 overflow-y-auto space-y-1">
          {filtered.map((n) => (
            <button
              key={n.id}
              type="button"
              onClick={() => {
                onPick(n.id);
                onClose();
              }}
              className="flex w-full items-center justify-between rounded px-2.5 py-2 text-left text-xs hover:bg-[var(--bg-hover)]"
            >
              <div className="min-w-0">
                <p className="truncate font-semibold">{n.payload.title}</p>
                {n.payload.preview_snippet && (
                  <p className="truncate text-[10px] text-[var(--text-muted)]">
                    {n.payload.preview_snippet}
                  </p>
                )}
              </div>
              <span className="ml-2 font-mono text-[10px] opacity-60">{n.payload.word_count}w</span>
            </button>
          ))}
          {filtered.length === 0 && (
            <p className="p-4 text-center text-xs text-[var(--text-muted)]">No matching notes.</p>
          )}
        </div>
      </div>
    </div>
  );
};

// 2. New Workspace / Project Template Modal
export const NewWorkspaceModal: React.FC<{
  onCreate: (name: string, template: string) => Promise<void>;
  onClose: () => void;
}> = ({ onCreate, onClose }) => {
  const [name, setName] = useState("");
  const [template, setTemplate] = useState("curriculum");
  const [busy, setBusy] = useState(false);

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div className="w-full max-w-md rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl space-y-4">
        <div className="flex items-center justify-between">
          <h2 className="text-base font-semibold">New Notes Workspace</h2>
          <button type="button" onClick={onClose}>
            <X className="h-4 w-4" />
          </button>
        </div>
        <div className="space-y-3 text-xs">
          <label className="block space-y-1">
            <span className="font-medium">Workspace Name</span>
            <input
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Class 10 Physics — Term 2"
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2 outline-none"
            />
          </label>
          <div className="space-y-1.5">
            <span className="font-medium">Starter Template</span>
            {WORKSPACE_TEMPLATES.map((t) => (
              <label
                key={t.id}
                className={`flex cursor-pointer items-start gap-2 rounded border p-2 ${
                  template === t.id
                    ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)]"
                    : "border-[var(--border-default)]"
                }`}
              >
                <input
                  type="radio"
                  checked={template === t.id}
                  onChange={() => setTemplate(t.id)}
                  className="mt-0.5"
                />
                <span>
                  <span className="font-semibold block">{t.label}</span>
                  <span className="text-[11px] text-[var(--text-muted)]">{t.desc}</span>
                </span>
              </label>
            ))}
          </div>
        </div>
        <div className="flex justify-end gap-2">
          <button type="button" onClick={onClose} className="rounded border px-3 py-1.5 text-xs">
            Cancel
          </button>
          <button
            type="button"
            disabled={busy || !name.trim()}
            onClick={async () => {
              setBusy(true);
              try {
                await onCreate(name.trim(), template);
                onClose();
              } finally {
                setBusy(false);
              }
            }}
            className="rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)] disabled:opacity-50"
          >
            Create Workspace
          </button>
        </div>
      </div>
    </div>
  );
};

// 3. Backups, External Markdown Folder & Sync Modal
export const BackupsAndFoldersModal: React.FC<{
  workspaceId: string;
  onRefreshAll: () => Promise<void>;
  onNotice: (msg: string) => void;
  onClose: () => void;
}> = ({ workspaceId, onRefreshAll, onNotice, onClose }) => {
  const [backups, setBackups] = useState<BackupEntry[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = async () => {
    try {
      setBackups(await tauriApi.listNotesVaultBackups());
    } catch (e) {
      setError(formatNoteError(e));
    }
  };

  useEffect(() => {
    load();
  }, []);

  const handleMountFolder = async () => {
    if (!isTauriRuntime()) return;
    const picked = await openDialog({ directory: true });
    if (!picked || typeof picked !== "string") return;
    setBusy(true);
    setError(null);
    try {
      const res = await tauriApi.mountExternalMarkdownFolder(workspaceId, picked);
      await onRefreshAll();
      onNotice(`Mounted "${res.folder.payload.name}" (${res.imported_count} .md files).`);
    } catch (e) {
      setError(formatNoteError(e));
    } finally {
      setBusy(false);
    }
  };

  const handleBackupNow = async () => {
    setBusy(true);
    setError(null);
    try {
      const b = await tauriApi.createNotesVaultBackup();
      await load();
      onNotice(`Created local backup: ${b.filename}`);
    } catch (e) {
      setError(formatNoteError(e));
    } finally {
      setBusy(false);
    }
  };

  const handleSyncFolder = async () => {
    if (!isTauriRuntime()) return;
    const picked = await openDialog({ directory: true });
    if (!picked || typeof picked !== "string") return;
    setBusy(true);
    setError(null);
    try {
      const out = await tauriApi.syncNotesVaultToFolder(picked);
      onNotice(`Synced notes vault snapshot → ${out}`);
    } catch (e) {
      setError(formatNoteError(e));
    } finally {
      setBusy(false);
    }
  };

  const handleRestore = async (filename: string) => {
    setBusy(true);
    setError(null);
    try {
      const count = await tauriApi.restoreNotesVaultBackup(filename);
      await onRefreshAll();
      onNotice(`Restored ${count} records from ${filename}.`);
    } catch (e) {
      setError(formatNoteError(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div className="w-full max-w-xl rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl space-y-4">
        <div className="flex items-center justify-between">
          <h2 className="flex items-center gap-1.5 text-base font-semibold">
            <Archive className="h-4 w-4 text-[var(--accent-primary)]" />
            Local Backups, Sync &amp; External Markdown Folders
          </h2>
          <button type="button" onClick={onClose}>
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex flex-wrap gap-2 text-xs">
          <button
            type="button"
            disabled={busy}
            onClick={handleMountFolder}
            className="inline-flex items-center gap-1.5 rounded border border-[var(--border-default)] px-3 py-1.5 hover:bg-[var(--bg-hover)]"
          >
            <FolderOpen className="h-3.5 w-3.5" /> Mount External .md Folder
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={handleBackupNow}
            className="inline-flex items-center gap-1.5 rounded bg-[var(--accent-primary)] px-3 py-1.5 font-medium text-[var(--text-on-accent)]"
          >
            <Archive className="h-3.5 w-3.5" /> Create Backup Now
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={handleSyncFolder}
            className="inline-flex items-center gap-1.5 rounded border border-[var(--border-default)] px-3 py-1.5 hover:bg-[var(--bg-hover)]"
          >
            Export Sync Snapshot
          </button>
        </div>

        {error && (
          <div className="rounded border border-rose-300 bg-rose-50 px-3 py-1.5 text-xs text-rose-800">
            {error}
          </div>
        )}

        <div className="max-h-64 overflow-y-auto rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2 space-y-1.5 text-xs">
          {backups.length === 0 ? (
            <p className="p-4 text-center text-[var(--text-muted)]">
              No local backups created yet. Click <strong>Create Backup Now</strong>.
            </p>
          ) : (
            backups.map((b) => (
              <div
                key={b.filename}
                className="flex items-center justify-between rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2"
              >
                <div>
                  <p className="font-mono font-medium">{b.filename}</p>
                  <p className="text-[10px] text-[var(--text-muted)]">
                    {Math.max(1, Math.round(b.bytes / 1024))} KB • {b.created_at.slice(0, 16).replace("T", " ")}
                  </p>
                </div>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => handleRestore(b.filename)}
                  className="rounded border border-[var(--border-default)] px-2.5 py-1 text-[11px] hover:bg-[var(--bg-hover)]"
                >
                  Restore
                </button>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
};

// 4. Table Builder Modal
export const TableBuilderModal: React.FC<{
  onInsert: (mdTable: string) => void;
  onClose: () => void;
}> = ({ onInsert, onClose }) => {
  const [rows, setRows] = useState(3);
  const [cols, setCols] = useState(3);

  const buildTable = () => {
    const header = `| ${Array.from({ length: cols }, (_, i) => `Column ${i + 1}`).join(" | ")} |`;
    const sep = `| ${Array.from({ length: cols }, () => "---").join(" | ")} |`;
    const body = Array.from(
      { length: rows },
      (_, r) => `| ${Array.from({ length: cols }, (_, c) => `Cell ${r + 1},${c + 1}`).join(" | ")} |`
    ).join("\n");
    return `\n${header}\n${sep}\n${body}\n`;
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div className="w-full max-w-sm rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl space-y-4">
        <div className="flex items-center justify-between">
          <h2 className="flex items-center gap-1.5 text-sm font-semibold">
            <Table2 className="h-4 w-4 text-[var(--accent-primary)]" /> Insert Markdown Table
          </h2>
          <button type="button" onClick={onClose}>
            <X className="h-4 w-4" />
          </button>
        </div>
        <div className="grid grid-cols-2 gap-3 text-xs">
          <label className="space-y-1">
            <span className="font-medium">Rows (2–10)</span>
            <input
              type="number"
              min={2}
              max={10}
              value={rows}
              onChange={(e) => setRows(Math.max(2, Math.min(10, Number(e.target.value) || 2)))}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5"
            />
          </label>
          <label className="space-y-1">
            <span className="font-medium">Columns (2–8)</span>
            <input
              type="number"
              min={2}
              max={8}
              value={cols}
              onChange={(e) => setCols(Math.max(2, Math.min(8, Number(e.target.value) || 2)))}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5"
            />
          </label>
        </div>
        <div className="flex justify-end gap-2">
          <button type="button" onClick={onClose} className="rounded border px-3 py-1.5 text-xs">
            Cancel
          </button>
          <button
            type="button"
            onClick={() => {
              onInsert(buildTable());
              onClose();
            }}
            className="rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
          >
            Insert Table
          </button>
        </div>
      </div>
    </div>
  );
};

// 5. Smart Paste Modal
export const SmartPasteModal: React.FC<{
  onInsert: (text: string) => void;
  onClose: () => void;
}> = ({ onInsert, onClose }) => {
  const [raw, setRaw] = useState("");
  const detected = !raw.trim()
    ? "Empty"
    : /^https?:\/\/\S+$/i.test(raw.trim())
    ? "Web URL"
    : /<[a-z][\s\S]*>/i.test(raw)
    ? "HTML"
    : /(^#|\*\*|\[.*\]\(.*\))/m.test(raw)
    ? "Markdown"
    : "Plain Text";

  const convertToMarkdown = (src: string) => {
    const trimmed = src.trim();
    if (/^https?:\/\/\S+$/i.test(trimmed)) {
      return `[${trimmed}](${trimmed})`;
    }
    return src
      .replace(/<h1[^>]*>(.*?)<\/h1>/gi, "# $1\n\n")
      .replace(/<h2[^>]*>(.*?)<\/h2>/gi, "## $1\n\n")
      .replace(/<(strong|b)[^>]*>(.*?)<\/\1>/gi, "**$2**")
      .replace(/<(em|i)[^>]*>(.*?)<\/\1>/gi, "*$2*")
      .replace(/<p[^>]*>(.*?)<\/p>/gi, "$1\n\n")
      .replace(/<br\s*\/?>/gi, "\n")
      .replace(/<[^>]+>/g, "")
      .trim();
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div className="w-full max-w-lg rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl space-y-3">
        <div className="flex items-center justify-between">
          <h2 className="flex items-center gap-1.5 text-sm font-semibold">
            <ClipboardPaste className="h-4 w-4 text-[var(--accent-primary)]" />
            Smart Paste
            <span className="ml-1 rounded bg-[var(--accent-subtle)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--accent-primary)]">
              Detected: {detected}
            </span>
          </h2>
          <button type="button" onClick={onClose}>
            <X className="h-4 w-4" />
          </button>
        </div>
        <textarea
          autoFocus
          value={raw}
          onChange={(e) => setRaw(e.target.value)}
          rows={6}
          placeholder="Paste HTML, a URL, Markdown, or plain text…"
          className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] p-2.5 text-xs outline-none"
        />
        <div className="flex justify-end gap-2 text-xs">
          <button type="button" onClick={onClose} className="rounded border px-3 py-1.5">
            Cancel
          </button>
          <button
            type="button"
            disabled={!raw.trim()}
            onClick={() => {
              onInsert(raw.replace(/<[^>]+>/g, ""));
              onClose();
            }}
            className="rounded border border-[var(--border-default)] px-3 py-1.5 disabled:opacity-50"
          >
            Insert Plain Text
          </button>
          <button
            type="button"
            disabled={!raw.trim()}
            onClick={() => {
              onInsert(convertToMarkdown(raw));
              onClose();
            }}
            className="rounded bg-[var(--accent-primary)] px-3 py-1.5 font-medium text-[var(--text-on-accent)] disabled:opacity-50"
          >
            Insert as Markdown
          </button>
        </div>
      </div>
    </div>
  );
};
