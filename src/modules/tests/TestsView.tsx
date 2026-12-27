import React, { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Plus, Printer, CheckCircle2, AlertTriangle, RotateCcw, Pencil, Trash2, Check, Languages, KeyRound, Repeat, Upload, SlidersHorizontal, Play, Share2, ChevronDown } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { MathText } from "@/components/pdf/MathText";
import { renderPdfMathHtml } from "@/components/pdf/pdfMathFormat";
import { SaveStatusBadge, type SaveStatus } from "@/components/common/SaveStatusBadge";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import { SARVAM_API_KEY_SETTING, translateTextWithSarvam } from "@/lib/sarvamTranslate";
import { convertIndicScriptOffline } from "@/lib/indicOfflineScript";
import type { JsonDocument, QuestionPayload, QuizRuntimeConfig, TestExamPayload } from "@/lib/types";
import { BulkQuestionImportModal } from "./BulkQuestionImportModal";
import { DEFAULT_QUIZ_CONFIG, QuizSettingsDrawer } from "./QuizSettingsDrawer";
import { InteractiveQuizRunner } from "./InteractiveQuizRunner";
import { StandaloneExportModal } from "./StandaloneExportModal";
import { QuestionBankManager } from "./QuestionBankManager";

const TRANSLATE_LANGUAGES = [
  { code: "en", label: "English" },
  { code: "hi", label: "Hindi (हिन्दी)" },
  { code: "kn", label: "Kannada (ಕನ್ನಡ)" },
  { code: "ta", label: "Tamil (தமிழ்)" },
  { code: "te", label: "Telugu (తెలుగు)" },
  { code: "mr", label: "Marathi (मराठी)" },
  { code: "bn", label: "Bengali (বাংলা)" },
  { code: "gu", label: "Gujarati (ગુજરાતી)" },
  { code: "ml", label: "Malayalam (മലയാളം)" },
  { code: "pa", label: "Punjabi (ਪੰਜਾਬੀ)" },
  { code: "ur", label: "Urdu (اردو)" },
  { code: "or", label: "Odia (ଓଡ଼ିଆ)" },
  { code: "as", label: "Assamese (অসমীয়া)" },
];

const COMPETENCY_QUESTION_TYPES = new Set([
  "mcq_single",
  "mcq_multi",
  "assertion_reason",
  "case_study",
  "match_following",
]);

function roundMarks(val: number): number {
  return Math.round(val * 100) / 100;
}

export const TestsView: React.FC = () => {
  const { t } = useTranslation();
  const [questions, setQuestions] = useState<JsonDocument<QuestionPayload>[]>([]);
  const [exams, setExams] = useState<JsonDocument<TestExamPayload>[]>([]);
  const [activeExamId, setActiveExamId] = useState<string>("");
  const [saveStatus, setSaveStatus] = useState<SaveStatus>("idle");
  const [lastSavedAt, setLastSavedAt] = useState<Date | null>(null);

  const [editingQId, setEditingQId] = useState<string | null>(null);
  const [newStem, setNewStem] = useState("");
  const [newType, setNewType] = useState("case_study");
  const [newMarks, setNewMarks] = useState(4);
  const [newBlooms, setNewBlooms] = useState("evaluate");
  const [newOptions, setNewOptions] = useState<string[]>(["", "", "", ""]);
  const [newAnswerKey, setNewAnswerKey] = useState("A");
  const [regradeToast, setRegradeToast] = useState<string | null>(null);
  const [exportingPdf, setExportingPdf] = useState(false);
  const [targetLang, setTargetLang] = useState("hi");
  const [translatingId, setTranslatingId] = useState<string | null>(null);
  const [translatingPaper, setTranslatingPaper] = useState(false);
  const [sarvamKey, setSarvamKey] = useState("");
  const [showSarvamConfig, setShowSarvamConfig] = useState(false);
  const [headerMenu, setHeaderMenu] = useState<"translate" | "tools" | "qtype" | "blooms" | null>(null);
  const [activeTab, setActiveTab] = useState<"bank" | "exam" | "quiz" | "shared_banks">("bank");
  const [bulkImportOpen, setBulkImportOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [exportModalOpen, setExportModalOpen] = useState(false);
  const [quizConfigDraft, setQuizConfigDraft] = useState<QuizRuntimeConfig>(DEFAULT_QUIZ_CONFIG);
  const [newCorrectIndices, setNewCorrectIndices] = useState<number[]>([0]);
  const [bankSummary, setBankSummary] = useState({
    total_questions: 0,
    total_marks: 0,
    competency_pct: 0,
  });

  const refreshBankSummary = useCallback(async () => {
    try {
      const s = await tauriApi.getQuestionBankSummary();
      setBankSummary(s);
    } catch {
      // Non-fatal
    }
  }, []);

  const hydrate = useCallback(async () => {
    const [qList, eList] = await Promise.all([
      tauriApi.listQuestions(),
      tauriApi.listTestExams(),
    ]);
    setQuestions(qList);
    if (eList.length === 0) {
      const initialMaxMarks = roundMarks(
        qList.reduce((sum, q) => sum + (Number(q.payload.marks) || 0), 0)
      );
      const created = await tauriApi.upsertTestExam({
        title: "Class 10-A • Mathematics (Unit Test)",
        class_id: "",
        subject_code: "MATH",
        exam_date: "2026-12-20",
        duration_minutes: 45,
        max_marks: initialMaxMarks,
        status: "draft",
        instructions: [],
        sections: [{ name: "Section A", description: "Questions", question_ids: qList.map((q) => q.id) }],
      });
      setExams([created]);
      setActiveExamId(created.id);
    } else {
      setExams(eList);
      setActiveExamId((prev) => (eList.some((x) => x.id === prev) ? prev : eList[0].id));
    }
  }, []);

  useEffect(() => {
    hydrate();
    refreshBankSummary();
    tauriApi
      .getAppSetting<string>(SARVAM_API_KEY_SETTING)
      .then((k) => {
        if (typeof k === "string") setSarvamKey(k);
      })
      .catch(() => {});
  }, [hydrate, refreshBankSummary]);

  const activeExam = exams.find((e) => e.id === activeExamId);

  useEffect(() => {
    if (activeExam) {
      setQuizConfigDraft({ ...DEFAULT_QUIZ_CONFIG, ...(activeExam.payload.quiz_config ?? {}) });
    }
  }, [activeExamId, activeExam]);

  const showToast = useCallback((msg: string, ms = 4500) => {
    setRegradeToast(msg);
    setTimeout(() => setRegradeToast(null), ms);
  }, []);

  const formatCorrectKey = (indices: number[]) =>
    indices
      .slice()
      .sort((a, b) => a - b)
      .map((i) => String.fromCharCode(65 + i))
      .join(",");

  const isOptionCorrect = (q: QuestionPayload, optIdx: number) => {
    if (q.correct_option_indices && q.correct_option_indices.length > 0) {
      return q.correct_option_indices.includes(optIdx);
    }
    const letter = ["A", "B", "C", "D"][optIdx];
    return q.answer_key
      .split(",")
      .map((s) => s.trim().toUpperCase())
      .includes(letter);
  };

  const liveTotalMarks = roundMarks(
    questions.reduce((sum, q) => sum + (Number(q.payload.marks) || 0), 0)
  );
  const liveCompetencyMarks = questions.reduce(
    (sum, q) =>
      sum +
      (COMPETENCY_QUESTION_TYPES.has(q.payload.question_type)
        ? Number(q.payload.marks) || 0
        : 0),
    0
  );
  const totalMarks =
    questions.length > 0
      ? liveTotalMarks
      : roundMarks(bankSummary.total_marks || activeExam?.payload.max_marks || 0);
  const competencyPct =
    liveTotalMarks > 0
      ? Math.round((liveCompetencyMarks / liveTotalMarks) * 100)
      : bankSummary.competency_pct;

  const persistExam = async (patch: Partial<TestExamPayload>) => {
    if (!activeExam) return;
    setSaveStatus("saving");
    try {
      const saved = await tauriApi.upsertTestExam(
        { ...activeExam.payload, ...patch, max_marks: totalMarks },
        activeExam.id
      );
      setExams((prev) => prev.map((e) => (e.id === saved.id ? saved : e)));
      setSaveStatus("saved");
      setLastSavedAt(new Date());
    } catch {
      setSaveStatus("error");
    }
  };

  const isMcqType = (t: string) => t === "mcq_single" || t === "mcq_multi";

  const addQuestion = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newStem.trim()) return;
    setSaveStatus("saving");
    const cleanedOptions = isMcqType(newType)
      ? newOptions.map((o) => o.trim())
      : [];
    const correctIndices =
      newType === "mcq_multi"
        ? newCorrectIndices
        : newType === "mcq_single"
        ? [Math.max(0, ["A", "B", "C", "D"].indexOf(newAnswerKey))]
        : [];
    const created = await tauriApi.upsertQuestion({
      grade_level: 10,
      subject_code: "MATH",
      question_type: newType,
      difficulty: "medium",
      blooms_level: newBlooms,
      language_code: "en",
      marks: newMarks,
      stem: newStem.trim(),
      options: cleanedOptions,
      answer_key: isMcqType(newType) ? formatCorrectKey(correctIndices) : "",
      rubric_keywords: [],
      correct_option_indices: correctIndices,
    });
    setQuestions((prev) => [created, ...prev]);
    setNewStem("");
    setNewOptions(["", "", "", ""]);
    setNewAnswerKey("A");
    setNewCorrectIndices([0]);
    await refreshBankSummary();
    setSaveStatus("saved");
    setLastSavedAt(new Date());
  };

  const saveQuestion = async (qDoc: JsonDocument<QuestionPayload>) => {
    setSaveStatus("saving");
    const saved = await tauriApi.upsertQuestion(qDoc.payload, qDoc.id);
    setQuestions((prev) => prev.map((x) => (x.id === saved.id ? saved : x)));
    setEditingQId(null);
    await refreshBankSummary();
    setSaveStatus("saved");
    setLastSavedAt(new Date());
  };

  const deleteQuestion = async (id: string) => {
    await tauriApi.deleteRecord("questions", id);
    setQuestions((prev) => prev.filter((q) => q.id !== id));
    await refreshBankSummary();
  };

  const handleRegradeFirst = async () => {
    if (!activeExam || questions.length === 0) return;
    const count = await tauriApi.regradeTestQuestion(
      activeExam.id,
      questions[0].id,
      questions[0].payload.marks,
      "Grace/bonus marks regrade"
    );
    setRegradeToast(`Selective Question Regrade updated ${count} submission(s) in SQLite & audit_logs.`);
    setTimeout(() => setRegradeToast(null), 3500);
  };

  const handleExportPdf = async () => {
    if (!activeExam) {
      window.print();
      return;
    }
    if (!isTauriRuntime()) {
      window.print();
      return;
    }
    setExportingPdf(true);
    try {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const safeName = (activeExam.payload.title || "mcraft-exam-paper").replace(
        /[^a-z0-9_-]/gi,
        "_"
      );
      const destPath = await save({
        defaultPath: `${safeName}.pdf`,
        filters: [{ name: "PDF Document", extensions: ["pdf"] }],
      });
      if (!destPath) {
        setExportingPdf(false);
        return;
      }

      // Sync current question IDs into active exam before exporting
      const syncedSections =
        activeExam.payload.sections.length > 0
          ? activeExam.payload.sections.map((s, idx) =>
              idx === 0 ? { ...s, question_ids: questions.map((q) => q.id) } : s
            )
          : [
              {
                name: "Section A",
                description: "Questions",
                question_ids: questions.map((q) => q.id),
              },
            ];
      const syncedExam = await tauriApi.upsertTestExam(
        { ...activeExam.payload, max_marks: totalMarks, sections: syncedSections },
        activeExam.id
      );
      setExams((prev) => prev.map((e) => (e.id === syncedExam.id ? syncedExam : e)));

      const savedPath = await tauriApi.exportTestPdf(syncedExam.id, destPath);
      setRegradeToast(`Exported A4 PDF to ${savedPath}`);
      setTimeout(() => setRegradeToast(null), 5000);
    } catch (err) {
      setRegradeToast(
        `PDF export failed: ${err instanceof Error ? err.message : String(err)}`
      );
      setTimeout(() => setRegradeToast(null), 5000);
    } finally {
      setExportingPdf(false);
    }
  };

  const handleTranslateQuestion = async (qId: string) => {
    setTranslatingId(qId);
    try {
      if (sarvamKey.trim()) {
        try {
          const qDoc = questions.find((x) => x.id === qId);
          if (!qDoc) return;
          const translatedStem = await translateTextWithSarvam(
            qDoc.payload.stem,
            targetLang,
            sarvamKey.trim()
          );
          const translatedOpts = await Promise.all(
            (qDoc.payload.options ?? []).map((opt) =>
              opt.trim()
                ? translateTextWithSarvam(opt, targetLang, sarvamKey.trim())
                : Promise.resolve(opt)
            )
          );
          const saved = await tauriApi.upsertQuestion(
            {
              ...qDoc.payload,
              stem: translatedStem,
              options: translatedOpts,
              language_code: targetLang,
            },
            qDoc.id
          );
          setQuestions((prev) => prev.map((x) => (x.id === saved.id ? saved : x)));
          setRegradeToast(`Translated question to ${targetLang.toUpperCase()} via Sarvam AI.`);
          setTimeout(() => setRegradeToast(null), 4000);
          return;
        } catch {
          // Fall through to Rust backend (handles Sarvam AI without CORS + MyMemory fallback)
        }
      }
      const updated = await tauriApi.translateTestQuestion(qId, targetLang, false);
      setQuestions((prev) => prev.map((x) => (x.id === updated.id ? updated : x)));
      setRegradeToast(`Translated question to ${targetLang.toUpperCase()}.`);
      setTimeout(() => setRegradeToast(null), 4000);
    } catch (err) {
      setRegradeToast(
        `Translation failed: ${err instanceof Error ? err.message : String(err)}`
      );
      setTimeout(() => setRegradeToast(null), 6000);
    } finally {
      setTranslatingId(null);
    }
  };

  const handleTranslatePaper = async () => {
    if (!activeExam) return;
    setTranslatingPaper(true);
    try {
      if (sarvamKey.trim()) {
        try {
          const translatedTitle = await translateTextWithSarvam(
            activeExam.payload.title,
            targetLang,
            sarvamKey.trim()
          );
          await tauriApi.upsertTestExam(
            { ...activeExam.payload, title: translatedTitle },
            activeExam.id
          );
          const updatedList: JsonDocument<QuestionPayload>[] = [];
          for (const qDoc of questions) {
            const tStem = await translateTextWithSarvam(
              qDoc.payload.stem,
              targetLang,
              sarvamKey.trim()
            );
            const tOpts = await Promise.all(
              (qDoc.payload.options ?? []).map((opt) =>
                opt.trim()
                  ? translateTextWithSarvam(opt, targetLang, sarvamKey.trim())
                  : Promise.resolve(opt)
              )
            );
            const saved = await tauriApi.upsertQuestion(
              {
                ...qDoc.payload,
                stem: tStem,
                options: tOpts,
                language_code: targetLang,
              },
              qDoc.id
            );
            updatedList.push(saved);
          }
          setQuestions(updatedList);
          await hydrate();
          setRegradeToast(`Translated entire exam paper to ${targetLang.toUpperCase()} via Sarvam AI.`);
          setTimeout(() => setRegradeToast(null), 4000);
          return;
        } catch {
          // Fall through to Rust backend (handles Sarvam AI without CORS + MyMemory fallback)
        }
      }
      const updatedQs = await tauriApi.translateEntireTestPaper(activeExam.id, targetLang);
      setQuestions(updatedQs);
      await hydrate();
      setRegradeToast(`Translated entire exam paper to ${targetLang.toUpperCase()}.`);
      setTimeout(() => setRegradeToast(null), 4000);
    } catch (err) {
      setRegradeToast(
        `Paper translation failed: ${err instanceof Error ? err.message : String(err)}`
      );
      setTimeout(() => setRegradeToast(null), 6000);
    } finally {
      setTranslatingPaper(false);
    }
  };

  const handleConvertScriptOffline = async () => {
    if (!activeExam) return;
    setTranslatingPaper(true);
    try {
      const convertedTitle = await convertIndicScriptOffline(activeExam.payload.title, targetLang);
      await tauriApi.upsertTestExam(
        { ...activeExam.payload, title: convertedTitle },
        activeExam.id
      );
      const updatedList: JsonDocument<QuestionPayload>[] = [];
      for (const qDoc of questions) {
        const cStem = await convertIndicScriptOffline(qDoc.payload.stem, targetLang);
        const cOpts = await Promise.all(
          (qDoc.payload.options ?? []).map((opt) =>
            convertIndicScriptOffline(opt, targetLang)
          )
        );
        const saved = await tauriApi.upsertQuestion(
          {
            ...qDoc.payload,
            stem: cStem,
            options: cOpts,
            language_code: targetLang,
          },
          qDoc.id
        );
        updatedList.push(saved);
      }
      setQuestions(updatedList);
      await hydrate();
      setRegradeToast(
        `Converted script to ${targetLang.toUpperCase()} offline via Sanscript (0 rate limits).`
      );
      setTimeout(() => setRegradeToast(null), 4000);
    } finally {
      setTranslatingPaper(false);
    }
  };

  const handleSaveSarvamKey = async (e: React.FormEvent) => {
    e.preventDefault();
    await tauriApi.setAppSetting(SARVAM_API_KEY_SETTING, sarvamKey.trim());
    setShowSarvamConfig(false);
    setRegradeToast(
      sarvamKey.trim()
        ? "Sarvam AI API key saved in encrypted SQLite."
        : "Sarvam AI key cleared (using built-in translator fallback)."
    );
    setTimeout(() => setRegradeToast(null), 3500);
  };

  return (
    <div className="space-y-4">
      {/* Compact Header Surface Card */}
      <div className="flex flex-col gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2.5 shadow-sm">
        <div className="flex items-center justify-between gap-2">
          <div className="min-w-0">
            <h1 className="truncate whitespace-nowrap text-base font-semibold tracking-tight">
              Question Bank &amp; Blueprint
            </h1>
            <p className="hidden truncate text-[11px] text-[var(--text-secondary)] md:block">
              SQLite bank • CBSE &ge;50% competency validator • ∑ KaTeX Math • Selective regrade
            </p>
          </div>
          <div className="shrink-0">
            <SaveStatusBadge status={saveStatus} lastSavedAt={lastSavedAt} />
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-2 text-xs">
          <div className="flex items-center gap-1.5">
            {/* Translate / Script Dropdown */}
            <div className="relative">
              <button
                type="button"
                aria-haspopup="menu"
                aria-expanded={headerMenu === "translate"}
                onClick={() => setHeaderMenu(headerMenu === "translate" ? null : "translate")}
                className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              >
                <Languages className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                <span>Translate</span>
                <ChevronDown
                  className={`h-3.5 w-3.5 text-[var(--text-muted)] transition-transform ${
                    headerMenu === "translate" ? "rotate-180" : ""
                  }`}
                />
              </button>
              {headerMenu === "translate" && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setHeaderMenu(null)} />
                  <div
                    role="menu"
                    className="absolute start-0 z-30 mt-1.5 w-64 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-2 shadow-lg space-y-1.5"
                  >
                    <div className="px-1 text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                      Target Language
                    </div>
                    <select
                      aria-label="Target Translation Language"
                      value={targetLang}
                      onChange={(e) => setTargetLang(e.target.value)}
                      className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs"
                    >
                      {TRANSLATE_LANGUAGES.map((l) => (
                        <option key={l.code} value={l.code}>
                          {l.label}
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        handleTranslatePaper();
                        setHeaderMenu(null);
                      }}
                      disabled={translatingPaper || questions.length === 0}
                      className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs font-medium text-[var(--accent-primary)] hover:bg-[var(--bg-active)] disabled:opacity-50"
                    >
                      <Languages className="h-3.5 w-3.5" />
                      {translatingPaper ? "Translating…" : "Translate Entire Paper"}
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        handleConvertScriptOffline();
                        setHeaderMenu(null);
                      }}
                      disabled={translatingPaper || questions.length === 0}
                      className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs font-medium text-emerald-700 hover:bg-emerald-50 disabled:opacity-50 dark:text-emerald-300 dark:hover:bg-emerald-950/40"
                    >
                      <Repeat className="h-3.5 w-3.5" />
                      Convert Script (Offline)
                    </button>
                    <div className="border-t border-[var(--border-subtle)] pt-1">
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          setShowSarvamConfig((v) => !v);
                          setHeaderMenu(null);
                        }}
                        className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                      >
                        <KeyRound className={`h-3.5 w-3.5 ${sarvamKey.trim() ? "text-emerald-500" : "text-amber-500"}`} />
                        Sarvam AI API Key
                      </button>
                    </div>
                  </div>
                </>
              )}
            </div>

            {/* Tools Dropdown */}
            <div className="relative">
              <button
                type="button"
                aria-haspopup="menu"
                aria-expanded={headerMenu === "tools"}
                onClick={() => setHeaderMenu(headerMenu === "tools" ? null : "tools")}
                className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              >
                <SlidersHorizontal className="h-3.5 w-3.5" />
                <span>Tools</span>
                <ChevronDown
                  className={`h-3.5 w-3.5 text-[var(--text-muted)] transition-transform ${
                    headerMenu === "tools" ? "rotate-180" : ""
                  }`}
                />
              </button>
              {headerMenu === "tools" && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setHeaderMenu(null)} />
                  <div
                    role="menu"
                    className="absolute start-0 z-30 mt-1.5 w-52 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                  >
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        setBulkImportOpen(true);
                        setHeaderMenu(null);
                      }}
                      className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)]"
                    >
                      <Upload className="h-3.5 w-3.5" /> Bulk Import
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        setSettingsOpen(true);
                        setHeaderMenu(null);
                      }}
                      className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)]"
                    >
                      <SlidersHorizontal className="h-3.5 w-3.5" /> Quiz Settings
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      disabled={!activeExam}
                      onClick={() => {
                        setExportModalOpen(true);
                        setHeaderMenu(null);
                      }}
                      className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)] disabled:opacity-50"
                    >
                      <Share2 className="h-3.5 w-3.5" /> HTML / Shuffled Sets
                    </button>
                    <div className="my-1 border-t border-[var(--border-subtle)]" />
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        handleRegradeFirst();
                        setHeaderMenu(null);
                      }}
                      className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)]"
                    >
                      <RotateCcw className="h-3.5 w-3.5" /> Regrade Question
                    </button>
                  </div>
                </>
              )}
            </div>
          </div>

          <button
            type="button"
            onClick={handleExportPdf}
            disabled={exportingPdf}
            className="inline-flex h-8 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
          >
            <Printer className="h-3.5 w-3.5" />
            <span className="hidden sm:inline">{exportingPdf ? "Exporting…" : "Export A4 PDF"}</span>
            <span className="sm:hidden">{exportingPdf ? "…" : "PDF"}</span>
          </button>
        </div>
      </div>

      {/* Single-Row Tab Strip */}
      <div className="flex items-center gap-1 overflow-x-auto rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-1 text-xs">
        {[
          { id: "bank" as const, short: "Bank", label: "Question Bank" },
          { id: "shared_banks" as const, short: "XML & GIFT", label: "Shared Banks / XML & GIFT" },
          { id: "exam" as const, short: "Exam Builder", label: "Exam Builder & Exports" },
          { id: "quiz" as const, short: "Quiz", label: "Interactive Quiz", icon: Play },
        ].map((tab) => {
          const Icon = tab.icon;
          return (
            <button
              key={tab.id}
              type="button"
              onClick={() => setActiveTab(tab.id)}
              className={`inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] px-3 py-1.5 font-medium transition ${
                activeTab === tab.id
                  ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              {Icon && <Icon className="h-3.5 w-3.5" />}
              <span className="hidden lg:inline">{tab.label}</span>
              <span className="lg:hidden">{tab.short}</span>
            </button>
          );
        })}
      </div>

      {/* Compact CBSE Competency Banner */}
      <SurfaceCard className="flex flex-wrap items-center justify-between gap-2 px-3.5 py-2.5">
        <div className="flex items-center gap-2 text-xs font-medium">
          {competencyPct >= 50 ? (
            <CheckCircle2 className="h-4 w-4 shrink-0 text-[var(--status-success)]" />
          ) : (
            <AlertTriangle className="h-4 w-4 shrink-0 text-[var(--status-warning)]" />
          )}
          <span className="whitespace-nowrap">
            CBSE Competency:{" "}
            <strong className="tabular-nums">{competencyPct}%</strong>
            <span className="ml-1.5 hidden text-[var(--text-muted)] sm:inline">
              (Benchmark &ge;50%)
            </span>
          </span>
        </div>
        <span className="whitespace-nowrap text-xs text-[var(--text-muted)] tabular-nums">
          {questions.length} Qs • {totalMarks} Marks
        </span>
      </SurfaceCard>

      {regradeToast && (
        <div className="rounded-[var(--radius-md)] bg-[var(--status-success-bg)] px-4 py-2 text-xs font-medium text-[var(--status-success)]">
          {regradeToast}
        </div>
      )}

      {showSarvamConfig && (
        <SurfaceCard className="p-3.5">
          <form onSubmit={handleSaveSarvamKey} className="flex flex-wrap items-center gap-2 text-xs">
            <span className="font-semibold">Sarvam AI API Subscription Key:</span>
            <input
              type="password"
              value={sarvamKey}
              onChange={(e) => setSarvamKey(e.target.value)}
              placeholder="Enter Sarvam AI api-subscription-key..."
              className="w-full flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5 sm:w-auto sm:min-w-[240px]"
            />
            <button
              type="submit"
              className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3 py-1.5 font-medium text-[var(--text-on-accent)]"
            >
              Save Key
            </button>
          </form>
        </SurfaceCard>
      )}

      {activeTab === "shared_banks" ? (
        <QuestionBankManager />
      ) : activeTab === "quiz" && activeExam ? (
        <InteractiveQuizRunner
          testId={activeExam.id}
          examTitle={activeExam.payload.title}
          onOpenSettings={() => setSettingsOpen(true)}
          onToast={showToast}
        />
      ) : (
      <div className="grid grid-cols-1 gap-6 lg:grid-cols-12">
        <SurfaceCard className={`space-y-3 p-4 ${activeTab === "exam" ? "hidden" : "lg:col-span-6"}`}>
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-sm font-semibold">Question Bank Builder</h2>
            <span className="text-[11px] text-[var(--text-muted)] tabular-nums">
              {questions.length} saved
            </span>
          </div>
          <form
            onSubmit={addQuestion}
            className="space-y-2.5 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3"
          >
            <div className="grid grid-cols-1 gap-2 text-xs sm:grid-cols-3">
              <div className="space-y-1">
                <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                  Type
                </span>
                <div className="relative">
                  <button
                    type="button"
                    aria-label="Question Type"
                    aria-haspopup="listbox"
                    aria-expanded={headerMenu === "qtype"}
                    onClick={() => setHeaderMenu(headerMenu === "qtype" ? null : "qtype")}
                    className="flex h-8 w-full items-center justify-between gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
                  >
                    <span className="truncate">
                      {(
                        {
                          mcq_single: "MCQ (Single)",
                          mcq_multi: "MCQ (Multi)",
                          assertion_reason: "Assertion-Reason",
                          case_study: "Case Study",
                          short_answer: "Short Answer",
                          long_answer: "Long Answer",
                        } as Record<string, string>
                      )[newType] ?? newType}
                    </span>
                    <ChevronDown
                      className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                        headerMenu === "qtype" ? "rotate-180" : ""
                      }`}
                    />
                  </button>
                  {headerMenu === "qtype" && (
                    <>
                      <div className="fixed inset-0 z-20" onClick={() => setHeaderMenu(null)} />
                      <div
                        role="listbox"
                        className="absolute start-0 z-30 mt-1 w-48 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                      >
                        {(
                          [
                            ["mcq_single", "MCQ (Single)"],
                            ["mcq_multi", "MCQ (Multi)"],
                            ["assertion_reason", "Assertion-Reason"],
                            ["case_study", "Case Study"],
                            ["short_answer", "Short Answer"],
                            ["long_answer", "Long Answer"],
                          ] as const
                        ).map(([val, label]) => (
                          <button
                            key={val}
                            type="button"
                            role="option"
                            aria-selected={newType === val}
                            onClick={() => {
                              setNewType(val);
                              setHeaderMenu(null);
                            }}
                            className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                              newType === val
                                ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                                : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                            }`}
                          >
                            <span>{label}</span>
                            {newType === val && <Check className="h-3.5 w-3.5 shrink-0" />}
                          </button>
                        ))}
                      </div>
                    </>
                  )}
                </div>
              </div>

              <div className="space-y-1">
                <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                  Bloom&rsquo;s Level
                </span>
                <div className="relative">
                  <button
                    type="button"
                    aria-label="Bloom's Level"
                    aria-haspopup="listbox"
                    aria-expanded={headerMenu === "blooms"}
                    onClick={() => setHeaderMenu(headerMenu === "blooms" ? null : "blooms")}
                    className="flex h-8 w-full items-center justify-between gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs capitalize text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
                  >
                    <span className="truncate">{newBlooms}</span>
                    <ChevronDown
                      className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                        headerMenu === "blooms" ? "rotate-180" : ""
                      }`}
                    />
                  </button>
                  {headerMenu === "blooms" && (
                    <>
                      <div className="fixed inset-0 z-20" onClick={() => setHeaderMenu(null)} />
                      <div
                        role="listbox"
                        className="absolute start-0 z-30 mt-1 w-40 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                      >
                        {(["remember", "understand", "apply", "analyze", "evaluate"] as const).map(
                          (val) => (
                            <button
                              key={val}
                              type="button"
                              role="option"
                              aria-selected={newBlooms === val}
                              onClick={() => {
                                setNewBlooms(val);
                                setHeaderMenu(null);
                              }}
                              className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs capitalize transition ${
                                newBlooms === val
                                  ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                                  : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                              }`}
                            >
                              <span>{val}</span>
                              {newBlooms === val && <Check className="h-3.5 w-3.5 shrink-0" />}
                            </button>
                          )
                        )}
                      </div>
                    </>
                  )}
                </div>
              </div>

              <label className="space-y-1">
                <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                  Marks
                </span>
                <input
                  aria-label="Marks"
                  type="number"
                  min={1}
                  max={20}
                  value={newMarks}
                  onChange={(e) => setNewMarks(Number(e.target.value))}
                  className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs tabular-nums"
                />
              </label>
            </div>
            <div className="flex gap-2">
              <input
                value={newStem}
                onChange={(e) => setNewStem(e.target.value)}
                placeholder="Enter question stem…"
                className="h-8 min-w-0 flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs placeholder:text-[var(--text-muted)]"
              />
              <button
                type="submit"
                className="inline-flex h-8 shrink-0 items-center gap-1 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
              >
                <Plus className="h-3.5 w-3.5" /> Add
              </button>
            </div>
            {isMcqType(newType) && (
              <div className="space-y-2 pt-1">
                <div className="grid grid-cols-2 gap-2 text-xs">
                  {["A", "B", "C", "D"].map((letter, optIdx) => (
                    <div key={letter} className="flex items-center gap-1.5">
                      <span className="w-5 text-center font-semibold text-[var(--text-muted)]">
                        {letter})
                      </span>
                      <input
                        value={newOptions[optIdx] ?? ""}
                        onChange={(e) => {
                          const val = e.target.value;
                          setNewOptions((prev) => {
                            const next = [...prev];
                            while (next.length < 4) next.push("");
                            next[optIdx] = val;
                            return next;
                          });
                        }}
                        placeholder={`Option ${letter}`}
                        className="flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
                      />
                    </div>
                  ))}
                </div>
                <div className="flex flex-wrap items-center gap-2 text-xs">
                  <span className="text-[var(--text-muted)]">
                    {newType === "mcq_multi" ? "Correct Options (select all):" : "Correct Answer:"}
                  </span>
                  {newType === "mcq_multi" ? (
                    <div className="flex items-center gap-2">
                      {["A", "B", "C", "D"].map((l, idx) => (
                        <label key={l} className="inline-flex cursor-pointer items-center gap-1">
                          <input
                            type="checkbox"
                            checked={newCorrectIndices.includes(idx)}
                            onChange={(e) =>
                              setNewCorrectIndices((prev) =>
                                e.target.checked
                                  ? [...prev, idx].sort((a, b) => a - b)
                                  : prev.filter((x) => x !== idx)
                              )
                            }
                          />
                          <span>{l}</span>
                        </label>
                      ))}
                    </div>
                  ) : (
                    <select
                      value={newAnswerKey}
                      onChange={(e) => setNewAnswerKey(e.target.value)}
                      className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
                    >
                      {["A", "B", "C", "D"].map((l) => (
                        <option key={l} value={l}>
                          Option {l}
                        </option>
                      ))}
                    </select>
                  )}
                </div>
              </div>
            )}
          </form>

          {questions.length === 0 ? (
            <div className="py-8 text-center text-xs text-[var(--text-muted)]">
              No questions yet. Add one above or use Tools &rarr; Bulk Import.
            </div>
          ) : (
            <div className="space-y-2.5">
              {questions.map((q, idx) => (
                <div
                  key={q.id}
                  className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] p-3 text-sm"
                >
                  {editingQId === q.id ? (
                    <div className="space-y-2 text-xs">
                      <div className="grid grid-cols-3 gap-2">
                        <select
                          value={q.payload.question_type}
                          onChange={(e) =>
                            setQuestions((prev) =>
                              prev.map((x) =>
                                x.id === q.id
                                  ? { ...x, payload: { ...x.payload, question_type: e.target.value } }
                                  : x
                              )
                            )
                          }
                          className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                        >
                          <option value="mcq_single">MCQ</option>
                          <option value="assertion_reason">Assertion-Reason</option>
                          <option value="case_study">Case Study</option>
                          <option value="short_answer">Short Answer</option>
                          <option value="long_answer">Long Answer</option>
                        </select>
                        <input
                          type="number"
                          min={1}
                          max={20}
                          value={q.payload.marks}
                          onChange={(e) =>
                            setQuestions((prev) =>
                              prev.map((x) =>
                                x.id === q.id
                                  ? { ...x, payload: { ...x.payload, marks: Number(e.target.value) } }
                                  : x
                              )
                            )
                          }
                          className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                        />
                        <button
                          onClick={() => saveQuestion(q)}
                          className="inline-flex items-center justify-center gap-1 rounded bg-[var(--accent-primary)] text-white"
                        >
                          <Check className="h-3.5 w-3.5" /> Save
                        </button>
                      </div>
                      <div className="flex flex-wrap items-center gap-1 pt-0.5">
                        <span className="mr-1 rounded bg-emerald-600/10 px-1.5 py-0.5 text-[10px] font-semibold text-emerald-700 dark:text-emerald-300">
                          ∑ KaTeX
                        </span>
                        {[
                          { label: "$...$", snippet: " $x^2 + y^2 = r^2$" },
                          { label: "a/b", snippet: " $\\frac{a}{b}$" },
                          { label: "√x", snippet: " $\\sqrt{x}$" },
                          { label: "xⁿ", snippet: " $x^{n}$" },
                          { label: "∫", snippet: " $\\int_a^b f(x)\\,dx$" },
                          { label: "∑", snippet: " $\\sum_{i=1}^{n} x_i$" },
                          { label: "θ", snippet: " $\\theta$" },
                        ].map((chip) => (
                          <button
                            key={chip.label}
                            type="button"
                            onClick={() =>
                              setQuestions((prev) =>
                                prev.map((x) =>
                                  x.id === q.id
                                    ? {
                                        ...x,
                                        payload: {
                                          ...x.payload,
                                          stem: `${x.payload.stem}${chip.snippet}`,
                                        },
                                      }
                                    : x
                                )
                              )
                            }
                            className="h-5 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 font-mono text-[10px] text-[var(--text-secondary)] hover:border-emerald-600/50 hover:text-[var(--text-primary)]"
                            title={`Insert ${chip.snippet.trim()}`}
                          >
                            {chip.label}
                          </button>
                        ))}
                      </div>
                      <textarea
                        rows={2}
                        value={q.payload.stem}
                        onChange={(e) =>
                          setQuestions((prev) =>
                            prev.map((x) =>
                              x.id === q.id
                                ? { ...x, payload: { ...x.payload, stem: e.target.value } }
                                : x
                            )
                          )
                        }
                        placeholder="Type question text (supports KaTeX LaTeX like $E=mc^2$ or $\frac{a}{b}$)"
                        className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] p-2 text-xs"
                      />
                      <div className="rounded border border-emerald-600/20 bg-emerald-500/5 px-2.5 py-1.5 text-xs text-[var(--text-primary)]">
                        <span className="mr-1.5 text-[10px] font-semibold uppercase tracking-wide text-emerald-700 dark:text-emerald-300">
                          KaTeX Preview:
                        </span>
                        {renderPdfMathHtml(q.payload.stem) ? (
                          <MathText text={q.payload.stem} />
                        ) : (
                          <span className="text-[11px] text-[var(--text-muted)]">
                            Wrap equations in <code>$...$</code> or click a button above.
                          </span>
                        )}
                      </div>
                      {isMcqType(q.payload.question_type) && (
                        <div className="space-y-1.5 pt-1">
                          <div className="grid grid-cols-2 gap-1.5">
                            {["A", "B", "C", "D"].map((letter, optIdx) => (
                              <div key={letter} className="flex items-center gap-1">
                                <span className="w-4 font-semibold text-[var(--text-muted)]">
                                  {letter})
                                </span>
                                <input
                                  value={q.payload.options?.[optIdx] ?? ""}
                                  onChange={(e) => {
                                    const val = e.target.value;
                                    setQuestions((prev) =>
                                      prev.map((x) => {
                                        if (x.id !== q.id) return x;
                                        const opts = [...(x.payload.options ?? [])];
                                        while (opts.length < 4) opts.push("");
                                        opts[optIdx] = val;
                                        return { ...x, payload: { ...x.payload, options: opts } };
                                      })
                                    );
                                  }}
                                  placeholder={`Option ${letter}`}
                                  className="flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                                />
                              </div>
                            ))}
                          </div>
                          <div className="flex items-center gap-2">
                            <span className="text-[var(--text-muted)]">Correct Answer:</span>
                            <select
                              value={q.payload.answer_key || "A"}
                              onChange={(e) => {
                                const ans = e.target.value;
                                setQuestions((prev) =>
                                  prev.map((x) =>
                                    x.id === q.id
                                      ? { ...x, payload: { ...x.payload, answer_key: ans } }
                                      : x
                                  )
                                );
                              }}
                              className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                            >
                              {["A", "B", "C", "D"].map((l) => (
                                <option key={l} value={l}>
                                  Option {l}
                                </option>
                              ))}
                            </select>
                          </div>
                        </div>
                      )}
                    </div>
                  ) : (
                    <>
                      <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
                        <span>
                          Q{idx + 1} • {q.payload.question_type} • {q.payload.blooms_level}
                        </span>
                        <div className="flex items-center gap-2">
                          <span className="font-semibold text-[var(--text-primary)]">
                            {q.payload.marks} Marks
                          </span>
                          <button
                            onClick={() => handleTranslateQuestion(q.id)}
                            disabled={translatingId === q.id}
                            className="rounded p-1 text-[var(--accent-primary)] hover:bg-[var(--accent-subtle)] disabled:opacity-50"
                            title={`Translate question to ${targetLang.toUpperCase()}`}
                          >
                            <Languages className="h-3 w-3" />
                          </button>
                          <button
                            onClick={() => setEditingQId(q.id)}
                            className="rounded p-1 hover:bg-[var(--bg-hover)]"
                          >
                            <Pencil className="h-3 w-3" />
                          </button>
                          <button
                            onClick={() => deleteQuestion(q.id)}
                            className="rounded p-1 text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </div>
                      </div>
                      <p className="mt-1 whitespace-pre-wrap">
                        <MathText text={q.payload.stem} />
                      </p>
                      {q.payload.code_block && (
                        <pre className="mt-2 overflow-x-auto rounded bg-slate-900 p-2.5 font-mono text-[11px] text-slate-100">
                          <code>{q.payload.code_block}</code>
                        </pre>
                      )}
                      {isMcqType(q.payload.question_type) &&
                        (q.payload.options?.length ?? 0) > 0 && (
                          <div className="mt-2 grid grid-cols-2 gap-1.5 text-xs">
                            {q.payload.options.slice(0, 6).map((opt, optIdx) => {
                              const letter = String.fromCharCode(65 + optIdx);
                              const isCorrect = isOptionCorrect(q.payload, optIdx);
                              return (
                                <div
                                  key={letter}
                                  className={`rounded px-2 py-1 ${
                                    isCorrect
                                      ? "bg-[var(--status-success-bg)] font-medium text-[var(--status-success)]"
                                      : "bg-[var(--bg-canvas)] text-[var(--text-secondary)]"
                                  }`}
                                >
                                  ({letter}) <MathText text={opt || "—"} />
                                </div>
                              );
                            })}
                          </div>
                        )}
                      {q.payload.explanation && (
                        <p className="mt-1.5 text-[11px] italic text-[var(--text-muted)]">
                          Explanation: {q.payload.explanation}
                        </p>
                      )}
                    </>
                  )}
                </div>
              ))}
            </div>
          )}
        </SurfaceCard>

        {activeExam && (
          <SurfaceCard elevated className={`p-8 ${activeTab === "exam" ? "lg:col-span-12" : "lg:col-span-6"}`}>
            <div className="border-b border-[var(--border-default)] pb-4 text-center">
              <div className="text-xs font-semibold uppercase tracking-widest text-[var(--text-muted)]">
                {t("tests.exam_paper_header", "Examination Paper")}
              </div>
              <input
                value={activeExam.payload.title}
                onChange={(e) => {
                  const title = e.target.value;
                  setExams((prev) =>
                    prev.map((x) =>
                      x.id === activeExam.id ? { ...x, payload: { ...x.payload, title } } : x
                    )
                  );
                }}
                onBlur={() => persistExam({ title: activeExam.payload.title })}
                className="mt-1 w-full bg-transparent text-center text-lg font-bold focus:outline-none"
              />
              <div className="mt-1 flex items-center justify-center gap-6 text-xs text-[var(--text-secondary)]">
                <span className="tabular-nums">Max Marks: {totalMarks}</span>
                <label className="flex items-center gap-1.5">
                  Time:
                  <input
                    type="number"
                    min={10}
                    max={180}
                    value={activeExam.payload.duration_minutes}
                    onChange={(e) => {
                      const duration_minutes = Number(e.target.value);
                      setExams((prev) =>
                        prev.map((x) =>
                          x.id === activeExam.id
                            ? { ...x, payload: { ...x.payload, duration_minutes } }
                            : x
                        )
                      );
                    }}
                    onBlur={() =>
                      persistExam({ duration_minutes: activeExam.payload.duration_minutes })
                    }
                    className="w-12 rounded border border-[var(--border-subtle)] bg-transparent px-1.5 py-0.5 text-center tabular-nums [appearance:textfield] [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none"
                  />
                  Mins
                </label>
              </div>
            </div>
            <div className="mt-5 space-y-4 text-sm">
              {questions.map((q, idx) => (
                <div key={q.id} className="space-y-1">
                  <div className="flex justify-between gap-4">
                    <span>
                      <strong>Q{idx + 1}.</strong> <MathText text={q.payload.stem} />
                    </span>
                    <span className="shrink-0 font-mono text-xs text-[var(--text-muted)]">
                      [{q.payload.marks}]
                    </span>
                  </div>
                  {isMcqType(q.payload.question_type) &&
                    (q.payload.options?.length ?? 0) > 0 && (
                      <div className="grid grid-cols-2 gap-x-6 gap-y-1 pl-5 text-xs text-[var(--text-secondary)]">
                        {q.payload.options.slice(0, 4).map((opt, optIdx) => (
                          <div key={optIdx}>
                            ({["A", "B", "C", "D"][optIdx]}) <MathText text={opt || "—"} />
                          </div>
                        ))}
                      </div>
                    )}
                </div>
              ))}
            </div>
          </SurfaceCard>
        )}
      </div>
      )}

      <BulkQuestionImportModal
        open={bulkImportOpen}
        onClose={() => setBulkImportOpen(false)}
        onImported={async (created) => {
          setQuestions((prev) => [...created, ...prev]);
          await refreshBankSummary();
          showToast(`Imported ${created.length} question(s) into SQLCipher Question Bank.`);
        }}
      />

      <QuizSettingsDrawer
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        config={quizConfigDraft}
        totalQuestions={questions.length}
        onChange={setQuizConfigDraft}
        onSave={async () => {
          await persistExam({ quiz_config: quizConfigDraft });
          showToast("Saved quiz runtime settings.");
        }}
      />

      {activeExam && (
        <StandaloneExportModal
          open={exportModalOpen}
          onClose={() => setExportModalOpen(false)}
          testId={activeExam.id}
          examTitle={activeExam.payload.title}
          onToast={showToast}
        />
      )}
    </div>
  );
};
