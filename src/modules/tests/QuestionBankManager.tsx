import React, { useCallback, useEffect, useState } from "react";
import { Database, Download, Upload, Plus, Search, ChevronDown, Check } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type { JsonDocument, QuestionBankPayload, QuestionPayload } from "@/lib/types";

export const QuestionBankManager: React.FC = () => {
  const [banks, setBanks] = useState<JsonDocument<QuestionBankPayload>[]>([]);
  const [activeBankId, setActiveBankId] = useState<string>("");
  const [newBankName, setNewBankName] = useState("");
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<JsonDocument<QuestionPayload>[]>([]);
  const [interopText, setInteropText] = useState("");
  const [interopMode, setInteropMode] = useState<"xml" | "gift">("xml");
  const [bankMenuOpen, setBankMenuOpen] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const loadBanks = useCallback(async () => {
    const list = await tauriApi.listQuestionBanks();
    setBanks(list);
    if (!activeBankId && list.length > 0) setActiveBankId(list[0].id);
  }, [activeBankId]);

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

          <button
            type="button"
            onClick={handleExportXml}
            className="inline-flex h-8 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            <Download className="h-3.5 w-3.5" />
            <span className="hidden sm:inline">Export Moodle XML</span>
            <span className="sm:hidden">Export XML</span>
          </button>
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
              placeholder="Search stems, bilingual text, or options…"
              className="w-full bg-transparent text-xs focus:outline-none"
            />
          </div>
          <div className="max-h-72 divide-y divide-[var(--border-subtle)] overflow-y-auto">
            {results.map((q) => (
              <div key={q.id} className="py-2.5 text-xs">
                <div className="flex items-center justify-between text-[11px] text-[var(--text-muted)]">
                  <span>{q.payload.question_type} • {q.payload.subject_code}</span>
                  <span className="tabular-nums">{q.payload.marks} marks</span>
                </div>
                <p className="mt-0.5 font-medium">{q.payload.stem}</p>
                {q.payload.secondary_stem && (
                  <p className="mt-0.5 text-[var(--text-secondary)]">{q.payload.secondary_stem}</p>
                )}
              </div>
            ))}
            {results.length === 0 && (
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
