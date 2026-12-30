import React, { useCallback, useEffect, useState } from "react";
import { Database, Download, Upload, Plus, Search, ChevronDown, Check } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { ResponsiveScrollTable } from "@/components/common/ResponsiveScrollTable";
import { QuestionDiagramRenderer } from "@/components/common/QuestionDiagramRenderer";
import { MathText } from "@/components/pdf/MathText";
import { tauriApi } from "@/lib/tauriApi";
import type {
  JsonDocument,
  NcertQaCoverageRow,
  QuestionBankPayload,
  QuestionPayload,
} from "@/lib/types";

export const QuestionBankManager: React.FC = () => {
  const [banks, setBanks] = useState<JsonDocument<QuestionBankPayload>[]>([]);
  const [activeBankId, setActiveBankId] = useState<string>("");
  const [newBankName, setNewBankName] = useState("");
  const [query, setQuery] = useState("");
  const [typeFilter, setTypeFilter] = useState<string>("all");
  const [diagramFilter, setDiagramFilter] = useState<"all" | "any" | "math" | "chemistry" | "biology">("all");
  const [coverageRows, setCoverageRows] = useState<NcertQaCoverageRow[]>([]);
  const [showCoverage, setShowCoverage] = useState(false);
  const [categoryFilter, setCategoryFilter] = useState<string>("all");
  const [programTagFilter, setProgramTagFilter] = useState<string>("");
  const [taxonomyMatchedBankIds, setTaxonomyMatchedBankIds] = useState<Set<string> | null>(null);
  const [results, setResults] = useState<JsonDocument<QuestionPayload>[]>([]);
  const [interopText, setInteropText] = useState("");
  const [interopMode, setInteropMode] = useState<"xml" | "gift">("xml");
  const [bankMenuOpen, setBankMenuOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const loadBanks = useCallback(async () => {
    const list = await tauriApi.listQuestionBanks();
    setBanks(list);
    tauriApi
      .listNcertQaCoverage()
      .then(setCoverageRows)
      .catch(() => setCoverageRows([]));
  }, []);

  const runSearch = useCallback(async () => {
    const hits = await tauriApi.searchSharedQuestions({
      query,
      bankId: activeBankId || undefined,
    });
    setResults(hits);
  }, [query, activeBankId]);

  useEffect(() => {
    loadBanks();
  }, [loadBanks]);

  useEffect(() => {
    runSearch();
  }, [runSearch]);

  useEffect(() => {
    const hasCat = categoryFilter !== "all";
    const tag = programTagFilter.trim();
    if (!hasCat && !tag) {
      setTaxonomyMatchedBankIds(null);
      return;
    }
    let cancelled = false;
    tauriApi
      .searchByTaxonomy({
        entity_type: "question_bank",
        primary_category: hasCat ? categoryFilter : undefined,
        program_tag: tag || undefined,
      })
      .then((docs) => {
        if (!cancelled) {
          setTaxonomyMatchedBankIds(new Set(docs.map((d) => d.payload.entity_id)));
        }
      })
      .catch(() => {
        if (!cancelled) setTaxonomyMatchedBankIds(new Set());
      });
    return () => {
      cancelled = true;
    };
  }, [categoryFilter, programTagFilter]);

  const handleCreateBank = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newBankName.trim()) return;
    const created = await tauriApi.upsertQuestionBank({
      name: newBankName.trim(),
      subject_code: "MATH",
      grade_level: 10,
      description: "Shared department question bank",
      is_shared: true,
    });
    setBanks((prev) => [created, ...prev]);
    setActiveBankId(created.id);
    setNewBankName("");
  };

  const handleImport = async () => {
    if (!interopText.trim()) return;
    try {
      const imported =
        interopMode === "xml"
          ? await tauriApi.importMoodleXmlQuestions(interopText, activeBankId || undefined)
          : await tauriApi.importGiftQuestions(interopText, activeBankId || undefined);
      setToast(`Imported ${imported.length} question(s) via Moodle ${interopMode.toUpperCase()}.`);
      setInteropText("");
      await runSearch();
    } catch (err) {
      setToast(err instanceof Error ? err.message : String(err));
    }
  };

  const handleExportXml = async () => {
    const xml = await tauriApi.exportMoodleXmlQuestions(activeBankId || undefined);
    const blob = new Blob([xml], { type: "application/xml" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "mcraft-question-bank.xml";
    a.click();
    URL.revokeObjectURL(url);
    setToast("Exported Moodle XML.");
  };

  const handleExportQuml = async () => {
    const activeBank = banks.find((b) => b.id === activeBankId);
    const visible = filteredResults;
    if (visible.length === 0) {
      setToast("No questions in current view to export as QuML.");
      return;
    }
    const quml = await tauriApi.exportQumlQuestionSet({
      setName: activeBank?.payload.name ?? "MCraft Shared Bank",
      questionIds: visible.map((q) => q.id),
      gradeLevel: activeBank?.payload.grade_level ?? null,
      subjectCode: activeBank?.payload.subject_code ?? null,
    });
    const blob = new Blob([JSON.stringify(quml, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "mcraft-question-bank.quml.json";
    a.click();
    URL.revokeObjectURL(url);
    setToast(`Exported ${visible.length} question(s) as QuML v1.1 JSON.`);
  };

  const filteredResults = results.filter((q) => {
    if (typeFilter !== "all" && q.payload.question_type !== typeFilter) return false;
    if (diagramFilter !== "all") {
      const d = q.payload.diagram;
      if (!d) return false;
      if (diagramFilter !== "any") {
        const subj =
          d.kind === "excalidraw"
            ? d.subject
            : d.kind === "geometry"
            ? "math"
            : d.kind === "biology"
            ? "biology"
            : "general";
        if (subj !== diagramFilter) return false;
      }
    }
    if (taxonomyMatchedBankIds && q.payload.bank_id && !taxonomyMatchedBankIds.has(q.payload.bank_id)) {
      return false;
    }
    const tag = programTagFilter.trim().toLowerCase();
    if (tag) {
      const hasTag = (q.payload.tags ?? []).some((t) => t.toLowerCase().includes(tag));
      const inMatchedBank = Boolean(
        taxonomyMatchedBankIds && q.payload.bank_id && taxonomyMatchedBankIds.has(q.payload.bank_id)
      );
      if (!hasTag && !inMatchedBank) return false;
    }
    return true;
  });

  return (
    <div className="space-y-4">
      <SurfaceCard className="space-y-2.5 p-3.5">
        <div className="flex items-center justify-between gap-2 text-xs">
          <div className="flex min-w-0 flex-1 items-center gap-2">
            <Database className="h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
            <div className="relative min-w-[140px] max-w-[260px] flex-1">
              <button
                type="button"
                aria-label="Select Question Bank"
                aria-haspopup="listbox"
                aria-expanded={bankMenuOpen}
                onClick={() => setBankMenuOpen((o) => !o)}
                className="flex h-8 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
              >
                <span className="truncate">
                  {activeBankId
                    ? (() => {
                        const b = banks.find((x) => x.id === activeBankId);
                        return b ? `${b.payload.name} (${b.payload.subject_code})` : "All Banks";
                      })()
                    : "All Banks"}
                </span>
                <ChevronDown
                  className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                    bankMenuOpen ? "rotate-180" : ""
                  }`}
                />
              </button>
              {bankMenuOpen && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setBankMenuOpen(false)} />
                  <div
                    role="listbox"
                    className="absolute start-0 z-30 mt-1.5 max-h-64 w-64 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                  >
                    <button
                      type="button"
                      role="option"
                      aria-selected={activeBankId === ""}
                      onClick={() => {
                        setActiveBankId("");
                        setBankMenuOpen(false);
                      }}
                      className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                        activeBankId === ""
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span>All Banks</span>
                      {activeBankId === "" && <Check className="h-3.5 w-3.5 shrink-0" />}
                    </button>
                    {banks.map((b) => (
                      <button
                        key={b.id}
                        type="button"
                        role="option"
                        aria-selected={activeBankId === b.id}
                        onClick={() => {
                          setActiveBankId(b.id);
                          setBankMenuOpen(false);
                        }}
                        className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                          activeBankId === b.id
                            ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                            : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                        }`}
                      >
                        <span className="truncate">
                          {b.payload.name} ({b.payload.subject_code})
                        </span>
                        {activeBankId === b.id && <Check className="h-3.5 w-3.5 shrink-0" />}
                      </button>
                    ))}
                  </div>
                </>
              )}
            </div>
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            <button
              type="button"
              onClick={handleExportQuml}
              className="inline-flex h-8 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--accent-primary)]/40 bg-[var(--accent-subtle)] px-2.5 text-xs font-medium text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-[var(--text-on-accent)]"
            >
              <Download className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">Export QuML</span>
              <span className="sm:hidden">QuML</span>
            </button>
            <button
              type="button"
              onClick={handleExportXml}
              className="inline-flex h-8 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
            >
              <Download className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">Export Moodle XML</span>
              <span className="sm:hidden">XML</span>
            </button>
          </div>
        </div>

        <form onSubmit={handleCreateBank} className="flex items-center gap-1.5 border-t border-[var(--border-subtle)] pt-2 text-xs">
          <input
            value={newBankName}
            onChange={(e) => setNewBankName(e.target.value)}
            placeholder="New bank name…"
            className="h-8 min-w-0 flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 placeholder:text-[var(--text-muted)]"
          />
          <button
            type="submit"
            className="inline-flex h-8 shrink-0 items-center gap-1 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
          >
            <Plus className="h-3.5 w-3.5" /> Add Bank
          </button>
        </form>
      </SurfaceCard>

      {toast && (
        <div className="rounded-[var(--radius-sm)] bg-[var(--status-success-bg)] px-3 py-2 text-xs text-[var(--status-success)]">
          {toast}
        </div>
      )}

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
        <SurfaceCard className="space-y-3 p-4 lg:col-span-5">
          <div className="flex items-center justify-between text-xs">
            <span className="font-semibold">Import Moodle XML / GIFT</span>
            <div className="inline-flex rounded-[var(--radius-sm)] border border-[var(--border-default)] p-0.5">
              {(["xml", "gift"] as const).map((m) => (
                <button
                  key={m}
                  type="button"
                  onClick={() => setInteropMode(m)}
                  className={`rounded px-2 py-0.5 uppercase ${
                    interopMode === m ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]" : "text-[var(--text-muted)]"
                  }`}
                >
                  {m}
                </button>
              ))}
            </div>
          </div>
          <textarea
            value={interopText}
            onChange={(e) => setInteropText(e.target.value)}
            rows={6}
            placeholder={
              interopMode === "xml"
                ? "Paste Moodle XML (<quiz><question>...</question></quiz>)…"
                : "Paste GIFT format (Capital of India? {=New Delhi ~Mumbai})…"
            }
            className="w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-2.5 font-mono text-xs"
          />
          <button
            type="button"
            onClick={handleImport}
            disabled={!interopText.trim()}
            className="inline-flex h-8 w-full items-center justify-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-50"
          >
            <Upload className="h-3.5 w-3.5" /> Import {interopMode.toUpperCase()}
          </button>
        </SurfaceCard>

        <SurfaceCard className="space-y-3 p-4 lg:col-span-7">
          <div className="flex items-center gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5">
            <Search className="h-3.5 w-3.5 text-[var(--text-muted)]" />
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search stems, bilingual text, LO codes, or options…"
              className="w-full bg-transparent text-xs focus:outline-none"
            />
          </div>
          <div className="flex flex-wrap items-center gap-1.5 text-[10px]">
            {[
              ["all", "All"],
              ["mcq_single", "MCQ"],
              ["mcq_multi", "Multi-MCQ"],
              ["numerical", "Numerical"],
              ["case_study", "Case Study"],
              ["assertion_reason", "A-R"],
              ["short_answer", "Short"],
            ].map(([val, label]) => (
              <button
                key={val}
                type="button"
                onClick={() => setTypeFilter(val)}
                className={`rounded-full border px-2 py-0.5 font-medium transition ${
                  typeFilter === val
                    ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                    : "border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                }`}
              >
                {label}
              </button>
            ))}
            <select
              aria-label="Filter by primary category"
              value={categoryFilter}
              onChange={(e) => setCategoryFilter(e.target.value)}
              className="ms-auto h-6 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-[10px] text-[var(--text-secondary)]"
            >
              <option value="all">All Categories</option>
              <option value="Question Set">Question Set</option>
              <option value="Practice Worksheet">Practice Worksheet</option>
              <option value="Learning Resource">Learning Resource</option>
              <option value="Teacher CPD">Teacher CPD</option>
            </select>
            <input
              value={programTagFilter}
              onChange={(e) => setProgramTagFilter(e.target.value)}
              placeholder="#program tag…"
              className="h-6 w-28 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-[10px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)]"
            />
          </div>
          <div className="flex flex-wrap items-center justify-between gap-1.5 text-[10px]">
            <div className="flex flex-wrap items-center gap-1">
              <span className="font-semibold text-[var(--text-muted)]">Diagrams:</span>
              {(
                [
                  ["all", "All"],
                  ["any", "Has Diagram"],
                  ["math", "Math"],
                  ["chemistry", "Chemistry"],
                  ["biology", "Biology"],
                ] as const
              ).map(([val, lbl]) => (
                <button
                  key={val}
                  type="button"
                  onClick={() => setDiagramFilter(val)}
                  className={`rounded-full border px-2 py-0.5 font-medium transition ${
                    diagramFilter === val
                      ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                      : "border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                  }`}
                >
                  {lbl}
                </button>
              ))}
            </div>
            <button
              type="button"
              onClick={() => setShowCoverage((v) => !v)}
              className="rounded border border-[var(--border-default)] px-2 py-0.5 font-medium text-[var(--accent-primary)] hover:bg-[var(--bg-hover)]"
            >
              {showCoverage ? "Hide Class 1–12 Matrix" : `Class 1–12 Matrix (${coverageRows.length})`}
            </button>
          </div>
          {showCoverage && (
            <div className="rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2">
              <ResponsiveScrollTable>
                <table className="w-full min-w-[440px] text-left text-[11px]">
                  <thead className="border-b border-[var(--border-subtle)] text-[10px] uppercase text-[var(--text-muted)]">
                    <tr>
                      <th className="px-2 py-1">Class</th>
                      <th className="px-2 py-1">Subject</th>
                      <th className="px-2 py-1 text-right">Questions</th>
                      <th className="px-2 py-1 text-right">Diagrams</th>
                      <th className="px-2 py-1 text-right">Math / Chem / Bio</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[var(--border-subtle)]">
                    {coverageRows.map((row) => (
                      <tr key={`${row.grade_level}-${row.subject_code}`}>
                        <td className="px-2 py-1 font-medium">Class {row.grade_level}</td>
                        <td className="px-2 py-1">{row.subject_code}</td>
                        <td className="px-2 py-1 text-right tabular-nums">{row.question_count}</td>
                        <td className="px-2 py-1 text-right tabular-nums">{row.diagram_count}</td>
                        <td className="px-2 py-1 text-right tabular-nums text-[var(--text-muted)]">
                          {row.math_diagrams} / {row.chemistry_diagrams} / {row.biology_diagrams}
                        </td>
                      </tr>
                    ))}
                    {coverageRows.length === 0 && (
                      <tr>
                        <td colSpan={5} className="px-2 py-3 text-center text-[var(--text-muted)]">
                          No coverage data yet. Seed demo data or import an NCERT Q&amp;A dataset.
                        </td>
                      </tr>
                    )}
                  </tbody>
                </table>
              </ResponsiveScrollTable>
            </div>
          )}
          <div className="max-h-72 divide-y divide-[var(--border-subtle)] overflow-y-auto">
            {filteredResults.map((q) => (
              <div key={q.id} className="space-y-1 py-2.5 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-1 text-[11px] text-[var(--text-muted)]">
                  <span className="flex flex-wrap items-center gap-1.5">
                    <span className="font-medium text-[var(--text-secondary)]">{q.payload.question_type}</span>
                    <span>• {q.payload.subject_code}</span>
                    <span className="capitalize">• {q.payload.blooms_level}</span>
                    {q.payload.ncert_lo_code && (
                      <span className="rounded bg-[var(--accent-subtle)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--accent-primary)]">
                        {q.payload.ncert_lo_code}
                      </span>
                    )}
                  </span>
                  <span className="tabular-nums">{q.payload.marks} marks</span>
                </div>
                <p className="mt-0.5 font-medium">
                  <MathText text={q.payload.stem} />
                </p>
                {q.payload.diagram && (
                  <QuestionDiagramRenderer diagram={q.payload.diagram} mode="question" compact />
                )}
                {q.payload.secondary_stem && (
                  <p className="mt-0.5 text-[var(--text-secondary)]">
                    <MathText text={q.payload.secondary_stem} />
                  </p>
                )}
                {q.payload.question_type === "numerical" && q.payload.numerical_answer != null && (
                  <div className="text-[11px] text-emerald-700 dark:text-emerald-300">
                    Answer: {q.payload.numerical_answer} (±{q.payload.numerical_tolerance ?? 0.01})
                  </div>
                )}
                {q.payload.tags && q.payload.tags.length > 0 && (
                  <div className="flex flex-wrap gap-1 pt-0.5">
                    {q.payload.tags.map((tg) => (
                      <span
                        key={tg}
                        className="rounded-full border border-[var(--border-subtle)] px-1.5 py-0.5 text-[10px] text-[var(--text-muted)]"
                      >
                        #{tg}
                      </span>
                    ))}
                  </div>
                )}
              </div>
            ))}
            {filteredResults.length === 0 && (
              <div className="py-8 text-center text-xs text-[var(--text-muted)]">
                No matching questions found.
              </div>
            )}
          </div>
        </SurfaceCard>
      </div>
    </div>
  );
};
