import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  CheckCircle2,
  EyeOff,
  Eye,
  ShieldAlert,
  Upload,
  ScanText,
  Download,
  Trash2,
  ListPlus,
  ChevronDown,
  Check,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { ConfidenceBadge } from "@/components/common/ConfidenceBadge";
import { SaveStatusBadge, type SaveStatus } from "@/components/common/SaveStatusBadge";
import { ConfirmDeleteModal } from "@/components/common/ConfirmDeleteModal";
import { PdfAnnotationStudio } from "@/components/pdf/PdfAnnotationStudio";
import { repairDisjointedIndicAndLatinText } from "@/components/pdf/indicLegacyDecoder";
import { uploadFileForLan } from "@/lib/lanFileTransfer";
import { getTransportMode, isTauriRuntime, shouldUseRemoteOrTauri, tauriApi } from "@/lib/tauriApi";
import type {
  JsonDocument,
  NcertMarkup,
  OcrRuntimeStatus,
  QuestionPayload,
  StudentPayload,
  TestExamPayload,
  TestSubmissionPayload,
} from "@/lib/types";

const WORKFLOW_STAGES = [
  "not_marked",
  "in_marking",
  "marking_completed",
  "in_review",
  "ready_for_release",
  "released",
] as const;

const OCR_LANGUAGES = [
  { code: "auto", label: "Auto-Detect Bilingual (Indic + English)" },
  { code: "eng", label: "English (eng)" },
  { code: "hin", label: "Hindi (hin)" },
  { code: "kan", label: "Kannada (kan)" },
  { code: "tam", label: "Tamil (tam)" },
  { code: "tel", label: "Telugu (tel)" },
  { code: "mar", label: "Marathi (mar)" },
  { code: "ben", label: "Bengali (ben)" },
  { code: "asm", label: "Assamese (asm)" },
  { code: "guj", label: "Gujarati (guj)" },
  { code: "mal", label: "Malayalam (mal)" },
  { code: "ori", label: "Odia (ori)" },
  { code: "pan", label: "Punjabi (pan)" },
  { code: "san", label: "Sanskrit (san)" },
  { code: "urd", label: "Urdu (urd)" },
];

const QUICK_FEEDBACK_CHIPS = [
  "Correct formula & steps",
  "Step marks awarded",
  "Missing units",
  "Calculation error",
  "Needs labelled diagram",
];

export const OcrGradingView: React.FC = () => {
  const [submissions, setSubmissions] = useState<JsonDocument<TestSubmissionPayload>[]>([]);
  const [exams, setExams] = useState<JsonDocument<TestExamPayload>[]>([]);
  const [questions, setQuestions] = useState<JsonDocument<QuestionPayload>[]>([]);
  const [students, setStudents] = useState<JsonDocument<StudentPayload>[]>([]);

  const [activeSubId, setActiveSubId] = useState<string>("");
  const [selectedExamId, setSelectedExamId] = useState<string>("");
  const [uploadStudentId, setUploadStudentId] = useState<string>("");
  const [ocrLang, setOcrLang] = useState<string>("auto");
  const [ocrEngine, setOcrEngine] = useState<"auto" | "indicphotoocr" | "tesseract">("auto");
  const [runtimeStatus, setRuntimeStatus] = useState<OcrRuntimeStatus | null>(null);

  const [blindGrading, setBlindGrading] = useState(true);
  const [cwsnMode, setCwsnMode] = useState(false);
  const [dyslexiaFont, setDyslexiaFont] = useState(false);
  const [openMenu, setOpenMenu] = useState<"exam" | "stage" | null>(null);
  const [stage, setStage] = useState<(typeof WORKFLOW_STAGES)[number]>("in_marking");

  const [saveStatus, setSaveStatus] = useState<SaveStatus>("idle");
  const [lastSavedAt, setLastSavedAt] = useState<Date | null>(null);
  const [statusBanner, setStatusBanner] = useState<string | null>(null);
  const [ocrRunning, setOcrRunning] = useState(false);
  const [uploading, setUploading] = useState(false);
  const [deleteOpen, setDeleteOpen] = useState(false);

  // PDF visual studio state
  const [rawPdfBytes, setRawPdfBytes] = useState<Uint8Array | null>(null);
  const [pdfPage, setPdfPage] = useState(1);
  const [pdfError, setPdfError] = useState<string | null>(null);

  const hydrate = useCallback(async () => {
    const bundle = await tauriApi.getOcrWorkbenchBundle();
    setSubmissions(
      bundle.submissions.map((sub) => ({
        ...sub,
        payload: {
          ...sub.payload,
          answers: sub.payload.answers.map((a) => ({
            ...a,
            extracted_text: repairDisjointedIndicAndLatinText(a.extracted_text),
          })),
        },
      }))
    );
    setExams(bundle.exams);
    setQuestions(bundle.questions);
    setStudents(bundle.students);

    if (bundle.exams.length > 0) {
      setSelectedExamId((prev) =>
        bundle.exams.some((e) => e.id === prev) ? prev : bundle.exams[0].id
      );
    }
    if (bundle.students.length > 0) {
      setUploadStudentId((prev) => prev || bundle.students[0].id);
    }
    if (bundle.submissions.length > 0) {
      setActiveSubId((prev) =>
        bundle.submissions.some((s) => s.id === prev) ? prev : bundle.submissions[0].id
      );
    }
  }, []);

  useEffect(() => {
    hydrate();
    tauriApi.checkIndicOcrRuntime().then(setRuntimeStatus).catch(() => {});
  }, [hydrate]);

  const activeSub = useMemo(
    () => submissions.find((s) => s.id === activeSubId),
    [submissions, activeSubId]
  );

  // Sync workflow stage & blind grading from active submission
  useEffect(() => {
    if (!activeSub) return;
    const wf = activeSub.payload.workflow;
    if (wf) {
      if (WORKFLOW_STAGES.includes(wf.stage as (typeof WORKFLOW_STAGES)[number])) {
        setStage(wf.stage as (typeof WORKFLOW_STAGES)[number]);
      }
      setBlindGrading(wf.blind_grading);
    }
    if (activeSub.payload.ocr_languages?.[0]) {
      setOcrLang(activeSub.payload.ocr_languages[0]);
    }
  }, [activeSub?.id]);

  // Load active submission PDF bytes
  useEffect(() => {
    let cancelled = false;
    setRawPdfBytes(null);
    setPdfPage(1);
    setPdfError(null);

    if (!activeSub || !shouldUseRemoteOrTauri()) return;

    (async () => {
      try {
        const bytes = await tauriApi.readSubmissionPdfBytes(activeSub.id);
        if (cancelled) return;
        setRawPdfBytes(new Uint8Array(bytes));
      } catch (err) {
        if (!cancelled) {
          setPdfError(err instanceof Error ? err.message : "Unable to load submission PDF");
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [activeSub?.id]);

  const questionMap = useMemo(() => {
    const map = new Map<string, QuestionPayload>();
    for (const q of questions) map.set(q.id, q.payload);
    return map;
  }, [questions]);

  const studentLabel = useCallback(
    (stuId: string) => {
      const found = students.find((s) => s.id === stuId);
      return found ? `${found.payload.full_name} (${found.payload.roll_no})` : stuId;
    },
    [students]
  );

  const answers = activeSub?.payload.answers ?? [];
  const totalScore = answers.reduce((a, b) => a + b.awarded_marks, 0);
  const maxTotal = answers.reduce((a, b) => a + b.max_marks, 0);

  const showNotice = (msg: string) => {
    setStatusBanner(msg);
    setTimeout(() => setStatusBanner(null), 4500);
  };

  const handleUploadSubmissionPdf = async () => {
    if (!selectedExamId) {
      showNotice("Create or select an Exam in Question Bank first.");
      return;
    }
    const stuId = uploadStudentId.trim() || "student_001";
    const mode = getTransportMode();
    if (!isTauriRuntime() && mode !== "lan_browser_client") {
      showNotice("PDF upload requires the MCraft desktop app or a connected School LAN session.");
      return;
    }
    if (mode === "lan_browser_client") {
      const input = document.createElement("input");
      input.type = "file";
      input.accept = "application/pdf";
      input.onchange = async () => {
        const file = input.files?.[0];
        if (!file) return;
        setUploading(true);
        try {
          const uploaded = await uploadFileForLan(file);
          const created = await tauriApi.uploadSubmissionPdf(
            selectedExamId,
            stuId,
            uploaded.file_ref
          );
          setSubmissions((prev) => [created, ...prev]);
          setActiveSubId(created.id);
          showNotice("Uploaded student PDF to Host Vault over School LAN.");
        } catch (err) {
          showNotice(`Upload failed: ${err instanceof Error ? err.message : String(err)}`);
        } finally {
          setUploading(false);
        }
      };
      input.click();
      return;
    }
    setUploading(true);
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({
        multiple: false,
        filters: [{ name: "Student Answer Sheet PDF", extensions: ["pdf"] }],
      });
      if (!picked || Array.isArray(picked)) {
        setUploading(false);
        return;
      }
      const sourceRef =
        mode === "lan_desktop_client" ? (await uploadFileForLan(picked)).file_ref : picked;
      const created = await tauriApi.uploadSubmissionPdf(selectedExamId, stuId, sourceRef);
      setSubmissions((prev) => [created, ...prev]);
      setActiveSubId(created.id);
      showNotice("Uploaded student PDF to encrypted Vault. Click 'Run OCR & Auto-Grade' to extract answers.");
    } catch (err) {
      showNotice(`Upload failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setUploading(false);
    }
  };

  const handleRunOcr = async () => {
    if (!activeSub) return;
    setOcrRunning(true);
    try {
      const langs =
        ocrLang === "auto" ? ["auto"] : ocrLang === "eng" ? ["eng"] : [ocrLang, "eng"];
      const updated = await tauriApi.runSubmissionOcr(activeSub.id, langs, ocrEngine);
      setSubmissions((prev) => prev.map((s) => (s.id === updated.id ? updated : s)));
      showNotice(
        `OCR completed via ${updated.payload.ocr_engine_used ?? ocrEngine} (${langs.join("+")}): ${updated.payload.answers.length} question(s) extracted.`
      );
    } catch (err) {
      showNotice(`OCR failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setOcrRunning(false);
    }
  };

  const handlePopulateManualSheet = async () => {
    if (!activeSub) return;
    try {
      const updated = await tauriApi.populateSubmissionManualSheet(activeSub.id);
      setSubmissions((prev) => prev.map((s) => (s.id === updated.id ? updated : s)));
      showNotice(`Populated ${updated.payload.answers.length} question(s) from SQLite Question Bank.`);
    } catch (err) {
      showNotice(`Failed to populate sheet: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const updateAnswerField = (
    qid: string,
    patch: Partial<TestSubmissionPayload["answers"][number]>
  ) => {
    if (!activeSub) return;
    setSaveStatus("unsaved");
    setSubmissions((prev) =>
      prev.map((sub) =>
        sub.id === activeSub.id
          ? {
              ...sub,
              payload: {
                ...sub.payload,
                answers: sub.payload.answers.map((a) =>
                  a.question_id === qid ? { ...a, ...patch } : a
                ),
              },
            }
          : sub
      )
    );
  };

  const handleApproveAndSave = async () => {
    if (!activeSub) return;
    setSaveStatus("saving");
    try {
      let saved = await tauriApi.approveSubmissionGrade(
        activeSub.id,
        activeSub.payload.answers,
        "tch_001"
      );
      if (shouldUseRemoteOrTauri()) {
        saved = await tauriApi.transitionMarkingWorkflow(activeSub.id, stage, blindGrading);
      }
      setSubmissions((prev) => prev.map((s) => (s.id === saved.id ? saved : s)));
      setSaveStatus("saved");
      setLastSavedAt(new Date());
      showNotice("Grade & workflow stage saved to encrypted SQLite + audit log.");
    } catch {
      setSaveStatus("error");
    }
  };

  const handleDeleteSubmission = async () => {
    if (!activeSub) return;
    await tauriApi.deleteRecord("test_submissions", activeSub.id);
    const remaining = submissions.filter((s) => s.id !== activeSub.id);
    setSubmissions(remaining);
    setActiveSubId(remaining[0]?.id ?? "");
    setDeleteOpen(false);
  };

  const handleExportMarksheetCsv = async () => {
    try {
      const csvText = await tauriApi.exportMarksheetCsv(blindGrading);
      const blob = new Blob([csvText], { type: "text/csv;charset=utf-8;" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = "mcraft_spot_evaluation_marksheet.csv";
      a.click();
      URL.revokeObjectURL(url);
    } catch (err) {
      showNotice(`CSV export failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  return (
    <div className={`space-y-4 ${dyslexiaFont ? "tracking-wide leading-relaxed" : ""}`}>
      {/* Compact Header Card */}
      <div className="flex flex-col gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2.5 shadow-sm">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="min-w-0">
            <h1 className="truncate whitespace-nowrap text-base font-semibold tracking-tight">
              Spot Evaluation &amp; OCR
            </h1>
            <p className="hidden truncate text-[11px] text-[var(--text-secondary)] md:block">
              6-stage evaluation • Multilingual OCR • Blind coding • CWSN accommodations
            </p>
          </div>
          <div className="shrink-0">
            <SaveStatusBadge status={saveStatus} lastSavedAt={lastSavedAt} onRetry={handleApproveAndSave} />
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-2 text-xs">
          <button
            type="button"
            onClick={() => setBlindGrading((b) => !b)}
            className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
          >
            {blindGrading ? <EyeOff className="h-3.5 w-3.5" /> : <Eye className="h-3.5 w-3.5" />}
            {blindGrading ? "Blind Code Active" : "Identity Visible"}
          </button>

          <div className="flex flex-wrap items-center gap-1.5">
            {submissions.length > 0 && (
              <button
                type="button"
                onClick={handleExportMarksheetCsv}
                className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
              >
                <Download className="h-3.5 w-3.5" /> Export CSV
              </button>
            )}

            {activeSub && (
              <button
                type="button"
                onClick={handleApproveAndSave}
                className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--status-success)] px-3 font-medium text-white"
              >
                <CheckCircle2 className="h-3.5 w-3.5" /> Approve ({totalScore}/{maxTotal})
              </button>
            )}
          </div>
        </div>
      </div>

      {/* Upload & OCR Action Bar */}
      <SurfaceCard className="flex flex-wrap items-center justify-between gap-2.5 p-3.5 text-xs">
        <div className="flex w-full flex-wrap items-center gap-2">
          <span className="text-[11px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
            Upload Answer Sheet
          </span>
          <div className="relative w-full flex-1 sm:w-auto sm:min-w-[200px]">
            <button
              type="button"
              aria-label="Select Exam"
              aria-haspopup="listbox"
              aria-expanded={openMenu === "exam"}
              onClick={() => setOpenMenu(openMenu === "exam" ? null : "exam")}
              className="flex h-8 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
            >
              <span className="truncate">
                {exams.find((ex) => ex.id === selectedExamId)?.payload.title ??
                  (exams.length === 0 ? "No exams created" : "Select exam")}
              </span>
              <ChevronDown
                className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                  openMenu === "exam" ? "rotate-180" : ""
                }`}
              />
            </button>
            {openMenu === "exam" && (
              <>
                <div className="fixed inset-0 z-20" onClick={() => setOpenMenu(null)} />
                <div
                  role="listbox"
                  className="absolute start-0 z-30 mt-1 max-h-60 w-full overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg sm:min-w-[240px]"
                >
                  {exams.length === 0 && (
                    <div className="px-2.5 py-2 text-xs text-[var(--text-muted)]">No exams created</div>
                  )}
                  {exams.map((ex) => (
                    <button
                      key={ex.id}
                      type="button"
                      role="option"
                      aria-selected={selectedExamId === ex.id}
                      onClick={() => {
                        setSelectedExamId(ex.id);
                        setOpenMenu(null);
                      }}
                      className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                        selectedExamId === ex.id
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span className="truncate">{ex.payload.title}</span>
                      {selectedExamId === ex.id && <Check className="h-3.5 w-3.5 shrink-0" />}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>

          {students.length > 0 ? (
            <select
              value={uploadStudentId}
              onChange={(e) => setUploadStudentId(e.target.value)}
              className="h-8 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs"
            >
              {students.map((stu) => (
                <option key={stu.id} value={stu.id}>
                  {stu.payload.full_name} ({stu.payload.roll_no})
                </option>
              ))}
            </select>
          ) : (
            <input
              value={uploadStudentId}
              onChange={(e) => setUploadStudentId(e.target.value)}
              placeholder="Student ID / Roll No"
              className="h-8 w-40 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs placeholder:text-[var(--text-muted)]"
            />
          )}

          <button
            onClick={handleUploadSubmissionPdf}
            disabled={uploading}
            className="touch-target inline-flex h-8 shrink-0 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
          >
            <Upload className="h-3.5 w-3.5" />
            {uploading ? "Uploading…" : "Upload Answer PDF"}
          </button>

          <label className="touch-target inline-flex h-8 shrink-0 cursor-pointer items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] md:hidden">
            <Upload className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
            <span>Scan Sheet</span>
            <input
              type="file"
              accept="image/*,application/pdf"
              capture="environment"
              className="sr-only"
              onChange={async (e) => {
                const file = e.target.files?.[0];
                e.target.value = "";
                if (!file || !selectedExamId) return;
                setUploading(true);
                try {
                  const uploaded = await uploadFileForLan(file);
                  await tauriApi.uploadSubmissionPdf(
                    selectedExamId,
                    uploadStudentId || "student",
                    uploaded.file_ref
                  );
                } catch {
                  // Handled via existing UI state
                } finally {
                  setUploading(false);
                }
              }}
            />
          </label>
        </div>

        {activeSub && (
          <div className="flex flex-wrap items-center gap-2">
            <select
              value={ocrLang}
              onChange={(e) => setOcrLang(e.target.value)}
              className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5"
            >
              {OCR_LANGUAGES.map((l) => (
                <option key={l.code} value={l.code}>
                  OCR: {l.label}
                </option>
              ))}
            </select>
            <select
              aria-label="OCR Engine"
              value={ocrEngine}
              onChange={(e) =>
                setOcrEngine(e.target.value as "auto" | "indicphotoocr" | "tesseract")
              }
              className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5"
            >
              <option value="auto">Engine: Auto (IndicPhotoOCR → Tesseract)</option>
              <option value="indicphotoocr">Engine: IndicPhotoOCR (Neural 3-Stage)</option>
              <option value="tesseract">Engine: Tesseract (Fast Local)</option>
            </select>
            {runtimeStatus && (
              <span className="rounded-full border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1 text-[10px] font-medium text-[var(--text-secondary)]">
                {runtimeStatus.indic_photo_ocr_available
                  ? `IndicPhotoOCR Ready (${runtimeStatus.device.toUpperCase()})`
                  : runtimeStatus.tesseract_available
                  ? `Tesseract Local • ${runtimeStatus.installed_tesseract_langs.length} langs`
                  : "OCR CLI Offline"}
              </span>
            )}
            <button
              onClick={handleRunOcr}
              disabled={ocrRunning}
              className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--accent-primary)]/40 bg-[var(--accent-subtle)] px-3 py-1.5 font-semibold text-[var(--accent-primary)] hover:bg-[var(--bg-active)] disabled:opacity-60"
            >
              <ScanText className="h-3.5 w-3.5" />
              {ocrRunning ? "Running OCR..." : "Run OCR & Auto-Grade"}
            </button>
          </div>
        )}
      </SurfaceCard>

      {/* CWSN / Workflow Stage Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-2.5 text-xs">
        <div className="flex flex-wrap items-center gap-3">
          <button
            onClick={() => setCwsnMode((v) => !v)}
            className={`inline-flex items-center gap-1.5 rounded px-2 py-1 font-medium transition ${
              cwsnMode
                ? "bg-blue-600 text-white"
                : "bg-[var(--bg-canvas)] text-[var(--status-info)]"
            }`}
          >
            <ShieldAlert className="h-3.5 w-3.5" />
            RPwD CWSN: {cwsnMode ? "Active (+20 min/hr)" : "Standard"}
          </button>
          <label className="inline-flex items-center gap-1.5 cursor-pointer text-[var(--text-secondary)]">
            <input
              type="checkbox"
              checked={dyslexiaFont}
              onChange={(e) => setDyslexiaFont(e.target.checked)}
            />
            Dyslexia-Friendly Spacing
          </label>
        </div>

        <div className="flex items-center gap-2">
          {submissions.length > 0 && (
            <select
              value={activeSubId}
              onChange={(e) => setActiveSubId(e.target.value)}
              className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
            >
              {submissions.map((s) => (
                <option key={s.id} value={s.id}>
                  {blindGrading ? `EVAL-${s.id.slice(0, 6)}` : studentLabel(s.payload.student_id)}
                  {" "}({s.payload.total_score}/{s.payload.max_score})
                </option>
              ))}
            </select>
          )}
          <div className="relative">
            <button
              type="button"
              aria-label="Workflow Stage"
              aria-haspopup="listbox"
              aria-expanded={openMenu === "stage"}
              onClick={() => setOpenMenu(openMenu === "stage" ? null : "stage")}
              className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
            >
              <span className="capitalize">Stage: {stage.replace(/_/g, " ")}</span>
              <ChevronDown
                className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                  openMenu === "stage" ? "rotate-180" : ""
                }`}
              />
            </button>
            {openMenu === "stage" && (
              <>
                <div className="fixed inset-0 z-20" onClick={() => setOpenMenu(null)} />
                <div
                  role="listbox"
                  className="absolute start-0 z-30 mt-1 w-48 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                >
                  {WORKFLOW_STAGES.map((st) => (
                    <button
                      key={st}
                      type="button"
                      role="option"
                      aria-selected={stage === st}
                      onClick={() => {
                        setStage(st);
                        setSaveStatus("unsaved");
                        setOpenMenu(null);
                      }}
                      className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs capitalize transition ${
                        stage === st
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span>{st.replace(/_/g, " ")}</span>
                      {stage === st && <Check className="h-3.5 w-3.5 shrink-0" />}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>
          {activeSub && (
            <button
              onClick={() => setDeleteOpen(true)}
              className="rounded border border-rose-200 p-1 text-rose-600 hover:bg-rose-50 dark:border-rose-900 dark:hover:bg-rose-950/40"
              title="Delete Submission"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </div>

      {statusBanner && (
        <div className="rounded-[var(--radius-md)] bg-[var(--status-success-bg)] px-4 py-2 text-xs font-medium text-[var(--status-success)]">
          {statusBanner}
        </div>
      )}

      {/* Main Split Evaluation Workbench */}
      {!activeSub ? (
        <SurfaceCard className="p-10 text-center text-sm text-[var(--text-muted)]">
          No submitted test PDFs queued for OCR grading yet. Use <strong>Upload Answer PDF</strong> above to begin Spot Evaluation.
        </SurfaceCard>
      ) : (
        <div className="grid grid-cols-1 gap-6 lg:grid-cols-12">
          {/* Left: Interactive Spot-Evaluation PDF Studio */}
          <SurfaceCard className="flex flex-col p-3 lg:col-span-6 h-[78vh]">
            <div className="mb-2 flex items-center justify-between text-xs px-1">
              <span className="truncate font-mono text-[11px] text-[var(--text-secondary)]">
                {blindGrading ? `BLIND_${activeSub.id.slice(0, 8)}.pdf` : activeSub.payload.source_pdf_path}
              </span>
            </div>

            {pdfError ? (
              <div className="flex flex-1 items-center justify-center text-xs text-rose-500">
                {pdfError}
              </div>
            ) : rawPdfBytes ? (
              <div className="flex-1 min-h-0">
                <PdfAnnotationStudio
                  mode="grading"
                  pdfBytes={rawPdfBytes}
                  chapterId={activeSub.id}
                  pageNumber={pdfPage}
                  onPageChange={setPdfPage}
                  highlights={[]}
                  markups={activeSub.payload.page_markups ?? []}
                  annotations={[]}
                  onAddHighlight={() => {}}
                  onDeleteHighlight={() => {}}
                  onSaveMarkup={async (mk: NcertMarkup) => {
                    const next = [...(activeSub.payload.page_markups ?? []), mk];
                    const updated = await tauriApi.saveSubmissionMarkups(activeSub.id, next);
                    setSubmissions((prev) => prev.map((s) => (s.id === updated.id ? updated : s)));
                  }}
                  onUpsertMarkup={async (mk: NcertMarkup) => {
                    const existing = activeSub.payload.page_markups ?? [];
                    const next = existing.some((x) => x.id === mk.id)
                      ? existing.map((x) => (x.id === mk.id ? mk : x))
                      : [...existing, mk];
                    const updated = await tauriApi.saveSubmissionMarkups(activeSub.id, next);
                    setSubmissions((prev) => prev.map((s) => (s.id === updated.id ? updated : s)));
                  }}
                  onDeleteMarkup={async (id: string) => {
                    const next = (activeSub.payload.page_markups ?? []).filter((m) => m.id !== id);
                    const updated = await tauriApi.saveSubmissionMarkups(activeSub.id, next);
                    setSubmissions((prev) => prev.map((s) => (s.id === updated.id ? updated : s)));
                  }}
                  onReplaceChapterState={async (_hl, nextMk) => {
                    const updated = await tauriApi.saveSubmissionMarkups(activeSub.id, nextMk);
                    setSubmissions((prev) => prev.map((s) => (s.id === updated.id ? updated : s)));
                  }}
                  defaultExportName={`${activeSub.id}_graded.pdf`}
                />
              </div>
            ) : (
              <div className="flex flex-1 items-center justify-center text-xs text-[var(--text-muted)]">
                Loading answer sheet PDF…
              </div>
            )}
          </SurfaceCard>

          {/* Right: Question-by-Question Grading & OCR Correction */}
          <div className="space-y-4 lg:col-span-6">
            {answers.length === 0 ? (
              <SurfaceCard className="p-8 text-center space-y-3">
                <p className="text-xs text-[var(--text-muted)]">
                  No extracted answers yet for this submission. Run OCR or populate a manual marking sheet from the Question Bank.
                </p>
                <div className="flex justify-center gap-2">
                  <button
                    onClick={handleRunOcr}
                    disabled={ocrRunning}
                    className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
                  >
                    <ScanText className="h-3.5 w-3.5" /> Run OCR &amp; Auto-Grade
                  </button>
                  <button
                    onClick={handlePopulateManualSheet}
                    className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
                  >
                    <ListPlus className="h-3.5 w-3.5" /> Populate Manual Sheet
                  </button>
                </div>
              </SurfaceCard>
            ) : (
              answers.map((ans, idx) => {
                const qMeta = questionMap.get(ans.question_id);
                return (
                  <SurfaceCard key={ans.question_id} className="space-y-2.5 p-4">
                    <div className="flex items-start justify-between gap-2">
                      <div>
                        <span className="text-sm font-semibold">
                          Q{idx + 1}. {qMeta ? qMeta.stem : ans.question_id}
                        </span>
                        {qMeta && (
                          <div className="mt-0.5 text-[11px] text-[var(--text-muted)]">
                            {qMeta.question_type} • {qMeta.blooms_level}
                            {qMeta.answer_key ? ` • Answer Key: ${qMeta.answer_key}` : ""}
                          </div>
                        )}
                      </div>
                      <ConfidenceBadge score={ans.ocr_confidence} />
                    </div>

                    <textarea
                      rows={2}
                      dir={/[\u0600-\u06FF]/.test(ans.extracted_text) ? "rtl" : "auto"}
                      value={ans.extracted_text}
                      onChange={(e) =>
                        updateAnswerField(ans.question_id, { extracted_text: e.target.value })
                      }
                      onBlur={(e) => {
                        const repaired = repairDisjointedIndicAndLatinText(e.target.value);
                        if (repaired !== e.target.value) {
                          updateAnswerField(ans.question_id, { extracted_text: repaired });
                        }
                      }}
                      placeholder="Extracted student response (editable)..."
                      className="w-full rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2 font-mono text-xs"
                    />

                    <input
                      value={ans.teacher_comment}
                      onChange={(e) =>
                        updateAnswerField(ans.question_id, { teacher_comment: e.target.value })
                      }
                      placeholder="Teacher feedback / rubric comment…"
                      className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
                    />

                    <div className="flex flex-wrap gap-1">
                      {QUICK_FEEDBACK_CHIPS.map((chip) => (
                        <button
                          key={chip}
                          onClick={() =>
                            updateAnswerField(ans.question_id, {
                              teacher_comment: ans.teacher_comment
                                ? `${ans.teacher_comment}; ${chip}`
                                : chip,
                            })
                          }
                          className="rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:border-[var(--accent-primary)]"
                        >
                          + {chip}
                        </button>
                      ))}
                    </div>

                    <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-3">
                      <div className="flex items-center gap-1">
                        <span className="text-xs font-medium mr-1">Marks:</span>
                        <button
                          onClick={() => updateAnswerField(ans.question_id, { awarded_marks: 0 })}
                          className="rounded border border-[var(--border-default)] px-1.5 py-0.5 text-[11px] hover:bg-[var(--bg-hover)]"
                        >
                          0
                        </button>
                        <button
                          onClick={() =>
                            updateAnswerField(ans.question_id, {
                              awarded_marks: +(ans.max_marks / 2).toFixed(1),
                            })
                          }
                          className="rounded border border-[var(--border-default)] px-1.5 py-0.5 text-[11px] hover:bg-[var(--bg-hover)]"
                        >
                          ½
                        </button>
                        <button
                          onClick={() =>
                            updateAnswerField(ans.question_id, { awarded_marks: ans.max_marks })
                          }
                          className="rounded border border-[var(--border-default)] px-1.5 py-0.5 text-[11px] hover:bg-[var(--bg-hover)]"
                        >
                          Full
                        </button>
                      </div>

                      <div className="flex items-center gap-1.5">
                        <button
                          onClick={() =>
                            updateAnswerField(ans.question_id, {
                              awarded_marks: Math.max(0, ans.awarded_marks - 0.5),
                            })
                          }
                          className="rounded border border-[var(--border-default)] px-2 py-0.5 text-xs"
                        >
                          -0.5
                        </button>
                        <input
                          type="number"
                          step={0.5}
                          min={0}
                          max={ans.max_marks}
                          value={ans.awarded_marks}
                          onChange={(e) =>
                            updateAnswerField(ans.question_id, {
                              awarded_marks: Math.max(
                                0,
                                Math.min(ans.max_marks, Number(e.target.value) || 0)
                              ),
                            })
                          }
                          className="w-14 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 py-0.5 text-center font-mono text-xs font-semibold tabular-nums"
                        />
                        <span className="font-mono text-xs text-[var(--text-muted)]">
                          / {ans.max_marks}
                        </span>
                        <button
                          onClick={() =>
                            updateAnswerField(ans.question_id, {
                              awarded_marks: Math.min(ans.max_marks, ans.awarded_marks + 0.5),
                            })
                          }
                          className="rounded border border-[var(--border-default)] px-2 py-0.5 text-xs"
                        >
                          +0.5
                        </button>
                      </div>
                    </div>
                  </SurfaceCard>
                );
              })
            )}
          </div>
        </div>
      )}

      <ConfirmDeleteModal
        open={deleteOpen}
        title="Delete Submission"
        description="Delete this student submission and its OCR grading record? This cannot be undone."
        onCancel={() => setDeleteOpen(false)}
        onConfirm={handleDeleteSubmission}
      />
    </div>
  );
};
