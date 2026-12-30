import React, { useCallback, useEffect, useState } from "react";
import { BookOpen, CheckCircle2, Play } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { TaxonomyChipBar } from "@/components/common/TaxonomyChipBar";
import { TaxonomyTagModal } from "@/components/common/TaxonomyTagModal";
import { tauriApi } from "@/lib/tauriApi";
import type { JsonDocument, SyllabusChapterPayload, TaxonomyMappingPayload } from "@/lib/types";

interface SyllabusMatrixTabProps {
  boardCode: string;
  gradeOrExam: string;
  subjectCode: string;
  onPracticeChapter: (chapterIdOrTitle: string) => void;
}

const STATUS_STYLE: Record<string, string> = {
  ncert_core: "bg-emerald-500/10 text-emerald-700 dark:text-emerald-300 border-emerald-600/20",
  state_addition: "bg-amber-500/10 text-amber-800 dark:text-amber-300 border-amber-600/20",
  rationalized_deleted: "bg-rose-500/10 text-rose-700 dark:text-rose-300 border-rose-600/20",
};

const STATUS_LABEL: Record<string, string> = {
  ncert_core: "NCERT Core",
  state_addition: "State Addition",
  rationalized_deleted: "Rationalized / Removed",
};

export const SyllabusMatrixTab: React.FC<SyllabusMatrixTabProps> = ({
  boardCode,
  gradeOrExam,
  subjectCode,
  onPracticeChapter,
}) => {
  const [chapters, setChapters] = useState<JsonDocument<SyllabusChapterPayload>[]>([]);
  const [loading, setLoading] = useState(true);
  const [completed, setCompleted] = useState<Record<string, boolean>>({});
  const [taxonomyMap, setTaxonomyMap] = useState<Record<string, TaxonomyMappingPayload>>({});
  const [taxTarget, setTaxTarget] = useState<{ id: string; title: string } | null>(null);
  const grade = gradeOrExam === "10" ? "10" : "12";

  const loadTaxonomies = useCallback(async () => {
    try {
      const list = await tauriApi.searchByTaxonomy({ entity_type: "syllabus_chapter" });
      const map: Record<string, TaxonomyMappingPayload> = {};
      for (const doc of list) {
        map[doc.payload.entity_id] = doc.payload;
      }
      setTaxonomyMap(map);
    } catch {
      // ignore if unavailable
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    tauriApi
      .getSyllabusChapters(boardCode, grade, subjectCode)
      .then((list) => {
        if (!cancelled) setChapters(list);
      })
      .catch(() => {
        if (!cancelled) setChapters([]);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    void loadTaxonomies();
    return () => {
      cancelled = true;
    };
  }, [boardCode, grade, subjectCode, loadTaxonomies]);

  const activeWeightage = chapters
    .filter((c) => c.payload.syllabus_status !== "rationalized_deleted")
    .reduce((acc, c) => acc + c.payload.weightage_marks, 0);

  return (
    <div className="space-y-4">
      <SurfaceCard className="flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="flex items-center gap-2.5">
          <BookOpen className="h-4 w-4 text-[var(--accent-primary)]" />
          <div>
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              NCERT & State Syllabus Matrix — Class {grade} {subjectCode}
            </h3>
            <p className="text-xs text-[var(--text-secondary)]">
              {boardCode} • Active Chapters: {chapters.filter((c) => c.payload.syllabus_status !== "rationalized_deleted").length} • Total Blueprint Weightage: {activeWeightage} Marks
            </p>
          </div>
        </div>
        <div className="text-xs text-[var(--text-secondary)]">
          Completed: {Object.values(completed).filter(Boolean).length} / {chapters.length}
        </div>
      </SurfaceCard>

      <div className="grid grid-cols-1 gap-2.5">
        {loading
          ? Array.from({ length: 5 }, (_, i) => (
              <div
                key={i}
                className="h-[74px] rounded-[var(--radius-lg)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3.5"
              >
                <div className="h-3 w-36 rounded bg-[var(--bg-hover)]" />
                <div className="mt-2 h-4 w-2/3 rounded bg-[var(--bg-hover)]" />
              </div>
            ))
          : chapters.map((doc) => {
          const ch = doc.payload;
          const isDeleted = ch.syllabus_status === "rationalized_deleted";
          const isDone = Boolean(completed[doc.id]);
          return (
            <SurfaceCard
              key={doc.id}
              className={`flex flex-wrap items-center justify-between gap-3 p-3.5 ${isDeleted ? "opacity-70" : ""}`}
            >
              <div className="flex min-w-0 flex-1 items-start gap-3">
                <button
                  type="button"
                  onClick={() => setCompleted((prev) => ({ ...prev, [doc.id]: !prev[doc.id] }))}
                  className={`mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded border ${
                    isDone
                      ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-white"
                      : "border-[var(--border-subtle)] bg-[var(--bg-canvas)] text-transparent"
                  }`}
                  aria-label="Mark chapter complete"
                >
                  <CheckCircle2 className="h-3.5 w-3.5" />
                </button>
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-xs font-semibold text-[var(--text-muted)]">
                      Unit {ch.unit_number} • Ch {ch.chapter_number}
                    </span>
                    <span
                      className={`rounded-full border px-2 py-0.5 text-[10px] font-medium ${
                        STATUS_STYLE[ch.syllabus_status] ?? STATUS_STYLE.ncert_core
                      }`}
                    >
                      {STATUS_LABEL[ch.syllabus_status] ?? ch.syllabus_status}
                    </span>
                  </div>
                  <h4
                    className={`mt-0.5 text-sm font-medium ${
                      isDeleted
                        ? "text-[var(--text-muted)] line-through"
                        : "text-[var(--text-primary)]"
                    }`}
                  >
                    {ch.title}
                  </h4>
                  {ch.topics.length > 0 && (
                    <p className="mt-0.5 text-[11px] text-[var(--text-secondary)]">
                      {ch.topics.join(" • ")}
                    </p>
                  )}
                  <div className="mt-1.5">
                    <TaxonomyChipBar
                      mapping={taxonomyMap[doc.id]}
                      compact
                      onEdit={() => setTaxTarget({ id: doc.id, title: ch.title })}
                    />
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-3">
                <div className="text-right">
                  <p className="text-xs font-semibold text-[var(--text-primary)]">
                    {ch.weightage_marks} M
                  </p>
                  <p className="text-[10px] text-[var(--text-muted)]">
                    {ch.pyq_frequency_count} PYQs
                  </p>
                </div>
                {!isDeleted && (
                  <button
                    type="button"
                    onClick={() => onPracticeChapter(ch.ncert_canonical_id || ch.title)}
                    className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-canvas)]"
                  >
                    <Play className="h-3 w-3" />
                    Practice
                  </button>
                )}
              </div>
            </SurfaceCard>
          );
        })}
      </div>

      {taxTarget && (
        <TaxonomyTagModal
          open={true}
          onClose={() => setTaxTarget(null)}
          entityType="syllabus_chapter"
          entityId={taxTarget.id}
          entityLabel={taxTarget.title}
          defaultOrg={{
            board: boardCode,
            grade,
            subject: subjectCode,
          }}
          onSaved={() => void loadTaxonomies()}
        />
      )}
    </div>
  );
};
