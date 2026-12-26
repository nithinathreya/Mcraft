import React, { useEffect, useState } from "react";
import { BookOpen, FileQuestion, Loader2, Presentation, X } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";
import type {
  JsonDocument,
  NcertBookPayload,
  QuestionPayload,
  SlideDeckRecord,
  StudyPlanPayload,
} from "@/lib/types";
import { formatSlideError, SLIDE_THEMES } from "./slideBridge";

interface ClassroomGeneratorModalProps {
  classId: string;
  subjectCode: string;
  onClose: () => void;
  onGenerated: (deck: SlideDeckRecord) => void;
}

export const ClassroomGeneratorModal: React.FC<ClassroomGeneratorModalProps> = ({
  classId,
  subjectCode,
  onClose,
  onGenerated,
}) => {
  const [tab, setTab] = useState<"study-plan" | "ncert" | "quiz">("study-plan");
  const [themeId, setThemeId] = useState("deckcraft");
  const [studyPlans, setStudyPlans] = useState<JsonDocument<StudyPlanPayload>[]>([]);
  const [books, setBooks] = useState<JsonDocument<NcertBookPayload>[]>([]);
  const [questions, setQuestions] = useState<JsonDocument<QuestionPayload>[]>([]);
  const [selectedPlanId, setSelectedPlanId] = useState("");
  const [selectedBookId, setSelectedBookId] = useState("");
  const [selectedChapterId, setSelectedChapterId] = useState("");
  const [selectedQIds, setSelectedQIds] = useState<string[]>([]);
  const [quizTitle, setQuizTitle] = useState("Classroom Quiz Deck");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    Promise.all([
      tauriApi.listStudyPlans(),
      tauriApi.listNcertBooks(),
      tauriApi.listQuestions(),
    ])
      .then(([plans, ncert, qs]) => {
        setStudyPlans(plans);
        if (plans[0]) setSelectedPlanId(plans[0].id);
        setBooks(ncert);
        if (ncert[0]) {
          setSelectedBookId(ncert[0].id);
          setSelectedChapterId(ncert[0].payload.chapters[0]?.chapter_id ?? "");
        }
        setQuestions(qs);
        setSelectedQIds(qs.slice(0, 5).map((q) => q.id));
      })
      .catch(() => {});
  }, []);

  const selectedBook = books.find((b) => b.id === selectedBookId);

  const handleGenerate = async () => {
    setError(null);
    setBusy(true);
    try {
      let deck: SlideDeckRecord;
      if (tab === "study-plan") {
        if (!selectedPlanId) throw new Error("Please select a study plan first.");
        deck = await tauriApi.generateDeckFromStudyPlan(selectedPlanId, themeId);
      } else if (tab === "ncert") {
        if (!selectedBookId || !selectedChapterId) {
          throw new Error("Please select an NCERT book and chapter.");
        }
        deck = await tauriApi.generateDeckFromNcertChapter(
          selectedBookId,
          selectedChapterId,
          themeId
        );
      } else {
        if (selectedQIds.length === 0) {
          throw new Error("Select at least one question from the Question Bank.");
        }
        deck = await tauriApi.generateQuizDeckFromQuestions({
          questionIds: selectedQIds,
          title: quizTitle.trim() || "Classroom Quiz Deck",
          classId,
          subjectCode,
          themeId,
        });
      }
      onGenerated(deck);
      onClose();
    } catch (err) {
      setError(formatSlideError(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div className="w-full max-w-xl rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-base font-semibold flex items-center gap-1.5">
              <Presentation className="h-4 w-4 text-[var(--accent-primary)]" />
              1-Click Classroom Deck Generator
            </h2>
            <p className="text-xs text-[var(--text-muted)]">
              Build a styled, editable presentation offline from your MCraft data.
            </p>
          </div>
          <button type="button" onClick={onClose} className="rounded p-1 hover:bg-[var(--bg-hover)]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex gap-1 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-1 text-xs">
          {[
            { id: "study-plan", label: "Study Plan", icon: BookOpen },
            { id: "ncert", label: "NCERT Chapter", icon: BookOpen },
            { id: "quiz", label: "Quiz Deck (Reveal)", icon: FileQuestion },
          ].map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setTab(item.id as typeof tab)}
                className={`flex flex-1 items-center justify-center gap-1.5 rounded-[var(--radius-sm)] px-2.5 py-1.5 font-medium transition ${
                  tab === item.id
                    ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-sm"
                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                {item.label}
              </button>
            );
          })}
        </div>

        <div className="space-y-3 text-xs">
          {tab === "study-plan" && (
            <label className="block space-y-1">
              <span className="font-medium text-[var(--text-secondary)]">Select Study Plan</span>
              <select
                value={selectedPlanId}
                onChange={(e) => setSelectedPlanId(e.target.value)}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2"
              >
                {studyPlans.length === 0 && <option value="">No study plans saved yet</option>}
                {studyPlans.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.payload.title} ({p.payload.subject_code} • {p.payload.weekly_blocks.length} weeks)
                  </option>
                ))}
              </select>
            </label>
          )}

          {tab === "ncert" && (
            <>
              <label className="block space-y-1">
                <span className="font-medium text-[var(--text-secondary)]">NCERT / State Textbook</span>
                <select
                  value={selectedBookId}
                  onChange={(e) => {
                    const id = e.target.value;
                    setSelectedBookId(id);
                    const b = books.find((x) => x.id === id);
                    setSelectedChapterId(b?.payload.chapters[0]?.chapter_id ?? "");
                  }}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2"
                >
                  {books.length === 0 && <option value="">No NCERT books found</option>}
                  {books.map((b) => (
                    <option key={b.id} value={b.id}>
                      Class {b.payload.grade_level} — {b.payload.book_title}
                    </option>
                  ))}
                </select>
              </label>
              <label className="block space-y-1">
                <span className="font-medium text-[var(--text-secondary)]">Chapter</span>
                <select
                  value={selectedChapterId}
                  onChange={(e) => setSelectedChapterId(e.target.value)}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2"
                >
                  {(selectedBook?.payload.chapters ?? []).map((ch) => (
                    <option key={ch.chapter_id} value={ch.chapter_id}>
                      Ch {ch.number}: {ch.title}
                    </option>
                  ))}
                </select>
              </label>
            </>
          )}

          {tab === "quiz" && (
            <>
              <label className="block space-y-1">
                <span className="font-medium text-[var(--text-secondary)]">Quiz Deck Title</span>
                <input
                  value={quizTitle}
                  onChange={(e) => setQuizTitle(e.target.value)}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
                />
              </label>
              <div className="max-h-44 space-y-1 overflow-y-auto rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2">
                {questions.length === 0 && (
                  <p className="p-2 text-[11px] text-[var(--text-muted)]">
                    No questions in Question Bank yet.
                  </p>
                )}
                {questions.map((q) => {
                  const checked = selectedQIds.includes(q.id);
                  return (
                    <label
                      key={q.id}
                      className="flex cursor-pointer items-start gap-2 rounded p-1.5 hover:bg-[var(--bg-hover)]"
                    >
                      <input
                        type="checkbox"
                        checked={checked}
                        onChange={() =>
                          setSelectedQIds((prev) =>
                            checked ? prev.filter((x) => x !== q.id) : [...prev, q.id]
                          )
                        }
                        className="mt-0.5"
                      />
                      <span className="line-clamp-2 text-[11px]">
                        <strong>[{q.payload.marks}m]</strong> {q.payload.stem}
                      </span>
                    </label>
                  );
                })}
              </div>
              <p className="text-[10px] text-[var(--text-muted)]">
                Each question slide includes a click-triggered <strong>Entrance: Fade</strong> answer-reveal box for live classroom quizzes.
              </p>
            </>
          )}

          <label className="block space-y-1">
            <span className="font-medium text-[var(--text-secondary)]">Theme</span>
            <select
              value={themeId}
              onChange={(e) => setThemeId(e.target.value)}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2"
            >
              {SLIDE_THEMES.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.label}
                </option>
              ))}
            </select>
          </label>
        </div>

        {error && (
          <div className="rounded border border-rose-300 bg-rose-50 px-3 py-2 text-xs text-rose-800 dark:border-rose-900 dark:bg-rose-950/40 dark:text-rose-200">
            {error}
          </div>
        )}

        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={handleGenerate}
            className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-1.5 text-xs font-medium text-[var(--text-on-accent)] disabled:opacity-60"
          >
            {busy ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Presentation className="h-3.5 w-3.5" />}
            Generate Deck
          </button>
        </div>
      </div>
    </div>
  );
};
