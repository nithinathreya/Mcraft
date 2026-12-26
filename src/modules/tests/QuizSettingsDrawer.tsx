import React from "react";
import { X, SlidersHorizontal } from "lucide-react";
import type { QuizRuntimeConfig } from "@/lib/types";

interface QuizSettingsDrawerProps {
  open: boolean;
  onClose: () => void;
  config: QuizRuntimeConfig;
  totalQuestions: number;
  onChange: (next: QuizRuntimeConfig) => void;
  onSave: () => void;
}

export const DEFAULT_QUIZ_CONFIG: QuizRuntimeConfig = {
  total_time_seconds: 0,
  questions_to_pick: null,
  shuffle_questions: false,
  shuffle_options: false,
  instant_feedback: true,
  allow_partial_credit: true,
  zero_on_wrong_multi: true,
  negative_mark_ratio: 0.0,
  pass_percentage: 33.0,
};

export const QuizSettingsDrawer: React.FC<QuizSettingsDrawerProps> = ({
  open,
  onClose,
  config,
  totalQuestions,
  onChange,
  onSave,
}) => {
  if (!open) return null;

  const update = (patch: Partial<QuizRuntimeConfig>) => onChange({ ...config, ...patch });

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/40 backdrop-blur-xs">
      <div className="flex h-full w-full max-w-sm flex-col border-l border-[var(--border-default)] bg-[var(--bg-surface)] shadow-2xl">
        <div className="flex items-center justify-between border-b border-[var(--border-default)] px-4 py-3.5">
          <div className="flex items-center gap-2">
            <SlidersHorizontal className="h-4 w-4 text-[var(--accent-primary)]" />
            <h2 className="text-sm font-semibold">Quiz &amp; Scoring Settings</h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 hover:bg-[var(--bg-hover)]"
            aria-label="Close quiz settings"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-5 overflow-y-auto p-4 text-xs">
          <div className="space-y-1.5">
            <label className="font-semibold text-[var(--text-primary)]">
              Timer (seconds) <span className="font-normal text-[var(--text-muted)]">(0 = untimed)</span>
            </label>
            <input
              type="number"
              min={0}
              max={18000}
              step={30}
              value={config.total_time_seconds}
              onChange={(e) => update({ total_time_seconds: Math.max(0, Number(e.target.value)) })}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
            />
            <div className="flex flex-wrap gap-1.5 pt-1">
              {[0, 90, 300, 900, 1800, 3600].map((sec) => (
                <button
                  key={sec}
                  type="button"
                  onClick={() => update({ total_time_seconds: sec })}
                  className="rounded-full border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-0.5 hover:bg-[var(--bg-hover)]"
                >
                  {sec === 0 ? "Untimed" : sec < 120 ? `${sec}s` : `${sec / 60}m`}
                </button>
              ))}
            </div>
          </div>

          <div className="space-y-1.5">
            <label className="font-semibold text-[var(--text-primary)]">
              Questions to Pick (Random Pool)
            </label>
            <input
              type="number"
              min={0}
              max={Math.max(totalQuestions, 1)}
              value={config.questions_to_pick ?? ""}
              placeholder={`All (${totalQuestions})`}
              onChange={(e) => {
                const raw = e.target.value;
                update({ questions_to_pick: raw === "" || Number(raw) <= 0 ? null : Number(raw) });
              }}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
            />
            <p className="text-[11px] text-[var(--text-muted)]">
              Leave blank to include all {totalQuestions} question(s).
            </p>
          </div>

          <div className="space-y-2.5 border-t border-[var(--border-subtle)] pt-4">
            <div className="font-semibold text-[var(--text-primary)]">Behavior &amp; Shuffling</div>
            {[
              { key: "shuffle_questions" as const, label: "Shuffle question order" },
              { key: "shuffle_options" as const, label: "Shuffle answer options (remaps keys)" },
              {
                key: "instant_feedback" as const,
                label: "Instant feedback (Practice Mode)",
              },
              {
                key: "allow_partial_credit" as const,
                label: "Multi-choice partial credit (Refloow rule)",
              },
              {
                key: "zero_on_wrong_multi" as const,
                label: "Any wrong pick in multi-choice gives 0%",
              },
            ].map((item) => (
              <label key={item.key} className="flex cursor-pointer items-center justify-between gap-2">
                <span>{item.label}</span>
                <input
                  type="checkbox"
                  checked={Boolean(config[item.key])}
                  onChange={(e) => update({ [item.key]: e.target.checked })}
                  className="h-4 w-4 accent-[var(--accent-primary)]"
                />
              </label>
            ))}
          </div>

          <div className="space-y-3 border-t border-[var(--border-subtle)] pt-4">
            <div className="font-semibold text-[var(--text-primary)]">Marking Thresholds</div>
            <div className="space-y-1">
              <label className="text-[var(--text-secondary)]">Negative Marking Ratio</label>
              <select
                value={config.negative_mark_ratio}
                onChange={(e) => update({ negative_mark_ratio: Number(e.target.value) })}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              >
                <option value={0}>0 (No negative marking — CBSE default)</option>
                <option value={0.25}>-0.25 (-1/4 per wrong — JEE/NEET style)</option>
                <option value={0.33}>-0.33 (-1/3 per wrong — UPSC style)</option>
                <option value={0.5}>-0.50 (-1/2 per wrong)</option>
                <option value={1}>-1.00 (Full negative mark)</option>
              </select>
            </div>
            <div className="space-y-1">
              <label className="text-[var(--text-secondary)]">Pass Percentage (%)</label>
              <input
                type="number"
                min={0}
                max={100}
                value={config.pass_percentage}
                onChange={(e) => update({ pass_percentage: Math.min(100, Math.max(0, Number(e.target.value))) })}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              />
            </div>
          </div>
        </div>

        <div className="flex justify-end gap-2 border-t border-[var(--border-default)] px-4 py-3">
          <button
            type="button"
            onClick={onClose}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium"
          >
            Close
          </button>
          <button
            type="button"
            onClick={() => {
              onSave();
              onClose();
            }}
            className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-1.5 text-xs font-semibold text-[var(--text-on-accent)]"
          >
            Save Settings
          </button>
        </div>
      </div>
    </div>
  );
};
