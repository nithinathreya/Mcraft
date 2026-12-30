import React, { useCallback, useEffect, useRef, useState } from "react";
import { useEditor, EditorContent } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import { SpellCheck2, ListPlus, BookOpen, Plus, Save, Trash2, ChevronDown, Check, Tag, QrCode } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { SaveStatusBadge, type SaveStatus } from "@/components/common/SaveStatusBadge";
import { ConfirmDeleteModal } from "@/components/common/ConfirmDeleteModal";
import { TaxonomyTagModal } from "@/components/common/TaxonomyTagModal";
import { DialCodeBadge } from "@/components/common/DialCodeBadge";
import { tauriApi } from "@/lib/tauriApi";
import type {
  GlossaryEntryPayload,
  JsonDocument,
  StudyPlanPayload,
  WeeklyPacingBlock,
  WritingAnalysisReport,
} from "@/lib/types";

export const StudyPlanView: React.FC = () => {
  const [plans, setPlans] = useState<JsonDocument<StudyPlanPayload>[]>([]);
  const [activeId, setActiveId] = useState<string>("");
  const [planMenuOpen, setPlanMenuOpen] = useState(false);
  const [glossary, setGlossary] = useState<JsonDocument<GlossaryEntryPayload>[]>([]);
  const [saveStatus, setSaveStatus] = useState<SaveStatus>("idle");
  const [lastSavedAt, setLastSavedAt] = useState<Date | null>(null);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [taxOpen, setTaxOpen] = useState(false);
  const [activeDial, setActiveDial] = useState<import("@/lib/types").DialCodePayload | null>(null);

  const [newTerm, setNewTerm] = useState("");
  const [newTrans, setNewTrans] = useState("");
  const [report, setReport] = useState<WritingAnalysisReport>({
    diagnostics: [],
    flesch_reading_ease: 0,
    flesch_kincaid_grade: 0,
    style_score: 100,
    passive_voice_count: 0,
    sticky_sentence_count: 0,
    word_count: 0,
    sentence_count: 0,
  });
  const [checking, setChecking] = useState(false);
  const saveTimerRef = useRef<number | null>(null);

  const activeDoc = plans.find((p) => p.id === activeId);

  const editor = useEditor({
    extensions: [StarterKit],
    content: "<p></p>",
    onUpdate: ({ editor: ed }) => {
      if (!activeId) return;
      const plain = ed.getText();
      const contentJson = ed.getJSON();
      setPlans((prev) =>
        prev.map((p) =>
          p.id === activeId
            ? { ...p, payload: { ...p.payload, plain_text: plain, content_json: contentJson } }
            : p
        )
      );
      setSaveStatus("unsaved");
    },
  });

  const hydrate = useCallback(async () => {
    const [spList, glossList] = await Promise.all([
      tauriApi.listStudyPlans(),
      tauriApi.listGlossaryEntries(),
    ]);
    setGlossary(glossList);
    if (spList.length === 0) {
      const created = await tauriApi.upsertStudyPlan({
        title: "Class 10 Mathematics — Term 1 Study Plan",
        class_id: "",
        subject_code: "MATH",
        teacher_id: "tch_001",
        board_code: "CBSE",
        language_code: "en",
        status: "active",
        term_start: "2026-04-01",
        term_end: "2026-09-30",
        content_json: { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "Week 1: Introduce Quadratic Equations (NCERT Ch 4)." }] }] },
        plain_text: "Week 1: Introduce Quadratic Equations (NCERT Ch 4).",
        weekly_blocks: [
          {
            week_number: 1,
            title: "Quadratic Equations — Factorization",
            ncert_chapter_ids: ["10_math_4"],
            learning_outcomes: "Solve quadratic equations by factorization",
            classroom_activities: "Area problem exploration",
            homework: "Ex 4.2",
            assessment_checkpoint: "Quick Exit Ticket",
            completion_pct: 50,
          },
        ],
      });
      setPlans([created]);
      setActiveId(created.id);
    } else {
      setPlans(spList);
      setActiveId((prev) => (spList.some((p) => p.id === prev) ? prev : spList[0].id));
    }
  }, []);

  useEffect(() => {
    hydrate();
  }, [hydrate]);

  useEffect(() => {
    if (editor && activeDoc) {
      const currentText = editor.getText();
      if (currentText !== activeDoc.payload.plain_text) {
        editor.commands.setContent(
          (activeDoc.payload.content_json as Record<string, unknown>) || `<p>${activeDoc.payload.plain_text}</p>`
        );
      }
    }
  }, [activeId, editor]);

  const persistActivePlan = useCallback(async () => {
    if (!activeDoc) return;
    setSaveStatus("saving");
    try {
      const saved = await tauriApi.upsertStudyPlan(activeDoc.payload, activeDoc.id);
      setPlans((prev) => prev.map((p) => (p.id === saved.id ? saved : p)));
      setSaveStatus("saved");
      setLastSavedAt(new Date());
    } catch {
      setSaveStatus("error");
    }
  }, [activeDoc]);

  // 600ms debounced auto-save when unsaved
  useEffect(() => {
    if (saveStatus !== "unsaved") return;
    if (saveTimerRef.current) window.clearTimeout(saveTimerRef.current);
    saveTimerRef.current = window.setTimeout(() => {
      persistActivePlan();
    }, 600);
    return () => {
      if (saveTimerRef.current) window.clearTimeout(saveTimerRef.current);
    };
  }, [saveStatus, persistActivePlan]);

  // Cmd/Ctrl + S immediate save
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        persistActivePlan();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [persistActivePlan]);

  // Grammar & Readability analysis
  useEffect(() => {
    const txt = activeDoc?.payload.plain_text ?? "";
    const timer = setTimeout(async () => {
      if (!txt.trim()) return;
      setChecking(true);
      try {
        const res = await tauriApi.analyzeWriting(txt, activeDoc?.payload.language_code ?? "en");
        setReport(res);
      } finally {
        setChecking(false);
      }
    }, 300);
    return () => clearTimeout(timer);
  }, [activeDoc?.payload.plain_text, activeDoc?.payload.language_code]);

  const handleCreatePlan = async () => {
    const created = await tauriApi.upsertStudyPlan({
      title: `New Study Plan ${plans.length + 1}`,
      class_id: "",
      subject_code: "SCI",
      teacher_id: "tch_001",
      board_code: "CBSE",
      language_code: "en",
      status: "draft",
      term_start: "2026-04-01",
      term_end: "2026-09-30",
      content_json: { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "Start writing your study plan…" }] }] },
      plain_text: "Start writing your study plan…",
      weekly_blocks: [],
    });
    setPlans((prev) => [created, ...prev]);
    setActiveId(created.id);
  };

  const handleDeletePlan = async () => {
    if (!activeDoc) return;
    await tauriApi.deleteRecord("study_plans", activeDoc.id);
    const rem = plans.filter((p) => p.id !== activeDoc.id);
    setPlans(rem);
    setActiveId(rem[0]?.id ?? "");
    setDeleteConfirmOpen(false);
  };

  const updateActivePayload = (patch: Partial<StudyPlanPayload>) => {
    if (!activeDoc) return;
    setPlans((prev) =>
      prev.map((p) => (p.id === activeDoc.id ? { ...p, payload: { ...p.payload, ...patch } } : p))
    );
    setSaveStatus("unsaved");
  };

  const handleAddGlossary = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newTerm.trim()) return;
    const saved = await tauriApi.upsertGlossaryEntry({
      grade_level: 10,
      subject_code: activeDoc?.payload.subject_code ?? "MATH",
      term: newTerm.trim(),
      definition: newTrans.trim() || "Indic translation",
      translations: { summary: newTrans.trim() },
    });
    setGlossary((prev) => [saved, ...prev]);
    setNewTerm("");
    setNewTrans("");
  };

  const handleDeleteGlossary = async (id: string) => {
    await tauriApi.deleteRecord("glossaries", id);
    setGlossary((prev) => prev.filter((g) => g.id !== id));
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-col gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 shadow-sm">
        {/* Row 1: Plan Selector + New + Delete + Save */}
        <div className="flex items-center justify-between gap-2">
          <div className="flex min-w-0 flex-1 items-center gap-1.5">
            <div className="relative min-w-[160px] max-w-[340px] flex-1">
              <button
                type="button"
                aria-label="Select Study Plan"
                aria-haspopup="listbox"
                aria-expanded={planMenuOpen}
                onClick={() => setPlanMenuOpen((o) => !o)}
                className="flex h-8 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-semibold text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
              >
                <span className="truncate">
                  {plans.find((p) => p.id === activeId)?.payload.title ?? "Select Study Plan"}
                </span>
                <ChevronDown
                  className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                    planMenuOpen ? "rotate-180" : ""
                  }`}
                />
              </button>

              {planMenuOpen && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setPlanMenuOpen(false)} />
                  <div
                    role="listbox"
                    className="absolute start-0 z-30 mt-1.5 max-h-72 w-full overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg sm:min-w-[240px]"
                  >
                    {plans.map((p) => {
                      const isSelected = p.id === activeId;
                      return (
                        <button
                          key={p.id}
                          type="button"
                          role="option"
                          aria-selected={isSelected}
                          onClick={() => {
                            setActiveId(p.id);
                            setPlanMenuOpen(false);
                          }}
                          className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-2 text-start text-xs transition ${
                            isSelected
                              ? "bg-[var(--bg-active)] font-semibold text-[var(--accent-primary)]"
                              : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                          }`}
                        >
                          <span className="truncate">{p.payload.title}</span>
                          {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                        </button>
                      );
                    })}
                    {plans.length === 0 && (
                      <div className="px-2.5 py-2 text-xs text-[var(--text-muted)]">No study plans yet</div>
                    )}
                  </div>
                </>
              )}
            </div>
            <button
              type="button"
              onClick={handleCreatePlan}
              title="New Plan"
              className="inline-flex h-8 shrink-0 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
            >
              <Plus className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">New Plan</span>
            </button>
            {activeDoc && (
              <button
                type="button"
                onClick={() => setDeleteConfirmOpen(true)}
                title="Delete Plan"
                className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[var(--radius-sm)] border border-transparent text-[var(--status-danger)] hover:border-[var(--status-danger)]/20 hover:bg-[var(--status-danger-bg)]"
              >
                <Trash2 className="h-3.5 w-3.5" />
              </button>
            )}
          </div>

          <button
            type="button"
            onClick={persistActivePlan}
            className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
          >
            <Save className="h-3.5 w-3.5" />
            <span>Save</span>
            <span className="hidden opacity-80 sm:inline">(⌘S)</span>
          </button>
        </div>

        {/* Row 2: Compact status & readability metrics */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-1.5 text-[11px]">
          <SaveStatusBadge status={saveStatus} lastSavedAt={lastSavedAt} onRetry={persistActivePlan} />

          <div className="flex flex-wrap items-center gap-1.5">
            {activeDoc && (
              <>
                <button
                  type="button"
                  onClick={() => setTaxOpen(true)}
                  className="inline-flex items-center gap-1 rounded-full border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-0.5 font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
                >
                  <Tag className="h-3 w-3" /> Tag Boards
                </button>
                {activeDial ? (
                  <DialCodeBadge code={activeDial.code} label={activeDoc.payload.title} scanCount={activeDial.scan_count} />
                ) : (
                  <button
                    type="button"
                    onClick={async () => {
                      const doc = await tauriApi.generateDialCode({
                        target_entity_type: "study_plan",
                        target_entity_id: activeDoc.id,
                        label: activeDoc.payload.title,
                        board_code: activeDoc.payload.board_code || "CBSE",
                        subject_code: activeDoc.payload.subject_code || "GEN",
                      });
                      setActiveDial(doc.payload);
                    }}
                    className="inline-flex items-center gap-1 rounded-full border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-0.5 font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
                  >
                    <QrCode className="h-3 w-3" /> DIAL QR
                  </button>
                )}
              </>
            )}
            <span className="rounded-full bg-[var(--bg-active)] px-2.5 py-0.5 font-medium text-[var(--accent-primary)]">
              Grade {report.flesch_kincaid_grade.toFixed(1)}
            </span>
            <span className="rounded-full bg-[var(--status-success-bg)] px-2.5 py-0.5 font-medium text-[var(--status-success)]">
              Style {Math.round(report.style_score)}/100
            </span>
            <span className="inline-flex items-center gap-1 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-0.5 font-medium text-[var(--text-secondary)]">
              <SpellCheck2 className="h-3 w-3" />
              {checking ? "Checking…" : `${report.diagnostics.length} Notes`}
            </span>
          </div>
        </div>
      </div>

      {activeDoc && (
        <div className="grid grid-cols-1 gap-6 lg:grid-cols-12">
          <div className="space-y-5 lg:col-span-8">
            <SurfaceCard className="p-5">
              <div className="mb-3 flex items-center gap-3 border-b border-[var(--border-subtle)] pb-2">
                <input
                  value={activeDoc.payload.title}
                  onChange={(e) => updateActivePayload({ title: e.target.value })}
                  className="flex-1 bg-transparent text-lg font-semibold focus:outline-none"
                />
                <select
                  value={activeDoc.payload.status}
                  onChange={(e) => updateActivePayload({ status: e.target.value })}
                  className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1 text-xs capitalize"
                >
                  <option value="draft">Draft</option>
                  <option value="active">Active</option>
                  <option value="completed">Completed</option>
                </select>
              </div>
              {editor && (
                <div className="mb-3 flex flex-wrap gap-1.5 border-b border-[var(--border-subtle)] pb-2 text-xs">
                  <button
                    onClick={() => editor.chain().focus().toggleBold().run()}
                    className={`rounded px-2 py-1 font-semibold ${
                      editor.isActive("bold") ? "bg-[var(--bg-active)] text-[var(--accent-primary)]" : "hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    Bold
                  </button>
                  <button
                    onClick={() => editor.chain().focus().toggleItalic().run()}
                    className={`rounded px-2 py-1 italic ${
                      editor.isActive("italic") ? "bg-[var(--bg-active)] text-[var(--accent-primary)]" : "hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    Italic
                  </button>
                  <button
                    onClick={() => editor.chain().focus().toggleHeading({ level: 2 }).run()}
                    className={`rounded px-2 py-1 font-semibold ${
                      editor.isActive("heading", { level: 2 })
                        ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                        : "hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    H2
                  </button>
                  <button
                    onClick={() => editor.chain().focus().toggleBulletList().run()}
                    className={`rounded px-2 py-1 ${
                      editor.isActive("bulletList")
                        ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                        : "hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    • List
                  </button>
                </div>
              )}
              <div className="min-h-[200px] rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-4 text-sm leading-relaxed">
                <EditorContent editor={editor} className="prose max-w-none focus:outline-none" />
              </div>
            </SurfaceCard>

            <SurfaceCard className="space-y-3 p-5">
              <div className="flex items-center justify-between">
                <h2 className="text-sm font-semibold">Weekly Pacing Blocks</h2>
                <button
                  onClick={() => {
                    const nextWeek: WeeklyPacingBlock = {
                      week_number: activeDoc.payload.weekly_blocks.length + 1,
                      title: "New Week Topic",
                      ncert_chapter_ids: [],
                      learning_outcomes: "",
                      classroom_activities: "",
                      homework: "",
                      assessment_checkpoint: "",
                      completion_pct: 0,
                    };
                    updateActivePayload({
                      weekly_blocks: [...activeDoc.payload.weekly_blocks, nextWeek],
                    });
                  }}
                  className="inline-flex items-center gap-1 rounded-[var(--radius-md)] border border-[var(--border-default)] px-2.5 py-1 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  <Plus className="h-3.5 w-3.5" /> Add Week
                </button>
              </div>
              {activeDoc.payload.weekly_blocks.map((wk, idx) => (
                <div
                  key={idx}
                  className="flex flex-wrap items-center gap-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs"
                >
                  <span className="font-mono font-semibold text-[var(--accent-primary)]">
                    W{wk.week_number}
                  </span>
                  <input
                    value={wk.title}
                    onChange={(e) => {
                      const updated = activeDoc.payload.weekly_blocks.map((b, i) =>
                        i === idx ? { ...b, title: e.target.value } : b
                      );
                      updateActivePayload({ weekly_blocks: updated });
                    }}
                    className="flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                  />
                  <input
                    type="number"
                    min={0}
                    max={100}
                    value={wk.completion_pct}
                    onChange={(e) => {
                      const updated = activeDoc.payload.weekly_blocks.map((b, i) =>
                        i === idx ? { ...b, completion_pct: Number(e.target.value) } : b
                      );
                      updateActivePayload({ weekly_blocks: updated });
                    }}
                    className="w-16 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1 text-xs"
                  />
                  <span>%</span>
                  <button
                    onClick={() => {
                      const updated = activeDoc.payload.weekly_blocks.filter((_, i) => i !== idx);
                      updateActivePayload({ weekly_blocks: updated });
                    }}
                    className="text-[var(--status-danger)]"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              ))}
            </SurfaceCard>
          </div>

          <SurfaceCard className="space-y-4 p-5 lg:col-span-4">
            <div className="flex items-center gap-2 text-sm font-semibold">
              <ListPlus className="h-4 w-4 text-[var(--accent-primary)]" />
              Writing Quality &amp; Grammar
            </div>

            <div className="grid grid-cols-3 gap-2 rounded-[var(--radius-md)] bg-[var(--bg-canvas)] p-2.5 text-center text-xs">
              <div>
                <div className="text-[var(--text-muted)]">Words</div>
                <div className="font-semibold tabular-nums">{report.word_count}</div>
              </div>
              <div>
                <div className="text-[var(--text-muted)]">Ease</div>
                <div className="font-semibold tabular-nums">{report.flesch_reading_ease.toFixed(0)}</div>
              </div>
              <div>
                <div className="text-[var(--text-muted)]">Passive</div>
                <div className="font-semibold tabular-nums">{report.passive_voice_count}</div>
              </div>
            </div>

            {report.diagnostics.length === 0 ? (
              <div className="rounded-[var(--radius-md)] bg-[var(--status-success-bg)] p-3 text-xs text-[var(--status-success)]">
                Clean! No spelling, grammar, or passive-voice issues found.
              </div>
            ) : (
              <div className="max-h-56 space-y-2 overflow-y-auto">
                {report.diagnostics.map((d, idx) => (
                  <div
                    key={idx}
                    className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-semibold text-[var(--status-warning)]">{d.rule_id}</span>
                      {d.engine && (
                        <span className="rounded bg-[var(--bg-hover)] px-1.5 py-0.5 text-[10px] text-[var(--text-muted)]">
                          {d.engine}
                        </span>
                      )}
                    </div>
                    <div className="mt-1 text-[var(--text-secondary)]">{d.message}</div>
                  </div>
                ))}
              </div>
            )}

            <div className="border-t border-[var(--border-subtle)] pt-4">
              <div className="mb-2 flex items-center gap-2 text-xs font-semibold text-[var(--text-muted)]">
                <BookOpen className="h-3.5 w-3.5" /> 22-Language Indic Glossary ({glossary.length})
              </div>
              <form onSubmit={handleAddGlossary} className="mb-3 space-y-1.5">
                <input
                  value={newTerm}
                  onChange={(e) => setNewTerm(e.target.value)}
                  placeholder="Add term (e.g. Parabola)"
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs"
                />
                <div className="flex gap-1.5">
                  <input
                    value={newTrans}
                    onChange={(e) => setNewTrans(e.target.value)}
                    placeholder="Indic translations…"
                    className="flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs"
                  />
                  <button
                    type="submit"
                    className="rounded bg-[var(--accent-primary)] px-2.5 py-1 text-xs font-medium text-white"
                  >
                    Add
                  </button>
                </div>
              </form>
              <div className="space-y-2 text-xs">
                {glossary.map((g) => (
                  <div
                    key={g.id}
                    className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5"
                  >
                    <div className="flex items-center justify-between font-semibold text-[var(--accent-primary)]">
                      <span>{g.payload.term}</span>
                      <button
                        onClick={() => handleDeleteGlossary(g.id)}
                        className="text-[var(--status-danger)]"
                      >
                        <Trash2 className="h-3 w-3" />
                      </button>
                    </div>
                    <div className="mt-1 text-[var(--text-secondary)]">{g.payload.definition}</div>
                  </div>
                ))}
              </div>
            </div>
          </SurfaceCard>
        </div>
      )}

      <ConfirmDeleteModal
        open={deleteConfirmOpen}
        title="Delete Study Plan"
        description={`Delete "${activeDoc?.payload.title}" permanently from SQLite?`}
        onCancel={() => setDeleteConfirmOpen(false)}
        onConfirm={handleDeletePlan}
      />
      {activeDoc && (
        <TaxonomyTagModal
          open={taxOpen}
          onClose={() => setTaxOpen(false)}
          entityType="study_plan"
          entityId={activeDoc.id}
          entityLabel={activeDoc.payload.title}
          defaultOrg={{
            board: activeDoc.payload.board_code || "CBSE",
            subject: activeDoc.payload.subject_code || "MATH",
          }}
        />
      )}
    </div>
  );
};
