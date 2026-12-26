import React, { useState } from "react";
import { Stamp, X } from "lucide-react";
import type { WatermarkOptions } from "./pdfLibExporter";

interface WatermarkModalProps {
  open: boolean;
  initial: WatermarkOptions;
  onClose: () => void;
  onExportWithWatermark: (opts: WatermarkOptions) => void;
}

export const WatermarkModal: React.FC<WatermarkModalProps> = ({
  open,
  initial,
  onClose,
  onExportWithWatermark,
}) => {
  const [opts, setOpts] = useState<WatermarkOptions>({
    ...initial,
    enabled: true,
    text: initial.text || "CLASS 10 REVISION • MCRAFT",
  });

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-sm">
      <div className="w-full max-w-md rounded-[var(--radius-xl)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-[var(--shadow-float)]">
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
          <h3 className="flex items-center gap-2 text-sm font-semibold">
            <Stamp className="h-4 w-4 text-[var(--accent-primary)]" />
            Add Watermark &amp; Export PDF
          </h3>
          <button
            onClick={onClose}
            className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="mt-4 space-y-3 text-xs">
          <div>
            <label className="mb-1 block font-medium text-[var(--text-secondary)]">
              Watermark Text
            </label>
            <input
              type="text"
              value={opts.text}
              onChange={(e) => setOpts({ ...opts, text: e.target.value })}
              placeholder="School / Teacher / Class Revision"
              className="w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-2 text-xs"
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block font-medium text-[var(--text-secondary)]">
                Opacity ({Math.round(opts.opacity * 100)}%)
              </label>
              <input
                type="range"
                min={0.05}
                max={0.5}
                step={0.05}
                value={opts.opacity}
                onChange={(e) => setOpts({ ...opts, opacity: Number(e.target.value) })}
                className="w-full"
              />
            </div>
            <div>
              <label className="mb-1 block font-medium text-[var(--text-secondary)]">
                Rotation ({opts.rotationDeg}°)
              </label>
              <input
                type="range"
                min={-45}
                max={45}
                step={5}
                value={opts.rotationDeg}
                onChange={(e) => setOpts({ ...opts, rotationDeg: Number(e.target.value) })}
                className="w-full"
              />
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="mb-1 block font-medium text-[var(--text-secondary)]">
                Font Size ({opts.fontSize}px)
              </label>
              <input
                type="range"
                min={18}
                max={64}
                step={2}
                value={opts.fontSize}
                onChange={(e) => setOpts({ ...opts, fontSize: Number(e.target.value) })}
                className="w-full"
              />
            </div>
            <div>
              <label className="mb-1 block font-medium text-[var(--text-secondary)]">Color</label>
              <div className="flex items-center gap-2 pt-1">
                {["#4F46E5", "#0F172A", "#DC2626", "#059669"].map((c) => (
                  <button
                    key={c}
                    type="button"
                    onClick={() => setOpts({ ...opts, colorHex: c })}
                    style={{ backgroundColor: c }}
                    className={`h-5 w-5 rounded-full border ${
                      opts.colorHex === c ? "ring-2 ring-[var(--accent-primary)] ring-offset-1" : ""
                    }`}
                  />
                ))}
              </div>
            </div>
          </div>

          <label className="flex items-center gap-2 pt-1">
            <input
              type="checkbox"
              checked={opts.tiled}
              onChange={(e) => setOpts({ ...opts, tiled: e.target.checked })}
            />
            <span>Tile across entire page (3×3 grid)</span>
          </label>
        </div>

        <div className="mt-5 flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={!opts.text.trim()}
            onClick={() => {
              onExportWithWatermark({ ...opts, enabled: true });
              onClose();
            }}
            className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3.5 py-1.5 text-xs font-medium text-[var(--text-on-accent)] disabled:opacity-50"
          >
            Export Watermarked PDF
          </button>
        </div>
      </div>
    </div>
  );
};
