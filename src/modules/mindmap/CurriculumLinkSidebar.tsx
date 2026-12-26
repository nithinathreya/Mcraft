import React, { useEffect, useState } from "react";
import { BookOpen, FileText, HelpCircle, Plus } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";
import type {
  JsonDocument,
  MindMapPayload,
  NcertBookPayload,
  QuestionPayload,
  StudyPlanPayload,
} from "@/lib/types";

interface CurriculumLinkSidebarProps {
  activeDoc?: JsonDocument<MindMapPayload>;
  onInsertCard: (title: string, subtitle?: string) => void;
  onUpdateLinks: (patch: Partial<MindMapPayload>) => void;
}

export const CurriculumLinkSidebar: React.FC<CurriculumLinkSidebarProps> = ({
  activeDoc,
  onInsertCard,
  onUpdateLinks,
}) => {
  const [books, setBooks] = useState<JsonDocument<NcertBookPayload>[]>([]);
  const [plans, setPlans] = useState<JsonDocument<StudyPlanPayload>[]>([]);
  const [questions, setQuestions] = useState<JsonDocument<QuestionPayload>[]>([]);
  const [bookSearch, setBookSearch] = useState("");

  useEffect(() => {
    Promise.all([
      tauriApi.listNcertBooks().catch(() => []),
      tauriApi.listStudyPlans().catch(() => []),
      tauriApi.listQuestions().catch(() => []),
    ]).then(([b, p, q]) => {
      setBooks(b);
      setPlans(p);
      setQuestions(q);
    });
  }, []);

  if (!activeDoc) return null;

  const filteredBooks = books
    .filter((b) =>
      `${b.payload.book_title} Class ${b.payload.grade_level} ${b.payload.subject_category}`
        .toLowerCase()
        .includes(bookSearch.toLowerCase())
    )
    .slice(0, 12);

  const linkedQIds = activeDoc.payload.linked_question_ids ?? [];

  return (
    <div className="p-3 space-y-4 text-xs overflow-y-auto h-full">
      {/* Linked Study Plan */}
      <div className="space-y-1.5">
        <div className="flex items-center gap-1.5 font-semibold text-slate-700 dark:text-slate-200">
          <FileText className="w-3.5 h-3.5 text-[var(--accent-primary)]" />
          Linked Study Plan
        </div>
        <select
          value={activeDoc.payload.linked_study_plan_id ?? ""}
          onChange={(e) =>
            onUpdateLinks({ linked_study_plan_id: e.target.value || null })
          }
          className="w-full px-2 py-1.5 rounded border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900"
        >
          <option value="">— None linked —</option>
          {plans.map((p) => (
            <option key={p.id} value={p.id}>
              {p.payload.title} ({p.payload.subject_code})
            </option>
          ))}
        </select>
      </div>

      {/* Linked NCERT Chapter */}
      <div className="space-y-1.5">
        <div className="flex items-center gap-1.5 font-semibold text-slate-700 dark:text-slate-200">
          <BookOpen className="w-3.5 h-3.5 text-emerald-500" />
          NCERT Chapter Cards
        </div>
        <input
          value={bookSearch}
          onChange={(e) => setBookSearch(e.target.value)}
          placeholder="Filter NCERT books (e.g. Class 10 Maths)..."
          className="w-full px-2 py-1.5 rounded border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900"
        />
        <div className="max-h-48 overflow-y-auto space-y-1.5 pr-1">
          {filteredBooks.map((b) => (
            <div
              key={b.id}
              className="p-2 rounded border border-slate-200 dark:border-slate-700 bg-slate-50/60 dark:bg-slate-800/40 space-y-1"
            >
              <div className="font-medium text-slate-800 dark:text-slate-100 truncate">
                Class {b.payload.grade_level} • {b.payload.book_title}
              </div>
              <div className="flex flex-wrap gap-1">
                {b.payload.chapters.slice(0, 6).map((ch) => {
                  const isLinked = activeDoc.payload.linked_ncert_chapter_id === ch.chapter_id;
                  return (
                    <button
                      key={ch.chapter_id}
                      onClick={() => {
                        onUpdateLinks({ linked_ncert_chapter_id: ch.chapter_id });
                        onInsertCard(
                          `Ch ${ch.number}: ${ch.title}`,
                          `NCERT Class ${b.payload.grade_level} • ${b.payload.book_title}`
                        );
                      }}
                      className={`inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[11px] border transition ${
                        isLinked
                          ? "bg-emerald-600 text-white border-emerald-600"
                          : "bg-[var(--bg-surface)] border-[var(--border-default)] hover:border-[var(--accent-primary)]"
                      }`}
                      title={`Link & insert Ch ${ch.number}: ${ch.title}`}
                    >
                      <Plus className="w-2.5 h-2.5" />
                      Ch {ch.number}
                    </button>
                  );
                })}
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Linked Question Bank Items */}
      <div className="space-y-1.5">
        <div className="flex items-center gap-1.5 font-semibold text-slate-700 dark:text-slate-200">
          <HelpCircle className="w-3.5 h-3.5 text-amber-500" />
          Question Bank ({linkedQIds.length} linked)
        </div>
        <div className="max-h-40 overflow-y-auto space-y-1 pr-1">
          {questions.slice(0, 15).map((q) => {
            const checked = linkedQIds.includes(q.id);
            return (
              <label
                key={q.id}
                className="flex items-start gap-2 p-1.5 rounded border border-slate-200 dark:border-slate-700 hover:bg-slate-50 dark:hover:bg-slate-800/50 cursor-pointer"
              >
                <input
                  type="checkbox"
                  checked={checked}
                  onChange={() => {
                    const next = checked
                      ? linkedQIds.filter((id) => id !== q.id)
                      : [...linkedQIds, q.id];
                    onUpdateLinks({ linked_question_ids: next });
                  }}
                />
                <span className="line-clamp-2 text-[11px] text-slate-700 dark:text-slate-300">
                  {q.payload.stem}
                </span>
              </label>
            );
          })}
          {questions.length === 0 && (
            <p className="text-[11px] text-slate-400">No saved questions yet.</p>
          )}
        </div>
      </div>
    </div>
  );
};
