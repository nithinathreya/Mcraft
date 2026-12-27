import React, { useEffect, useMemo, useState } from "react";
import { ScanSearch } from "lucide-react";
import { PdfAnnotationStudio } from "@/components/pdf/PdfAnnotationStudio";
import type { MiragePageDocument, MirageRuntimeStatus } from "@/components/pdf/mirageTypes";
import { shouldUseRemoteOrTauri, tauriApi } from "@/lib/tauriApi";
import type { NcertAnnotation, NcertHighlight, NcertMarkup } from "@/lib/types";

function dataUrlToBytes(dataUrl: string): Uint8Array {
  const idx = dataUrl.indexOf(",");
  const b64 = idx >= 0 ? dataUrl.slice(idx + 1) : dataUrl;
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) {
    out[i] = bin.charCodeAt(i);
  }
  return out;
}

interface StoredAnnotations {
  highlights: NcertHighlight[];
  markups: NcertMarkup[];
  annotations: NcertAnnotation[];
}

function loadStored(storageKey: string): StoredAnnotations {
  try {
    const raw = localStorage.getItem(storageKey);
    if (!raw) return { highlights: [], markups: [], annotations: [] };
    const parsed = JSON.parse(raw) as Partial<StoredAnnotations>;
    return {
      highlights: Array.isArray(parsed.highlights) ? parsed.highlights : [],
      markups: Array.isArray(parsed.markups) ? parsed.markups : [],
      annotations: Array.isArray(parsed.annotations) ? parsed.annotations : [],
    };
  } catch {
    return { highlights: [], markups: [], annotations: [] };
  }
}

interface PyqPdfCanvasViewerProps {
  dataUrl: string;
  paperId?: string;
  title?: string;
  languageCode?: string;
  localPdfPath?: string | null;
}

export const PyqPdfCanvasViewer: React.FC<PyqPdfCanvasViewerProps> = ({
  dataUrl,
  paperId = "pyq_default",
  title = "exam-paper",
  languageCode = "en",
  localPdfPath = null,
}) => {
  const storageKey = `mcraft_exam_prep_ann:${paperId}`;
  const [pageNumber, setPageNumber] = useState(1);
  const [viewMode, setViewMode] = useState<"visual" | "flow" | "layout">("visual");
  const [state, setState] = useState<StoredAnnotations>(() => loadStored(storageKey));
  const [mirageStatus, setMirageStatus] = useState<MirageRuntimeStatus | null>(null);
  const [mirageEnabled, setMirageEnabled] = useState(false);
  const [mirageDoc, setMirageDoc] = useState<MiragePageDocument | null>(null);
  const [mirageLoading, setMirageLoading] = useState(false);

  useEffect(() => {
    setPageNumber(1);
    setState(loadStored(storageKey));
    setMirageDoc(null);
  }, [storageKey]);

  useEffect(() => {
    if (!shouldUseRemoteOrTauri()) return;
    tauriApi
      .checkMirageOcrStatus()
      .then(setMirageStatus)
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (!mirageEnabled || viewMode === "visual" || !localPdfPath || !mirageStatus?.mirage_available) {
      setMirageDoc(null);
      return;
    }
    let cancelled = false;
    setMirageLoading(true);
    tauriApi
      .runMiragePdfPageOcr({
        pdfPath: localPdfPath,
        pageNumber,
        langHint: languageCode,
      })
      .then((doc) => {
        if (!cancelled) setMirageDoc(doc);
      })
      .catch(() => {
        if (!cancelled) setMirageDoc(null);
      })
      .finally(() => {
        if (!cancelled) setMirageLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [mirageEnabled, viewMode, localPdfPath, pageNumber, languageCode, mirageStatus?.mirage_available]);

  const persist = (next: StoredAnnotations) => {
    setState(next);
    try {
      localStorage.setItem(storageKey, JSON.stringify(next));
    } catch {
      // ignore storage quota errors
    }
  };

  const pdfBytes = useMemo(() => {
    try {
      return dataUrlToBytes(dataUrl);
    } catch {
      return null;
    }
  }, [dataUrl]);

  if (!pdfBytes) {
    return (
      <div className="flex flex-1 items-center justify-center p-6 text-xs text-rose-700 dark:text-rose-300">
        Could not decode PDF bytes for display.
      </div>
    );
  }

  return (
    <div className="flex h-full min-h-0 flex-1 flex-col bg-[var(--bg-canvas)]">
      {/* Compact NCERT-style reading mode bar */}
      <div className="flex h-9 shrink-0 items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-4 text-xs">
        <div className="flex items-center gap-1.5">
          {(
            [
              { id: "visual", label: "PDF & Highlight" },
              { id: "flow", label: "Clean Reading" },
              { id: "layout", label: "Text Layout" },
            ] as const
          ).map((m) => (
            <button
              key={m.id}
              type="button"
              onClick={() => setViewMode(m.id)}
              className={`h-6 rounded-md px-2.5 text-[11px] font-medium transition ${
                viewMode === m.id
                  ? "bg-[var(--accent-primary)] text-white"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-canvas)] hover:text-[var(--text-primary)]"
              }`}
            >
              {m.label}
            </button>
          ))}
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setMirageEnabled((e) => !e)}
            title={
              mirageStatus?.mirage_available
                ? "Toggle Mirage 22MB Vision + KaTeX OCR Layer"
                : "Enable Mirage 22MB Vision OCR (`pip install cactus-compute`). Falls back to pdf.js + KaTeX automatically."
            }
            className={`inline-flex h-6 items-center gap-1 rounded-md border px-2 text-[10px] font-medium transition ${
              mirageEnabled && mirageStatus?.mirage_available
                ? "border-emerald-600/50 bg-emerald-500/15 text-emerald-800 dark:text-emerald-300"
                : "border-[var(--border-subtle)] bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            <ScanSearch className="h-3 w-3" />
            {mirageLoading ? "Mirage…" : "Mirage + KaTeX"}
          </button>
          <span className="text-[11px] text-[var(--text-muted)]">
            {state.highlights.length} highlights • {state.markups.length} markups • {state.annotations.length} notes
          </span>
        </div>
      </div>

      <div className="min-h-0 flex-1 p-2">
        <PdfAnnotationStudio
          pdfBytes={pdfBytes}
          chapterId={paperId}
          pageNumber={pageNumber}
          onPageChange={setPageNumber}
          highlights={state.highlights}
          markups={state.markups}
          annotations={state.annotations}
          viewMode={viewMode}
          bookLanguageCode={languageCode}
          mirageDoc={mirageDoc}
          defaultExportName={title.replace(/[^\w\-]+/g, "_")}
          mode="study"
          onAddHighlight={(h) =>
            persist({ ...state, highlights: [...state.highlights, h] })
          }
          onDeleteHighlight={(id) =>
            persist({ ...state, highlights: state.highlights.filter((h) => h.id !== id) })
          }
          onSaveMarkup={(m) =>
            persist({ ...state, markups: [...state.markups, m] })
          }
          onUpsertMarkup={(m) => {
            const exists = state.markups.some((x) => x.id === m.id);
            persist({
              ...state,
              markups: exists
                ? state.markups.map((x) => (x.id === m.id ? m : x))
                : [...state.markups, m],
            });
          }}
          onDeleteMarkup={(id) =>
            persist({ ...state, markups: state.markups.filter((m) => m.id !== id) })
          }
          onReplaceChapterState={(highlights, markups) =>
            persist({ ...state, highlights, markups })
          }
          onAddPinnedNote={(page, xPct, yPct, text) => {
            const note: NcertAnnotation = {
              id: `note_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
              chapter_id: paperId,
              page,
              note_text: text,
              x: xPct,
              y: yPct,
              created_at: new Date().toISOString(),
            };
            persist({ ...state, annotations: [...state.annotations, note] });
          }}
        />
      </div>
    </div>
  );
};
