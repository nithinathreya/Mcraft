import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Plus, Printer, CheckCircle2, AlertTriangle, RotateCcw, Pencil, Trash2, Check, Languages, KeyRound, Repeat, Upload, SlidersHorizontal, Play, Share2, ChevronDown, Wifi, QrCode, Tag, Send, Search, FilePlus2, GraduationCap, Save, Eye, EyeOff, PenTool, Compass } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { MathText } from "@/components/pdf/MathText";
import { renderPdfMathHtml } from "@/components/pdf/pdfMathFormat";
import { SaveStatusBadge, type SaveStatus } from "@/components/common/SaveStatusBadge";
import { ConfirmDeleteModal } from "@/components/common/ConfirmDeleteModal";
import { TaxonomyChipBar } from "@/components/common/TaxonomyChipBar";
import { TaxonomyTagModal } from "@/components/common/TaxonomyTagModal";
import { DialCodeBadge } from "@/components/common/DialCodeBadge";
import { DiagramEditorModal } from "@/components/common/DiagramEditorModal";
import { JsxGraphStudioModal } from "@/components/jsxgraph/JsxGraphStudioModal";
import { QuestionDiagramRenderer } from "@/components/common/QuestionDiagramRenderer";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import { filterClassesForSession } from "@/lib/rbac";
import { useAppStore } from "@/store/appStore";
import { SARVAM_API_KEY_SETTING, translateTextWithSarvam } from "@/lib/sarvamTranslate";
import { convertIndicScriptOffline } from "@/lib/indicOfflineScript";
import type { CourseClassPayload, DialCodePayload, ExcalidrawDiagramSpec, JsonDocument, QuestionDiagram, QuestionPayload, QuizRuntimeConfig, TaxonomyMappingPayload, TestExamPayload } from "@/lib/types";
import { BulkQuestionImportModal } from "./BulkQuestionImportModal";
import { DEFAULT_QUIZ_CONFIG, QuizSettingsDrawer } from "./QuizSettingsDrawer";
import { InteractiveQuizRunner } from "./InteractiveQuizRunner";
import { StandaloneExportModal } from "./StandaloneExportModal";
import { QuestionBankManager } from "./QuestionBankManager";
import { ClassroomLanModal } from "@/modules/classroom-lan/ClassroomLanModal";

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
  const setGlobalClassId = useAppStore((s) => s.setActiveClassId);
  const pendingTestExamId = useAppStore((s) => s.pendingTestExamId);
  const activeSession = useAppStore((s) => s.activeSession);
  const [classes, setClasses] = useState<JsonDocument<CourseClassPayload>[]>([]);
  const [selectedClassId, setSelectedClassId] = useState<string>("");
  const [questions, setQuestions] = useState<JsonDocument<QuestionPayload>[]>([]);
  const [exams, setExams] = useState<JsonDocument<TestExamPayload>[]>([]);
  const [activeExamId, setActiveExamId] = useState<string>("");
  const [draftPaper, setDraftPaper] = useState<TestExamPayload | null>(null);
  const initializedRef = useRef(false);
  const [saveStatus, setSaveStatus] = useState<SaveStatus>("idle");
  const [lastSavedAt, setLastSavedAt] = useState<Date | null>(null);

  const [editingQId, setEditingQId] = useState<string | null>(null);
  const [newStem, setNewStem] = useState("");
  const [newType, setNewType] = useState("case_study");
  const [newMarks, setNewMarks] = useState(4);
  const [newBlooms, setNewBlooms] = useState("evaluate");
  const [newOptions, setNewOptions] = useState<string[]>(["", "", "", ""]);
  const [newAnswerKey, setNewAnswerKey] = useState("A");
  const [newNumericalAnswer, setNewNumericalAnswer] = useState("");
  const [newNumericalTolerance, setNewNumericalTolerance] = useState("0.01");
  const [newExplanation, setNewExplanation] = useState("");
  const [newLoCode, setNewLoCode] = useState("");
  const [newTagsRaw, setNewTagsRaw] = useState("");
  const [newDiagram, setNewDiagram] = useState<QuestionDiagram | null>(null);
  const [jsxGraphTarget, setJsxGraphTarget] = useState<
    | null
    | { mode: "new" }
    | { mode: "existing"; question: JsonDocument<QuestionPayload> }
  >(null);
  const [diagramModalTarget, setDiagramModalTarget] = useState<
    | null
    | { mode: "new" }
    | { mode: "existing"; question: JsonDocument<QuestionPayload> }
  >(null);
  const [showMoreFields, setShowMoreFields] = useState(false);
  const [questionFilter, setQuestionFilter] = useState("");
  const [typeFilter, setTypeFilter] = useState("all");
  const [bankScope, setBankScope] = useState<"paper" | "all">("paper");
  const [taxonomyOpen, setTaxonomyOpen] = useState(false);
  const [examTaxonomy, setExamTaxonomy] = useState<TaxonomyMappingPayload | null>(null);
  const [examDialCode, setExamDialCode] = useState<DialCodePayload | null>(null);
  const [mintingDial, setMintingDial] = useState(false);
  const [submittingReview, setSubmittingReview] = useState(false);
  const [examPendingDelete, setExamPendingDelete] = useState<JsonDocument<TestExamPayload> | null>(null);
  const [regradeToast, setRegradeToast] = useState<string | null>(null);
  const [exportingPdf, setExportingPdf] = useState(false);
  const [targetLang, setTargetLang] = useState("hi");
  const [translatingId, setTranslatingId] = useState<string | null>(null);
  const [translatingPaper, setTranslatingPaper] = useState(false);
  const [sarvamKey, setSarvamKey] = useState("");
  const [showSarvamConfig, setShowSarvamConfig] = useState(false);
  const [headerMenu, setHeaderMenu] = useState<"translate" | "tools" | "qtype" | "blooms" | "exams" | "classes" | null>(null);
  const [activeTab, setActiveTab] = useState<"bank" | "exam" | "quiz" | "shared_banks">("bank");
  const [bulkImportOpen, setBulkImportOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [exportModalOpen, setExportModalOpen] = useState(false);
  const [lanModalOpen, setLanModalOpen] = useState(false);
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

  const showToast = useCallback((msg: string, ms = 4500) => {
    setRegradeToast(msg);
    setTimeout(() => setRegradeToast(null), ms);
  }, []);

  const buildBlankDraft = useCallback(
    (cls: JsonDocument<CourseClassPayload> | undefined, fallbackClassId: string): TestExamPayload => {
      const subj = cls?.payload.subjects?.[0]?.subject_code || "MATH";
      const label = cls ? cls.payload.name : "General";
      return {
        title: `${label} • Unit Test`,
        class_id: cls?.id ?? fallbackClassId,
        subject_code: subj,
        exam_date: new Date().toISOString().slice(0, 10),
        duration_minutes: 45,
        max_marks: 0,
        status: "draft",
        instructions: [],
        sections: [{ name: "Section A", description: "Questions", question_ids: [] }],
        quiz_config: { ...DEFAULT_QUIZ_CONFIG },
      };
    },
    []
  );

  const hydrate = useCallback(async () => {
    const [qList, eList, rawClasses] = await Promise.all([
      tauriApi.listQuestions(),
      tauriApi.listTestExams(),
      tauriApi.listClasses().catch(() => [] as JsonDocument<CourseClassPayload>[]),
    ]);
    const visibleClasses = filterClassesForSession(rawClasses, activeSession);
    setQuestions(qList);
    setExams(eList);
    setClasses(visibleClasses);

    const pendingId = useAppStore.getState().pendingTestExamId;
    if (pendingId) {
      const pendingExam = eList.find((e) => e.id === pendingId);
      useAppStore.getState().setPendingTestExamId(null);
      if (pendingExam) {
        const examClassId = pendingExam.payload.class_id || "";
        initializedRef.current = true;
        setSelectedClassId(examClassId);
        if (examClassId) setGlobalClassId(examClassId);
        setActiveExamId(pendingExam.id);
        setDraftPaper(null);
        setQuestionFilter("");
        setTypeFilter("all");
        setBankScope("paper");
        setActiveTab("bank");
        showToast(`Opened "${pendingExam.payload.title}" from Exam Prep Studio.`);
        return;
      }
    }

    if (!initializedRef.current) {
      initializedRef.current = true;
      const curGlobalClassId = useAppStore.getState().activeClassId;
      const initialClass =
        visibleClasses.find((c) => c.id === curGlobalClassId) ?? visibleClasses[0];
      const initClassId = initialClass?.id ?? "";
      setSelectedClassId(initClassId);
      const forClass = eList.filter((e) => (e.payload.class_id || "") === initClassId);
      if (forClass.length > 0) {
        setActiveExamId(forClass[0].id);
        setDraftPaper(null);
      } else {
        setActiveExamId("");
        setDraftPaper(buildBlankDraft(initialClass, initClassId));
      }
    }
  }, [activeSession, buildBlankDraft, setGlobalClassId, showToast]);

  // Initial load on mount (never re-runs when local class/exam selections change)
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

  // Dedicated handoff watcher when user clicks "Send to Test Maker" from Exam Prep Studio
  useEffect(() => {
    if (!pendingTestExamId || !initializedRef.current) return;
    hydrate();
  }, [pendingTestExamId, hydrate]);

  const selectedClass = classes.find((c) => c.id === selectedClassId);
  const classExams = useMemo(
    () => exams.filter((e) => (e.payload.class_id || "") === selectedClassId),
    [exams, selectedClassId]
  );
  const activeExam = activeExamId ? exams.find((e) => e.id === activeExamId) : undefined;
  const isDraftPaper = !activeExam;
  const activePaperPayload = useMemo(
    () =>
      activeExam?.payload ??
      draftPaper ??
      buildBlankDraft(selectedClass, selectedClassId),
    [activeExam, draftPaper, buildBlankDraft, selectedClass, selectedClassId]
  );

  useEffect(() => {
    if (activeExam) {
      setQuizConfigDraft({ ...DEFAULT_QUIZ_CONFIG, ...(activeExam.payload.quiz_config ?? {}) });
      tauriApi
        .getTaxonomyMapping("test_exam", activeExam.id)
        .then((doc) => setExamTaxonomy(doc?.payload ?? null))
        .catch(() => setExamTaxonomy(null));
      tauriApi
        .listDialCodes("test_exam")
        .then((codes) => {
          const match = codes.find(
            (c) => c.payload.target_entity_id === activeExam.id && c.payload.status === "active"
          );
          setExamDialCode(match?.payload ?? null);
        })
        .catch(() => setExamDialCode(null));
    } else {
      setQuizConfigDraft({ ...DEFAULT_QUIZ_CONFIG, ...(draftPaper?.quiz_config ?? {}) });
      setExamTaxonomy(null);
      setExamDialCode(null);
    }
  }, [activeExamId, activeExam, draftPaper?.quiz_config]);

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

  const activeExamQuestionIds = useMemo(
    () => Array.from(new Set(activePaperPayload.sections.flatMap((s) => s.question_ids))),
    [activePaperPayload.sections]
  );

  const paperQuestionIdSet = useMemo(
    () => new Set(activeExamQuestionIds),
    [activeExamQuestionIds]
  );

  const paperQuestions = useMemo(() => {
    const byId = new Map(questions.map((q) => [q.id, q]));
    return activeExamQuestionIds
      .map((id) => byId.get(id))
      .filter((q): q is JsonDocument<QuestionPayload> => Boolean(q));
  }, [questions, activeExamQuestionIds]);

  const calcMarksForIds = useCallback(
    (ids: string[], qPool: JsonDocument<QuestionPayload>[] = questions) => {
      const idSet = new Set(ids);
      return roundMarks(
        qPool.reduce((sum, q) => sum + (idSet.has(q.id) ? Number(q.payload.marks) || 0 : 0), 0)
      );
    },
    [questions]
  );

  const totalMarks = roundMarks(
    paperQuestions.reduce((sum, q) => sum + (Number(q.payload.marks) || 0), 0)
  );
  const paperCompetencyMarks = paperQuestions.reduce(
    (sum, q) =>
      sum +
      (COMPETENCY_QUESTION_TYPES.has(q.payload.question_type)
        ? Number(q.payload.marks) || 0
        : 0),
    0
  );
  const competencyPct =
    totalMarks > 0
      ? Math.round((paperCompetencyMarks / totalMarks) * 100)
      : paperQuestions.length === 0
      ? 0
      : bankSummary.competency_pct;

  const ensureSavedPaper = useCallback(
    async (
      patch?: Partial<TestExamPayload>,
      qPool: JsonDocument<QuestionPayload>[] = questions
    ): Promise<JsonDocument<TestExamPayload> | null> => {
      setSaveStatus("saving");
      try {
        const merged: TestExamPayload = {
          ...activePaperPayload,
          ...patch,
          class_id: patch?.class_id ?? (activeExam ? activeExam.payload.class_id : selectedClassId),
        };
        const ids = Array.from(new Set(merged.sections.flatMap((s) => s.question_ids)));
        merged.max_marks = calcMarksForIds(ids, qPool);
        const saved = await tauriApi.upsertTestExam(merged, activeExam?.id);
        setExams((prev) =>
          prev.some((e) => e.id === saved.id)
            ? prev.map((e) => (e.id === saved.id ? saved : e))
            : [saved, ...prev]
        );
        setActiveExamId(saved.id);
        setDraftPaper(null);
        setSaveStatus("saved");
        setLastSavedAt(new Date());
        return saved;
      } catch {
        setSaveStatus("error");
        return null;
      }
    },
    [activeExam, activePaperPayload, calcMarksForIds, questions, selectedClassId]
  );

  const persistExam = async (patch: Partial<TestExamPayload>) => {
    await ensureSavedPaper(patch);
  };

  const resetQuestionBuilder = useCallback(() => {
    setEditingQId(null);
    setNewStem("");
    setNewOptions(["", "", "", ""]);
    setNewAnswerKey("A");
    setNewCorrectIndices([0]);
    setNewNumericalAnswer("");
    setNewNumericalTolerance("0.01");
    setNewExplanation("");
    setNewLoCode("");
    setNewTagsRaw("");
    setShowMoreFields(false);
    setQuestionFilter("");
    setTypeFilter("all");
    setBankScope("paper");
  }, []);

  const handleSelectClass = useCallback(
    (newClassId: string) => {
      setSelectedClassId(newClassId);
      setGlobalClassId(newClassId);
      const cls = classes.find((c) => c.id === newClassId);
      // Always open a fresh blank test draft & clear the Question Bank Builder when switching classes
      setActiveExamId("");
      setDraftPaper(buildBlankDraft(cls, newClassId));
      resetQuestionBuilder();
      setHeaderMenu(null);
      setExamTaxonomy(null);
      setExamDialCode(null);
      showToast(
        `Opened new blank test for ${cls?.payload.name ?? "Unassigned"}. Saved class papers are in the Papers menu.`
      );
    },
    [buildBlankDraft, classes, resetQuestionBuilder, setGlobalClassId, showToast]
  );

  const isMcqType = (t: string) => t === "mcq_single" || t === "mcq_multi";

  const handleOpenBlankPaper = () => {
    setActiveExamId("");
    setDraftPaper(buildBlankDraft(selectedClass, selectedClassId));
    resetQuestionBuilder();
    setHeaderMenu(null);
    setExamTaxonomy(null);
    setExamDialCode(null);
    showToast(`Started a new blank test paper for ${selectedClass?.payload.name ?? "this class"}.`);
  };

  const toggleQuestionInPaper = async (qId: string) => {
    const exists = paperQuestionIdSet.has(qId);
    const secs =
      activePaperPayload.sections.length > 0
        ? activePaperPayload.sections.map((s, idx) => {
            if (exists) {
              return { ...s, question_ids: s.question_ids.filter((id) => id !== qId) };
            }
            return idx === 0 && !s.question_ids.includes(qId)
              ? { ...s, question_ids: [...s.question_ids, qId] }
              : s;
          })
        : [{ name: "Section A", description: "Questions", question_ids: exists ? [] : [qId] }];
    await ensureSavedPaper({ sections: secs });
  };

  const handleMintExamDial = async () => {
    if (!activeExam) return;
    setMintingDial(true);
    try {
      const doc = await tauriApi.generateDialCode({
        target_entity_type: "test_exam",
        target_entity_id: activeExam.id,
        label: activeExam.payload.title,
        board_code: examTaxonomy?.organisational_framework.board ?? "CBSE",
        grade: examTaxonomy?.organisational_framework.grade ?? "10",
        subject_code: activeExam.payload.subject_code || "GEN",
      });
      setExamDialCode(doc.payload);
      showToast(`DIAL QR code ready: ${doc.payload.code}`);
    } catch (err) {
      showToast(`DIAL code failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setMintingDial(false);
    }
  };

  const handleSubmitPaperForReview = async () => {
    if (!activeExam) return;
    setSubmittingReview(true);
    try {
      await tauriApi.submitAssetForReview({
        entityType: "test_exam",
        entityId: activeExam.id,
        title: activeExam.payload.title,
        department: activeExam.payload.subject_code || undefined,
        comment: `Submitted from Test Maker (${activeExamQuestionIds.length || questions.length} questions, ${totalMarks} marks).`,
      });
      showToast("Paper submitted to CoKreat Content Review Queue (Staff Collab).");
    } catch (err) {
      showToast(`Review submission failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setSubmittingReview(false);
    }
  };

  const handleConfirmDeleteExam = async () => {
    const target = examPendingDelete;
    if (!target) return;
    setSaveStatus("saving");
    try {
      await tauriApi.deleteRecord("tests_exams", target.id);
      const lanStatus = await tauriApi.getClassroomLanStatus().catch(() => null);
      if (lanStatus?.running && lanStatus.active_test_id === target.id) {
        await tauriApi.setClassroomLanActiveTest(null).catch(() => {});
      }
      // Re-read authoritative list from SQLite so UI strictly mirrors the database
      const freshExams = await tauriApi.listTestExams();
      setExams(freshExams);
      if (activeExamId === target.id) {
        setActiveExamId("");
        setDraftPaper(buildBlankDraft(selectedClass, selectedClassId));
        resetQuestionBuilder();
        setExamTaxonomy(null);
        setExamDialCode(null);
      }
      setExamPendingDelete(null);
      setHeaderMenu(null);
      setSaveStatus("saved");
      setLastSavedAt(new Date());
      showToast(`Deleted "${target.payload.title}" and its submissions from the database.`);
    } catch (err) {
      setSaveStatus("error");
      showToast(`Delete failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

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
    const parsedNum = newType === "numerical" && newNumericalAnswer.trim() !== ""
      ? Number(newNumericalAnswer)
      : null;
    const parsedTol = newType === "numerical" && newNumericalTolerance.trim() !== ""
      ? Math.max(0, Number(newNumericalTolerance))
      : null;
    const parsedTags = newTagsRaw
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    const created = await tauriApi.upsertQuestion({
      grade_level:
        selectedClass?.payload.grade_level ??
        (Number(examTaxonomy?.organisational_framework.grade) || 10),
      subject_code: activePaperPayload.subject_code || "MATH",
      question_type: newType,
      difficulty: "medium",
      blooms_level: newBlooms,
      language_code: "en",
      marks: newMarks,
      stem: newStem.trim(),
      options: cleanedOptions,
      answer_key: isMcqType(newType)
        ? formatCorrectKey(correctIndices)
        : newType === "numerical" && parsedNum != null && Number.isFinite(parsedNum)
        ? String(parsedNum)
        : "",
      rubric_keywords: [],
      correct_option_indices: correctIndices,
      explanation: newExplanation.trim() || null,
      ncert_lo_code: newLoCode.trim() || null,
      tags: parsedTags,
      numerical_answer: parsedNum != null && Number.isFinite(parsedNum) ? parsedNum : null,
      numerical_tolerance: parsedTol != null && Number.isFinite(parsedTol) ? parsedTol : null,
      diagram: newDiagram,
    });
    const nextQuestions = [created, ...questions];
    setQuestions(nextQuestions);
    // Attach new question to active paper (persists blank draft into SQLite for the selected class)
    const secs =
      activePaperPayload.sections.length > 0
        ? activePaperPayload.sections.map((s, idx) =>
            idx === 0 && !s.question_ids.includes(created.id)
              ? { ...s, question_ids: [...s.question_ids, created.id] }
              : s
          )
        : [{ name: "Section A", description: "Questions", question_ids: [created.id] }];
    await ensureSavedPaper({ sections: secs }, nextQuestions);
    setNewStem("");
    setNewOptions(["", "", "", ""]);
    setNewAnswerKey("A");
    setNewCorrectIndices([0]);
    setNewNumericalAnswer("");
    setNewNumericalTolerance("0.01");
    setNewExplanation("");
    setNewLoCode("");
    setNewTagsRaw("");
    setNewDiagram(null);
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
    setSaveStatus("saving");
    try {
      await tauriApi.deleteRecord("questions", id);
      // Backend atomically deletes the question and scrubs its ID from all tests_exams sections.
      const [freshQuestions, freshExams] = await Promise.all([
        tauriApi.listQuestions(),
        tauriApi.listTestExams(),
      ]);
      setQuestions(freshQuestions);
      setExams(freshExams);
      if (draftPaper) {
        setDraftPaper((prev) =>
          prev
            ? {
                ...prev,
                sections: prev.sections.map((s) => ({
                  ...s,
                  question_ids: s.question_ids.filter((qid) => qid !== id),
                })),
              }
            : null
        );
      }
      await refreshBankSummary();
      setSaveStatus("saved");
      setLastSavedAt(new Date());
      showToast("Question deleted from the database.");
    } catch (err) {
      setSaveStatus("error");
      showToast(`Delete failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const scopedQuestions =
    bankScope === "paper" ? paperQuestions : questions;

  const filteredQuestions = scopedQuestions.filter((q) => {
    if (typeFilter !== "all" && q.payload.question_type !== typeFilter) return false;
    if (!questionFilter.trim()) return true;
    const needle = questionFilter.trim().toLowerCase();
    return (
      q.payload.stem.toLowerCase().includes(needle) ||
      (q.payload.ncert_lo_code ?? "").toLowerCase().includes(needle) ||
      (q.payload.tags ?? []).some((tg) => tg.toLowerCase().includes(needle)) ||
      q.payload.blooms_level.toLowerCase().includes(needle)
    );
  });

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

      // Sync current paper's question IDs (scoped to this class test) before exporting
      const syncedSections =
        activeExam.payload.sections.length > 0
          ? activeExam.payload.sections.map((s, idx) =>
              idx === 0 ? { ...s, question_ids: paperQuestions.map((q) => q.id) } : s
            )
          : [
              {
                name: "Section A",
                description: "Questions",
                question_ids: paperQuestions.map((q) => q.id),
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
              SQLCipher bank • CBSE &ge;50% • QuML v1.1 • ∑ KaTeX • DIAL QR • Classroom Wi-Fi
            </p>
          </div>
          <div className="shrink-0">
            <SaveStatusBadge status={saveStatus} lastSavedAt={lastSavedAt} />
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-2 text-xs">
          <div className="flex flex-wrap items-center gap-1.5">
            {/* Class Selector (Switching class opens a new blank test for that class) */}
            <div className="relative">
              <button
                type="button"
                aria-haspopup="listbox"
                aria-expanded={headerMenu === "classes"}
                onClick={() => setHeaderMenu(headerMenu === "classes" ? null : "classes")}
                className="inline-flex h-8 max-w-[180px] items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--accent-primary)]/40 bg-[var(--accent-subtle)] px-2.5 font-medium text-[var(--accent-primary)] hover:opacity-90"
                title="Select class (opens a new blank test for that class)"
              >
                <GraduationCap className="h-3.5 w-3.5 shrink-0" />
                <span className="truncate">
                  {selectedClass?.payload.name ?? (classes.length === 0 ? "All Classes" : "Unassigned")}
                </span>
                <ChevronDown
                  className={`h-3.5 w-3.5 shrink-0 transition-transform ${
                    headerMenu === "classes" ? "rotate-180" : ""
                  }`}
                />
              </button>
              {headerMenu === "classes" && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setHeaderMenu(null)} />
                  <div
                    role="listbox"
                    className="absolute start-0 z-30 mt-1.5 max-h-64 w-60 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                  >
                    <div className="px-2 pb-1 text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                      Switch Class (New Blank Test)
                    </div>
                    {classes.map((cls) => {
                      const count = exams.filter((e) => (e.payload.class_id || "") === cls.id).length;
                      return (
                        <button
                          key={cls.id}
                          type="button"
                          role="option"
                          aria-selected={cls.id === selectedClassId}
                          onClick={() => handleSelectClass(cls.id)}
                          className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                            cls.id === selectedClassId
                              ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                              : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                          }`}
                        >
                          <span className="truncate">{cls.payload.name}</span>
                          <span className="shrink-0 text-[10px] text-[var(--text-muted)] tabular-nums">
                            {count} test{count === 1 ? "" : "s"}
                          </span>
                        </button>
                      );
                    })}
                    <div className="my-1 border-t border-[var(--border-subtle)]" />
                    <button
                      type="button"
                      role="option"
                      aria-selected={selectedClassId === ""}
                      onClick={() => handleSelectClass("")}
                      className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                        selectedClassId === ""
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span>Unassigned / General</span>
                      <span className="shrink-0 text-[10px] text-[var(--text-muted)] tabular-nums">
                        {exams.filter((e) => !(e.payload.class_id || "")).length}
                      </span>
                    </button>
                  </div>
                </>
              )}
            </div>

            {/* Saved Class Test Papers Switcher */}
            <div className="relative">
              <button
                type="button"
                aria-haspopup="listbox"
                aria-expanded={headerMenu === "exams"}
                onClick={() => setHeaderMenu(headerMenu === "exams" ? null : "exams")}
                className="inline-flex h-8 max-w-[200px] items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                title="Switch, create, or delete saved tests for this class"
              >
                <span className="truncate">
                  {isDraftPaper ? `Draft: ${activePaperPayload.title}` : activePaperPayload.title}
                </span>
                <ChevronDown
                  className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                    headerMenu === "exams" ? "rotate-180" : ""
                  }`}
                />
              </button>
              {headerMenu === "exams" && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setHeaderMenu(null)} />
                  <div
                    role="listbox"
                    className="absolute start-0 z-30 mt-1.5 w-64 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                  >
                    <div className="px-2 pb-1 text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                      {selectedClass ? `${selectedClass.payload.name} Papers` : "Unassigned Papers"} ({classExams.length})
                    </div>
                    {classExams.length === 0 && (
                      <div className="px-2 py-2 text-[11px] text-[var(--text-muted)]">
                        No saved tests for this class yet.
                      </div>
                    )}
                    {classExams.map((ex) => (
                      <div
                        key={ex.id}
                        className={`flex items-center gap-1 rounded-[var(--radius-sm)] pr-1 transition ${
                          ex.id === activeExamId
                            ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                            : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                        }`}
                      >
                        <button
                          type="button"
                          role="option"
                          aria-selected={ex.id === activeExamId}
                          onClick={() => {
                            setActiveExamId(ex.id);
                            setDraftPaper(null);
                            setHeaderMenu(null);
                          }}
                          className={`flex min-w-0 flex-1 items-center justify-between gap-2 px-2.5 py-1.5 text-start text-xs ${
                            ex.id === activeExamId ? "font-medium" : ""
                          }`}
                        >
                          <span className="truncate">{ex.payload.title}</span>
                          {ex.id === activeExamId && <Check className="h-3.5 w-3.5 shrink-0" />}
                        </button>
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            setHeaderMenu(null);
                            setExamPendingDelete(ex);
                          }}
                          className="shrink-0 rounded p-1 text-[var(--text-muted)] hover:bg-[var(--status-danger-bg)] hover:text-[var(--status-danger)]"
                          title={`Delete "${ex.payload.title}"`}
                          aria-label={`Delete ${ex.payload.title}`}
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    ))}
                    <div className="my-1 border-t border-[var(--border-subtle)]" />
                    <button
                      type="button"
                      onClick={handleOpenBlankPaper}
                      className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs font-medium text-[var(--accent-primary)] hover:bg-[var(--accent-subtle)]"
                    >
                      <FilePlus2 className="h-3.5 w-3.5" /> New Blank Test Paper
                    </button>
                  </div>
                </>
              )}
            </div>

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

          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => setLanModalOpen(true)}
              className="inline-flex h-8 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--accent-primary)]/40 bg-[var(--accent-subtle)] px-2.5 font-medium text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-[var(--text-on-accent)]"
              title="Start Student Classroom Wi-Fi Quiz"
            >
              <Wifi className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">Classroom Wi-Fi</span>
            </button>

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

      {/* Compact CBSE Competency & Standards Bar */}
      <SurfaceCard className="flex flex-wrap items-center justify-between gap-2 px-3.5 py-2.5">
        <div className="flex flex-wrap items-center gap-2.5 text-xs font-medium">
          <div className="flex items-center gap-1.5">
            {competencyPct >= 50 ? (
              <CheckCircle2 className="h-4 w-4 shrink-0 text-[var(--status-success)]" />
            ) : (
              <AlertTriangle className="h-4 w-4 shrink-0 text-[var(--status-warning)]" />
            )}
            <span className="whitespace-nowrap">
              CBSE Competency:{" "}
              <strong className="tabular-nums">{competencyPct}%</strong>
              <span className="ml-1.5 hidden text-[var(--text-muted)] sm:inline">
                (&ge;50%)
              </span>
            </span>
          </div>
          {activeExam && (
            <TaxonomyChipBar
              mapping={examTaxonomy}
              compact
              onEdit={() => setTaxonomyOpen(true)}
            />
          )}
          {examDialCode && (
            <DialCodeBadge
              code={examDialCode.code}
              label={examDialCode.label}
              scanCount={examDialCode.scan_count}
            />
          )}
        </div>
        <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
          <span className="mr-1 whitespace-nowrap text-xs text-[var(--text-muted)] tabular-nums">
            {paperQuestions.length} in Paper • {totalMarks} Marks
            <span className="ml-1 hidden md:inline">({questions.length} in bank)</span>
          </span>
          {isDraftPaper ? (
            <button
              type="button"
              onClick={async () => {
                const saved = await ensureSavedPaper();
                if (saved) showToast(`Saved "${saved.payload.title}" to ${selectedClass?.payload.name ?? "Unassigned"}.`);
              }}
              className="inline-flex h-7 items-center gap-1 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-2.5 font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
              title="Save this blank test paper for the selected class"
            >
              <Save className="h-3 w-3" /> Save Test
            </button>
          ) : activeExam ? (
            <>
              <button
                type="button"
                onClick={async () => {
                  const nextStatus = activeExam.payload.status === "published" ? "draft" : "published";
                  await persistExam({ status: nextStatus });
                  showToast(
                    nextStatus === "published"
                      ? "Test marked Published (ready for Student Wi-Fi)."
                      : "Test set to Draft (hidden from Published-only filter)."
                  );
                }}
                className={`inline-flex h-7 items-center gap-1 rounded-[var(--radius-sm)] border px-2 font-medium transition ${
                  activeExam.payload.status === "published"
                    ? "border-emerald-600/40 bg-[var(--status-success-bg)] text-[var(--status-success)]"
                    : "border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-secondary)] hover:border-[var(--accent-primary)]"
                }`}
                title="Toggle test visibility status (Published vs Draft)"
              >
                {activeExam.payload.status === "published" ? (
                  <>
                    <Eye className="h-3 w-3" /> Published
                  </>
                ) : (
                  <>
                    <EyeOff className="h-3 w-3" /> Draft
                  </>
                )}
              </button>
              <button
                type="button"
                onClick={() => setTaxonomyOpen(true)}
                className="inline-flex h-7 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--text-primary)]"
                title="Tag NCERT / CBSE / State Boards"
              >
                <Tag className="h-3 w-3" /> Boards
              </button>
              <button
                type="button"
                onClick={handleMintExamDial}
                disabled={mintingDial}
                className="inline-flex h-7 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--text-primary)] disabled:opacity-50"
                title="Generate offline DIAL QR code for this paper"
              >
                <QrCode className="h-3 w-3" /> {mintingDial ? "…" : examDialCode ? "DIAL Ready" : "DIAL QR"}
              </button>
              <button
                type="button"
                onClick={handleSubmitPaperForReview}
                disabled={submittingReview}
                className="inline-flex h-7 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--text-primary)] disabled:opacity-50"
                title="Submit paper to CoKreat Content Review Queue"
              >
                <Send className="h-3 w-3" /> {submittingReview ? "…" : "Review"}
              </button>
              <button
                type="button"
                onClick={() => setExamPendingDelete(activeExam)}
                className="inline-flex h-7 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--status-danger)]/30 bg-[var(--bg-canvas)] px-2 font-medium text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                title={`Delete "${activeExam.payload.title}"`}
                aria-label={`Delete paper ${activeExam.payload.title}`}
              >
                <Trash2 className="h-3 w-3" /> <span className="hidden sm:inline">Delete Paper</span>
              </button>
            </>
          ) : null}
        </div>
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
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="text-sm font-semibold">Question Bank Builder</h2>
            <div className="inline-flex rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-0.5 text-[11px]">
              <button
                type="button"
                onClick={() => setBankScope("paper")}
                className={`rounded px-2 py-0.5 font-medium transition tabular-nums ${
                  bankScope === "paper"
                    ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                This Test ({paperQuestions.length})
              </button>
              <button
                type="button"
                onClick={() => setBankScope("all")}
                className={`rounded px-2 py-0.5 font-medium transition tabular-nums ${
                  bankScope === "all"
                    ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                All Bank ({questions.length})
              </button>
            </div>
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
                          numerical: "Numerical",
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
                            ["numerical", "Numerical"],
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
            <div className="flex flex-wrap items-center gap-1 pt-0.5">
              <span className="mr-1 rounded bg-emerald-600/10 px-1.5 py-0.5 text-[10px] font-semibold text-emerald-700 dark:text-emerald-300">
                ∑ KaTeX
              </span>
              {[
                { label: "$...$", snippet: " $x^2 + y^2 = r^2$" },
                { label: "a/b", snippet: " $\\frac{a}{b}$" },
                { label: "√x", snippet: " $\\sqrt{x}$" },
                { label: "xⁿ", snippet: " $x^{n}$" },
                { label: "θ", snippet: " $\\theta$" },
                { label: "Ω", snippet: " $\\Omega$" },
              ].map((chip) => (
                <button
                  key={chip.label}
                  type="button"
                  onClick={() => setNewStem((s) => `${s}${chip.snippet}`)}
                  className="h-5 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-1.5 font-mono text-[10px] text-[var(--text-secondary)] hover:border-emerald-600/50 hover:text-[var(--text-primary)]"
                  title={`Insert ${chip.snippet.trim()}`}
                >
                  {chip.label}
                </button>
              ))}
              <button
                type="button"
                onClick={() => setShowMoreFields((v) => !v)}
                className="ml-auto text-[10px] font-medium text-[var(--accent-primary)] hover:underline"
              >
                {showMoreFields ? "Hide LO & Hint" : "+ LO / Hint / Tags"}
              </button>
            </div>
            <div className="flex gap-2">
              <input
                value={newStem}
                onChange={(e) => setNewStem(e.target.value)}
                placeholder="Enter question stem (supports KaTeX $...$ & Indic Unicode)…"
                className="h-8 min-w-0 flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs placeholder:text-[var(--text-muted)]"
              />
              <button
                type="submit"
                className="inline-flex h-8 shrink-0 items-center gap-1 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
              >
                <Plus className="h-3.5 w-3.5" /> Add
              </button>
            </div>
            {newStem.includes("$") && renderPdfMathHtml(newStem) && (
              <div className="rounded border border-emerald-600/20 bg-emerald-500/5 px-2.5 py-1.5 text-xs text-[var(--text-primary)]">
                <span className="mr-1.5 text-[10px] font-semibold uppercase tracking-wide text-emerald-700 dark:text-emerald-300">
                  KaTeX Preview:
                </span>
                <MathText text={newStem} />
              </div>
            )}
            {newType === "numerical" && (
              <div className="grid grid-cols-2 gap-2 text-xs">
                <label className="space-y-1">
                  <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                    Correct Value
                  </span>
                  <input
                    type="number"
                    step="any"
                    value={newNumericalAnswer}
                    onChange={(e) => setNewNumericalAnswer(e.target.value)}
                    placeholder="e.g., 2.5"
                    className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5"
                  />
                </label>
                <label className="space-y-1">
                  <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                    Tolerance (±)
                  </span>
                  <input
                    type="number"
                    step="any"
                    min={0}
                    value={newNumericalTolerance}
                    onChange={(e) => setNewNumericalTolerance(e.target.value)}
                    placeholder="0.01"
                    className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5"
                  />
                </label>
              </div>
            )}
            {showMoreFields && (
              <div className="grid grid-cols-1 gap-2 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2.5 text-xs sm:grid-cols-2">
                <label className="space-y-1 sm:col-span-2">
                  <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                    Explanation / Hint (shown in QuML Player &amp; Student Wi-Fi)
                  </span>
                  <input
                    value={newExplanation}
                    onChange={(e) => setNewExplanation(e.target.value)}
                    placeholder="e.g., Use Ohm's law: I = V / R"
                    className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5"
                  />
                </label>
                <label className="space-y-1">
                  <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                    NCERT LO Code
                  </span>
                  <input
                    value={newLoCode}
                    onChange={(e) => setNewLoCode(e.target.value)}
                    placeholder="e.g., SC1004 / MA1002"
                    className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-mono"
                  />
                </label>
                <label className="space-y-1">
                  <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                    Tags (comma-separated)
                  </span>
                  <input
                    value={newTagsRaw}
                    onChange={(e) => setNewTagsRaw(e.target.value)}
                    placeholder="cbse, chapter-4, hots"
                    className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5"
                  />
                </label>
              </div>
            )}
            <div className="flex flex-wrap items-center gap-2 pt-1">
              <button
                type="button"
                onClick={() => setDiagramModalTarget({ mode: "new" })}
                className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--accent-primary)]/40 bg-[var(--accent-subtle)] px-2.5 text-xs font-medium text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-white"
              >
                <PenTool className="h-3.5 w-3.5" />
                {newDiagram?.kind === "excalidraw"
                  ? "Edit Diagram in Excalidraw"
                  : "Draw Diagram in Excalidraw (Math / Chem / Bio)"}
              </button>
              <button
                type="button"
                onClick={() => setJsxGraphTarget({ mode: "new" })}
                className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:border-[var(--accent-primary)] hover:bg-[var(--accent-subtle)]"
              >
                <Compass className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                {newDiagram?.kind === "jsxgraph" ? "Edit Interactive Graph" : "Create Interactive Graph (JSXGraph)"}
              </button>
              {newDiagram && (
                <button
                  type="button"
                  onClick={() => setNewDiagram(null)}
                  className="text-xs text-[var(--status-danger)] hover:underline"
                >
                  Remove Diagram
                </button>
              )}
            </div>
            {newDiagram && (
              <QuestionDiagramRenderer
                diagram={newDiagram}
                mode="question"
                compact
                onEdit={() => {
                  if (newDiagram.kind === "jsxgraph") {
                    setJsxGraphTarget({ mode: "new" });
                  } else {
                    setDiagramModalTarget({ mode: "new" });
                  }
                }}
              />
            )}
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

          {scopedQuestions.length > 0 && (
            <div className="flex flex-wrap items-center gap-2 text-xs">
              <div className="flex min-w-[160px] flex-1 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1">
                <Search className="h-3.5 w-3.5 text-[var(--text-muted)]" />
                <input
                  value={questionFilter}
                  onChange={(e) => setQuestionFilter(e.target.value)}
                  placeholder="Filter stem, LO code, Bloom's, or #tag…"
                  className="w-full bg-transparent text-xs focus:outline-none"
                />
              </div>
              <select
                value={typeFilter}
                onChange={(e) => setTypeFilter(e.target.value)}
                className="h-7 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs"
              >
                <option value="all">All Types</option>
                <option value="mcq_single">MCQ (Single)</option>
                <option value="mcq_multi">MCQ (Multi)</option>
                <option value="numerical">Numerical</option>
                <option value="case_study">Case Study</option>
                <option value="assertion_reason">Assertion-Reason</option>
                <option value="short_answer">Short Answer</option>
                <option value="long_answer">Long Answer</option>
              </select>
            </div>
          )}

          {filteredQuestions.length === 0 ? (
            <div className="py-8 text-center text-xs text-[var(--text-muted)]">
              {bankScope === "paper" ? (
                <>
                  No questions in this test yet. Add one above, use <strong>Tools &rarr; Bulk Import</strong>, or switch to{" "}
                  <button
                    type="button"
                    onClick={() => setBankScope("all")}
                    className="font-medium text-[var(--accent-primary)] hover:underline"
                  >
                    All Bank ({questions.length})
                  </button>{" "}
                  to reuse saved questions.
                </>
              ) : (
                <>No matching questions in the bank. Add one above or clear your filters.</>
              )}
            </div>
          ) : (
            <div className="space-y-2.5">
              {filteredQuestions.map((q, idx) => (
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
                          <option value="mcq_single">MCQ (Single)</option>
                          <option value="mcq_multi">MCQ (Multi)</option>
                          <option value="numerical">Numerical</option>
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
                      {q.payload.question_type === "numerical" && (
                        <div className="grid grid-cols-2 gap-2 pt-1">
                          <label className="space-y-0.5">
                            <span className="text-[10px] text-[var(--text-muted)]">Correct Value</span>
                            <input
                              type="number"
                              step="any"
                              value={q.payload.numerical_answer ?? ""}
                              onChange={(e) => {
                                const val = e.target.value === "" ? null : Number(e.target.value);
                                setQuestions((prev) =>
                                  prev.map((x) =>
                                    x.id === q.id
                                      ? {
                                          ...x,
                                          payload: {
                                            ...x.payload,
                                            numerical_answer: val,
                                            answer_key: val != null ? String(val) : "",
                                          },
                                        }
                                      : x
                                  )
                                );
                              }}
                              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                            />
                          </label>
                          <label className="space-y-0.5">
                            <span className="text-[10px] text-[var(--text-muted)]">Tolerance (±)</span>
                            <input
                              type="number"
                              step="any"
                              min={0}
                              value={q.payload.numerical_tolerance ?? 0.01}
                              onChange={(e) => {
                                const tol = Number(e.target.value);
                                setQuestions((prev) =>
                                  prev.map((x) =>
                                    x.id === q.id
                                      ? { ...x, payload: { ...x.payload, numerical_tolerance: tol } }
                                      : x
                                  )
                                );
                              }}
                              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                            />
                          </label>
                        </div>
                      )}
                      <div className="grid grid-cols-1 gap-2 pt-1 sm:grid-cols-2">
                        <input
                          value={q.payload.ncert_lo_code ?? ""}
                          onChange={(e) => {
                            const v = e.target.value;
                            setQuestions((prev) =>
                              prev.map((x) =>
                                x.id === q.id
                                  ? { ...x, payload: { ...x.payload, ncert_lo_code: v || null } }
                                  : x
                              )
                            );
                          }}
                          placeholder="NCERT LO Code (e.g. SC1004)"
                          className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1 font-mono"
                        />
                        <input
                          value={q.payload.explanation ?? ""}
                          onChange={(e) => {
                            const v = e.target.value;
                            setQuestions((prev) =>
                              prev.map((x) =>
                                x.id === q.id
                                  ? { ...x, payload: { ...x.payload, explanation: v || null } }
                                  : x
                              )
                            );
                          }}
                          placeholder="Hint / Explanation (QuML)"
                          className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                        />
                      </div>
                      <div className="flex flex-wrap items-center gap-2 pt-0.5">
                        <button
                          type="button"
                          onClick={() => setJsxGraphTarget({ mode: "existing", question: q })}
                          className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1 text-[10px] font-medium text-[var(--text-primary)] hover:border-[var(--accent-primary)] hover:bg-[var(--accent-subtle)]"
                        >
                          <Compass className="h-3 w-3 text-[var(--accent-primary)]" />
                          {q.payload.diagram?.kind === "jsxgraph"
                            ? "Edit Interactive Graph"
                            : "Add Interactive Graph"}
                        </button>
                        <button
                          type="button"
                          onClick={() => setDiagramModalTarget({ mode: "existing", question: q })}
                          className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1 text-[10px] font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
                        >
                          <PenTool className="h-3 w-3" />
                          {q.payload.diagram?.kind === "excalidraw"
                            ? "Edit Excalidraw Diagram"
                            : "Add Excalidraw Diagram"}
                        </button>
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
                          {q.payload.question_type === "mcq_multi" ? (
                            <div className="flex items-center gap-2">
                              <span className="text-[var(--text-muted)]">Correct:</span>
                              {["A", "B", "C", "D"].map((l, optIdx) => {
                                const checked = isOptionCorrect(q.payload, optIdx);
                                return (
                                  <label key={l} className="inline-flex cursor-pointer items-center gap-1">
                                    <input
                                      type="checkbox"
                                      checked={checked}
                                      onChange={(e) =>
                                        setQuestions((prev) =>
                                          prev.map((x) => {
                                            if (x.id !== q.id) return x;
                                            const cur = x.payload.correct_option_indices ?? [];
                                            const next = e.target.checked
                                              ? Array.from(new Set([...cur, optIdx])).sort((a, b) => a - b)
                                              : cur.filter((c) => c !== optIdx);
                                            return {
                                              ...x,
                                              payload: {
                                                ...x.payload,
                                                correct_option_indices: next,
                                                answer_key: formatCorrectKey(next),
                                              },
                                            };
                                          })
                                        )
                                      }
                                    />
                                    <span>{l}</span>
                                  </label>
                                );
                              })}
                            </div>
                          ) : (
                            <div className="flex items-center gap-2">
                              <span className="text-[var(--text-muted)]">Correct Answer:</span>
                              <select
                                value={q.payload.answer_key || "A"}
                                onChange={(e) => {
                                  const ans = e.target.value;
                                  const idxVal = Math.max(0, ["A", "B", "C", "D"].indexOf(ans));
                                  setQuestions((prev) =>
                                    prev.map((x) =>
                                      x.id === q.id
                                        ? {
                                            ...x,
                                            payload: {
                                              ...x.payload,
                                              answer_key: ans,
                                              correct_option_indices: [idxVal],
                                            },
                                          }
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
                          )}
                        </div>
                      )}
                    </div>
                  ) : (
                    <>
                      <div className="flex flex-wrap items-center justify-between gap-1 text-xs text-[var(--text-muted)]">
                        <span className="flex flex-wrap items-center gap-1.5">
                          <span>
                            Q{idx + 1} • {q.payload.question_type} • {q.payload.blooms_level}
                          </span>
                          {q.payload.ncert_lo_code && (
                            <span className="rounded bg-[var(--accent-subtle)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--accent-primary)]">
                              {q.payload.ncert_lo_code}
                            </span>
                          )}
                          {q.payload.stem.includes("$") && (
                            <span className="rounded bg-emerald-600/10 px-1.5 py-0.5 text-[10px] font-semibold text-emerald-700 dark:text-emerald-300">
                              ∑ KaTeX
                            </span>
                          )}
                        </span>
                        <div className="flex items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() => toggleQuestionInPaper(q.id)}
                            className={`rounded-full px-2 py-0.5 text-[10px] font-semibold transition ${
                              paperQuestionIdSet.has(q.id)
                                ? "bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                                : "border border-[var(--border-default)] text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
                            }`}
                            title={
                              paperQuestionIdSet.has(q.id)
                                ? "Remove from this class test paper"
                                : "Include in this class test paper"
                            }
                          >
                            {paperQuestionIdSet.has(q.id) ? "In Paper ✓" : "+ Paper"}
                          </button>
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
                      {q.payload.diagram ? (
                        <div className="mt-2">
                          <QuestionDiagramRenderer
                            diagram={q.payload.diagram}
                            mode="question"
                            compact
                            onEdit={() => {
                              if (q.payload.diagram?.kind === "jsxgraph") {
                                setJsxGraphTarget({ mode: "existing", question: q });
                              } else {
                                setDiagramModalTarget({ mode: "existing", question: q });
                              }
                            }}
                          />
                        </div>
                      ) : (
                        <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                          <button
                            type="button"
                            onClick={() => setJsxGraphTarget({ mode: "existing", question: q })}
                            className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] px-2 py-0.5 text-[10px] font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
                          >
                            <Compass className="h-2.5 w-2.5 text-[var(--accent-primary)]" /> Add Interactive Graph
                          </button>
                          <button
                            type="button"
                            onClick={() => setDiagramModalTarget({ mode: "existing", question: q })}
                            className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] px-2 py-0.5 text-[10px] font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
                          >
                            <PenTool className="h-2.5 w-2.5" /> Add Excalidraw Diagram
                          </button>
                        </div>
                      )}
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
                      {q.payload.question_type === "numerical" && q.payload.numerical_answer != null && (
                        <div className="mt-1.5 inline-flex items-center gap-1 rounded bg-[var(--status-success-bg)] px-2 py-0.5 font-mono text-[11px] font-medium text-[var(--status-success)]">
                          Answer: {q.payload.numerical_answer} (±{q.payload.numerical_tolerance ?? 0.01})
                        </div>
                      )}
                      {q.payload.explanation && (
                        <p className="mt-1.5 text-[11px] italic text-[var(--text-muted)]">
                          Hint/Explanation: <MathText text={q.payload.explanation} />
                        </p>
                      )}
                      {q.payload.tags && q.payload.tags.length > 0 && (
                        <div className="mt-1.5 flex flex-wrap gap-1">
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
                    </>
                  )}
                </div>
              ))}
            </div>
          )}
        </SurfaceCard>

        <SurfaceCard elevated className={`p-8 ${activeTab === "exam" ? "lg:col-span-12" : "lg:col-span-6"}`}>
          <div className="border-b border-[var(--border-default)] pb-4 text-center">
            <div className="flex items-center justify-center gap-2 text-xs font-semibold uppercase tracking-widest text-[var(--text-muted)]">
              <span>{t("tests.exam_paper_header", "Examination Paper")}</span>
              {selectedClass && (
                <span className="rounded-full bg-[var(--accent-subtle)] px-2 py-0.5 text-[10px] tracking-normal text-[var(--accent-primary)]">
                  {selectedClass.payload.name}
                </span>
              )}
              {isDraftPaper && (
                <span className="rounded-full border border-dashed border-[var(--border-default)] px-2 py-0.5 text-[10px] tracking-normal text-[var(--text-muted)]">
                  Blank Draft
                </span>
              )}
            </div>
            <input
              value={activePaperPayload.title}
              onChange={(e) => {
                const title = e.target.value;
                if (activeExam) {
                  setExams((prev) =>
                    prev.map((x) =>
                      x.id === activeExam.id ? { ...x, payload: { ...x.payload, title } } : x
                    )
                  );
                } else {
                  setDraftPaper((prev) => ({ ...(prev ?? activePaperPayload), title }));
                }
              }}
              onBlur={() => {
                if (activeExam) persistExam({ title: activeExam.payload.title });
              }}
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
                  value={activePaperPayload.duration_minutes}
                  onChange={(e) => {
                    const duration_minutes = Number(e.target.value);
                    if (activeExam) {
                      setExams((prev) =>
                        prev.map((x) =>
                          x.id === activeExam.id
                            ? { ...x, payload: { ...x.payload, duration_minutes } }
                            : x
                        )
                      );
                    } else {
                      setDraftPaper((prev) => ({
                        ...(prev ?? activePaperPayload),
                        duration_minutes,
                      }));
                    }
                  }}
                  onBlur={() => {
                    if (activeExam) persistExam({ duration_minutes: activeExam.payload.duration_minutes });
                  }}
                  className="w-12 rounded border border-[var(--border-subtle)] bg-transparent px-1.5 py-0.5 text-center tabular-nums [appearance:textfield] [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none"
                />
                Mins
              </label>
            </div>
          </div>
          {paperQuestions.length === 0 ? (
            <div className="py-12 text-center text-xs text-[var(--text-muted)]">
              Blank test paper for{" "}
              <strong className="text-[var(--text-primary)]">
                {selectedClass?.payload.name ?? "Unassigned"}
              </strong>
              . Add a new question on the left, click <strong>+ Paper</strong> on any bank item, or use <strong>Tools → Bulk Import</strong>.
            </div>
          ) : (
            <div className="mt-5 space-y-4 text-sm">
              {paperQuestions.map((q, idx) => (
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
          )}
        </SurfaceCard>
      </div>
      )}

      <BulkQuestionImportModal
        open={bulkImportOpen}
        onClose={() => setBulkImportOpen(false)}
        onImported={async (created) => {
          const nextQuestions = [...created, ...questions];
          setQuestions(nextQuestions);
          if (created.length > 0) {
            const newIds = created.map((c) => c.id);
            const secs =
              activePaperPayload.sections.length > 0
                ? activePaperPayload.sections.map((s, idx) =>
                    idx === 0
                      ? { ...s, question_ids: Array.from(new Set([...s.question_ids, ...newIds])) }
                      : s
                  )
                : [{ name: "Section A", description: "Questions", question_ids: newIds }];
            await ensureSavedPaper({ sections: secs }, nextQuestions);
          }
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
          questionIds={
            activeExamQuestionIds.length > 0
              ? activeExamQuestionIds
              : questions.map((q) => q.id)
          }
          boardCode={examTaxonomy?.organisational_framework.board ?? null}
          gradeLevel={Number(examTaxonomy?.organisational_framework.grade) || null}
          subjectCode={activeExam.payload.subject_code || null}
          onToast={showToast}
        />
      )}

      {activeExam && (
        <TaxonomyTagModal
          open={taxonomyOpen}
          onClose={() => setTaxonomyOpen(false)}
          entityType="test_exam"
          entityId={activeExam.id}
          entityLabel={activeExam.payload.title}
          defaultOrg={{
            board: "CBSE",
            medium: "English",
            grade: "10",
            subject: activeExam.payload.subject_code || "Mathematics",
          }}
          onSaved={(saved) => {
            setExamTaxonomy(saved);
            showToast("Saved dual-framework board taxonomy.");
          }}
        />
      )}

      <ClassroomLanModal
        open={lanModalOpen}
        onClose={() => setLanModalOpen(false)}
        classId={activeExam?.payload.class_id || selectedClassId}
        activeTestId={activeExam?.id}
      />

      <ConfirmDeleteModal
        open={Boolean(examPendingDelete)}
        title="Delete Exam Paper?"
        description={
          examPendingDelete
            ? `Permanently delete "${examPendingDelete.payload.title}" and its associated submissions/DIAL QR from the database? Questions stay in the Question Bank.`
            : ""
        }
        onCancel={() => setExamPendingDelete(null)}
        onConfirm={handleConfirmDeleteExam}
      />

      <JsxGraphStudioModal
        open={Boolean(jsxGraphTarget)}
        onClose={() => setJsxGraphTarget(null)}
        initialSpec={
          jsxGraphTarget?.mode === "existing"
            ? jsxGraphTarget.question.payload.diagram?.kind === "jsxgraph"
              ? jsxGraphTarget.question.payload.diagram.jsxgraph_spec
              : null
            : newDiagram?.kind === "jsxgraph"
            ? newDiagram.jsxgraph_spec
            : null
        }
        initialAltText={
          jsxGraphTarget?.mode === "existing"
            ? jsxGraphTarget.question.payload.diagram?.kind === "jsxgraph"
              ? jsxGraphTarget.question.payload.diagram.alt_text
              : undefined
            : newDiagram?.kind === "jsxgraph"
            ? newDiagram.alt_text
            : undefined
        }
        initialCaption={
          jsxGraphTarget?.mode === "existing"
            ? jsxGraphTarget.question.payload.diagram?.kind === "jsxgraph"
              ? jsxGraphTarget.question.payload.diagram.caption ?? undefined
              : undefined
            : newDiagram?.kind === "jsxgraph"
            ? newDiagram.caption ?? undefined
            : undefined
        }
        allowSaveToQuestionBank={jsxGraphTarget?.mode !== "existing"}
        onSave={async (result) => {
          const nextDiagram: QuestionDiagram = {
            kind: "jsxgraph",
            subject: result.spec.subject,
            diagram_version: 1,
            alt_text: result.altText,
            caption: result.caption ?? null,
            jsxgraph_spec: result.spec,
            question_svg: result.questionSvg,
            solution_svg: result.solutionSvg,
            interactive_in_quiz: result.interactiveInQuiz ?? true,
          };
          if (jsxGraphTarget?.mode === "existing") {
            const qDoc = jsxGraphTarget.question;
            const updatedPayload: QuestionPayload = { ...qDoc.payload, diagram: nextDiagram };
            const saved = await tauriApi.upsertQuestion(updatedPayload, qDoc.id);
            setQuestions((prev) => prev.map((x) => (x.id === saved.id ? saved : x)));
            showToast("Updated interactive JSXGraph diagram on question.");
            return;
          }
          setNewDiagram(nextDiagram);
          showToast("Attached interactive JSXGraph diagram to question.");
        }}
        onQuestionSaved={async () => {
          const fresh = await tauriApi.listQuestions().catch(() => []);
          if (fresh.length > 0) setQuestions(fresh);
          showToast("Saved new JSXGraph question to Question Bank!");
        }}
      />

      <DiagramEditorModal
        open={Boolean(diagramModalTarget)}
        onClose={() => setDiagramModalTarget(null)}
        initialDiagram={
          diagramModalTarget?.mode === "new"
            ? newDiagram
            : diagramModalTarget?.mode === "existing"
            ? diagramModalTarget.question.payload.diagram ?? null
            : null
        }
        defaultSubject={
          (activePaperPayload?.subject_code || "").toUpperCase().includes("BIO")
            ? "biology"
            : (activePaperPayload?.subject_code || "").toUpperCase().includes("CHEM")
            ? "chemistry"
            : "math"
        }
        onSave={async (spec: ExcalidrawDiagramSpec) => {
          if (!diagramModalTarget) return;
          if (diagramModalTarget.mode === "new") {
            setNewDiagram(spec);
            showToast("Attached Excalidraw diagram to new question.");
            return;
          }
          const qDoc = diagramModalTarget.question;
          const updatedPayload: QuestionPayload = { ...qDoc.payload, diagram: spec };
          const saved = await tauriApi.upsertQuestion(updatedPayload, qDoc.id);
          setQuestions((prev) => prev.map((x) => (x.id === saved.id ? saved : x)));
          showToast("Saved Excalidraw diagram to question.");
        }}
      />
    </div>
  );
};
