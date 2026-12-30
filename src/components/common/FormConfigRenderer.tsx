import React from "react";
import type { FormFieldConfig } from "@/lib/types";

interface FormConfigRendererProps {
  fields: FormFieldConfig[];
  values: Record<string, unknown>;
  onChange: (next: Record<string, unknown>) => void;
  disabled?: boolean;
}

/**
 * Lightweight declarative JSON-driven form renderer (Sunbird SB-Forms pattern).
 * Supports conditional `visible_when`, validation hints, ratings, rubric scales, and RTL text.
 */
export const FormConfigRenderer: React.FC<FormConfigRendererProps> = ({
  fields,
  values,
  onChange,
  disabled = false,
}) => {
  const setField = (key: string, val: unknown) => {
    onChange({ ...values, [key]: val });
  };

  const isVisible = (f: FormFieldConfig) => {
    if (!f.visible_when) return true;
    return values[f.visible_when.field] === f.visible_when.equals;
  };

  const getValidationError = (f: FormFieldConfig, val: unknown): string | null => {
    if (val === undefined || val === null || val === "") return null;
    if (f.field_type === "number" && typeof val === "number") {
      if (f.min != null && val < f.min) return `Minimum value is ${f.min}.`;
      if (f.max != null && val > f.max) return `Maximum value is ${f.max}.`;
    }
    if ((f.field_type === "text" || f.field_type === "textarea") && typeof val === "string" && f.pattern) {
      try {
        if (!new RegExp(f.pattern).test(val)) return "Value does not match the required format.";
      } catch {
        // ignore invalid regex pattern in config
      }
    }
    return null;
  };

  return (
    <div className="space-y-3 text-xs">
      {fields.filter(isVisible).map((f) => {
        const val = values[f.key];
        const err = getValidationError(f, val);
        return (
          <div key={f.key} className="space-y-1">
            <label className="block font-medium text-[var(--text-primary)]">
              {f.label}
              {f.required && <span className="ms-0.5 text-red-600">*</span>}
            </label>
            {f.help_text && (
              <p className="text-[10px] text-[var(--text-tertiary)]">{f.help_text}</p>
            )}

            {f.field_type === "textarea" && (
              <textarea
                dir="auto"
                disabled={disabled}
                rows={3}
                value={typeof val === "string" ? val : ""}
                placeholder={f.placeholder ?? ""}
                onChange={(e) => setField(f.key, e.target.value)}
                className="w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[var(--text-primary)]"
              />
            )}

            {(f.field_type === "text" || f.field_type === "date") && (
              <input
                dir="auto"
                disabled={disabled}
                type={f.field_type}
                value={typeof val === "string" ? val : ""}
                placeholder={f.placeholder ?? ""}
                onChange={(e) => setField(f.key, e.target.value)}
                className="w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[var(--text-primary)]"
              />
            )}

            {f.field_type === "number" && (
              <input
                disabled={disabled}
                type="number"
                min={f.min ?? undefined}
                max={f.max ?? undefined}
                value={typeof val === "number" || typeof val === "string" ? val : ""}
                onChange={(e) => setField(f.key, e.target.value === "" ? "" : Number(e.target.value))}
                className="w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[var(--text-primary)]"
              />
            )}

            {f.field_type === "select" && (
              <select
                disabled={disabled}
                value={typeof val === "string" ? val : ""}
                onChange={(e) => setField(f.key, e.target.value)}
                className="w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[var(--text-primary)]"
              >
                <option value="">Select…</option>
                {f.options.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            )}

            {f.field_type === "multiselect" && (
              <div className="flex flex-wrap gap-1.5 pt-0.5">
                {f.options.map((opt) => {
                  const arr = Array.isArray(val) ? (val as string[]) : [];
                  const selected = arr.includes(opt.value);
                  return (
                    <button
                      key={opt.value}
                      type="button"
                      disabled={disabled}
                      onClick={() =>
                        setField(
                          f.key,
                          selected ? arr.filter((x) => x !== opt.value) : [...arr, opt.value]
                        )
                      }
                      className={`rounded-full border px-3 py-1 text-[11px] font-medium transition ${
                        selected
                          ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-white"
                          : "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
                      }`}
                    >
                      {opt.label}
                    </button>
                  );
                })}
              </div>
            )}

            {f.field_type === "radio" && (
              <div className="flex flex-wrap gap-2 pt-0.5">
                {f.options.map((opt) => {
                  const selected = val === opt.value;
                  return (
                    <button
                      key={opt.value}
                      type="button"
                      disabled={disabled}
                      onClick={() => setField(f.key, opt.value)}
                      className={`rounded-full border px-3 py-1 text-[11px] font-medium transition ${
                        selected
                          ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                          : "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
                      }`}
                    >
                      {opt.label}
                    </button>
                  );
                })}
              </div>
            )}

            {f.field_type === "checkbox" && (
              <label className="inline-flex cursor-pointer items-center gap-2 pt-0.5">
                <input
                  disabled={disabled}
                  type="checkbox"
                  checked={Boolean(val)}
                  onChange={(e) => setField(f.key, e.target.checked)}
                  className="h-4 w-4 accent-[var(--accent-primary)]"
                />
                <span className="text-[var(--text-secondary)]">Yes / Observed</span>
              </label>
            )}

            {(f.field_type === "rating" || f.field_type === "rubric_scale") && (
              <div className="flex flex-wrap gap-1.5 pt-0.5">
                {Array.from(
                  { length: Math.max(1, (f.max ?? (f.field_type === "rubric_scale" ? 4 : 5)) - (f.min ?? 1) + 1) },
                  (_, i) => (f.min ?? 1) + i
                ).map((score) => {
                  const selected = Number(val) === score;
                  return (
                    <button
                      key={score}
                      type="button"
                      disabled={disabled}
                      onClick={() => setField(f.key, score)}
                      className={`min-w-9 rounded-[var(--radius-md)] border px-2.5 py-1.5 font-semibold transition ${
                        selected
                          ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-white"
                          : "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      {score}
                    </button>
                  );
                })}
              </div>
            )}

            {err && (
              <p className="text-[10px] font-medium text-[var(--status-danger)]">{err}</p>
            )}
          </div>
        );
      })}
    </div>
  );
};
