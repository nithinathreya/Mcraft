import React, { useState } from "react";
import { Sigma, X } from "lucide-react";

const QUICK_SYMBOLS = ["±", "√", "π", "θ", "Δ", "∑", "∫", "→", "⇌", "°", "²", "³", "∞", "≈", "≠", "≤", "≥"];

export function renderEquationToPngDataUrl(formula: string, color: string): string {
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d");
  if (!ctx) return "";

  const font = 'italic 600 34px "Times New Roman", Cambria, Georgia, serif';
  ctx.font = font;
  const textWidth = Math.max(80, ctx.measureText(formula).width);
  canvas.width = Math.ceil(textWidth + 44);
  canvas.height = 84;

  const drawCtx = canvas.getContext("2d");
  if (!drawCtx) return "";
  drawCtx.fillStyle = "rgba(255,255,255,0.92)";
  drawCtx.strokeStyle = color;
  drawCtx.lineWidth = 3;
  drawCtx.beginPath();
  drawCtx.roundRect(3, 3, canvas.width - 6, canvas.height - 6, 12);
  drawCtx.fill();
  drawCtx.stroke();

  drawCtx.fillStyle = color;
  drawCtx.font = font;
  drawCtx.textAlign = "center";
  drawCtx.textBaseline = "middle";
  drawCtx.fillText(formula, canvas.width / 2, canvas.height / 2 + 2);

  return canvas.toDataURL("image/png");
}

interface EquationStampModalProps {
  open: boolean;
  defaultColor: string;
  onClose: () => void;
  onPlaceEquation: (dataUrl: string, formula: string, color: string) => void;
}

export const EquationStampModal: React.FC<EquationStampModalProps> = ({
  open,
  defaultColor,
  onClose,
  onPlaceEquation,
}) => {
  const [formula, setFormula] = useState("x = (-b ± √(b² - 4ac)) / 2a");
  const [color, setColor] = useState(defaultColor || "#4F46E5");

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-sm">
      <div className="w-full max-w-md rounded-[var(--radius-xl)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-[var(--shadow-float)]">
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
          <h3 className="flex items-center gap-2 text-sm font-semibold">
            <Sigma className="h-4 w-4 text-[var(--accent-primary)]" />
            Place Math / Science Equation Stamp
          </h3>
          <button
            onClick={onClose}
            className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="mt-4 space-y-3">
          <input
            type="text"
            value={formula}
            onChange={(e) => setFormula(e.target.value)}
            placeholder="Enter formula or chemical equation…"
            className="w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-2 font-serif text-sm"
          />

          <div className="flex flex-wrap gap-1">
            {QUICK_SYMBOLS.map((sym) => (
              <button
                key={sym}
                type="button"
                onClick={() => setFormula((f) => `${f}${sym}`)}
                className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-0.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
              >
                {sym}
              </button>
            ))}
          </div>

          <div className="flex items-center justify-between">
            <span className="text-xs text-[var(--text-secondary)]">Ink Color</span>
            <div className="flex gap-2">
              {["#4F46E5", "#0F172A", "#DC2626", "#059669"].map((c) => (
                <button
                  key={c}
                  type="button"
                  onClick={() => setColor(c)}
                  style={{ backgroundColor: c }}
                  className={`h-5 w-5 rounded-full border ${
                    color === c ? "ring-2 ring-[var(--accent-primary)] ring-offset-1" : ""
                  }`}
                />
              ))}
            </div>
          </div>

          <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-white p-3 text-center">
            <div className="mb-1 text-[10px] uppercase tracking-wider text-slate-400">Preview</div>
            <div style={{ color }} className="font-serif text-lg font-semibold italic">
              {formula || "—"}
            </div>
          </div>
        </div>

        <div className="mt-4 flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={!formula.trim()}
            onClick={() => {
              const dataUrl = renderEquationToPngDataUrl(formula.trim(), color);
              onPlaceEquation(dataUrl, formula.trim(), color);
              onClose();
            }}
            className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3.5 py-1.5 text-xs font-medium text-[var(--text-on-accent)] disabled:opacity-50"
          >
            Place Equation
          </button>
        </div>
      </div>
    </div>
  );
};
