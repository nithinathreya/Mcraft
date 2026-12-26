import React, { useEffect, useState } from "react";
import { Workflow, X, BookOpen } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";
import type { JsonDocument, StudyPlanPayload } from "@/lib/types";

interface MermaidImportModalProps {
  open: boolean;
  onClose: () => void;
  onInsertMermaid: (mermaidText: string, linkedPlan?: JsonDocument<StudyPlanPayload>) => Promise<void>;
}

const DEFAULT_MERMAID = `flowchart TD
    root["Quadratic Equations (NCERT Ch 4)"] --> std["Standard Form: ax² + bx + c = 0"]
    root --> methods["Solution Methods"]
    methods --> fac["Factorisation"]
    methods --> qf["Quadratic Formula"]
    root --> disc["Discriminant: D = b² - 4ac"]`;

export function studyPlanToMermaid(plan: StudyPlanPayload): string {
  const esc = (s: string) => s.replace(/"/g, "'").replace(/\n/g, " ").trim();
  const lines = ["flowchart TD", `    root["${esc(plan.title)}"]`];
  for (const wk of plan.weekly_blocks ?? []) {
    const wkId = `wk_${wk.week_number}`;
    lines.push(`    ${wkId}["W${wk.week_number}: ${esc(wk.title)}"]`);
    lines.push(`    root --> ${wkId}`);
    const out = (wk.learning_outcomes ?? "").trim();
    if (out) {
      lines.push(`    ${wkId}_out("${esc(out.slice(0, 72))}")`);
      lines.push(`    ${wkId} --> ${wkId}_out`);
    }
  }
  return lines.join("\n");
}

export const MermaidImportModal: React.FC<MermaidImportModalProps> = ({
  open,
  onClose,
  onInsertMermaid,
}) => {
  const [plans, setPlans] = useState<JsonDocument<StudyPlanPayload>[]>([]);
  const [selectedPlanId, setSelectedPlanId] = useState("");
  const [mermaidText, setMermaidText] = useState(DEFAULT_MERMAID);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setError(null);
    tauriApi
      .listStudyPlans()
      .then((list) => setPlans(list))
      .catch(() => setPlans([]));
  }, [open]);

  if (!open) return null;

  const selectedPlan = plans.find((p) => p.id === selectedPlanId);

  const handleLoadStudyPlan = async (planId: string) => {
    setSelectedPlanId(planId);
    if (!planId) return;
    try {
      const mermaid = await tauriApi.buildStudyPlanMermaid(planId);
      setMermaidText(mermaid);
    } catch {
      const plan = plans.find((p) => p.id === planId);
      if (plan) {
        setMermaidText(studyPlanToMermaid(plan.payload));
      }
    }
  };

  const handleConvert = async () => {
    if (!mermaidText.trim()) {
      setError("Please enter Mermaid syntax or select a Study Plan.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await onInsertMermaid(mermaidText, selectedPlan);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-sm p-4">
      <div className="w-full max-w-2xl rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 shadow-2xl overflow-hidden">
        <div className="flex items-center justify-between px-4 py-3 border-b border-slate-200 dark:border-slate-800">
          <div className="flex items-center gap-2 font-semibold text-sm text-slate-900 dark:text-slate-100">
            <Workflow className="w-4 h-4 text-[var(--accent-primary)]" />
            MCraft Mermaid &amp; Study Plan Mind Map Generator
          </div>
          <button
            onClick={onClose}
            className="p-1 rounded hover:bg-slate-100 dark:hover:bg-slate-800 text-slate-500"
            aria-label="Close"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-4 space-y-3">
          <div className="space-y-1">
            <label className="text-xs font-medium text-slate-600 dark:text-slate-300 flex items-center gap-1.5">
              <BookOpen className="w-3.5 h-3.5 text-emerald-500" />
              1-Click Populate from Saved MCraft Study Plan
            </label>
            <select
              value={selectedPlanId}
              onChange={(e) => handleLoadStudyPlan(e.target.value)}
              className="w-full px-3 py-2 text-xs rounded-lg border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800"
            >
              <option value="">— Or write custom Mermaid diagram below —</option>
              {plans.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.payload.title} ({p.payload.subject_code} • {p.payload.weekly_blocks.length} weeks)
                </option>
              ))}
            </select>
          </div>

          <div className="space-y-1">
            <label className="text-xs font-medium text-slate-600 dark:text-slate-300">
              Mermaid Diagram Source (flowchart, mindmap, sequence)
            </label>
            <textarea
              value={mermaidText}
              onChange={(e) => setMermaidText(e.target.value)}
              rows={9}
              className="w-full px-3 py-2 font-mono text-xs rounded-lg border border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-primary)] focus:outline-none focus:ring-2 focus:ring-[var(--border-focus)]"
            />
          </div>

          {error && (
            <div className="px-3 py-2 rounded-lg bg-rose-50 dark:bg-rose-950/50 border border-rose-200 dark:border-rose-800 text-xs text-rose-700 dark:text-rose-300">
              {error}
            </div>
          )}
        </div>

        <div className="flex items-center justify-end gap-2 px-4 py-3 border-t border-slate-200 dark:border-slate-800 bg-slate-50 dark:bg-slate-900/60">
          <button
            onClick={onClose}
            className="px-3 py-1.5 text-xs font-medium rounded-lg border border-slate-200 dark:border-slate-700 hover:bg-slate-100 dark:hover:bg-slate-800"
          >
            Cancel
          </button>
          <button
            onClick={handleConvert}
            disabled={busy}
            className="inline-flex items-center gap-1.5 px-4 py-1.5 text-xs font-semibold rounded-lg bg-[var(--accent-primary)] text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-50"
          >
            <Workflow className="w-3.5 h-3.5" />
            {busy ? "Generating..." : "Render on Canvas"}
          </button>
        </div>
      </div>
    </div>
  );
};
