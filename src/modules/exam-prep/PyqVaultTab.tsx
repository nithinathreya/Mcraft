import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  CheckCircle2,
  ExternalLink,
  FileText,
  FolderOpen,
  Loader2,
  RefreshCw,
  Search,
  X,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { isTauriRuntime, openInAppPortal, shouldUseRemoteOrTauri, tauriApi } from "@/lib/tauriApi";
import type {
  IndianExamBoardSpec,
  JsonDocument,
  PyqPaperPayload,
} from "@/lib/types";
import { PyqPdfCanvasViewer } from "./PyqPdfCanvasViewer";

interface PyqVaultTabProps {
  boardCode: string;
  gradeOrExam: string;
  activeBoard?: IndianExamBoardSpec;
  onToast: (msg: string) => void;
}

export const PyqVaultTab: React.FC<PyqVaultTabProps> = ({
  boardCode,
  gradeOrExam,
  activeBoard,
  onToast,
}) => {
  const [papers, setPapers] = useState<JsonDocument<PyqPaperPayload>[]>([]);
  const [loading, setLoading] = useState(true);
  const [syncing, setSyncing] = useState(false);
  const [syncingGit, setSyncingGit] = useState(false);
  const [importing, setImporting] = useState(false);
  const [fetchingKey, setFetchingKey] = useState<string | null>(null);
  const [viewer, setViewer] = useState<{
    paperId: string;
    title: string;
    dataUrl: string;
    localPath?: string | null;
    sourceUrl?: string | null;
    parsedCount: number;
    languageCode?: string;
  } | null>(null);
  const [query, setQuery] = useState("");
  const [yearFilter, setYearFilter] = useState<string>("all");
  const [sourceKind, setSourceKind] = useState<"all" | "pyq" | "ncert">("all");

  const loadSeqRef = useRef(0);

  const loadPapers = useCallback(async () => {
    const seq = ++loadSeqRef.current;
    try {
      const list = await tauriApi.listPyqPapers({
        boardCode,
        gradeOrExam,
      });
      if (seq === loadSeqRef.current) setPapers(list);
    } catch {
      if (seq === loadSeqRef.current) setPapers([]);
    } finally {
      if (seq === loadSeqRef.current) setLoading(false);
    }
  }, [boardCode, gradeOrExam]);

  useEffect(() => {
    setLoading(true);
    loadPapers();
  }, [loadPapers]);

  const handleSync = async () => {
    setSyncing(true);
    try {
      const res = await tauriApi.syncOfficialPyqIndex({
        boardCode,
        gradeOrExam,
        fromYear: 2015,
        toYear: new Date().getFullYear(),
      });
      await loadPapers();
      onToast(
        res.warning
          ? `Indexed ${res.saved_count} official entries. ${res.warning}`
          : `Indexed ${res.saved_count} official PYQ entries for ${boardCode} (${gradeOrExam}).`
      );
    } catch (err) {
      onToast(`PYQ sync failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setSyncing(false);
    }
  };

  const handleSyncGit = async () => {
    setSyncingGit(true);
    try {
      const res = await tauriApi.syncGithubPyqIndex({
        boardCode,
        gradeOrExam,
        fromYear: 2015,
        toYear: new Date().getFullYear(),
      });
      await loadPapers();
      onToast(
        res.warning
          ? res.warning
          : `Fetched ${res.saved_count} direct PDFs from GitHub (${boardCode === "CBSE" && gradeOrExam === "10" ? "boards10" : "ALL-PYQ-Papers"}) for ${boardCode}.`
      );
    } catch (err) {
      onToast(`Fetch PDF-Git failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setSyncingGit(false);
    }
  };

  const handleImportPair = async () => {
    if (!isTauriRuntime()) {
      onToast("PDF import requires the desktop MCraft app.");
      return;
    }
    setImporting(true);
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const paperPath = await open({
        title: "Select Question Paper PDF",
        filters: [{ name: "PDF", extensions: ["pdf"] }],
      });
      if (!paperPath || Array.isArray(paperPath)) return;

      const keyPath = await open({
        title: "Select Official Answer Key PDF (Optional)",
        filters: [{ name: "PDF", extensions: ["pdf"] }],
      });

      const doc = await tauriApi.importPyqPdfPair(
        {
          board_code: boardCode,
          state_code: activeBoard?.state_code ?? null,
          grade_or_exam: gradeOrExam,
          subject_code: gradeOrExam === "NEET_UG" ? "PCB" : gradeOrExam.startsWith("JEE") ? "PCM" : "PHY",
          year: new Date().getFullYear(),
          session_or_set: "Imported Set",
        },
        paperPath,
        typeof keyPath === "string" ? keyPath : null
      );
      await loadPapers();
      onToast(
        `Imported PDF pair (${doc.payload.parsed_question_ids.length} questions parsed & aligned).`
      );
    } catch (err) {
      onToast(`Import failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setImporting(false);
    }
  };

  const handleOpenLink = useCallback(
    async (url: string, label: string) => {
      try {
        await openInAppPortal(url, `${boardCode} • ${label}`);
      } catch (err) {
        onToast(`Could not open ${label}: ${err instanceof Error ? err.message : String(err)}`);
      }
    },
    [boardCode, onToast]
  );

  const handleFetchPdf = useCallback(
    async (doc: JsonDocument<PyqPaperPayload>, kind: "paper" | "answer_key") => {
      const p = doc.payload;
      const url = kind === "answer_key" ? p.answer_key_url : p.source_url;
      const label = kind === "answer_key" ? "Answer Key" : "Question Paper";
      if (!shouldUseRemoteOrTauri()) {
        if (url) window.open(url, "_blank", "noopener,noreferrer");
        return;
      }
      const key = `${doc.id}:${kind}`;
      setFetchingKey(key);
      try {
        const res = await tauriApi.fetchPyqPdfAndIngest(doc.id, kind, url);
        await loadPapers();
        setViewer({
          paperId: `${doc.id}:${kind}`,
          title: `${p.board_code} ${p.subject_code} ${p.year} — ${label}`,
          dataUrl: res.data_url,
          localPath: res.local_path,
          sourceUrl: res.resolved_pdf_url || url,
          parsedCount: res.parsed_questions_count,
          languageCode: p.language_code,
        });
        if (!res.already_cached && res.parsed_questions_count > 0) {
          onToast(
            `Fetched PDF${res.watermark_cleaned ? " (watermark cleaned)" : ""} & added ${res.parsed_questions_count} PYQ questions to the Exam Paper Engine.`
          );
        } else if (!res.already_cached && kind === "answer_key") {
          onToast(
            `Fetched official Answer Key PDF${res.watermark_cleaned ? " (watermark cleaned)" : ""} & aligned available PYQ answers.`
          );
        } else if (!res.already_cached && res.watermark_cleaned) {
          onToast("Watermark removed before display.");
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        onToast(`Direct PDF fetch failed: ${msg}`);
        if (url) {
          await openInAppPortal(url, `${boardCode} • ${label}`).catch(() => {});
        }
      } finally {
        setFetchingKey(null);
      }
    },
    [boardCode, loadPapers, onToast]
  );

  const years = useMemo(() => {
    const uniq = new Set(papers.map((p) => String(p.payload.year)));
    return Array.from(uniq).sort((a, b) => Number(b) - Number(a));
  }, [papers]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return papers.filter((p) => {
      if (yearFilter !== "all" && String(p.payload.year) !== yearFilter) return false;
      if (sourceKind !== "all") {
        const isNcert =
          p.payload.session_or_set.toLowerCase().includes("ncert") ||
          p.payload.board_code.toUpperCase() === "NCERT";
        if (sourceKind === "ncert" && !isNcert) return false;
        if (sourceKind === "pyq" && isNcert) return false;
      }
      if (!q) return true;
      return (
        p.payload.subject_code.toLowerCase().includes(q) ||
        p.payload.session_or_set.toLowerCase().includes(q) ||
        String(p.payload.year).includes(q)
      );
    });
  }, [papers, query, yearFilter, sourceKind]);

  return (
    <div className="space-y-4">
      <SurfaceCard className="p-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              PYQ & Official Answer Key Vault
            </h3>
            <p className="text-xs text-[var(--text-secondary)]">
              {activeBoard?.name ?? boardCode} • {activeBoard?.adapter_mode === "direct_html_pdf" ? "Direct Portal Indexer" : "Portal-Assisted Capture"} • 2015–{new Date().getFullYear()}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {activeBoard?.official_pyq_portal && (
              <button
                type="button"
                onClick={() => handleOpenLink(activeBoard.official_pyq_portal, "Official Portal")}
                className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-3 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-canvas)]"
              >
                <ExternalLink className="h-3.5 w-3.5" />
                Official Portal
              </button>
            )}
            <button
              type="button"
              onClick={handleImportPair}
              disabled={importing}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-3 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-subtle)] disabled:opacity-60"
            >
              <FolderOpen className="h-3.5 w-3.5" />
              {importing ? "Importing…" : "Import PDF Pair"}
            </button>
            <button
              type="button"
              onClick={handleSyncGit}
              disabled={syncingGit}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-emerald-600/40 bg-emerald-500/10 px-3 text-xs font-medium text-emerald-800 hover:bg-emerald-500/20 disabled:opacity-60 dark:text-emerald-300"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${syncingGit ? "animate-spin" : ""}`} />
              {syncingGit ? "Fetching Git…" : "Fetch PDF-Git"}
            </button>
            <button
              type="button"
              onClick={handleSync}
              disabled={syncing}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[var(--accent-primary)] px-3 text-xs font-medium text-white hover:opacity-90 disabled:opacity-60"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${syncing ? "animate-spin" : ""}`} />
              {syncing ? "Syncing…" : "Sync Official Index"}
            </button>
          </div>
        </div>

        <div className="mt-3 flex flex-wrap items-center gap-2">
          <div className="relative w-full flex-1 sm:w-auto sm:min-w-[200px]">
            <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-[var(--text-muted)]" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Filter by subject, year, or set…"
              className="h-8 w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] pl-8 pr-3 text-xs text-[var(--text-primary)] outline-none focus:border-[var(--accent-primary)]"
            />
          </div>
          <div className="flex flex-wrap items-center gap-1">
            {(
              [
                ["all", "All Sources"],
                ["pyq", "Board/JEE/NEET PYQs"],
                ["ncert", "NCERT Q&A"],
              ] as const
            ).map(([k, lbl]) => (
              <button
                key={k}
                type="button"
                onClick={() => setSourceKind(k)}
                className={`h-7 rounded-md px-2.5 text-[11px] font-medium ${
                  sourceKind === k
                    ? "bg-[var(--accent-subtle)] text-[var(--accent-primary)] ring-1 ring-[var(--accent-primary)]/40"
                    : "bg-[var(--bg-subtle)] text-[var(--text-secondary)]"
                }`}
              >
                {lbl}
              </button>
            ))}
            <button
              type="button"
              onClick={() => setYearFilter("all")}
              className={`h-7 rounded-md px-2.5 text-[11px] font-medium ${
                yearFilter === "all"
                  ? "bg-[var(--accent-primary)] text-white"
                  : "bg-[var(--bg-subtle)] text-[var(--text-secondary)]"
              }`}
            >
              All Years
            </button>
            {years.slice(0, 6).map((yr) => (
              <button
                key={yr}
                type="button"
                onClick={() => setYearFilter(yr)}
                className={`h-7 rounded-md px-2.5 text-[11px] font-medium ${
                  yearFilter === yr
                    ? "bg-[var(--accent-primary)] text-white"
                    : "bg-[var(--bg-subtle)] text-[var(--text-secondary)]"
                }`}
              >
                {yr}
              </button>
            ))}
          </div>
        </div>
      </SurfaceCard>

      {loading ? (
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3" aria-busy="true">
          {Array.from({ length: 6 }, (_, i) => (
            <div
              key={i}
              className="h-[132px] rounded-[var(--radius-lg)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
            >
              <div className="h-3 w-24 rounded bg-[var(--bg-hover)]" />
              <div className="mt-2 h-4 w-3/4 rounded bg-[var(--bg-hover)]" />
              <div className="mt-2 h-3 w-1/2 rounded bg-[var(--bg-hover)]" />
              <div className="mt-4 flex gap-2 border-t border-[var(--border-subtle)] pt-3">
                <div className="h-7 w-28 rounded bg-[var(--bg-hover)]" />
                <div className="h-7 w-24 rounded bg-[var(--bg-hover)]" />
              </div>
            </div>
          ))}
        </div>
      ) : filtered.length === 0 ? (
        <SurfaceCard className="p-8 text-center">
          <FileText className="mx-auto mb-2 h-8 w-8 text-[var(--text-muted)]" />
          <p className="text-sm font-medium text-[var(--text-primary)]">
            No PYQ papers indexed for {boardCode} ({gradeOrExam}) yet.
          </p>
          <p className="mt-1 text-xs text-[var(--text-secondary)]">
            Click <strong>Sync Official Index</strong> to seed 2015–{new Date().getFullYear()} official entries or <strong>Import PDF Pair</strong> to ingest downloaded papers.
          </p>
        </SurfaceCard>
      ) : (
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
          {filtered.map((doc) => {
            const p = doc.payload;
            return (
              <SurfaceCard key={doc.id} className="flex flex-col justify-between p-4">
                <div>
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <p className="text-xs font-semibold text-[var(--accent-primary)]">
                        {p.year} • {p.session_or_set}
                      </p>
                      <h4 className="mt-0.5 text-sm font-semibold text-[var(--text-primary)]">
                        {p.board_code} {p.subject_code} ({p.grade_or_exam})
                      </h4>
                    </div>
                    {p.verified_official && (
                      <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/10 px-2 py-0.5 text-[10px] font-medium text-emerald-700 dark:text-emerald-300">
                        <CheckCircle2 className="h-3 w-3" />
                        Official
                      </span>
                    )}
                  </div>
                  <p className="mt-2 text-xs text-[var(--text-secondary)]">
                    {p.total_marks} Marks • {p.duration_minutes} mins •{" "}
                    {p.parsed_question_ids.length > 0
                      ? `${p.parsed_question_ids.length} parsed Qs`
                      : "Catalog link ready"}
                  </p>
                </div>

                <div className="mt-3 flex flex-wrap items-center gap-2 border-t border-[var(--border-subtle)] pt-3">
                  {(p.source_url || p.question_paper_pdf_relpath) && (
                    <button
                      type="button"
                      disabled={fetchingKey === `${doc.id}:paper`}
                      onClick={() => handleFetchPdf(doc, "paper")}
                      className="inline-flex h-7 items-center gap-1 rounded-md border border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-2.5 text-[11px] font-medium text-[var(--text-primary)] hover:bg-[var(--bg-canvas)] disabled:opacity-60"
                    >
                      {fetchingKey === `${doc.id}:paper` ? (
                        <Loader2 className="h-3 w-3 animate-spin" />
                      ) : (
                        <FileText className="h-3 w-3" />
                      )}
                      {p.question_paper_pdf_relpath ? "View Paper PDF" : "Fetch Paper PDF"}
                    </button>
                  )}
                  {(p.answer_key_url || p.answer_key_pdf_relpath) && (
                    <button
                      type="button"
                      disabled={fetchingKey === `${doc.id}:answer_key`}
                      onClick={() => handleFetchPdf(doc, "answer_key")}
                      className="inline-flex h-7 items-center gap-1 rounded-md border border-emerald-600/30 bg-emerald-500/10 px-2.5 text-[11px] font-medium text-emerald-700 dark:text-emerald-300 disabled:opacity-60"
                    >
                      {fetchingKey === `${doc.id}:answer_key` ? (
                        <Loader2 className="h-3 w-3 animate-spin" />
                      ) : null}
                      {p.answer_key_pdf_relpath ? "View Key PDF" : "Fetch Key PDF"}
                    </button>
                  )}
                </div>
              </SurfaceCard>
            );
          })}
        </div>
      )}

      {viewer && (
        <div className="fixed inset-0 z-50 flex flex-col bg-[var(--bg-canvas)]">
          <div
            data-tauri-drag-region
            className="flex min-h-12 shrink-0 items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-elevated)] pb-2 pl-3 pr-3 pt-[max(0.5rem,var(--safe-top))] sm:pl-20 sm:pr-4 sm:py-0"
          >
            <div className="min-w-0 flex items-center gap-2.5">
              <FileText className="h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
              <span className="truncate text-xs font-semibold text-[var(--text-primary)]">
                {viewer.title}
              </span>
              {viewer.parsedCount > 0 && (
                <span className="shrink-0 rounded-full bg-emerald-500/10 px-2 py-0.5 text-[10px] font-medium text-emerald-700 dark:text-emerald-300">
                  {viewer.parsedCount} Qs in Engine
                </span>
              )}
            </div>
            <div className="flex items-center gap-2">
              {viewer.sourceUrl && (
                <button
                  type="button"
                  onClick={() => handleOpenLink(viewer.sourceUrl!, "Source PDF")}
                  className="inline-flex h-7 items-center gap-1 rounded-md border border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-2.5 text-[11px] font-medium text-[var(--text-primary)]"
                >
                  <ExternalLink className="h-3 w-3" />
                  Open Portal
                </button>
              )}
              <button
                type="button"
                onClick={() => setViewer(null)}
                className="inline-flex h-7 w-7 items-center justify-center rounded-md border border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-[var(--text-primary)] hover:bg-[var(--bg-canvas)]"
                aria-label="Close PDF viewer"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
          <PyqPdfCanvasViewer
            dataUrl={viewer.dataUrl}
            paperId={viewer.paperId}
            title={viewer.title}
            languageCode={viewer.languageCode}
            localPdfPath={viewer.localPath}
          />
        </div>
      )}
    </div>
  );
};
