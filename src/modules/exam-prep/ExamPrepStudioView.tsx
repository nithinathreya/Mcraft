import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  CheckCircle2,
  ChevronDown,
  FileDown,
  FileSpreadsheet,
  History,
  Play,
  QrCode,
  RefreshCw,
  Settings2,
  ShieldCheck,
  Target,
  Trash2,
  Zap,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { DialCodeBadge } from "@/components/common/DialCodeBadge";
import { MathText } from "@/components/pdf/MathText";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import { useAppStore } from "@/store/appStore";
import type {
  GeneratedPaperRecord,
  IndianExamBoardSpec,
  JsonDocument,
} from "@/lib/types";
import { InteractiveQuizRunner } from "@/modules/tests/InteractiveQuizRunner";
import { PyqVaultTab } from "./PyqVaultTab";
import { SyllabusMatrixTab } from "./SyllabusMatrixTab";

const EXAM_MODES = [
  { id: "10", label: "Class 10" },
  { id: "12", label: "Class 12" },
  { id: "JEE_MAIN", label: "JEE Main" },
  { id: "JEE_ADV", label: "JEE Adv" },
  { id: "NEET_UG", label: "NEET UG" },
];

const SUBJECT_OPTIONS = [
  { code: "PHY", label: "Physics" },
  { code: "CHEM", label: "Chemistry" },
  { code: "MATH", label: "Mathematics" },
  { code: "BIO", label: "Biology" },
  { code: "SCI", label: "Science" },
];

const LANG_OPTIONS = [
  { code: "en", label: "English" },
  { code: "hi", label: "Hindi" },
  { code: "kn", label: "Kannada" },
  { code: "ta", label: "Tamil" },
  { code: "te", label: "Telugu" },
  { code: "mr", label: "Marathi" },
  { code: "bn", label: "Bengali" },
  { code: "gu", label: "Gujarati" },
  { code: "ml", label: "Malayalam" },
  { code: "pa", label: "Punjabi" },
  { code: "or", label: "Odia" },
  { code: "ur", label: "Urdu" },
];

interface CustomDropdownProps {
  label: string;
  value: string;
  options: { id: string; label: string; sub?: string }[];
  onChange: (id: string) => void;
  minWidth?: string;
}

const CustomDropdown: React.FC<CustomDropdownProps> = ({
  label,
  value,
  options,
  onChange,
  minWidth = "min-w-[160px]",
}) => {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [open]);

  const current = options.find((o) => o.id === value) ?? options[0];

  return (
    <div ref={ref} className={`relative ${minWidth}`}>
      <span className="mb-1 block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
        {label}
      </span>
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        className="flex h-9 w-full items-center justify-between gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 text-left text-xs font-medium text-[var(--text-primary)] hover:border-[var(--accent-primary)]"
      >
        <span className="truncate">{current?.label ?? value}</span>
        <ChevronDown className="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" />
      </button>
      {open && (
        <div className="absolute left-0 right-0 z-30 mt-1 max-h-64 overflow-y-auto rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] p-1 shadow-lg">
          {options.map((opt) => (
            <button
              key={opt.id}
              type="button"
              onClick={() => {
                onChange(opt.id);
                setOpen(false);
              }}
              className={`flex w-full items-center justify-between gap-2 rounded-md px-2.5 py-2 text-left text-xs hover:bg-[var(--bg-subtle)] ${
                opt.id === value
                  ? "bg-[var(--accent-primary)]/10 font-semibold text-[var(--accent-primary)]"
                  : "text-[var(--text-primary)]"
              }`}
            >
              <span className="min-w-0 flex-1 truncate">
                {opt.label}
                {opt.sub ? (
                  <span className="ml-1 text-[10px] font-normal text-[var(--text-muted)]">
                    • {opt.sub}
                  </span>
                ) : null}
              </span>
              {opt.id === value && <Check className="h-3.5 w-3.5 shrink-0" />}
            </button>
          ))}
        </div>
      )}
    </div>
  );
};

export const ExamPrepStudioView: React.FC = () => {
  const [boards, setBoards] = useState<IndianExamBoardSpec[]>([]);
  const [examMode, setExamMode] = useState("12");
  const [boardCode, setBoardCode] = useState("CBSE");
  const [subjectCode, setSubjectCode] = useState("PHY");
  const [languageCode, setLanguageCode] = useState("en");

  const [tab, setTab] = useState<"generator" | "pyq" | "syllabus" | "history">("generator");
  const [paperView, setPaperView] = useState<"questions" | "answer_key">("questions");
  const [patternMode, setPatternMode] = useState<"full" | "rapid_30min">("full");
  const [sourceMode, setSourceMode] = useState<"mixed" | "pyq_only" | "template_only">("mixed");
  const [strictRationalized, setStrictRationalized] = useState(true);
  const [showOptions, setShowOptions] = useState(false);

  const [generating, setGenerating] = useState(false);
  const [loadingHistory, setLoadingHistory] = useState(true);
  const [activePaper, setActivePaper] = useState<JsonDocument<GeneratedPaperRecord> | null>(null);
  const [history, setHistory] = useState<JsonDocument<GeneratedPaperRecord>[]>([]);
  const [cbtTestId, setCbtTestId] = useState<string | null>(null);
  const [paperDial, setPaperDial] = useState<JsonDocument<import("@/lib/types").DialCodePayload> | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  useEffect(() => {
    if (!activePaper?.id) {
      setPaperDial(null);
      return;
    }
    const targetId = activePaper.id;
    tauriApi
      .listDialCodes("exam_paper")
      .then((list) => {
        const hit = list.find((d) => d.payload.target_entity_id === targetId && d.payload.status === "active") ?? null;
        setPaperDial(hit);
      })
      .catch(() => {});
  }, [activePaper?.id]);
  const toastTimerRef = useRef<number | null>(null);
  const historySeqRef = useRef(0);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    if (toastTimerRef.current !== null) window.clearTimeout(toastTimerRef.current);
    toastTimerRef.current = window.setTimeout(() => {
      setToast((cur) => (cur === msg ? null : cur));
    }, 5000);
  }, []);

  useEffect(() => {
    let cancelled = false;
    tauriApi
      .listIndianExamBoards()
      .then((list) => {
        if (!cancelled && list.length > 0) setBoards(list);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      if (toastTimerRef.current !== null) window.clearTimeout(toastTimerRef.current);
    };
  }, []);

  const loadHistory = useCallback(async () => {
    const seq = ++historySeqRef.current;
    try {
      const list = await tauriApi.listGeneratedExamPapers({
        boardCode,
        gradeOrExam: examMode,
      });
      if (seq === historySeqRef.current) setHistory(list);
    } catch {
      if (seq === historySeqRef.current) setHistory([]);
    } finally {
      if (seq === historySeqRef.current) setLoadingHistory(false);
    }
  }, [boardCode, examMode]);

  useEffect(() => {
    setLoadingHistory(true);
    loadHistory();
  }, [loadHistory]);

  const activeBoard = useMemo(
    () => boards.find((b) => b.code === boardCode),
    [boards, boardCode]
  );

  const boardOptions = useMemo(() => {
    if (boards.length === 0) {
      return [
        { id: "CBSE", label: "CBSE (National)" },
        { id: "KA", label: "Karnataka (KSEAB)" },
        { id: "JEE_MAIN", label: "NTA JEE Main" },
        { id: "NEET_UG", label: "NTA NEET UG" },
      ];
    }
    return boards.map((b) => ({
      id: b.code,
      label: b.code === "CBSE" || b.code === "CISCE" || b.code === "NIOS" || b.code === "NCERT" || b.category === "competitive"
        ? b.code.replace("_", " ")
        : `${b.name} (${b.code})`,
      sub: b.category === "competitive" ? "Entrance" : b.board_code_12,
    }));
  }, [boards]);

  const handleModeChange = (mode: string) => {
    setExamMode(mode);
    if (mode === "JEE_MAIN" || mode === "JEE_ADV" || mode === "NEET_UG") {
      setBoardCode(mode);
    } else if (boardCode === "JEE_MAIN" || boardCode === "JEE_ADV" || boardCode === "NEET_UG") {
      setBoardCode("CBSE");
    }
  };

  const handleGenerate = async (chapterIds: string[] = []) => {
    setGenerating(true);
    setCbtTestId(null);
    try {
      const subjects =
        examMode === "JEE_MAIN" || examMode === "JEE_ADV"
          ? ["PHY", "CHEM", "MATH"]
          : examMode === "NEET_UG"
          ? ["PHY", "CHEM", "BOT", "ZOO"]
          : [subjectCode];

      const doc = await tauriApi.oneClickGenerateExamPaper({
        board_code: boardCode,
        grade_or_exam: examMode,
        subject_codes: subjects,
        language_code: languageCode,
        selected_chapter_ids: chapterIds,
        source_mode: sourceMode,
        pattern_mode: patternMode,
        strict_rationalized_syllabus: strictRationalized,
        use_local_ai: false,
      });
      setActivePaper(doc);
      setPaperView("questions");
      setTab("generator");
      await loadHistory();
      showToast(
        `Generated ${doc.payload.paper_code} (${doc.payload.answer_key_entries.length} Qs • ${doc.payload.total_marks} Marks).`
      );
    } catch (err) {
      showToast(`Generation failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setGenerating(false);
    }
  };

  const handleDeletePaper = async (paperId: string, paperCode: string) => {
    try {
      await tauriApi.deleteGeneratedExamPaper(paperId, true);
      if (activePaper?.id === paperId) {
        setActivePaper(null);
      }
      await loadHistory();
      showToast(`Deleted ${paperCode} and its generated questions.`);
    } catch (err) {
      showToast(`Delete failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const handleRemoveQuestion = async (questionId: string, qNum: number) => {
    if (!activePaper) return;
    try {
      const updated = await tauriApi.removeQuestionFromGeneratedPaper(activePaper.id, questionId);
      setActivePaper(updated);
      await loadHistory();
      showToast(`Removed Q${qNum} from ${updated.payload.paper_code}.`);
    } catch (err) {
      showToast(`Could not remove question: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const handleSendToTestMaker = async (paperId: string, paperCode: string) => {
    try {
      const store = useAppStore.getState();
      // Resolve corresponding class from courses_classes matching the paper's grade/board
      let targetClassId: string | null = null;
      const paperMeta =
        activePaper?.id === paperId
          ? activePaper.payload
          : history.find((h) => h.id === paperId)?.payload;
      const rawGrade = paperMeta?.grade_or_exam ?? examMode;
      const parsedGrade =
        Number.parseInt(rawGrade, 10) ||
        (/10/.test(rawGrade) ? 10 : /11/.test(rawGrade) ? 11 : 12);
      const boardUp = (paperMeta?.board_code ?? boardCode).toUpperCase();
      try {
        const clsList = await tauriApi.listClasses();
        const activeClasses = clsList.filter((c) => c.payload.is_archived === 0);
        const preferredCurrent = activeClasses.find(
          (c) => c.id === store.activeClassId && c.payload.grade_level === parsedGrade
        );
        const exactBoard = activeClasses.find((c) => {
          const cb = (c.payload.board_code || "").toUpperCase();
          return (
            c.payload.grade_level === parsedGrade &&
            Boolean(cb) &&
            (cb === boardUp || boardUp.startsWith(cb) || cb.startsWith(boardUp))
          );
        });
        const sameGrade = activeClasses.find((c) => c.payload.grade_level === parsedGrade);
        targetClassId = preferredCurrent?.id ?? exactBoard?.id ?? sameGrade?.id ?? null;
      } catch {
        targetClassId = null;
      }

      const testId = await tauriApi.sendExamPaperToTestMaker(paperId, targetClassId);
      if (targetClassId) {
        store.setActiveClassId(targetClassId);
      }
      store.setPendingTestExamId(testId);
      showToast(`Sent ${paperCode} to Test Maker.`);
      store.setActiveModule("tests");
    } catch (err) {
      showToast(`Could not send to Test Maker: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const handleExportPdfs = async (includeAnswerKey: boolean, includeOmr: boolean) => {
    if (!activePaper) return;
    if (!isTauriRuntime()) {
      showToast("PDF export requires the desktop MCraft app.");
      return;
    }
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const dir = await open({ directory: true, title: "Choose folder to save PDFs" });
      if (!dir || Array.isArray(dir)) return;
      const res = await tauriApi.exportGeneratedPaperPdfs(
        activePaper.id,
        dir,
        includeAnswerKey,
        includeOmr
      );
      showToast(`Exported PDF bundle for ${res.paper_code} to ${dir}`);
    } catch (err) {
      showToast(`Export failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  if (cbtTestId && activePaper) {
    return (
      <div className="space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-lg font-semibold text-[var(--text-primary)]">
              Timed CBT Test — {activePaper.payload.paper_code}
            </h2>
            <p className="text-xs text-[var(--text-secondary)]">
              {activePaper.payload.board_code} • {activePaper.payload.total_marks} Marks • {activePaper.payload.duration_minutes} mins
            </p>
          </div>
          <button
            type="button"
            onClick={() => setCbtTestId(null)}
            className="h-8 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-3 text-xs font-medium text-[var(--text-primary)]"
          >
            Back to Paper
          </button>
        </div>
        <InteractiveQuizRunner
          testId={cbtTestId}
          examTitle={activePaper.payload.title}
          cbtMode={examMode === "JEE_MAIN" || examMode === "JEE_ADV" || examMode === "NEET_UG" ? "nta" : "standard"}
          onOpenSettings={() => {}}
          onToast={showToast}
        />
      </div>
    );
  }

  return (
    <div className="mx-auto max-w-7xl space-y-5">
      {/* Header */}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight text-[var(--text-primary)]">
            All-India Exam Prep Studio
          </h1>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Class 10 & 12 (CBSE, CISCE, NIOS & 36 State/UT Boards) • JEE Main • JEE Advanced • NEET UG
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setShowOptions((s) => !s)}
            className="inline-flex h-10 items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-3 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-subtle)]"
          >
            <Settings2 className="h-3.5 w-3.5" />
            Options
          </button>
          <button
            type="button"
            onClick={() => handleGenerate()}
            disabled={generating}
            className="inline-flex h-10 items-center gap-2 rounded-lg bg-[var(--accent-primary)] px-4 text-sm font-semibold text-white shadow-sm hover:opacity-95 disabled:opacity-60"
          >
            {generating ? (
              <RefreshCw className="h-4 w-4 animate-spin" />
            ) : (
              <Zap className="h-4 w-4" />
            )}
            {generating ? "Generating…" : "Generate New Exam Paper"}
          </button>
        </div>
      </div>

      {/* Pinned Target Profile Bar */}
      <SurfaceCard className="p-4">
        <div className="flex flex-wrap items-center gap-1.5 pb-3 border-b border-[var(--border-subtle)]">
          {EXAM_MODES.map((m) => (
            <button
              key={m.id}
              type="button"
              onClick={() => handleModeChange(m.id)}
              className={`h-8 rounded-lg px-3 text-xs font-medium transition ${
                examMode === m.id
                  ? "bg-[var(--accent-primary)] text-white"
                  : "bg-[var(--bg-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              {m.label}
            </button>
          ))}
        </div>

        <div className="mt-3 flex flex-wrap items-end gap-3">
          <CustomDropdown
            label="Board / State / Exam"
            value={boardCode}
            options={boardOptions}
            onChange={setBoardCode}
            minWidth="w-full sm:w-auto sm:min-w-[240px] flex-1"
          />
          {examMode !== "JEE_MAIN" && examMode !== "JEE_ADV" && examMode !== "NEET_UG" && (
            <CustomDropdown
              label="Subject"
              value={subjectCode}
              options={SUBJECT_OPTIONS.map((s) => ({ id: s.code, label: s.label }))}
              onChange={setSubjectCode}
              minWidth="min-w-[160px]"
            />
          )}
          <CustomDropdown
            label="Medium / Language"
            value={languageCode}
            options={LANG_OPTIONS.map((l) => ({ id: l.code, label: l.label }))}
            onChange={setLanguageCode}
            minWidth="min-w-[140px]"
          />
          <CustomDropdown
            label="Pattern"
            value={patternMode}
            options={[
              { id: "full", label: "Full Official Pattern" },
              { id: "rapid_30min", label: "Rapid 30-Min Drill (15 Qs)" },
            ]}
            onChange={(v) => setPatternMode(v as "full" | "rapid_30min")}
            minWidth="w-full sm:w-auto sm:min-w-[200px]"
          />
        </div>

        {showOptions && (
          <div className="mt-3 flex flex-wrap items-center gap-4 border-t border-[var(--border-subtle)] pt-3 text-xs text-[var(--text-secondary)]">
            <label className="inline-flex cursor-pointer items-center gap-2">
              <input
                type="checkbox"
                checked={strictRationalized}
                onChange={(e) => setStrictRationalized(e.target.checked)}
                className="rounded border-[var(--border-subtle)]"
              />
              Exclude Rationalized / Deleted Chapters
            </label>
            <div className="flex items-center gap-1.5">
              <span>Pool:</span>
              {(["mixed", "pyq_only", "template_only"] as const).map((m) => (
                <button
                  key={m}
                  type="button"
                  onClick={() => setSourceMode(m)}
                  className={`rounded-md px-2.5 py-1 text-[11px] font-medium ${
                    sourceMode === m
                      ? "bg-[var(--accent-primary)] text-white"
                      : "bg-[var(--bg-subtle)] text-[var(--text-secondary)]"
                  }`}
                >
                  {m === "mixed" ? "Mixed (PYQ + Variants)" : m === "pyq_only" ? "PYQs Only" : "Variants Only"}
                </button>
              ))}
            </div>
          </div>
        )}
      </SurfaceCard>

      {/* Studio Tabs */}
      <div className="flex flex-wrap items-center gap-2 border-b border-[var(--border-subtle)] pb-2">
        {[
          { id: "generator", label: "One-Click Generator", icon: Zap },
          { id: "pyq", label: "PYQ & Answer Key Vault", icon: ShieldCheck },
          { id: "syllabus", label: "NCERT & State Syllabus", icon: Target },
          { id: "history", label: `Generated Sets (${loadingHistory ? "…" : history.length})`, icon: History },
        ].map((t) => {
          const Icon = t.icon;
          return (
            <button
              key={t.id}
              type="button"
              onClick={() => setTab(t.id as typeof tab)}
              className={`inline-flex h-8 items-center gap-1.5 rounded-lg px-3 text-xs font-medium ${
                tab === t.id
                  ? "bg-[var(--accent-primary)]/10 text-[var(--accent-primary)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-subtle)]"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {t.label}
            </button>
          );
        })}
      </div>

      {/* Tab Content */}
      {tab === "generator" && (
        <div className="space-y-4">
          {!activePaper ? (
            <SurfaceCard className="p-8 text-center">
              <Zap className="mx-auto mb-3 h-9 w-9 text-[var(--accent-primary)]" />
              <h3 className="text-base font-semibold text-[var(--text-primary)]">
                Ready to generate a fresh, non-repeating {boardCode} paper
              </h3>
              <p className="mx-auto mt-1 max-w-xl text-xs text-[var(--text-secondary)]">
                {activeBoard?.blueprint_summary ?? "Official board/entrance blueprint with paired Answer Key, step-wise marking scheme, printable Question Paper PDF, and OCR-ready OMR bubble sheet."}
              </p>
              <button
                type="button"
                onClick={() => handleGenerate()}
                disabled={generating}
                className="mt-5 inline-flex h-10 items-center gap-2 rounded-lg bg-[var(--accent-primary)] px-5 text-sm font-semibold text-white hover:opacity-95 disabled:opacity-60"
              >
                <Zap className="h-4 w-4" />
                Generate New Exam Paper
              </button>
            </SurfaceCard>
          ) : (
            <div className="space-y-4">
              {/* Action Strip */}
              <SurfaceCard className="p-4">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="rounded-md bg-[var(--accent-primary)]/10 px-2 py-0.5 text-[11px] font-semibold text-[var(--accent-primary)]">
                        {activePaper.payload.paper_code}
                      </span>
                      <span className="text-xs text-[var(--text-secondary)]">
                        {activePaper.payload.total_marks} Marks • {activePaper.payload.duration_minutes} mins •{" "}
                        {activePaper.payload.answer_key_entries.length} Questions •{" "}
                        {activePaper.payload.syllabus_coverage_pct}% Syllabus Coverage
                      </span>
                    </div>
                    <h3 className="mt-1 text-sm font-semibold text-[var(--text-primary)]">
                      {activePaper.payload.title}
                    </h3>
                  </div>

                  <div className="flex flex-wrap items-center gap-2">
                    {activePaper.payload.linked_test_exam_id && (
                      <button
                        type="button"
                        onClick={() => setCbtTestId(activePaper.payload.linked_test_exam_id!)}
                        className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[var(--accent-primary)] px-3 text-xs font-medium text-white hover:opacity-90"
                      >
                        <Play className="h-3.5 w-3.5" />
                        Start Timed CBT Test
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => handleSendToTestMaker(activePaper.id, activePaper.payload.paper_code)}
                      className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-emerald-600/40 bg-emerald-500/10 px-3 text-xs font-medium text-emerald-800 hover:bg-emerald-500/20 dark:text-emerald-300"
                    >
                      <FileSpreadsheet className="h-3.5 w-3.5" />
                      Send to Test Maker
                    </button>
                    {paperDial && paperDial.payload.target_entity_id === activePaper.id ? (
                      <DialCodeBadge
                        code={paperDial.payload.code}
                        label={activePaper.payload.title}
                        scanCount={paperDial.payload.scan_count}
                        onRemove={async () => {
                          await tauriApi.revokeDialCode(paperDial.id).catch(() => {});
                          setPaperDial(null);
                        }}
                      />
                    ) : (
                      <button
                        type="button"
                        onClick={async () => {
                          try {
                            const created = await tauriApi.generateDialCode({
                              target_entity_type: "exam_paper",
                              target_entity_id: activePaper.id,
                              label: activePaper.payload.title,
                              board_code: boardCode,
                              grade: examMode === "10" ? "10" : "12",
                              subject_code: subjectCode,
                            });
                            setPaperDial(created);
                            showToast(`Minted DIAL QR ${created.payload.code}`);
                          } catch (e) {
                            showToast(e instanceof Error ? e.message : String(e));
                          }
                        }}
                        className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-3 text-xs font-medium text-[var(--text-primary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
                      >
                        <QrCode className="h-3.5 w-3.5" />
                        DIAL QR
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => handleExportPdfs(true, true)}
                      className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-3 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-canvas)]"
                    >
                      <FileDown className="h-3.5 w-3.5" />
                      Export Paper + Key + OMR
                    </button>
                    <button
                      type="button"
                      onClick={() => handleGenerate()}
                      className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-3 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-subtle)]"
                    >
                      <RefreshCw className="h-3.5 w-3.5" />
                      Fresh Set
                    </button>
                    <button
                      type="button"
                      onClick={() => handleDeletePaper(activePaper.id, activePaper.payload.paper_code)}
                      className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 text-xs font-medium text-rose-700 hover:bg-rose-500/20 dark:text-rose-300"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      Delete Paper
                    </button>
                  </div>
                </div>

                <div className="mt-3 flex items-center gap-2 border-t border-[var(--border-subtle)] pt-3">
                  <button
                    type="button"
                    onClick={() => setPaperView("questions")}
                    className={`h-7 rounded-md px-3 text-xs font-medium ${
                      paperView === "questions"
                        ? "bg-[var(--accent-primary)] text-white"
                        : "bg-[var(--bg-subtle)] text-[var(--text-secondary)]"
                    }`}
                  >
                    Question Paper
                  </button>
                  <button
                    type="button"
                    onClick={() => setPaperView("answer_key")}
                    className={`inline-flex h-7 items-center gap-1 rounded-md px-3 text-xs font-medium ${
                      paperView === "answer_key"
                        ? "bg-emerald-700 text-white"
                        : "bg-[var(--bg-subtle)] text-[var(--text-secondary)]"
                    }`}
                  >
                    <CheckCircle2 className="h-3 w-3" />
                    Answer Key & Marking Scheme
                  </button>
                </div>
              </SurfaceCard>

              {paperView === "questions" ? (
                <div className="space-y-4">
                  {activePaper.payload.sections.map((sec) => (
                    <SurfaceCard key={sec.label} className="p-4">
                      <div className="border-b border-[var(--border-subtle)] pb-2">
                        <h4 className="text-sm font-semibold text-[var(--text-primary)]">
                          {sec.label} — {sec.title} ({sec.marks_per_question}M each)
                        </h4>
                        <p className="text-xs text-[var(--text-secondary)]">{sec.instruction}</p>
                      </div>
                      <div className="mt-3 space-y-3">
                        {sec.questions.map((q) => (
                          <div
                            key={q.question_id}
                            className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3"
                          >
                            <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-[var(--text-muted)]">
                              <span className="font-semibold text-[var(--text-primary)]">
                                Q{q.question_number}. ({q.marks} Marks)
                              </span>
                              <div className="flex items-center gap-2">
                                <span>{q.chapter_title}</span>
                                <span className="rounded bg-[var(--bg-subtle)] px-1.5 py-0.5 text-[10px]">
                                  {q.source_tag}
                                </span>
                                <button
                                  type="button"
                                  onClick={() => handleRemoveQuestion(q.question_id, q.question_number)}
                                  className="inline-flex h-6 w-6 items-center justify-center rounded border border-transparent text-[var(--text-muted)] hover:border-rose-500/30 hover:bg-rose-500/10 hover:text-rose-600"
                                  aria-label={`Delete question ${q.question_number}`}
                                  title="Delete this question"
                                >
                                  <Trash2 className="h-3.5 w-3.5" />
                                </button>
                              </div>
                            </div>
                            <p className="mt-1.5 text-sm text-[var(--text-primary)]">
                              <MathText text={q.stem} />
                            </p>
                            {q.options.length > 0 && (
                              <div className="mt-2 grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                                {q.options.map((opt, idx) => (
                                  <div
                                    key={idx}
                                    className="rounded border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-2.5 py-1.5 text-xs text-[var(--text-primary)]"
                                  >
                                    <span className="mr-1.5 font-semibold text-[var(--text-muted)]">
                                      ({String.fromCharCode(65 + idx)})
                                    </span>
                                    <MathText text={opt} />
                                  </div>
                                ))}
                              </div>
                            )}
                            {q.or_stem && (
                              <p className="mt-2 border-t border-dashed border-[var(--border-subtle)] pt-2 text-xs italic text-[var(--text-secondary)]">
                                <strong>OR:</strong> <MathText text={q.or_stem} />
                              </p>
                            )}
                          </div>
                        ))}
                      </div>
                    </SurfaceCard>
                  ))}
                </div>
              ) : (
                <SurfaceCard className="p-4">
                  <div className="grid grid-cols-1 gap-2.5 md:grid-cols-2">
                    {activePaper.payload.answer_key_entries.map((item) => (
                      <div
                        key={item.question_id}
                        className="rounded-lg border border-emerald-600/20 bg-emerald-500/5 p-3"
                      >
                        <div className="flex items-center justify-between gap-2 text-xs">
                          <span className="font-semibold text-[var(--text-primary)]">
                            Q{item.question_number} ({item.section_label})
                          </span>
                          {item.correct_answer.trim() ? (
                            <span className="rounded bg-emerald-600/15 px-2 py-0.5 font-semibold text-emerald-800 dark:text-emerald-300">
                              Key: {item.correct_answer}
                            </span>
                          ) : (
                            <span className="rounded border border-dashed border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-0.5 text-[11px] text-[var(--text-muted)]">
                              Key: &nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;
                            </span>
                          )}
                        </div>
                        {item.explanation && (
                          <p className="mt-1.5 text-xs text-[var(--text-secondary)]">
                            <MathText text={item.explanation} />
                          </p>
                        )}
                      </div>
                    ))}
                  </div>
                </SurfaceCard>
              )}
            </div>
          )}
        </div>
      )}

      {tab === "pyq" && (
        <PyqVaultTab
          boardCode={boardCode}
          gradeOrExam={examMode}
          activeBoard={activeBoard}
          onToast={showToast}
        />
      )}

      {tab === "syllabus" && (
        <SyllabusMatrixTab
          boardCode={boardCode}
          gradeOrExam={examMode}
          subjectCode={subjectCode}
          onPracticeChapter={(ch) => handleGenerate([ch])}
        />
      )}

      {tab === "history" && (
        <div className="space-y-2.5">
          {loadingHistory ? (
            <div className="space-y-2.5" aria-busy="true">
              {Array.from({ length: 3 }, (_, i) => (
                <div
                  key={i}
                  className="h-[74px] rounded-[var(--radius-lg)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3.5"
                >
                  <div className="h-3 w-24 rounded bg-[var(--bg-hover)]" />
                  <div className="mt-2 h-4 w-1/2 rounded bg-[var(--bg-hover)]" />
                </div>
              ))}
            </div>
          ) : history.length === 0 ? (
            <SurfaceCard className="p-6 text-center text-xs text-[var(--text-secondary)]">
              No papers generated for {boardCode} ({examMode}) yet.
            </SurfaceCard>
          ) : (
            history.map((doc) => (
              <SurfaceCard
                key={doc.id}
                className="flex flex-wrap items-center justify-between gap-3 p-3.5"
              >
                <div>
                  <p className="text-xs font-semibold text-[var(--accent-primary)]">
                    {doc.payload.paper_code}
                  </p>
                  <h4 className="text-sm font-medium text-[var(--text-primary)]">
                    {doc.payload.title}
                  </h4>
                  <p className="text-[11px] text-[var(--text-secondary)]">
                    {doc.payload.total_marks}M • {doc.payload.answer_key_entries.length} Qs •{" "}
                    {new Date(doc.created_at).toLocaleString()}
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => {
                      setActivePaper(doc);
                      setTab("generator");
                      setPaperView("questions");
                    }}
                    className="h-8 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-3 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-canvas)]"
                  >
                    Open Paper
                  </button>
                  <button
                    type="button"
                    onClick={() => handleDeletePaper(doc.id, doc.payload.paper_code)}
                    className="inline-flex h-8 w-8 items-center justify-center rounded-lg border border-rose-500/30 bg-rose-500/10 text-rose-700 hover:bg-rose-500/20 dark:text-rose-300"
                    aria-label={`Delete ${doc.payload.paper_code}`}
                    title="Delete generated paper"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </SurfaceCard>
            ))
          )}
        </div>
      )}

      {toast && (
        <div className="fixed bottom-5 right-5 z-50 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-4 py-2.5 text-xs font-medium text-[var(--text-primary)] shadow-lg">
          {toast}
        </div>
      )}
    </div>
  );
};
