import React, { useEffect, useState } from "react";
import {
  BarChart3,
  BookOpen,
  Camera,
  CheckCircle2,
  ImagePlus,
  Link2,
  ListTree,
  Paperclip,
  RotateCcw,
  ShieldCheck,
  CheckCheck,
  Tag,
  Target,
  X,
} from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";
import type {
  BacklinkHit,
  DailyWritingEntry,
  GoalMode,
  GoalUnit,
  NoteFolderRecord,
  NoteMetaPatch,
  NoteStatus,
  NoteWritingAnalysis,
  PreparedNoteRecord,
  ProofingIssue,
} from "@/lib/types";
import type { EditorThemePalette } from "./noteThemes";
import { NoteDictPanel } from "./NoteDictPanel";

export type InspectorTab = "goal" | "meta" | "outline" | "stats" | "proof" | "dict" | "attach";

interface NoteInspectorProps {
  theme: EditorThemePalette;
  note: PreparedNoteRecord;
  markdown: string;
  folders: NoteFolderRecord[];
  activeTab?: InspectorTab;
  onTabChange?: (tab: InspectorTab) => void;
  onIssueCountChange?: (count: number) => void;
  dictQuery?: string | null;
  onInsertAtCaret?: (text: string) => void;
  onInsertFootnote?: (headword: string, meaning: string, bookname: string) => void;
  onOpenPackManager?: () => void;
  onPatchMeta: (patch: NoteMetaPatch) => void;
  onReplaceMarkdown: (next: string) => void;
  onJumpToLine: (line: number) => void;
  onOpenNoteById: (id: string) => void;
  onCreateSnapshot: (label: string) => Promise<void>;
  onRestoreSnapshot: (snapId: string) => Promise<void>;
  onClose?: () => void;
  onNotice: (msg: string) => void;
}

export const NoteInspector: React.FC<NoteInspectorProps> = ({
  theme,
  note,
  markdown,
  folders,
  activeTab,
  onTabChange,
  onIssueCountChange,
  dictQuery,
  onInsertAtCaret,
  onInsertFootnote,
  onOpenPackManager,
  onPatchMeta,
  onReplaceMarkdown,
  onJumpToLine,
  onOpenNoteById,
  onCreateSnapshot,
  onRestoreSnapshot,
  onClose,
  onNotice,
}) => {
  const [internalTab, setInternalTab] = useState<InspectorTab>("goal");
  const tab = activeTab ?? internalTab;
  const setTab = (next: InspectorTab) => {
    if (onTabChange) onTabChange(next);
    else setInternalTab(next);
  };
  const [analysis, setAnalysis] = useState<NoteWritingAnalysis | null>(null);
  const [backlinks, setBacklinks] = useState<BacklinkHit[]>([]);
  const [history, setHistory] = useState<DailyWritingEntry[]>([]);
  const [ignoredIds, setIgnoredIds] = useState<string[]>([]);
  const [tagInput, setTagInput] = useState("");
  const [snapLabel, setSnapLabel] = useState("");
  const [imgCaption, setImgCaption] = useState("");
  const [imgUrl, setImgUrl] = useState("");
  const [proofingBusy, setProofingBusy] = useState(false);

  const goal = note.payload.goal ?? {
    enabled: false,
    target: 500,
    unit: "words" as GoalUnit,
    mode: "at_least" as GoalMode,
    deadline: "",
  };

  // Debounced live analysis with Harper (`harper-core`) + `Rust_Grammar` always enabled
  const runAnalysis = async (forceNotice = false) => {
    setProofingBusy(true);
    try {
      const res = await tauriApi.analyzeNoteWriting(
        markdown,
        note.payload.language_code || "en",
        true
      );
      setAnalysis(res);
      if (forceNotice) {
        const count = res.issues.filter((i) => !ignoredIds.includes(i.id)).length;
        onNotice(
          count === 0
            ? "Harper Grammar: no issues found."
            : `Harper Grammar found ${count} suggestion${count === 1 ? "" : "s"}.`
        );
      }
    } catch {
      // ignore outside tauri
    } finally {
      setProofingBusy(false);
    }
  };

  useEffect(() => {
    let cancelled = false;
    const t = window.setTimeout(async () => {
      try {
        const res = await tauriApi.analyzeNoteWriting(
          markdown,
          note.payload.language_code || "en",
          true
        );
        if (!cancelled) setAnalysis(res);
      } catch {
        // ignore outside tauri
      }
    }, 450);
    return () => {
      cancelled = true;
      window.clearTimeout(t);
    };
  }, [markdown, note.payload.language_code]);

  useEffect(() => {
    if (tab === "outline") {
      tauriApi.listNoteBacklinks(note.id).then(setBacklinks).catch(() => {});
    } else if (tab === "stats") {
      tauriApi.listNoteWritingHistory(7).then(setHistory).catch(() => {});
    }
  }, [tab, note.id]);

  const currentMetric = (() => {
    const wc = analysis?.stats.words ?? note.payload.word_count ?? 0;
    if (goal.unit === "characters") return analysis?.stats.chars_with_spaces ?? markdown.length;
    if (goal.unit === "pages") return Math.max(0.1, Number((wc / 250).toFixed(1)));
    return wc;
  })();

  const goalPct =
    goal.target > 0 ? Math.min(100, Math.round((currentMetric / goal.target) * 100)) : 0;

  const dailyPaceText = (() => {
    if (!goal.deadline) return null;
    const targetDate = new Date(`${goal.deadline}T23:59:59`);
    if (Number.isNaN(targetDate.getTime())) return null;
    const daysLeft = Math.max(1, Math.ceil((targetDate.getTime() - Date.now()) / 86_400_000));
    const remaining = Math.max(0, Math.ceil(goal.target - currentMetric));
    if (remaining === 0) return `Goal reached! (${daysLeft}d left)`;
    return `~${Math.ceil(remaining / daysLeft)} ${goal.unit}/day (${daysLeft} days left)`;
  })();

  const handleFixIssue = async (issue: ProofingIssue) => {
    setProofingBusy(true);
    try {
      const fixed = await tauriApi.applyNoteProofingFix(markdown, issue);
      onReplaceMarkdown(fixed);
      setIgnoredIds((p) => [...p, issue.id]);
    } finally {
      setProofingBusy(false);
    }
  };

  const handleTransform = async (kind: "proofread" | "tighten" | "summarize") => {
    setProofingBusy(true);
    try {
      const out = await tauriApi.applyNoteWritingTransform(markdown, kind);
      onReplaceMarkdown(out);
      onNotice(
        kind === "proofread"
          ? "Applied offline proofread fixes."
          : kind === "tighten"
          ? "Tightened wordy phrases."
          : "Appended Key Takeaways summary."
      );
    } finally {
      setProofingBusy(false);
    }
  };

  const primaryTabs: { id: "outline" | "proof_dict" | "info_goal" | "history"; label: string; icon: React.ReactNode; activeWhen: InspectorTab[] }[] = [
    { id: "outline", label: "Outline", icon: <ListTree className="h-3.5 w-3.5" />, activeWhen: ["outline"] },
    { id: "proof_dict", label: "Proof & Dict", icon: <ShieldCheck className="h-3.5 w-3.5" />, activeWhen: ["proof", "dict"] },
    { id: "info_goal", label: "Info & Goal", icon: <Target className="h-3.5 w-3.5" />, activeWhen: ["goal", "meta", "stats"] },
    { id: "history", label: "History", icon: <Paperclip className="h-3.5 w-3.5" />, activeWhen: ["attach"] },
  ];

  const defaultSubTab = (groupId: "outline" | "proof_dict" | "info_goal" | "history"): InspectorTab => {
    switch (groupId) {
      case "outline": return "outline";
      case "proof_dict": return "proof";
      case "info_goal": return "goal";
      case "history": return "attach";
    }
  };

  const visibleIssues = (analysis?.issues ?? []).filter((i) => !ignoredIds.includes(i.id));

  useEffect(() => {
    onIssueCountChange?.(visibleIssues.length);
  }, [visibleIssues.length, onIssueCountChange]);

  return (
    <aside
      style={{
        backgroundColor: theme.sidebarBg,
        borderColor: theme.border,
        color: theme.text,
      }}
      className="flex h-full min-h-0 w-80 flex-col border-l text-xs shadow-xl"
    >
      {/* 4 Labeled Primary Tabs + Close Drawer Button */}
      <div
        style={{ borderColor: theme.border }}
        className="flex items-stretch border-b text-[10px]"
      >
        <div className="grid flex-1 grid-cols-4">
        {primaryTabs.map((t) => {
          const active = t.activeWhen.includes(tab);
          return (
            <button
              key={t.id}
              type="button"
              onClick={() => setTab(defaultSubTab(t.id))}
              style={{
                borderColor: active ? theme.accent : "transparent",
                color: active ? theme.accent : theme.muted,
                backgroundColor: active ? theme.paneBg : "transparent",
              }}
              className="relative flex flex-col items-center gap-0.5 border-b-2 py-2 font-medium transition"
              title={t.label}
            >
              {t.icon}
              <span className="truncate">{t.label}</span>
              {t.id === "proof_dict" && visibleIssues.length > 0 && (
                <span
                  style={{ backgroundColor: theme.accent }}
                  className="absolute right-1.5 top-1 rounded-full px-1 text-[8px] font-bold leading-tight text-white"
                >
                  {visibleIssues.length > 9 ? "9+" : visibleIssues.length}
                </span>
              )}
            </button>
          );
        })}
        </div>
        {onClose && (
          <button
            type="button"
            onClick={onClose}
            style={{ borderColor: theme.border, color: theme.muted }}
            className="flex items-center justify-center border-l px-2 hover:bg-black/5 hover:text-[var(--text-primary)]"
            title="Close Inspector"
            aria-label="Close Inspector"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        )}
      </div>

      {/* Contextual Sub-Switches inside consolidated tabs */}
      {(tab === "proof" || tab === "dict") && (
        <div style={{ borderColor: theme.border, backgroundColor: theme.paneBg }} className="flex gap-1 border-b p-1.5 text-[11px]">
          <button
            type="button"
            onClick={() => setTab("proof")}
            style={{
              backgroundColor: tab === "proof" ? theme.accentSoft : "transparent",
              color: tab === "proof" ? theme.accent : theme.muted,
            }}
            className="flex flex-1 items-center justify-center gap-1 rounded px-2 py-1 font-medium"
          >
            <ShieldCheck className="h-3 w-3" /> Harper ({visibleIssues.length})
          </button>
          <button
            type="button"
            onClick={() => setTab("dict")}
            style={{
              backgroundColor: tab === "dict" ? theme.accentSoft : "transparent",
              color: tab === "dict" ? theme.accent : theme.muted,
            }}
            className="flex flex-1 items-center justify-center gap-1 rounded px-2 py-1 font-medium"
          >
            <BookOpen className="h-3 w-3" /> Dictionary
          </button>
        </div>
      )}
      {(tab === "goal" || tab === "meta" || tab === "stats") && (
        <div style={{ borderColor: theme.border, backgroundColor: theme.paneBg }} className="grid grid-cols-3 gap-1 border-b p-1.5 text-[11px]">
          {(
            [
              ["goal", "Goal", <Target key="g" className="h-3 w-3" />],
              ["meta", "Meta", <Tag key="m" className="h-3 w-3" />],
              ["stats", "Stats", <BarChart3 key="s" className="h-3 w-3" />],
            ] as const
          ).map(([id, lbl, ic]) => (
            <button
              key={id}
              type="button"
              onClick={() => setTab(id)}
              style={{
                backgroundColor: tab === id ? theme.accentSoft : "transparent",
                color: tab === id ? theme.accent : theme.muted,
              }}
              className="flex items-center justify-center gap-1 rounded px-2 py-1 font-medium"
            >
              {ic} {lbl}
            </button>
          ))}
        </div>
      )}

      <div className="flex-1 overflow-y-auto p-3 space-y-3">
        {/* 1. GOAL TAB */}
        {tab === "goal" && (
          <div className="space-y-3">
            <label className="flex items-center justify-between font-medium">
              <span>Enable Note Writing Goal</span>
              <input
                type="checkbox"
                checked={goal.enabled}
                onChange={(e) =>
                  onPatchMeta({ goal: { ...goal, enabled: e.target.checked } })
                }
              />
            </label>
            <div className="grid grid-cols-2 gap-2">
              <label className="space-y-1">
                <span className="text-[10px] opacity-70">Target</span>
                <input
                  type="number"
                  min={1}
                  value={goal.target}
                  onChange={(e) =>
                    onPatchMeta({
                      goal: { ...goal, target: Math.max(1, Number(e.target.value) || 1) },
                    })
                  }
                  style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                  className="w-full rounded border px-2 py-1"
                />
              </label>
              <label className="space-y-1">
                <span className="text-[10px] opacity-70">Unit</span>
                <select
                  value={goal.unit}
                  onChange={(e) =>
                    onPatchMeta({ goal: { ...goal, unit: e.target.value as GoalUnit } })
                  }
                  style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                  className="w-full rounded border px-2 py-1"
                >
                  <option value="words">Words</option>
                  <option value="characters">Characters</option>
                  <option value="pages">Pages</option>
                </select>
              </label>
            </div>
            <div className="grid grid-cols-2 gap-2">
              <label className="space-y-1">
                <span className="text-[10px] opacity-70">Mode</span>
                <select
                  value={goal.mode}
                  onChange={(e) =>
                    onPatchMeta({ goal: { ...goal, mode: e.target.value as GoalMode } })
                  }
                  style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                  className="w-full rounded border px-2 py-1"
                >
                  <option value="at_least">At least</option>
                  <option value="about">About</option>
                  <option value="at_most">At most</option>
                </select>
              </label>
              <label className="space-y-1">
                <span className="text-[10px] opacity-70">Deadline</span>
                <input
                  type="date"
                  value={goal.deadline}
                  onChange={(e) =>
                    onPatchMeta({ goal: { ...goal, deadline: e.target.value } })
                  }
                  style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                  className="w-full rounded border px-1.5 py-1 text-[11px]"
                />
              </label>
            </div>
            <div
              style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
              className="rounded border p-3 space-y-2"
            >
              <div className="flex items-center justify-between text-[11px]">
                <span className="font-semibold">
                  {currentMetric} / {goal.target} {goal.unit}
                </span>
                <span className="font-mono font-bold" style={{ color: goalPct >= 100 ? "#10B981" : theme.accent }}>
                  {goalPct}%
                </span>
              </div>
              <div className="h-2 w-full overflow-hidden rounded-full bg-black/10">
                <div
                  className="h-full rounded-full transition-all"
                  style={{
                    width: `${goalPct}%`,
                    backgroundColor: goalPct >= 100 ? "#10B981" : theme.accent,
                  }}
                />
              </div>
              {dailyPaceText && (
                <p className="text-[11px] opacity-75">{dailyPaceText}</p>
              )}
            </div>
          </div>
        )}

        {/* 2. META TAB */}
        {tab === "meta" && (
          <div className="space-y-3">
            <label className="block space-y-1">
              <span className="text-[10px] font-semibold uppercase opacity-65">Title</span>
              <input
                value={note.payload.title}
                onChange={(e) => onPatchMeta({ title: e.target.value })}
                style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                className="w-full rounded border px-2 py-1.5 font-medium"
              />
            </label>
            <label className="block space-y-1">
              <span className="text-[10px] font-semibold uppercase opacity-65">Folder</span>
              <select
                value={note.payload.folder_id || ""}
                onChange={(e) => onPatchMeta({ folder_id: e.target.value || null })}
                style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                className="w-full rounded border px-2 py-1.5"
              >
                <option value="">Unfiled (Root)</option>
                {folders.map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.payload.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="block space-y-1">
              <span className="text-[10px] font-semibold uppercase opacity-65">Status</span>
              <select
                value={note.payload.status ?? "draft"}
                onChange={(e) => onPatchMeta({ status: e.target.value as NoteStatus })}
                style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                className="w-full rounded border px-2 py-1.5"
              >
                <option value="draft">Draft</option>
                <option value="revised">Revised</option>
                <option value="final">Final</option>
                <option value="reference">Reference</option>
              </select>
            </label>
            <label className="flex items-center gap-2">
              <input
                type="checkbox"
                checked={Boolean(note.payload.is_material)}
                onChange={(e) => onPatchMeta({ is_material: e.target.checked })}
              />
              <span>Material / Reference Sheet (exclude from folder export)</span>
            </label>

            {/* Tags */}
            <div className="space-y-1.5">
              <span className="text-[10px] font-semibold uppercase opacity-65">Tags / Keywords</span>
              <div className="flex flex-wrap gap-1">
                {(note.payload.tags || []).map((t) => (
                  <span
                    key={t}
                    style={{ backgroundColor: theme.accentSoft, color: theme.accent }}
                    className="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-medium"
                  >
                    {t}
                    <button
                      type="button"
                      onClick={() =>
                        onPatchMeta({ tags: (note.payload.tags || []).filter((x) => x !== t) })
                      }
                    >
                      <X className="h-2.5 w-2.5" />
                    </button>
                  </span>
                ))}
              </div>
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  const v = tagInput.trim();
                  if (v && !(note.payload.tags || []).includes(v)) {
                    onPatchMeta({ tags: [...(note.payload.tags || []), v] });
                  }
                  setTagInput("");
                }}
                className="flex gap-1"
              >
                <input
                  value={tagInput}
                  onChange={(e) => setTagInput(e.target.value)}
                  placeholder="Add keyword…"
                  style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                  className="min-w-0 flex-1 rounded border px-2 py-1 text-[11px]"
                />
                <button
                  type="submit"
                  style={{ backgroundColor: theme.accent }}
                  className="rounded px-2 py-1 text-[10px] font-medium text-white"
                >
                  Add
                </button>
              </form>
            </div>

            {/* Sidecar notes */}
            <label className="block space-y-1">
              <span className="text-[10px] font-semibold uppercase opacity-65">
                Sidecar Notes (Excluded from Export)
              </span>
              <textarea
                rows={4}
                value={note.payload.sidecar_notes || ""}
                onChange={(e) => onPatchMeta({ sidecar_notes: e.target.value })}
                placeholder="Teaching cues, exam pointers, citations…"
                style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                className="w-full rounded border p-2 text-[11px] outline-none"
              />
            </label>
          </div>
        )}

        {/* 3. OUTLINE, BACKLINKS & SNAPSHOTS */}
        {tab === "outline" && (
          <div className="space-y-4">
            <div className="space-y-1">
              <p className="text-[10px] font-semibold uppercase opacity-65">Document Outline</p>
              {(analysis?.outline ?? []).length === 0 ? (
                <p className="text-[11px] opacity-60">Add `#` headings to generate outline.</p>
              ) : (
                analysis?.outline.map((h, i) => (
                  <button
                    key={`${h.line}_${i}`}
                    type="button"
                    onClick={() => onJumpToLine(h.line)}
                    style={{ paddingLeft: `${(h.level - 1) * 10}px` }}
                    className="block w-full truncate rounded px-1.5 py-1 text-left text-[11px] hover:bg-black/5"
                  >
                    <span className="mr-1 font-mono text-[9px] opacity-50">H{h.level}</span>
                    {h.title}
                  </button>
                ))
              )}
            </div>

            <div className="space-y-1 border-t pt-3" style={{ borderColor: theme.border }}>
              <p className="flex items-center gap-1 text-[10px] font-semibold uppercase opacity-65">
                <Link2 className="h-3 w-3" /> Incoming Backlinks ({backlinks.length})
              </p>
              {backlinks.length === 0 ? (
                <p className="text-[11px] opacity-60">
                  Link from another note with <code>[[{note.payload.title}]]</code>.
                </p>
              ) : (
                backlinks.map((b) => (
                  <button
                    key={b.note_id}
                    type="button"
                    onClick={() => onOpenNoteById(b.note_id)}
                    style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                    className="block w-full rounded border p-2 text-left text-[11px] hover:opacity-85"
                  >
                    <p className="font-semibold">{b.title}</p>
                    <p className="truncate text-[10px] opacity-65">{b.snippet}</p>
                  </button>
                ))
              )}
            </div>

            <div className="space-y-1.5 border-t pt-3" style={{ borderColor: theme.border }}>
              <p className="flex items-center gap-1 text-[10px] font-semibold uppercase opacity-65">
                <Camera className="h-3 w-3" /> Revision Snapshots
              </p>
              <form
                onSubmit={async (e) => {
                  e.preventDefault();
                  await onCreateSnapshot(snapLabel.trim() || "Saved draft");
                  setSnapLabel("");
                }}
                className="flex gap-1"
              >
                <input
                  value={snapLabel}
                  onChange={(e) => setSnapLabel(e.target.value)}
                  placeholder="Snapshot label…"
                  style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                  className="min-w-0 flex-1 rounded border px-2 py-1 text-[11px]"
                />
                <button
                  type="submit"
                  style={{ backgroundColor: theme.accent }}
                  className="rounded px-2 py-1 text-[10px] font-medium text-white"
                >
                  Save
                </button>
              </form>
              {(note.payload.snapshots || []).map((s) => (
                <div
                  key={s.id}
                  style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                  className="flex items-center justify-between rounded border px-2 py-1.5 text-[11px]"
                >
                  <div className="min-w-0">
                    <p className="truncate font-medium">{s.label}</p>
                    <p className="text-[10px] opacity-60">
                      {s.word_count}w • {s.created_at.slice(5, 16).replace("T", " ")}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => onRestoreSnapshot(s.id)}
                    className="inline-flex items-center gap-0.5 text-[10px] font-medium hover:underline"
                    style={{ color: theme.accent }}
                  >
                    <RotateCcw className="h-3 w-3" /> Restore
                  </button>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* 4. STATS & HISTORY */}
        {tab === "stats" && analysis && (
          <div className="space-y-3">
            <div className="grid grid-cols-2 gap-2">
              {[
                ["Words", analysis.stats.words],
                ["Characters", analysis.stats.chars_with_spaces],
                ["No Spaces", analysis.stats.chars_no_spaces],
                ["Sentences", analysis.stats.sentences],
                ["Paragraphs", analysis.stats.paragraphs],
                ["Est. Pages", analysis.stats.estimated_pages],
                ["Read Time", `${analysis.stats.reading_minutes}m`],
              ].map(([k, v]) => (
                <div
                  key={String(k)}
                  style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                  className="rounded border p-2"
                >
                  <p className="text-[10px] opacity-65">{k}</p>
                  <p className="text-sm font-bold">{v}</p>
                </div>
              ))}
            </div>

            <div className="space-y-1">
              <p className="text-[10px] font-semibold uppercase opacity-65">Frequent Words</p>
              <div className="flex flex-wrap gap-1">
                {analysis.stats.frequent_words.map((fw) => (
                  <span
                    key={fw.word}
                    style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                    className="rounded border px-2 py-0.5 text-[10px]"
                  >
                    {fw.word} <span className="opacity-60">({fw.count})</span>
                  </span>
                ))}
              </div>
            </div>

            <div className="space-y-1 border-t pt-3" style={{ borderColor: theme.border }}>
              <p className="text-[10px] font-semibold uppercase opacity-65">Last 7 Days</p>
              {history.length === 0 ? (
                <p className="text-[11px] opacity-60">Save notes to log daily writing progress.</p>
              ) : (
                history.map((h) => (
                  <div key={h.date} className="flex items-center justify-between text-[11px]">
                    <span className="font-mono opacity-75">{h.date}</span>
                    <span className="font-semibold">+{h.words_written}w</span>
                  </div>
                ))
              )}
            </div>
          </div>
        )}

        {/* 5. PROOF TAB (Harper Offline Grammar + Rust_Grammar) */}
        {tab === "proof" && (
          <div className="space-y-3">
            <div className="flex items-center justify-between text-[10px]">
              <span className="inline-flex items-center gap-1 font-semibold opacity-80">
                <ShieldCheck className="h-3.5 w-3.5" style={{ color: theme.accent }} />
                Harper Grammar (Offline)
              </span>
              <button
                type="button"
                disabled={proofingBusy}
                onClick={() => runAnalysis(true)}
                className="font-medium hover:underline disabled:opacity-50"
                style={{ color: theme.accent }}
              >
                {proofingBusy ? "Checking…" : "Re-check"}
              </button>
            </div>
            <div className="flex flex-wrap gap-1.5">
              <button
                type="button"
                disabled={proofingBusy}
                onClick={() => handleTransform("proofread")}
                style={{ backgroundColor: theme.accent }}
                className="inline-flex items-center gap-1 rounded px-2.5 py-1 text-[10px] font-medium text-white"
              >
                <CheckCheck className="h-3 w-3" /> Fix All
              </button>
              <button
                type="button"
                disabled={proofingBusy}
                onClick={() => handleTransform("tighten")}
                style={{ borderColor: theme.border }}
                className="rounded border px-2 py-1 text-[10px]"
              >
                Tighten
              </button>
              <button
                type="button"
                disabled={proofingBusy}
                onClick={() => handleTransform("summarize")}
                style={{ borderColor: theme.border }}
                className="rounded border px-2 py-1 text-[10px]"
              >
                Summarize
              </button>
            </div>

            {analysis?.flesch_reading_ease != null && (
              <div
                style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                className="grid grid-cols-3 gap-2 rounded border p-2 text-[10px]"
              >
                <div>
                  <span className="opacity-65">Flesch</span>
                  <p className="font-bold">{analysis.flesch_reading_ease.toFixed(0)}</p>
                </div>
                <div>
                  <span className="opacity-65">Grade</span>
                  <p className="font-bold">
                    {analysis.flesch_kincaid_grade != null
                      ? analysis.flesch_kincaid_grade.toFixed(1)
                      : "—"}
                  </p>
                </div>
                <div>
                  <span className="opacity-65">Passive</span>
                  <p className="font-bold">{analysis.passive_voice_count}</p>
                </div>
              </div>
            )}

            {visibleIssues.length === 0 ? (
              <div className="flex items-center gap-1.5 rounded border border-emerald-500/30 bg-emerald-500/10 p-3 text-[11px] text-emerald-700 dark:text-emerald-300">
                <CheckCircle2 className="h-4 w-4 shrink-0" />
                Harper says clean! No grammar or style issues detected.
              </div>
            ) : (
              <div className="space-y-1.5">
                {visibleIssues.map((iss) => {
                  const isSpelling = iss.kind === "spelling";
                  return (
                  <div
                    key={iss.id}
                    style={{
                      backgroundColor: theme.paneBg,
                      borderColor: theme.border,
                      borderLeftWidth: "3px",
                      borderLeftColor: isSpelling ? "#DC2626" : "#2563EB",
                    }}
                    className="rounded border p-2 space-y-1 text-[11px]"
                  >
                    <div className="flex items-center justify-between text-[9px] uppercase font-semibold opacity-80">
                      <button
                        type="button"
                        onClick={() => onJumpToLine(iss.line)}
                        className="inline-flex items-center gap-1 hover:underline"
                      >
                        <span
                          className="h-1.5 w-1.5 rounded-full"
                          style={{ backgroundColor: isSpelling ? "#DC2626" : "#2563EB" }}
                        />
                        {isSpelling ? "Spelling" : iss.kind} • Line {iss.line}
                      </button>
                      <span
                        className={
                          iss.engine === "harper-core"
                            ? "rounded bg-[var(--accent-subtle)] px-1 py-0.2 text-[var(--accent-primary)]"
                            : iss.engine === "indic-stardict"
                            ? "rounded bg-emerald-500/15 px-1 py-0.2 text-emerald-700 dark:text-emerald-300"
                            : ""
                        }
                      >
                        {iss.engine === "harper-core"
                          ? "Harper"
                          : iss.engine === "indic-stardict"
                          ? "Indic Dict"
                          : iss.engine}
                      </span>
                    </div>
                    <p>{iss.message}</p>
                    <div className="flex gap-2 pt-0.5 text-[10px]">
                      {iss.suggestion && (
                        <button
                          type="button"
                          onClick={() => handleFixIssue(iss)}
                          className="font-semibold hover:underline"
                          style={{ color: theme.accent }}
                        >
                          Fix → "{iss.suggestion}"
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => setIgnoredIds((p) => [...p, iss.id])}
                        className="opacity-60 hover:opacity-100"
                      >
                        Ignore
                      </button>
                    </div>
                  </div>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {/* 5B. DICT TAB (Offline StarDict Indic Reference) */}
        {tab === "dict" && (
          <NoteDictPanel
            theme={theme}
            defaultLang={note.payload.language_code || "kn"}
            externalQuery={dictQuery}
            onInsertAtCaret={onInsertAtCaret}
            onInsertFootnote={onInsertFootnote}
            onOpenPackManager={onOpenPackManager}
            onNotice={onNotice}
          />
        )}

        {/* 6. ATTACH & ANNOTATIONS */}
        {tab === "attach" && (
          <div className="space-y-4">
            <div className="space-y-1">
              <p className="text-[10px] font-semibold uppercase opacity-65">
                Annotations &amp; Footnotes ({analysis?.annotations.length ?? 0})
              </p>
              {(analysis?.annotations ?? []).length === 0 ? (
                <p className="text-[11px] opacity-60">
                  Use <code>%%comment%%</code>, <code>++note++</code>, or <code>[^1]: text</code>.
                </p>
              ) : (
                analysis?.annotations.map((a, i) => (
                  <button
                    key={`${a.line}_${i}`}
                    type="button"
                    onClick={() => onJumpToLine(a.line)}
                    style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                    className="block w-full rounded border p-2 text-left text-[11px]"
                  >
                    <span className="mr-1 font-mono text-[9px] uppercase opacity-60">
                      {a.kind} L{a.line}
                    </span>
                    <p className="mt-0.5">{a.text}</p>
                  </button>
                ))
              )}
            </div>

            <div className="space-y-1.5 border-t pt-3" style={{ borderColor: theme.border }}>
              <p className="flex items-center gap-1 text-[10px] font-semibold uppercase opacity-65">
                <ImagePlus className="h-3 w-3" /> Attach &amp; Insert Image
              </p>
              <input
                value={imgCaption}
                onChange={(e) => setImgCaption(e.target.value)}
                placeholder="Caption…"
                style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                className="w-full rounded border px-2 py-1 text-[11px]"
              />
              <input
                value={imgUrl}
                onChange={(e) => setImgUrl(e.target.value)}
                placeholder="Local path or image URL…"
                style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                className="w-full rounded border px-2 py-1 text-[11px]"
              />
              <button
                type="button"
                disabled={!imgUrl.trim()}
                onClick={() => {
                  const cap = imgCaption.trim() || "Figure";
                  onReplaceMarkdown(`${markdown}\n\n![${cap}](${imgUrl.trim()})\n`);
                  onPatchMeta({
                    images: [
                      ...(note.payload.images || []),
                      {
                        id: `img_${Date.now()}`,
                        caption: cap,
                        path_or_url: imgUrl.trim(),
                      },
                    ],
                  });
                  setImgCaption("");
                  setImgUrl("");
                  onNotice(`Inserted image "${cap}".`);
                }}
                style={{ backgroundColor: theme.accent }}
                className="w-full rounded py-1 text-[10px] font-medium text-white disabled:opacity-50"
              >
                + Attach &amp; Insert Image
              </button>
            </div>
          </div>
        )}
      </div>
    </aside>
  );
};
