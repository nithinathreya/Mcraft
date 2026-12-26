import React, { useEffect, useRef, useState } from "react";
import { Eraser, PenTool, Check, Trash2, X } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";

export interface StampPreset {
  id: string;
  label: string;
  color: string;
  badgeText: string;
}

export const CLASSROOM_STAMP_PRESETS: StampPreset[] = [
  { id: "tick", label: "✓ Correct", color: "#059669", badgeText: "✓" },
  { id: "cross", label: "✗ Incorrect", color: "#E11D48", badgeText: "✗" },
  { id: "half_mark", label: "½ Step Mark", color: "#D97706", badgeText: "½ Step" },
  { id: "board_imp", label: "★ Board Exam Imp.", color: "#4F46E5", badgeText: "★ BOARD IMP." },
  {
    id: "checked",
    label: "Verified & Checked",
    color: "#0284C7",
    badgeText: `CHECKED ${new Date().toLocaleDateString("en-IN", { day: "2-digit", month: "short" })}`,
  },
];

export function renderStampToPngDataUrl(preset: StampPreset): string {
  const canvas = document.createElement("canvas");
  const isSingleGlyph = preset.id === "tick" || preset.id === "cross";
  canvas.width = isSingleGlyph ? 140 : 340;
  canvas.height = isSingleGlyph ? 140 : 104;
  const ctx = canvas.getContext("2d");
  if (!ctx) return "";

  if (isSingleGlyph) {
    ctx.strokeStyle = preset.color;
    ctx.lineWidth = 8;
    ctx.beginPath();
    ctx.arc(70, 70, 56, 0, Math.PI * 2);
    ctx.fillStyle = "rgba(255,255,255,0.86)";
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = preset.color;
    ctx.font = "bold 76px system-ui, sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(preset.badgeText, 70, 74);
  } else {
    ctx.fillStyle = "rgba(255,255,255,0.92)";
    ctx.strokeStyle = preset.color;
    ctx.lineWidth = 6;
    ctx.beginPath();
    ctx.roundRect(6, 6, canvas.width - 12, canvas.height - 12, 16);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = preset.color;
    ctx.font = "bold 32px system-ui, sans-serif";
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(preset.badgeText, canvas.width / 2, canvas.height / 2 + 2);
  }
  return canvas.toDataURL("image/png");
}

interface SignaturePadModalProps {
  open: boolean;
  onClose: () => void;
  onPlaceSignature: (dataUrl: string, color: string) => void;
  onPlaceStamp: (preset: StampPreset, dataUrl: string) => void;
}

const SIGNATURES_SETTING_KEY = "teacher_signatures";

export const SignaturePadModal: React.FC<SignaturePadModalProps> = ({
  open,
  onClose,
  onPlaceSignature,
  onPlaceStamp,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [drawing, setDrawing] = useState(false);
  const [inkColor, setInkColor] = useState("#1E293B");
  const [hasStroke, setHasStroke] = useState(false);
  const [savedSignatures, setSavedSignatures] = useState<string[]>([]);

  useEffect(() => {
    if (!open) return;
    tauriApi
      .getAppSetting<string[]>(SIGNATURES_SETTING_KEY)
      .then((list) => {
        if (Array.isArray(list)) setSavedSignatures(list);
      })
      .catch(() => {});
  }, [open]);

  useEffect(() => {
    if (!open || !canvasRef.current) return;
    const canvas = canvasRef.current;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = 460 * dpr;
    canvas.height = 160 * dpr;
    const ctx = canvas.getContext("2d");
    if (ctx) {
      ctx.scale(dpr, dpr);
      ctx.lineCap = "round";
      ctx.lineJoin = "round";
      ctx.lineWidth = 2.6;
      ctx.strokeStyle = inkColor;
    }
  }, [open]);

  if (!open) return null;

  const getLocalPos = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    return {
      x: ((e.clientX - rect.left) / rect.width) * 460,
      y: ((e.clientY - rect.top) / rect.height) * 160,
    };
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const ctx = canvasRef.current?.getContext("2d");
    if (!ctx) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const pt = getLocalPos(e);
    ctx.strokeStyle = inkColor;
    ctx.beginPath();
    ctx.moveTo(pt.x, pt.y);
    setDrawing(true);
    setHasStroke(true);
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLCanvasElement>) => {
    if (!drawing) return;
    const ctx = canvasRef.current?.getContext("2d");
    if (!ctx) return;
    const pt = getLocalPos(e);
    ctx.lineTo(pt.x, pt.y);
    ctx.stroke();
  };

  const handlePointerUp = () => setDrawing(false);

  const clearPad = () => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.restore();
    setHasStroke(false);
  };

  const handlePlaceDrawn = async (saveToVault: boolean) => {
    if (!canvasRef.current || !hasStroke) return;
    const dataUrl = canvasRef.current.toDataURL("image/png");
    if (saveToVault) {
      const next = [dataUrl, ...savedSignatures.filter((s) => s !== dataUrl)].slice(0, 4);
      setSavedSignatures(next);
      await tauriApi.setAppSetting(SIGNATURES_SETTING_KEY, next).catch(() => {});
    }
    onPlaceSignature(dataUrl, inkColor);
    onClose();
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-sm">
      <div className="w-full max-w-lg rounded-[var(--radius-xl)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-[var(--shadow-float)]">
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
          <h3 className="flex items-center gap-2 text-sm font-semibold">
            <PenTool className="h-4 w-4 text-[var(--accent-primary)]" />
            Teacher Signature &amp; Classroom Stamps
          </h3>
          <button
            onClick={onClose}
            className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Classroom Stamps */}
        <div className="mt-4">
          <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
            1-Click Classroom &amp; Spot-Evaluation Stamps
          </div>
          <div className="flex flex-wrap gap-2">
            {CLASSROOM_STAMP_PRESETS.map((preset) => (
              <button
                key={preset.id}
                type="button"
                onClick={() => {
                  onPlaceStamp(preset, renderStampToPngDataUrl(preset));
                  onClose();
                }}
                style={{ borderColor: preset.color, color: preset.color }}
                className="rounded-[var(--radius-md)] border bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs font-semibold hover:opacity-85"
              >
                {preset.label}
              </button>
            ))}
          </div>
        </div>

        {/* Draw Signature */}
        <div className="mt-5">
          <div className="mb-2 flex items-center justify-between">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
              Draw Signature
            </span>
            <div className="flex items-center gap-2">
              {["#1E293B", "#2563EB", "#DC2626"].map((c) => (
                <button
                  key={c}
                  type="button"
                  onClick={() => setInkColor(c)}
                  style={{ backgroundColor: c }}
                  className={`h-4 w-4 rounded-full border ${
                    inkColor === c ? "ring-2 ring-[var(--accent-primary)] ring-offset-1" : ""
                  }`}
                />
              ))}
              <button
                type="button"
                onClick={clearPad}
                className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              >
                <Eraser className="h-3 w-3" /> Clear
              </button>
            </div>
          </div>

          <canvas
            ref={canvasRef}
            onPointerDown={handlePointerDown}
            onPointerMove={handlePointerMove}
            onPointerUp={handlePointerUp}
            className="h-40 w-full cursor-crosshair touch-none rounded-[var(--radius-md)] border border-dashed border-[var(--border-strong)] bg-white"
          />

          <div className="mt-3 flex justify-end gap-2">
            <button
              type="button"
              disabled={!hasStroke}
              onClick={() => handlePlaceDrawn(false)}
              className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)] disabled:opacity-50"
            >
              Place Once
            </button>
            <button
              type="button"
              disabled={!hasStroke}
              onClick={() => handlePlaceDrawn(true)}
              className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)] disabled:opacity-50"
            >
              <Check className="h-3.5 w-3.5" /> Save &amp; Place
            </button>
          </div>
        </div>

        {/* Saved Signatures */}
        {savedSignatures.length > 0 && (
          <div className="mt-4 border-t border-[var(--border-subtle)] pt-3">
            <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
              Saved Signatures (SQLCipher)
            </div>
            <div className="grid grid-cols-2 gap-2">
              {savedSignatures.map((sig, idx) => (
                <div
                  key={idx}
                  className="flex items-center justify-between rounded-[var(--radius-md)] border border-[var(--border-default)] bg-white p-1.5"
                >
                  <button
                    type="button"
                    onClick={() => {
                      onPlaceSignature(sig, inkColor);
                      onClose();
                    }}
                    className="flex-1 text-left"
                  >
                    <img src={sig} alt={`Signature ${idx + 1}`} className="h-10 w-auto object-contain" />
                  </button>
                  <button
                    type="button"
                    onClick={async () => {
                      const next = savedSignatures.filter((_, i) => i !== idx);
                      setSavedSignatures(next);
                      await tauriApi.setAppSetting(SIGNATURES_SETTING_KEY, next).catch(() => {});
                    }}
                    className="p-1 text-rose-500 hover:bg-rose-50"
                    title="Delete saved signature"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
