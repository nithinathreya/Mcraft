import React, { useState } from "react";
import { X, FileCode2, Files, Download } from "lucide-react";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";

interface StandaloneExportModalProps {
  open: boolean;
  onClose: () => void;
  testId: string;
  examTitle: string;
  onToast: (msg: string) => void;
}

export const StandaloneExportModal: React.FC<StandaloneExportModalProps> = ({
  open,
  onClose,
  testId,
  examTitle,
  onToast,
}) => {
  const [setLabels, setSetLabels] = useState("Set A, Set B, Set C");
  const [busy, setBusy] = useState(false);

  if (!open) return null;

  const safeBase = (examTitle || "mcraft-quiz").replace(/[^a-z0-9_-]/gi, "_");

  const handleExportHtml = async () => {
    setBusy(true);
    try {
      if (!isTauriRuntime()) {
        onToast("Standalone HTML file save requires desktop runtime.");
        return;
      }
      const { save } = await import("@tauri-apps/plugin-dialog");
      const dest = await save({
        defaultPath: `${safeBase}_OfflineQuiz.html`,
        filters: [{ name: "HTML Quiz", extensions: ["html"] }],
      });
      if (!dest) return;
      const saved = await tauriApi.exportStandaloneQuizHtml(testId, dest);
      onToast(`Exported standalone offline HTML quiz to ${saved}`);
      onClose();
    } catch (err) {
      onToast(`HTML export failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleExportMultiSetPdf = async () => {
    setBusy(true);
    try {
      if (!isTauriRuntime()) {
        onToast("Multi-set PDF export requires desktop runtime.");
        return;
      }
      const { open: openDialog } = await import("@tauri-apps/plugin-dialog");
      const dir = await openDialog({ directory: true, title: "Select Folder for Shuffled Exam Sets" });
      if (!dir || typeof dir !== "string") return;
      const labels = setLabels
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean);
      const files = await tauriApi.exportShuffledExamSetsPdf(testId, labels, dir);
      onToast(`Generated ${files.length} PDF files (${labels.join(", ")} + Answer Keys).`);
      onClose();
    } catch (err) {
      onToast(`Multi-set PDF failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleExportJson = async () => {
    setBusy(true);
    try {
      const json = await tauriApi.exportExamJson(testId);
      const blob = new Blob([json], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${safeBase}.json`;
      a.click();
      URL.revokeObjectURL(url);
      onToast("Exported Refloow-compatible JSON backup.");
    } catch (err) {
      onToast(`JSON export failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs">
      <div className="w-full max-w-lg rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] shadow-2xl">
        <div className="flex items-center justify-between border-b border-[var(--border-default)] px-5 py-3.5">
          <div>
            <h2 className="text-sm font-semibold">Export Quiz &amp; Shuffled Exam Sets</h2>
            <p className="text-xs text-[var(--text-muted)]">{examTitle}</p>
          </div>
          <button type="button" onClick={onClose} className="rounded p-1 hover:bg-[var(--bg-hover)]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-4 p-5 text-xs">
          <div className="space-y-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-4">
            <div className="flex items-center gap-2 font-semibold text-[var(--text-primary)]">
              <FileCode2 className="h-4 w-4 text-[var(--accent-primary)]" />
              Single-File Offline HTML Quiz
            </div>
            <p className="text-[var(--text-secondary)]">
              Zero-dependency `.html` file with dark/light mode, timer, shuffling, partial credit, instant feedback &amp; JSON score export. Share via USB/LAN/WhatsApp.
            </p>
            <button
              type="button"
              disabled={busy}
              onClick={handleExportHtml}
              className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3.5 py-1.5 font-semibold text-[var(--text-on-accent)] disabled:opacity-50"
            >
              Export Standalone HTML
            </button>
          </div>

          <div className="space-y-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-4">
            <div className="flex items-center gap-2 font-semibold text-[var(--text-primary)]">
              <Files className="h-4 w-4 text-emerald-600" />
              Multi-Set Shuffled PDF Papers + Answer Keys
            </div>
            <p className="text-[var(--text-secondary)]">
              Anti-cheating deterministic shuffles using MCraft&apos;s Rust PRNG. Each set gets its own Answer Key PDF.
            </p>
            <input
              value={setLabels}
              onChange={(e) => setSetLabels(e.target.value)}
              placeholder="Set A, Set B, Set C"
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
            />
            <button
              type="button"
              disabled={busy}
              onClick={handleExportMultiSetPdf}
              className="rounded-[var(--radius-md)] border border-emerald-500 bg-emerald-50 px-3.5 py-1.5 font-semibold text-emerald-800 hover:bg-emerald-100 disabled:opacity-50 dark:bg-emerald-950/60 dark:text-emerald-200"
            >
              Generate Shuffled PDF Sets
            </button>
          </div>

          <div className="flex items-center justify-between rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-4 py-3">
            <span className="font-medium">Refloow-Compatible JSON Export</span>
            <button
              type="button"
              disabled={busy}
              onClick={handleExportJson}
              className="inline-flex items-center gap-1 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-1.5 font-medium hover:bg-[var(--bg-hover)] disabled:opacity-50"
            >
              <Download className="h-3.5 w-3.5" /> Export JSON
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
