import React, { useEffect, useState } from "react";
import { BookOpen, FilePlus2, Loader2, X } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";
import type {
  JsonDocument,
  NcertBookPayload,
  PreparedNoteRecord,
  StudyPlanPayload,
} from "@/lib/types";
import { formatNoteError, INDIC_NATIVE_LANGUAGES } from "./notesBridge";

interface NoteGeneratorModalProps {
  classId: string;
  subjectCode: string;
  defaultLanguage: string;
  onClose: () => void;
  onCreated: (note: PreparedNoteRecord) => void;
}

export const NoteGeneratorModal: React.FC<NoteGeneratorModalProps> = ({
  classId,
  subjectCode,
  defaultLanguage,
  onClose,
  onCreated,
}) => {
  const [tab, setTab] = useState<"blank" | "ncert" | "study-plan">("blank");
  const [title, setTitle] = useState("New Lesson Note");
  const [template, setTemplate] = useState("lesson");
  const [subject, setSubject] = useState(subjectCode || "SCI");
  const [lang, setLang] = useState(defaultLanguage || "en");
  const [books, setBooks] = useState<JsonDocument<NcertBookPayload>[]>([]);
  const [plans, setPlans] = useState<JsonDocument<StudyPlanPayload>[]>([]);
  const [bookId, setBookId] = useState("");
  const [chapterId, setChapterId] = useState("");
  const [planId, setPlanId] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    Promise.all([tauriApi.listNcertBooks(), tauriApi.listStudyPlans()])
      .then(([b, p]) => {
        setBooks(b);
        if (b[0]) {
          setBookId(b[0].id);
          setChapterId(b[0].payload.chapters[0]?.chapter_id ?? "");
        }
        setPlans(p);
        if (p[0]) setPlanId(p[0].id);
      })
      .catch(() => {});
  }, []);

  const selectedBook = books.find((b) => b.id === bookId);

  const handleSubmit = async () => {
    setBusy(true);
    setError(null);
    try {
      let note: PreparedNoteRecord;
      if (tab === "blank") {
        note = await tauriApi.createPreparedNote({
          title: title.trim() || "Untitled Note",
          classId,
          subjectCode: subject.trim().toUpperCase() || "GEN",
          languageCode: lang,
          template,
        });
      } else if (tab === "ncert") {
        if (!bookId || !chapterId) throw new Error("Select an NCERT book and chapter.");
        note = await tauriApi.draftNoteFromNcertChapter(bookId, chapterId, lang);
      } else {
        if (!planId) throw new Error("Select a study plan first.");
        note = await tauriApi.draftNoteFromStudyPlan(planId, lang);
      }
      onCreated(note);
      onClose();
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div className="w-full max-w-lg rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-base font-semibold flex items-center gap-1.5">
              <FilePlus2 className="h-4 w-4 text-[var(--accent-primary)]" />
              Create or Draft Note
            </h2>
            <p className="text-xs text-[var(--text-muted)]">
              Lossless `.docx` stored encrypted in your local vault
            </p>
          </div>
          <button type="button" onClick={onClose} className="rounded p-1 hover:bg-[var(--bg-hover)]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex gap-1 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-1 text-xs">
          {[
            { id: "blank", label: "Template", icon: FilePlus2 },
            { id: "ncert", label: "From NCERT", icon: BookOpen },
            { id: "study-plan", label: "From Study Plan", icon: FilePlus2 },
          ].map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setTab(item.id as typeof tab)}
                className={`flex flex-1 items-center justify-center gap-1.5 rounded-[var(--radius-sm)] px-2.5 py-1.5 font-medium ${
                  tab === item.id
                    ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-sm"
                    : "text-[var(--text-secondary)]"
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                {item.label}
              </button>
            );
          })}
        </div>

        <div className="space-y-3 text-xs">
          {tab === "blank" && (
            <>
              <div className="grid grid-cols-3 gap-2">
                <label className="col-span-2 space-y-1">
                  <span className="font-medium">Note Title</span>
                  <input
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                    className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
                  />
                </label>
                <label className="space-y-1">
                  <span className="font-medium">Subject</span>
                  <input
                    value={subject}
                    onChange={(e) => setSubject(e.target.value.toUpperCase())}
                    className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
                  />
                </label>
              </div>
              <div className="grid grid-cols-4 gap-1.5">
                {[
                  { id: "lesson", label: "Lesson Note" },
                  { id: "blank", label: "Blank Page" },
                  { id: "report", label: "Report" },
                  { id: "letter", label: "Parent Letter" },
                ].map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    onClick={() => setTemplate(t.id)}
                    className={`rounded border px-2 py-2 text-[11px] font-medium ${
                      template === t.id
                        ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)]"
                        : "border-[var(--border-subtle)] bg-[var(--bg-canvas)]"
                    }`}
                  >
                    {t.label}
                  </button>
                ))}
              </div>
            </>
          )}

          {tab === "ncert" && (
            <>
              <label className="block space-y-1">
                <span className="font-medium">NCERT / State Textbook</span>
                <select
                  value={bookId}
                  onChange={(e) => {
                    const id = e.target.value;
                    setBookId(id);
                    const b = books.find((x) => x.id === id);
                    setChapterId(b?.payload.chapters[0]?.chapter_id ?? "");
                  }}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2"
                >
                  {books.map((b) => (
                    <option key={b.id} value={b.id}>
                      Class {b.payload.grade_level} — {b.payload.book_title}
                    </option>
                  ))}
                </select>
              </label>
              <label className="block space-y-1">
                <span className="font-medium">Chapter</span>
                <select
                  value={chapterId}
                  onChange={(e) => setChapterId(e.target.value)}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2"
                >
                  {(selectedBook?.payload.chapters ?? []).map((c) => (
                    <option key={c.chapter_id} value={c.chapter_id}>
                      Ch {c.number}: {c.title}
                    </option>
                  ))}
                </select>
              </label>
            </>
          )}

          {tab === "study-plan" && (
            <label className="block space-y-1">
              <span className="font-medium">Study Plan</span>
              <select
                value={planId}
                onChange={(e) => setPlanId(e.target.value)}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2"
              >
                {plans.length === 0 && <option value="">No study plans saved yet</option>}
                {plans.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.payload.title} ({p.payload.subject_code})
                  </option>
                ))}
              </select>
            </label>
          )}

          <label className="block space-y-1">
            <span className="font-medium">Primary Writing Language</span>
            <select
              value={lang}
              onChange={(e) => setLang(e.target.value)}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2"
            >
              {INDIC_NATIVE_LANGUAGES.map((l) => (
                <option key={l.id} value={l.id}>
                  {l.label} ({l.native})
                </option>
              ))}
            </select>
          </label>
        </div>

        {error && (
          <div className="rounded border border-rose-300 bg-rose-50 px-3 py-2 text-xs text-rose-800">
            {error}
          </div>
        )}

        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded border border-[var(--border-default)] px-3 py-1.5 text-xs"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={handleSubmit}
            className="inline-flex items-center gap-1.5 rounded bg-[var(--accent-primary)] px-4 py-1.5 text-xs font-medium text-[var(--text-on-accent)] disabled:opacity-60"
          >
            {busy && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
            Create Note
          </button>
        </div>
      </div>
    </div>
  );
};
