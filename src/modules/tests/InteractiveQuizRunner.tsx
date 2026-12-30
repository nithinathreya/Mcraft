import React, { useCallback, useEffect, useState } from "react";
import {
  Play,
  RotateCcw,
  Clock,
  CheckCircle2,
  XCircle,
  AlertCircle,
  ChevronLeft,
  ChevronRight,
  ChevronDown,
  Check,
  SlidersHorizontal,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { QuestionDiagramRenderer } from "@/components/common/QuestionDiagramRenderer";
import { MathText } from "@/components/pdf/MathText";
import { tauriApi } from "@/lib/tauriApi";
import type {
  QuizAttemptResult,
  QuizSession,
  QuizSessionQuestion,
  StudentPayload,
  JsonDocument,
} from "@/lib/types";

interface InteractiveQuizRunnerProps {
  testId: string;
  examTitle: string;
  cbtMode?: "standard" | "nta";
  onOpenSettings: () => void;
  onToast: (msg: string) => void;
}

const formatSeconds = (sec: number) => {
  const s = Math.max(0, Math.floor(sec));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${String(m).padStart(2, "0")}:${String(r).padStart(2, "0")}`;
};

export const InteractiveQuizRunner: React.FC<InteractiveQuizRunnerProps> = ({
  testId,
  examTitle,
  cbtMode = "standard",
  onOpenSettings,
  onToast,
}) => {
  const [session, setSession] = useState<QuizSession | null>(null);
  const [answers, setAnswers] = useState<Record<string, number[]>>({});
  const [textAnswers, setTextAnswers] = useState<Record<string, string>>({});
  const [revealedHints, setRevealedHints] = useState<Record<string, boolean>>({});
  const [attemptCount, setAttemptCount] = useState(0);
  const [markedForReview, setMarkedForReview] = useState<Record<string, boolean>>({});
  const [visitedIds, setVisitedIds] = useState<Record<string, boolean>>({});
  const [currentIdx, setCurrentIdx] = useState(0);
  const [remaining, setRemaining] = useState<number>(0);
  const [result, setResult] = useState<QuizAttemptResult | null>(null);
  const [students, setStudents] = useState<JsonDocument<StudentPayload>[]>([]);
  const [selectedStudentId, setSelectedStudentId] = useState<string>("");
  const [studentMenuOpen, setStudentMenuOpen] = useState(false);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    tauriApi
      .listStudents()
      .then(setStudents)
      .catch(() => {});
  }, []);

  const submitAttempt = useCallback(
    async (
      activeSession: QuizSession,
      currentAnswers: Record<string, number[]>,
      currentTextAnswers: Record<string, string> = textAnswers
    ) => {
      try {
        const submission = activeSession.questions.map((q) => ({
          question_id: q.question_id,
          selected_indices: currentAnswers[q.question_id] ?? [],
          text_answer: currentTextAnswers[q.question_id]?.trim() || null,
        }));
        const res = await tauriApi.gradeInteractiveQuizAttempt(
          activeSession.test_id,
          activeSession.seed,
          submission,
          selectedStudentId || undefined
        );
        setResult(res);
        setAttemptCount((c) => c + 1);
        void tauriApi.logTelemetryEvent({
          eid: "ASSESS",
          module_id: "tests",
          object_type: "quiz",
          object_id: activeSession.test_id,
          edata: {
            percentage: res.percentage,
            passed: res.passed,
            mode: activeSession.config.mode ?? "practice",
            total_questions: activeSession.questions.length,
          },
        });
        if (selectedStudentId) {
          onToast(`Score (${res.percentage}%) saved to test_submissions.`);
        }
      } catch (err) {
        onToast(`Grading failed: ${err instanceof Error ? err.message : String(err)}`);
      }
    },
    [selectedStudentId, onToast, textAnswers]
  );

  // Countdown timer with auto-submit at 0:00
  useEffect(() => {
    if (!session || result || session.config.total_time_seconds <= 0) return;
    if (remaining <= 0) {
      submitAttempt(session, answers, textAnswers);
      return;
    }
    const id = window.setTimeout(() => setRemaining((r) => r - 1), 1000);
    return () => window.clearTimeout(id);
  }, [session, result, remaining, answers, textAnswers, submitAttempt]);

  const startSession = async () => {
    setLoading(true);
    try {
      const s = await tauriApi.startInteractiveQuizSession(testId);
      setSession(s);
      setAnswers({});
      setTextAnswers({});
      setRevealedHints({});
      setMarkedForReview({});
      setVisitedIds({});
      setCurrentIdx(0);
      setResult(null);
      setRemaining(s.config.total_time_seconds);
    } catch (err) {
      onToast(`Could not start quiz: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setLoading(false);
    }
  };

  const toggleOption = (q: QuizSessionQuestion, optIdx: number) => {
    if (result) return;
    const isMulti = q.question_type === "mcq_multi" || q.correct_option_indices.length >= 2;
    setAnswers((prev) => {
      const cur = prev[q.question_id] ?? [];
      if (isMulti) {
        const next = cur.includes(optIdx)
          ? cur.filter((x) => x !== optIdx)
          : [...cur, optIdx].sort((a, b) => a - b);
        return { ...prev, [q.question_id]: next };
      }
      return { ...prev, [q.question_id]: [optIdx] };
    });
  };

  const evaluateInstantFeedback = (q: QuizSessionQuestion, picked: number[]) => {
    const pSet = new Set(picked);
    const cSet = new Set(q.correct_option_indices);
    if (pSet.size === 0 || cSet.size === 0) return null;
    const isMulti = q.question_type === "mcq_multi" || cSet.size >= 2;
    if (isMulti) {
      const hasWrong = picked.some((i) => !cSet.has(i));
      if (hasWrong) return { status: "wrong" as const, msg: "Incorrect pick detected (0% on wrong multi-choice)." };
      if (pSet.size === cSet.size) return { status: "correct" as const, msg: `All ${cSet.size} correct options selected!` };
      const earned = session?.config.allow_partial_credit
        ? Math.round((q.marks * (pSet.size / cSet.size)) * 100) / 100
        : 0;
      return {
        status: "partial" as const,
        msg: `Partial credit: ${earned}/${q.marks} mark(s) (${pSet.size}/${cSet.size} right so far).`,
      };
    }
    const ok = picked.length === 1 && cSet.has(picked[0]);
    return ok
      ? { status: "correct" as const, msg: `Correct! +${q.marks} mark(s).` }
      : { status: "wrong" as const, msg: "Incorrect option selected." };
  };

  if (!session) {
    return (
      <SurfaceCard className="mx-auto max-w-2xl space-y-5 p-6 text-center">
        <div className="space-y-1">
          <div className="flex items-center justify-center gap-2">
            <h2 className="text-base font-semibold">Interactive Quiz Player</h2>
            <span className="rounded-full bg-[var(--accent-subtle)] px-2 py-0.5 text-[10px] font-semibold uppercase text-[var(--accent-primary)]">
              QuML {cbtMode === "nta" ? "Exam" : "Ready"}
            </span>
          </div>
          <p className="text-xs text-[var(--text-secondary)]">
            {examTitle} • Offline QuML Player with shuffling, partial credit, hints, timer &amp; instant feedback
          </p>
        </div>

        <div className="mx-auto flex max-w-md flex-col items-stretch gap-1.5 text-left text-xs">
          <span className="text-[11px] font-medium text-[var(--text-muted)]">
            Record score for student (optional)
          </span>
          <div className="relative">
            <button
              type="button"
              aria-label="Select student to record score"
              aria-haspopup="listbox"
              aria-expanded={studentMenuOpen}
              onClick={() => setStudentMenuOpen((o) => !o)}
              className="flex h-9 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            >
              <span className="truncate">
                {selectedStudentId
                  ? (() => {
                      const s = students.find((x) => x.id === selectedStudentId);
                      return s ? `${s.payload.full_name} (${s.payload.roll_no})` : "Select student";
                    })()
                  : "Practice / Classroom Projection (don't save)"}
              </span>
              <ChevronDown
                className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                  studentMenuOpen ? "rotate-180" : ""
                }`}
              />
            </button>
            {studentMenuOpen && (
              <>
                <div className="fixed inset-0 z-20" onClick={() => setStudentMenuOpen(false)} />
                <div
                  role="listbox"
                  className="absolute start-0 z-30 mt-1.5 max-h-60 w-full overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                >
                  <button
                    type="button"
                    role="option"
                    aria-selected={selectedStudentId === ""}
                    onClick={() => {
                      setSelectedStudentId("");
                      setStudentMenuOpen(false);
                    }}
                    className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-2 text-start text-xs transition ${
                      selectedStudentId === ""
                        ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                        : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <span>Practice / Classroom Projection (don&rsquo;t save)</span>
                    {selectedStudentId === "" && <Check className="h-3.5 w-3.5 shrink-0" />}
                  </button>
                  {students.map((s) => (
                    <button
                      key={s.id}
                      type="button"
                      role="option"
                      aria-selected={selectedStudentId === s.id}
                      onClick={() => {
                        setSelectedStudentId(s.id);
                        setStudentMenuOpen(false);
                      }}
                      className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-2 text-start text-xs transition ${
                        selectedStudentId === s.id
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span className="truncate">
                        {s.payload.full_name} ({s.payload.roll_no})
                      </span>
                      {selectedStudentId === s.id && <Check className="h-3.5 w-3.5 shrink-0" />}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-center gap-3">
          <button
            type="button"
            onClick={onOpenSettings}
            className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--border-default)] px-4 py-2 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            <SlidersHorizontal className="h-3.5 w-3.5" /> Quiz Settings
          </button>
          <button
            type="button"
            onClick={startSession}
            disabled={loading}
            className="inline-flex items-center gap-2 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-5 py-2 text-xs font-semibold text-[var(--text-on-accent)] disabled:opacity-50"
          >
            <Play className="h-3.5 w-3.5" /> {loading ? "Starting..." : "Start Interactive Quiz"}
          </button>
        </div>
      </SurfaceCard>
    );
  }

  if (result) {
    return (
      <div className="space-y-4">
        <SurfaceCard className="flex flex-wrap items-center justify-between gap-4 p-6">
          <div>
            <div className="text-xs font-medium uppercase tracking-wider text-[var(--text-muted)]">
              Quiz Result • Seed #{result.seed}
            </div>
            <div className="mt-1 flex items-baseline gap-3">
              <span className="text-3xl font-bold tabular-nums">{result.percentage}%</span>
              <span className="text-sm text-[var(--text-secondary)]">
                ({result.earned_marks} / {result.max_marks} marks)
              </span>
              <span
                className={`rounded-full px-2.5 py-0.5 text-xs font-semibold ${
                  result.passed
                    ? "bg-[var(--status-success-bg)] text-[var(--status-success)]"
                    : "bg-[var(--status-danger-bg)] text-[var(--status-danger)]"
                }`}
              >
                {result.passed ? "PASSED" : "NEEDS PRACTICE"}
              </span>
            </div>
            <p className="mt-1 text-xs text-[var(--text-muted)]">
              Correct: {result.correct_count} • Partial: {result.partial_count} • Wrong: {result.wrong_count} • Unanswered: {result.unanswered_count}
            </p>
          </div>
          <div className="flex items-center gap-2">
            {session.config.max_attempts && attemptCount >= session.config.max_attempts ? (
              <span className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-1.5 text-xs text-[var(--text-muted)]">
                Attempt limit reached ({attemptCount}/{session.config.max_attempts})
              </span>
            ) : (
              <button
                type="button"
                onClick={startSession}
                className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-2 text-xs font-semibold text-[var(--text-on-accent)]"
              >
                <RotateCcw className="h-3.5 w-3.5" /> Retake (New Shuffle)
              </button>
            )}
          </div>
        </SurfaceCard>

        <div className="space-y-2.5">
          {result.grades.map((g) => {
            const q = session.questions.find((x) => x.question_id === g.question_id);
            if (!q) return null;
            const hideSolutions = session.config.show_solutions === "never";
            return (
              <SurfaceCard key={g.question_id} className="space-y-2 p-4 text-xs">
                <div className="flex items-center justify-between gap-2">
                  <span className="font-semibold">
                    Q{g.display_number}. <MathText text={q.stem} />
                  </span>
                  <span
                    className={`shrink-0 rounded px-2 py-0.5 font-semibold uppercase ${
                      g.status === "correct"
                        ? "bg-[var(--status-success-bg)] text-[var(--status-success)]"
                        : g.status === "partial"
                        ? "bg-amber-100 text-amber-800 dark:bg-amber-950/60 dark:text-amber-300"
                        : "bg-[var(--status-danger-bg)] text-[var(--status-danger)]"
                    }`}
                  >
                    {g.status} ({g.earned_marks}/{g.max_marks})
                  </span>
                </div>
                {q.diagram && (
                  <QuestionDiagramRenderer
                    diagram={q.solution_diagram ?? q.diagram}
                    mode={hideSolutions ? "question" : "solution"}
                    compact
                  />
                )}
                {q.code_block && (
                  <pre className="overflow-x-auto rounded bg-slate-900 p-2 font-mono text-[11px] text-slate-100">
                    <code>{q.code_block}</code>
                  </pre>
                )}
                {!hideSolutions && (
                  <>
                    <div className="text-[var(--text-secondary)]">
                      Correct:{" "}
                      <span className="font-medium text-[var(--status-success)]">
                        {q.question_type === "numerical"
                          ? q.numerical_answer != null
                            ? `${q.numerical_answer} (±${q.numerical_tolerance ?? 0.01})`
                            : "—"
                          : g.correct_indices
                              .map((ci) => `(${String.fromCharCode(65 + ci)}) ${q.options[ci] ?? ""}`)
                              .join(" • ") || "—"}
                      </span>
                    </div>
                    {g.explanation && (
                      <div className="italic text-[var(--text-muted)]">
                        Explanation: <MathText text={g.explanation} />
                      </div>
                    )}
                  </>
                )}
              </SurfaceCard>
            );
          })}
        </div>
      </div>
    );
  }

  const activeQ = session.questions[currentIdx];
  const picked = activeQ ? answers[activeQ.question_id] ?? [] : [];
  const typedAns = activeQ ? textAnswers[activeQ.question_id] ?? "" : "";
  const isNumerical = activeQ?.question_type === "numerical";
  const isSubjective =
    activeQ &&
    !isNumerical &&
    activeQ.options.length === 0;
  const activeQAnswered = isNumerical || isSubjective ? typedAns.trim().length > 0 : picked.length > 0;
  const isSequential = session.config.navigation === "sequential";
  const canSkip = session.config.allow_skip ?? true;
  const showFeedback = (session.config.show_feedback ?? true) && session.config.instant_feedback;
  const isMulti =
    activeQ && (activeQ.question_type === "mcq_multi" || activeQ.correct_option_indices.length >= 2);
  const instantFb =
    activeQ && showFeedback && !isNumerical && !isSubjective && picked.length > 0
      ? evaluateInstantFeedback(activeQ, picked)
      : null;

  return (
    <div className="space-y-4">
      <SurfaceCard className="flex flex-wrap items-center justify-between gap-3 p-3.5 text-xs">
        <div className="flex flex-wrap items-center gap-1.5">
          {session.config.mode && (
            <span className="mr-1 rounded-full bg-[var(--accent-subtle)] px-2 py-0.5 text-[10px] font-semibold uppercase text-[var(--accent-primary)]">
              {session.config.mode}
            </span>
          )}
          {isSequential && (
            <span className="mr-1 rounded-full border border-[var(--border-default)] px-2 py-0.5 text-[10px] font-medium text-[var(--text-muted)]">
              Sequential
            </span>
          )}
          {session.questions.map((q, idx) => {
            const answered =
              q.question_type === "numerical" || q.options.length === 0
                ? (textAnswers[q.question_id] ?? "").trim().length > 0
                : (answers[q.question_id] ?? []).length > 0;
            const marked = Boolean(markedForReview[q.question_id]);
            const visited = Boolean(visitedIds[q.question_id]) || idx === currentIdx;
            const navLocked = isSequential && idx > currentIdx;
            const ntaClass =
              marked && answered
                ? "border-amber-600 bg-amber-600 text-white"
                : marked
                ? "border-amber-500 bg-amber-500/20 text-amber-800 dark:text-amber-300"
                : answered
                ? "border-emerald-700 bg-emerald-700 text-white"
                : visited
                ? "border-rose-500 bg-rose-500/15 text-rose-700 dark:text-rose-300"
                : "border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-secondary)]";
            const stdClass =
              idx === currentIdx
                ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                : answered
                ? "border border-[var(--accent-primary)] bg-[var(--bg-canvas)] text-[var(--accent-primary)]"
                : "border border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-secondary)]";
            return (
              <button
                key={q.question_id}
                type="button"
                disabled={navLocked}
                onClick={() => {
                  setVisitedIds((prev) => ({ ...prev, [q.question_id]: true }));
                  setCurrentIdx(idx);
                }}
                className={`h-8 min-w-[32px] rounded border px-2 font-semibold disabled:opacity-40 ${
                  cbtMode === "nta" ? ntaClass : stdClass
                } ${cbtMode === "nta" && idx === currentIdx ? "ring-2 ring-[var(--accent-primary)]" : ""}`}
              >
                {idx + 1}
              </button>
            );
          })}
          {cbtMode === "nta" && activeQ && (
            <button
              type="button"
              onClick={() =>
                setMarkedForReview((prev) => ({
                  ...prev,
                  [activeQ.question_id]: !prev[activeQ.question_id],
                }))
              }
              className="ml-2 h-8 rounded border border-amber-500/40 bg-amber-500/10 px-2.5 text-[11px] font-medium text-amber-800 dark:text-amber-300"
            >
              {markedForReview[activeQ.question_id] ? "Unmark Review" : "Mark for Review"}
            </button>
          )}
        </div>
        <div className="flex items-center gap-3">
          {session.config.total_time_seconds > 0 && (
            <span
              className={`inline-flex items-center gap-1 rounded-full px-3 py-1 font-mono font-semibold ${
                remaining <= 60
                  ? "bg-[var(--status-danger-bg)] text-[var(--status-danger)]"
                  : "bg-[var(--bg-canvas)] text-[var(--text-primary)]"
              }`}
            >
              <Clock className="h-3.5 w-3.5" /> {formatSeconds(remaining)}
            </span>
          )}
          <button
            type="button"
            onClick={() => submitAttempt(session, answers, textAnswers)}
            className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3.5 py-1.5 font-semibold text-[var(--text-on-accent)]"
          >
            Submit Quiz
          </button>
        </div>
      </SurfaceCard>

      {activeQ && (
        <SurfaceCard className="space-y-4 p-6">
          <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-[var(--text-muted)]">
            <div className="flex flex-wrap items-center gap-2">
              <span>
                Question {activeQ.display_number} of {session.questions.length}
              </span>
              {activeQ.ncert_lo_code && (
                <span className="rounded bg-[var(--bg-canvas)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-secondary)]">
                  LO: {activeQ.ncert_lo_code}
                </span>
              )}
              <span className="capitalize text-[11px]">{activeQ.blooms_level}</span>
            </div>
            <span className="font-medium text-[var(--text-secondary)]">
              {isNumerical
                ? "Numerical Response"
                : isSubjective
                ? "Written Response"
                : isMulti
                ? "Multi-Choice (Select all that apply)"
                : "Single-Choice"}{" "}
              • {activeQ.marks} mark(s)
            </span>
          </div>

          <p className="whitespace-pre-wrap text-base font-medium leading-relaxed">
            <MathText text={activeQ.stem} />
          </p>
          {activeQ.secondary_stem && (
            <p className="whitespace-pre-wrap text-sm text-[var(--text-secondary)]">
              <MathText text={activeQ.secondary_stem} />
            </p>
          )}

          {activeQ.diagram && (
            <QuestionDiagramRenderer diagram={activeQ.diagram} mode="question" />
          )}

          {activeQ.code_block && (
            <pre className="overflow-x-auto rounded-[var(--radius-md)] bg-slate-950 p-4 font-mono text-xs leading-relaxed text-slate-100">
              <code>{activeQ.code_block}</code>
            </pre>
          )}

          {isNumerical || isSubjective ? (
            <div className="space-y-2">
              <input
                type={isNumerical ? "number" : "text"}
                step="any"
                value={typedAns}
                onChange={(e) =>
                  setTextAnswers((prev) => ({ ...prev, [activeQ.question_id]: e.target.value }))
                }
                placeholder={
                  isNumerical
                    ? "Enter numerical answer (e.g., 2.5)…"
                    : "Type your written response…"
                }
                className="w-full max-w-sm rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3.5 py-2.5 text-sm focus:outline-none focus:ring-1 focus:ring-[var(--accent-primary)]"
              />
              {isNumerical && activeQ.numerical_tolerance != null && session.config.show_hints && (
                <div className="text-[11px] text-[var(--text-muted)]">
                  Tolerance: ±{activeQ.numerical_tolerance}
                </div>
              )}
            </div>
          ) : (
            <div className="grid gap-2">
              {activeQ.options.map((opt, oi) => {
                const isSelected = picked.includes(oi);
                const isRight = activeQ.correct_option_indices.includes(oi);
                const reveal = showFeedback && isSelected;
                return (
                  <button
                    key={oi}
                    type="button"
                    onClick={() => toggleOption(activeQ, oi)}
                    className={`flex items-start gap-3 rounded-[var(--radius-md)] border px-4 py-3 text-left text-sm transition ${
                      reveal && isRight
                        ? "border-emerald-500 bg-[var(--status-success-bg)] text-[var(--status-success)]"
                        : reveal && !isRight
                        ? "border-rose-500 bg-[var(--status-danger-bg)] text-[var(--status-danger)]"
                        : isSelected
                        ? "border-[var(--accent-primary)] bg-[var(--bg-canvas)] font-medium"
                        : "border-[var(--border-default)] bg-[var(--bg-surface)] hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <span className="mt-0.5 font-mono text-xs font-semibold">
                      {isMulti ? (isSelected ? "☑" : "☐") : String.fromCharCode(65 + oi) + ")"}
                    </span>
                    <span className="flex-1">
                      <MathText text={opt} />
                    </span>
                  </button>
                );
              })}
            </div>
          )}

          {session.config.show_hints &&
            activeQ.explanation &&
            session.config.show_solutions !== "never" &&
            !instantFb && (
              <div>
                <button
                  type="button"
                  onClick={() =>
                    setRevealedHints((prev) => ({
                      ...prev,
                      [activeQ.question_id]: !prev[activeQ.question_id],
                    }))
                  }
                  className="text-xs font-medium text-[var(--accent-primary)] hover:underline"
                >
                  {revealedHints[activeQ.question_id] ? "Hide Hint" : "Show Hint"}
                </button>
                {revealedHints[activeQ.question_id] && (
                  <div className="mt-1.5 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-xs text-[var(--text-secondary)]">
                    <MathText text={activeQ.explanation} />
                  </div>
                )}
              </div>
            )}

          {instantFb && (
            <div
              className={`flex items-start gap-2 rounded-[var(--radius-md)] px-3.5 py-2.5 text-xs ${
                instantFb.status === "correct"
                  ? "bg-[var(--status-success-bg)] text-[var(--status-success)]"
                  : instantFb.status === "partial"
                  ? "bg-amber-100 text-amber-900 dark:bg-amber-950/50 dark:text-amber-200"
                  : "bg-[var(--status-danger-bg)] text-[var(--status-danger)]"
              }`}
            >
              {instantFb.status === "correct" ? (
                <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" />
              ) : instantFb.status === "partial" ? (
                <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
              ) : (
                <XCircle className="mt-0.5 h-4 w-4 shrink-0" />
              )}
              <span>
                {instantFb.msg}
                {activeQ.explanation && session.config.show_solutions === "immediate"
                  ? ` ${activeQ.explanation}`
                  : ""}
              </span>
            </div>
          )}

          {instantFb && activeQ.diagram && session.config.show_solutions === "immediate" && (
            <QuestionDiagramRenderer
              diagram={activeQ.solution_diagram ?? activeQ.diagram}
              mode="solution"
            />
          )}

          <div className="flex items-center justify-between border-t border-[var(--border-subtle)] pt-4">
            <button
              type="button"
              disabled={currentIdx === 0 || isSequential}
              onClick={() => setCurrentIdx((i) => Math.max(0, i - 1))}
              className="inline-flex items-center gap-1 rounded-[var(--radius-md)] border border-[var(--border-default)] px-3.5 py-1.5 text-xs font-medium disabled:opacity-40"
            >
              <ChevronLeft className="h-3.5 w-3.5" /> Previous
            </button>
            <button
              type="button"
              disabled={currentIdx >= session.questions.length - 1 || (!canSkip && !activeQAnswered)}
              onClick={() => setCurrentIdx((i) => Math.min(session.questions.length - 1, i + 1))}
              title={!canSkip && !activeQAnswered ? "Answer this question before continuing" : undefined}
              className="inline-flex items-center gap-1 rounded-[var(--radius-md)] border border-[var(--border-default)] px-3.5 py-1.5 text-xs font-medium disabled:opacity-40"
            >
              Next <ChevronRight className="h-3.5 w-3.5" />
            </button>
          </div>
        </SurfaceCard>
      )}
    </div>
  );
};
