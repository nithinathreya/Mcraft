import React, { useRef, useState } from "react";
import { X, Upload, AlertTriangle, CheckCircle2, FileCode2, FileText, FolderOpen, ExternalLink, Database } from "lucide-react";
import { MathText } from "@/components/pdf/MathText";
import { openExternalUrl, tauriApi } from "@/lib/tauriApi";
import type { BulkImportDefaults, BulkParseResult, JsonDocument, NcertQaImportSummary, QuestionPayload } from "@/lib/types";

interface BulkQuestionImportModalProps {
  open: boolean;
  onClose: () => void;
  onImported: (created: JsonDocument<QuestionPayload>[]) => void;
}

const SAMPLE_TEXT = `1. Which planet is known as the Red Planet?
• Earth
• Mars *
• Jupiter
• Venus
Explanation: Iron oxide gives Mars its reddish color.

2. <q>What does this Python code print?</q>
\`\`\`python
print(2 ** 3)
\`\`\`
A. 6
B. 8 *
C. 9
// ** is the exponentiation operator.

3. Select all prime numbers below 6:
- 2 *
- 3 *
- 4
- 5 *`;

export const BulkQuestionImportModal: React.FC<BulkQuestionImportModalProps> = ({
  open,
  onClose,
  onImported,
}) => {
  const [mode, setMode] = useState<"text" | "json" | "quml" | "ncert">("text");
  const [ncertSummary, setNcertSummary] = useState<NcertQaImportSummary | null>(null);
  const [rawInput, setRawInput] = useState("");
  const [defaults, setDefaults] = useState<BulkImportDefaults>({
    grade_level: 10,
    subject_code: "MATH",
    difficulty: "medium",
    blooms_level: "understand",
    language_code: "en",
    marks: 1,
  });
  const [preview, setPreview] = useState<BulkParseResult | null>(null);
  const [parsing, setParsing] = useState(false);
  const [committing, setCommitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  if (!open) return null;

  const handleLoadFile = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      const content = typeof reader.result === "string" ? reader.result : "";
      setRawInput(content);
      setPreview(null);
      setNcertSummary(null);
      const lower = file.name.toLowerCase();
      if (lower.includes(".quml")) {
        setMode("quml");
      } else if (lower.endsWith(".jsonl") || lower.endsWith(".csv")) {
        setMode("ncert");
      } else if (lower.endsWith(".json")) {
        try {
          const parsed = JSON.parse(content);
          setMode(
            parsed && parsed.quml_version
              ? "quml"
              : parsed && parsed.schema === "mcraft_ncert_qa_v1"
              ? "ncert"
              : "json"
          );
        } catch {
          setMode("json");
        }
      } else {
        setMode("text");
      }
    };
    reader.readAsText(file);
    e.target.value = "";
  };

  const insertSnippet = (snippet: string) => {
    setRawInput((prev) => (prev ? `${prev}\n${snippet}` : snippet));
  };

  const handleParse = async () => {
    setError(null);
    if (!rawInput.trim()) return;
    setParsing(true);
    try {
      if (mode === "ncert") {
        const sum = await tauriApi.importNcertQaBundle({
          rawContent: rawInput,
          formatHint: "auto",
          dryRun: true,
        });
        setNcertSummary(sum);
        setPreview(null);
        return;
      }
      const res =
        mode === "text"
          ? await tauriApi.parseBulkQuestionsText(rawInput, defaults)
          : mode === "quml"
          ? await tauriApi
              .importQumlQuestionSet(rawInput, false)
              .then((q) => ({
                parsed: q.valid_questions,
                warnings: q.errors.map((e) => ({
                  question_index: e.row_index,
                  message: `${e.identifier}: ${e.message}`,
                })),
              }))
          : await tauriApi.importRefloowJsonQuestions(rawInput, defaults);
      setPreview(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      setPreview(null);
    } finally {
      setParsing(false);
    }
  };

  const handleCommit = async () => {
    if (mode === "ncert") {
      if (!rawInput.trim()) return;
      setCommitting(true);
      setError(null);
      try {
        const sum = await tauriApi.importNcertQaBundle({
          rawContent: rawInput,
          formatHint: "auto",
          dryRun: false,
        });
        setNcertSummary(sum);
        const refreshed = await tauriApi.listQuestions();
        onImported(refreshed);
        setRawInput("");
        onClose();
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      } finally {
        setCommitting(false);
      }
      return;
    }
    if (!preview || preview.parsed.length === 0) return;
    setCommitting(true);
    setError(null);
    try {
      const created = await tauriApi.commitBulkQuestions(preview.parsed);
      onImported(created);
      setRawInput("");
      setPreview(null);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setCommitting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs">
      <div className="flex max-h-[90vh] w-full max-w-5xl flex-col overflow-hidden rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] shadow-2xl">
        <div className="flex items-center justify-between border-b border-[var(--border-default)] px-5 py-3.5">
          <div>
            <h2 className="text-base font-semibold">Bulk Question Converter</h2>
            <p className="text-xs text-[var(--text-muted)]">
              Paste Refloow text, Refloow JSON, or Sunbird QuML v1.1 JSON (preserves KaTeX, Indic Unicode, LO codes &amp; numerical items)
            </p>
          </div>
          <button
            onClick={onClose}
            className="rounded-[var(--radius-md)] p-1.5 hover:bg-[var(--bg-hover)]"
            aria-label="Close bulk import modal"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="grid flex-1 grid-cols-1 gap-4 overflow-y-auto p-5 lg:grid-cols-2">
          <div className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="inline-flex rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-0.5 text-xs">
                <button
                  type="button"
                  onClick={() => {
                    setMode("text");
                    setPreview(null);
                  }}
                  className={`inline-flex items-center gap-1 rounded px-2.5 py-1 font-medium ${
                    mode === "text" ? "bg-[var(--bg-surface)] shadow-xs" : "text-[var(--text-muted)]"
                  }`}
                >
                  <FileText className="h-3.5 w-3.5" /> Human-Readable
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setMode("json");
                    setPreview(null);
                  }}
                  className={`inline-flex items-center gap-1 rounded px-2.5 py-1 font-medium ${
                    mode === "json" ? "bg-[var(--bg-surface)] shadow-xs" : "text-[var(--text-muted)]"
                  }`}
                >
                  <FileCode2 className="h-3.5 w-3.5" /> Refloow JSON
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setMode("quml");
                    setPreview(null);
                    setNcertSummary(null);
                  }}
                  className={`inline-flex items-center gap-1 rounded px-2.5 py-1 font-medium ${
                    mode === "quml" ? "bg-[var(--bg-surface)] shadow-xs" : "text-[var(--text-muted)]"
                  }`}
                >
                  <Upload className="h-3.5 w-3.5" /> QuML JSON
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setMode("ncert");
                    setPreview(null);
                    setNcertSummary(null);
                  }}
                  className={`inline-flex items-center gap-1 rounded px-2.5 py-1 font-medium ${
                    mode === "ncert" ? "bg-[var(--bg-surface)] shadow-xs" : "text-[var(--text-muted)]"
                  }`}
                >
                  <Database className="h-3.5 w-3.5" /> NCERT Dataset
                </button>
              </div>
              <div className="flex items-center gap-2">
                <input
                  ref={fileInputRef}
                  type="file"
                  accept=".txt,.json,.jsonl,.csv,.quml.json"
                  onChange={handleLoadFile}
                  className="hidden"
                />
                <button
                  type="button"
                  onClick={() => fileInputRef.current?.click()}
                  className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  <FolderOpen className="h-3 w-3" /> Load File
                </button>
                {mode === "text" && (
                  <button
                    type="button"
                    onClick={() => setRawInput(SAMPLE_TEXT)}
                    className="inline-flex items-center gap-1 text-xs font-medium text-[var(--accent-primary)] hover:underline"
                  >
                    <FileText className="h-3 w-3" /> Load Sample
                  </button>
                )}
              </div>
            </div>

            {mode === "ncert" && (
              <div className="space-y-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5 text-[11px]">
                <div className="font-semibold text-[var(--text-primary)]">
                  Curated Open-Source NCERT Datasets (on-demand download &amp; import):
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {[
                    ["KadamParth/Ncert_dataset", "https://huggingface.co/datasets/KadamParth/Ncert_dataset"],
                    ["FoundryAILabs k12-4.9m", "https://huggingface.co/datasets/FoundryAILabs/k12-indian-curriculum-4.9m"],
                    ["neural-arun/neet-bot", "https://github.com/neural-arun/neet-bot"],
                    ["srigalibe/NCERT Maths", "https://github.com/srigalibe/NCERT_India_Grade_Mathematics"],
                    ["Bioicons (MIT/CC0 SVG)", "https://github.com/duerrsimon/bioicons"],
                  ].map(([label, url]) => (
                    <button
                      key={url}
                      type="button"
                      onClick={() => openExternalUrl(url)}
                      className="inline-flex items-center gap-1 rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-0.5 text-[10px] font-medium text-[var(--accent-primary)] hover:underline"
                    >
                      {label} <ExternalLink className="h-2.5 w-2.5" />
                    </button>
                  ))}
                </div>
                {ncertSummary && (
                  <div className="rounded border border-emerald-600/30 bg-emerald-500/10 p-2 text-emerald-900 dark:text-emerald-200">
                    <strong>Dry-Run ({ncertSummary.format_detected.toUpperCase()}):</strong>{" "}
                    {ncertSummary.imported_count} new • {ncertSummary.skipped_duplicates} duplicate(s) skipped •{" "}
                    {ncertSummary.diagrams_validated} diagram(s) validated • {ncertSummary.invalid_count} invalid.
                  </div>
                )}
              </div>
            )}

            {mode === "text" && (
              <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
                <span className="text-[var(--text-muted)]">Syntax helpers:</span>
                {[
                  { label: "<q>...</q>", value: "<q>Multiline stem</q>" },
                  { label: "* Correct", value: "• Option *" },
                  { label: "```code```", value: "```python\nprint('hi')\n```" },
                  { label: "Explanation:", value: "Explanation: Why this answer is right." },
                ].map((chip) => (
                  <button
                    key={chip.label}
                    type="button"
                    onClick={() => insertSnippet(chip.value)}
                    className="rounded-full border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-0.5 font-mono hover:bg-[var(--bg-hover)]"
                  >
                    {chip.label}
                  </button>
                ))}
              </div>
            )}

            <div className="grid grid-cols-3 gap-2 text-xs">
              <label className="space-y-1">
                <span className="text-[var(--text-muted)]">Subject</span>
                <input
                  value={defaults.subject_code ?? "MATH"}
                  onChange={(e) => setDefaults((d) => ({ ...d, subject_code: e.target.value }))}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                />
              </label>
              <label className="space-y-1">
                <span className="text-[var(--text-muted)]">Grade</span>
                <input
                  type="number"
                  min={1}
                  max={12}
                  value={defaults.grade_level ?? 10}
                  onChange={(e) => setDefaults((d) => ({ ...d, grade_level: Number(e.target.value) }))}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                />
              </label>
              <label className="space-y-1">
                <span className="text-[var(--text-muted)]">Default Marks</span>
                <input
                  type="number"
                  min={0.5}
                  step={0.5}
                  value={defaults.marks ?? 1}
                  onChange={(e) => setDefaults((d) => ({ ...d, marks: Number(e.target.value) }))}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                />
              </label>
            </div>

            <textarea
              value={rawInput}
              onChange={(e) => setRawInput(e.target.value)}
              placeholder={
                mode === "text"
                  ? "1. Enter your question...\n• Option A\n• Option B *\n• Option C\nExplanation: ..."
                  : '[{"question": "2+2=?", "options": ["3","4","5"], "correct": [1]}]'
              }
              className="min-h-[280px] flex-1 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-3 font-mono text-xs leading-relaxed focus:outline-none focus:ring-1 focus:ring-[var(--accent-primary)]"
            />

            <button
              type="button"
              onClick={handleParse}
              disabled={parsing || !rawInput.trim()}
              className="inline-flex items-center justify-center gap-2 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-2 text-xs font-semibold text-[var(--text-on-accent)] disabled:opacity-50"
            >
              {parsing ? "Parsing..." : "Parse & Preview Questions"}
            </button>
          </div>

          <div className="flex flex-col gap-3">
            <div className="flex items-center justify-between">
              <h3 className="text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                Parsed Preview {preview ? `(${preview.parsed.length})` : ""}
              </h3>
              {preview && preview.warnings.length > 0 && (
                <span className="inline-flex items-center gap-1 rounded-full bg-amber-100 px-2 py-0.5 text-[11px] font-medium text-amber-800 dark:bg-amber-950/60 dark:text-amber-300">
                  <AlertTriangle className="h-3 w-3" /> {preview.warnings.length} warning(s)
                </span>
              )}
            </div>

            {error && (
              <div className="rounded-[var(--radius-md)] bg-[var(--status-danger-bg)] px-3 py-2 text-xs text-[var(--status-danger)]">
                {error}
              </div>
            )}

            {preview && preview.warnings.length > 0 && (
              <div className="space-y-1 rounded-[var(--radius-md)] border border-amber-300 bg-amber-50 p-2.5 text-xs text-amber-900 dark:border-amber-800 dark:bg-amber-950/40 dark:text-amber-200">
                {preview.warnings.map((w, i) => (
                  <div key={i} className="flex items-start gap-1.5">
                    <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                    <span>{w.message}</span>
                  </div>
                ))}
              </div>
            )}

            <div className="max-h-[380px] flex-1 space-y-2.5 overflow-y-auto pr-1">
              {!preview ? (
                <div className="flex h-48 items-center justify-center rounded-[var(--radius-md)] border border-dashed border-[var(--border-default)] text-xs text-[var(--text-muted)]">
                  Click &ldquo;Parse &amp; Preview Questions&rdquo; to inspect drafts before saving.
                </div>
              ) : preview.parsed.length === 0 ? (
                <div className="flex h-48 items-center justify-center rounded-[var(--radius-md)] border border-dashed border-[var(--border-default)] text-xs text-[var(--text-muted)]">
                  No numbered questions detected. Start each question with 1., 2., etc.
                </div>
              ) : (
                preview.parsed.map((q, idx) => (
                  <div
                    key={idx}
                    className="space-y-1.5 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2 text-[var(--text-muted)]">
                      <span className="flex flex-wrap items-center gap-1.5 font-semibold text-[var(--text-primary)]">
                        <span>Q{idx + 1}</span>
                        <span className="rounded bg-[var(--bg-surface)] px-1.5 py-0.5 text-[10px] uppercase">
                          {q.question_type}
                        </span>
                        <span className="rounded bg-[var(--bg-surface)] px-1.5 py-0.5 text-[10px] capitalize text-[var(--text-secondary)]">
                          {q.blooms_level}
                        </span>
                        {q.ncert_lo_code && (
                          <span className="rounded bg-[var(--accent-subtle)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--accent-primary)]">
                            {q.ncert_lo_code}
                          </span>
                        )}
                      </span>
                      <span>{q.marks} mark(s)</span>
                    </div>
                    <p className="whitespace-pre-wrap text-[var(--text-primary)]">
                      <MathText text={q.stem} />
                    </p>
                    {q.question_type === "numerical" && q.numerical_answer != null && (
                      <div className="inline-flex items-center gap-1 rounded bg-[var(--status-success-bg)] px-2 py-0.5 font-mono text-[11px] font-medium text-[var(--status-success)]">
                        Answer: {q.numerical_answer} (±{q.numerical_tolerance ?? 0.01})
                      </div>
                    )}
                    {q.code_block && (
                      <pre className="overflow-x-auto rounded bg-slate-900 p-2 font-mono text-[11px] text-slate-100">
                        <code>{q.code_block}</code>
                      </pre>
                    )}
                    <div className="grid grid-cols-1 gap-1 sm:grid-cols-2">
                      {q.options.map((opt, oi) => {
                        const isRight = q.correct_option_indices?.includes(oi);
                        return (
                          <div
                            key={oi}
                            className={`flex items-center gap-1 rounded px-2 py-1 ${
                              isRight
                                ? "bg-[var(--status-success-bg)] font-medium text-[var(--status-success)]"
                                : "bg-[var(--bg-surface)] text-[var(--text-secondary)]"
                            }`}
                          >
                            {isRight && <CheckCircle2 className="h-3 w-3 shrink-0" />}
                            <span>
                              ({String.fromCharCode(65 + oi)}) <MathText text={opt} />
                            </span>
                          </div>
                        );
                      })}
                    </div>
                    {q.explanation && (
                      <p className="text-[11px] italic text-[var(--text-muted)]">
                        Explanation: <MathText text={q.explanation} />
                      </p>
                    )}
                    {q.tags && q.tags.length > 0 && (
                      <div className="flex flex-wrap gap-1">
                        {q.tags.map((tg) => (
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
                ))
              )}
            </div>
          </div>
        </div>

        <div className="flex items-center justify-end gap-2 border-t border-[var(--border-default)] px-5 py-3">
          <button
            type="button"
            onClick={onClose}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-4 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={handleCommit}
            disabled={
              committing ||
              (mode === "ncert"
                ? !ncertSummary || ncertSummary.imported_count === 0
                : !preview || preview.parsed.length === 0)
            }
            className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-1.5 text-xs font-semibold text-[var(--text-on-accent)] disabled:opacity-50"
          >
            <Upload className="h-3.5 w-3.5" />
            {committing
              ? "Importing..."
              : mode === "ncert"
              ? `Import ${ncertSummary?.imported_count ?? 0} Unique Q&A Row(s)`
              : `Import ${preview?.parsed.length ?? 0} Question(s) to Bank`}
          </button>
        </div>
      </div>
    </div>
  );
};
