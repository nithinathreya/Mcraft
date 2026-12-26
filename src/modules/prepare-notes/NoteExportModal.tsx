import React, { useState } from "react";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import { Copy, Download, Loader2, Presentation, X } from "lucide-react";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type { NoteFolderRecord, PreparedNoteRecord } from "@/lib/types";
import { formatNoteError, NOTE_EXPORT_FORMATS } from "./notesBridge";

interface NoteExportModalProps {
  note: PreparedNoteRecord;
  markdown: string;
  activeFolder: NoteFolderRecord | null;
  onClose: () => void;
  onSuccess: (msg: string) => void;
  onSentToSlideshow: (deckId: string) => void;
}

const STYLE_PRESETS = [
  { id: "classic", label: "Classic Book" },
  { id: "modern", label: "Modern Essay" },
  { id: "academic", label: "Academic Paper" },
  { id: "manuscript", label: "Manuscript" },
];

const EXTRA_FORMATS = [
  { id: "print-html", label: "Print-Ready HTML (.html)", ext: "html", note: "CSS print media stylesheet with clean page breaks" },
  { id: "xhtml", label: "ePub XHTML (.xhtml)", ext: "xhtml", note: "Standards-compliant XHTML chapter for e-readers" },
];

export const NoteExportModal: React.FC<NoteExportModalProps> = ({
  note,
  markdown,
  activeFolder,
  onClose,
  onSuccess,
  onSentToSlideshow,
}) => {
  const allFormats = [...NOTE_EXPORT_FORMATS, ...EXTRA_FORMATS];
  const [scope, setScope] = useState<"note" | "folder">("note");
  const [format, setFormat] = useState("pdf");
  const [stylePreset, setStylePreset] = useState("classic");
  const [customCss, setCustomCss] = useState("");
  const [printMarkup, setPrintMarkup] = useState(false);
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const selected = allFormats.find((f) => f.id === format) ?? allFormats[0];

  const handleExport = async () => {
    setBusy(true);
    setError(null);
    try {
      const baseTitle =
        scope === "folder" && activeFolder ? activeFolder.payload.name : note.payload.title;
      const safeName = baseTitle.replace(/[^a-zA-Z0-9_-]+/g, "_");
      const defaultName = `${safeName}.${selected.ext}`;
      let destPath: string | null = defaultName;
      if (isTauriRuntime()) {
        destPath = await saveDialog({
          defaultPath: defaultName,
          filters: [{ name: selected.label, extensions: [selected.ext] }],
        });
      }
      if (!destPath) {
        setBusy(false);
        return;
      }
      const targetId = scope === "folder" && activeFolder ? activeFolder.id : note.id;
      const res = await tauriApi.exportCompiledNotes({
        scope,
        targetId,
        format,
        stylePreset,
        customCss,
        destPath,
        printMarkup,
        password: password.trim() || undefined,
      });
      onSuccess(
        `Exported ${scope === "folder" ? "compiled folder" : "note"} as ${format.toUpperCase()} (${Math.max(1, Math.round(res.bytes / 1024))} KB) → ${res.path}`
      );
      onClose();
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleCopyClean = async () => {
    const clean = markdown
      .replace(/%%[\s\S]*?%%/g, "")
      .replace(/\+\+[\s\S]*?\+\+/g, "")
      .trim();
    try {
      await navigator.clipboard.writeText(clean);
      onSuccess("Copied clean note Markdown (annotations stripped) to clipboard.");
    } catch {
      setError("Clipboard copy failed.");
    }
  };

  const handleSendToSlides = async () => {
    setBusy(true);
    setError(null);
    try {
      const deckId = await tauriApi.sendNoteToSlideshow(note.id, "deckcraft");
      onSuccess(`Created Slide Show deck from "${note.payload.title}".`);
      onSentToSlideshow(deckId);
      onClose();
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div className="w-full max-w-lg rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-base font-semibold">Export MCraft Note Document</h2>
            <p className="text-xs text-[var(--text-muted)]">
              Excludes Material sheets and strips %%comment%% / ++annotation++ notes automatically
            </p>
          </div>
          <button type="button" onClick={onClose} className="rounded p-1 hover:bg-[var(--bg-hover)]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3 text-xs">
          {/* Scope */}
          {activeFolder && (
            <div className="flex gap-2">
              <button
                type="button"
                onClick={() => setScope("note")}
                className={`flex-1 rounded border px-3 py-1.5 font-medium ${
                  scope === "note"
                    ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                    : "border-[var(--border-default)]"
                }`}
              >
                Current Note
              </button>
              <button
                type="button"
                onClick={() => setScope("folder")}
                className={`flex-1 rounded border px-3 py-1.5 font-medium ${
                  scope === "folder"
                    ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                    : "border-[var(--border-default)]"
                }`}
              >
                Compiled Folder: {activeFolder.payload.name}
              </button>
            </div>
          )}

          <label className="block space-y-1">
            <span className="font-medium text-[var(--text-secondary)]">Format</span>
            <select
              value={format}
              onChange={(e) => setFormat(e.target.value)}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2"
            >
              {allFormats.map((f) => (
                <option key={f.id} value={f.id}>
                  {f.label}
                </option>
              ))}
            </select>
            <p className="text-[11px] text-[var(--text-muted)]">{selected.note}</p>
          </label>

          {(format === "html" || format === "print-html" || format === "xhtml") && (
            <div className="space-y-2">
              <label className="block space-y-1">
                <span className="font-medium text-[var(--text-secondary)]">Style Preset</span>
                <select
                  value={stylePreset}
                  onChange={(e) => setStylePreset(e.target.value)}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
                >
                  {STYLE_PRESETS.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.label}
                    </option>
                  ))}
                </select>
              </label>
              <label className="block space-y-1">
                <span className="font-medium text-[var(--text-secondary)]">
                  Custom CSS (Optional)
                </span>
                <textarea
                  rows={2}
                  value={customCss}
                  onChange={(e) => setCustomCss(e.target.value)}
                  placeholder="body { font-size: 14px; }"
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] p-2 font-mono text-[11px]"
                />
              </label>
            </div>
          )}

          {format === "pdf" && (
            <label className="flex items-center gap-2">
              <input
                type="checkbox"
                checked={printMarkup}
                onChange={(e) => setPrintMarkup(e.target.checked)}
              />
              <span>Print Markup (include tracked changes &amp; review comments)</span>
            </label>
          )}

          {format === "docx" && (
            <label className="block space-y-1">
              <span className="font-medium text-[var(--text-secondary)]">
                Optional Document Password
              </span>
              <input
                type="password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder="Leave blank for unencrypted .docx"
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              />
            </label>
          )}
        </div>

        {error && (
          <div className="rounded border border-rose-300 bg-rose-50 px-3 py-2 text-xs text-rose-800">
            {error}
          </div>
        )}

        <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
          <div className="flex gap-1.5">
            <button
              type="button"
              disabled={busy}
              onClick={handleSendToSlides}
              className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] px-2.5 py-1.5 text-xs hover:bg-[var(--bg-hover)]"
            >
              <Presentation className="h-3.5 w-3.5" /> → Slides
            </button>
            <button
              type="button"
              onClick={handleCopyClean}
              className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] px-2.5 py-1.5 text-xs hover:bg-[var(--bg-hover)]"
            >
              <Copy className="h-3.5 w-3.5" /> Copy Clean
            </button>
          </div>
          <div className="flex gap-2">
            <button
              type="button"
              onClick={onClose}
              className="rounded border border-[var(--border-default)] px-3 py-1.5 text-xs"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={handleExport}
              className="inline-flex items-center gap-1.5 rounded bg-[var(--accent-primary)] px-3.5 py-1.5 text-xs font-medium text-[var(--text-on-accent)] disabled:opacity-50"
            >
              {busy ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Download className="h-3.5 w-3.5" />}
              Export {format.toUpperCase()}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
