import React, { useEffect, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import {
  CheckCircle2,
  Droplets,
  FolderOpen,
  Loader2,
  Eraser,
  X,
} from "lucide-react";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type {
  BatchWatermarkProgressEvent,
  BatchWatermarkReport,
  ColorCombineMode,
  DeepWatermarkConfig,
  WatermarkColorPreset,
} from "@/lib/types";

interface WatermarkCleanerModalProps {
  onClose: () => void;
}

const PRESET_DEFAULTS: Record<
  Exclude<WatermarkColorPreset, "custom">,
  { rgb: number; sat: number; val: number; label: string; desc: string }
> = {
  auto: { rgb: 140, sat: 40, val: 160, label: "Auto (Recommended)", desc: "Balanced RGB/HSV thresholds" },
  light_gray: { rgb: 165, sat: 45, val: 180, label: "Light Gray", desc: "Faint gray stamps & NCERT text" },
  faint_colored: { rgb: 140, sat: 35, val: 160, label: "Faint Colored", desc: "Light red, blue, cyan or yellow" },
  dark_clear: { rgb: 120, sat: 35, val: 145, label: "Dark Clear", desc: "Crisp black text over dark gray" },
};

export const WatermarkCleanerModal: React.FC<WatermarkCleanerModalProps> = ({
  onClose,
}) => {
  const [mode, setMode] = useState<"fast" | "deep">("fast");
  const [preset, setPreset] = useState<WatermarkColorPreset>("auto");
  const [rgbThreshold, setRgbThreshold] = useState(140);
  const [hsvSatMax, setHsvSatMax] = useState(40);
  const [hsvValMax, setHsvValMax] = useState(160);
  const [combineMode, setCombineMode] = useState<ColorCombineMode>("intersection");
  const [preserveDiagrams, setPreserveDiagrams] = useState(true);
  const [sourcePaths, setSourcePaths] = useState<string[]>([]);
  const [outputDir, setOutputDir] = useState("");
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<BatchWatermarkProgressEvent | null>(null);
  const [report, setReport] = useState<BatchWatermarkReport | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    listen<BatchWatermarkProgressEvent>("watermark-batch-progress", (e) => {
      setProgress(e.payload);
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      unlisten?.();
    };
  }, []);

  const applyPreset = (p: WatermarkColorPreset) => {
    setPreset(p);
    if (p !== "custom") {
      const d = PRESET_DEFAULTS[p];
      setRgbThreshold(d.rgb);
      setHsvSatMax(d.sat);
      setHsvValMax(d.val);
    }
  };

  const handlePickFiles = async () => {
    if (!isTauriRuntime()) return;
    const picked = await openDialog({
      multiple: true,
      filters: [
        {
          name: mode === "deep" ? "PDFs & Scanned Images" : "PDF Files",
          extensions: mode === "deep" ? ["pdf", "png", "jpg", "jpeg", "webp"] : ["pdf"],
        },
      ],
    });
    if (!picked) return;
    setSourcePaths(Array.isArray(picked) ? picked : [picked]);
    setReport(null);
    setError(null);
  };

  const handlePickOutput = async () => {
    if (!isTauriRuntime()) return;
    const picked = await openDialog({ directory: true, multiple: false });
    if (picked && typeof picked === "string") setOutputDir(picked);
  };

  const handleRun = async () => {
    if (sourcePaths.length === 0 || !outputDir) return;
    setBusy(true);
    setError(null);
    setReport(null);
    setProgress(null);
    try {
      const deepConfig: DeepWatermarkConfig = {
        preset,
        rgb_threshold: rgbThreshold,
        hsv_sat_max: hsvSatMax,
        hsv_val_max: hsvValMax,
        combine_mode: combineMode,
        min_component_pixels: 4,
        preserve_diagrams: preserveDiagrams,
      };
      const res = await tauriApi.batchCleanPdfWatermarks({
        sourcePaths,
        outputDir,
        mode,
        deepConfig: mode === "deep" ? deepConfig : null,
      });
      setReport(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div className="w-full max-w-lg rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl space-y-4 text-xs">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-sm font-semibold flex items-center gap-1.5">
              <Droplets className="h-4 w-4 text-[var(--accent-primary)]" />
              Export Clean PDF / Batch Watermark Remover
            </h3>
            <p className="text-[11px] text-[var(--text-muted)]">
              Pure-Rust offline cleaner — original PDFs are never modified
            </p>
          </div>
          <button type="button" onClick={onClose} className="rounded p-1 hover:bg-[var(--bg-hover)]">
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Mode Switcher */}
        <div className="grid grid-cols-2 gap-2">
          <button
            type="button"
            onClick={() => setMode("fast")}
            className={`rounded border p-2.5 text-left transition ${
              mode === "fast"
                ? "border-[var(--accent-primary)] bg-[var(--accent-primary)]/10"
                : "border-[var(--border-default)] bg-[var(--bg-canvas)]"
            }`}
          >
            <p className="font-semibold">Fast Mode (Layer / OCG)</p>
            <p className="text-[10px] text-[var(--text-muted)]">
              Strips OCG layers, watermark annotations &amp; Form XObjects
            </p>
          </button>
          <button
            type="button"
            onClick={() => setMode("deep")}
            className={`rounded border p-2.5 text-left transition ${
              mode === "deep"
                ? "border-[var(--accent-primary)] bg-[var(--accent-primary)]/10"
                : "border-[var(--border-default)] bg-[var(--bg-canvas)]"
            }`}
          >
            <p className="font-semibold">Deep Mode (RGB / HSV)</p>
            <p className="text-[10px] text-[var(--text-muted)]">
              Removes baked-in gray &amp; colored watermarks on scanned pages
            </p>
          </button>
        </div>

        {/* Deep Mode Presets & Sliders */}
        {mode === "deep" && (
          <div className="space-y-2.5 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
            <div className="flex flex-wrap gap-1.5">
              {(["auto", "light_gray", "faint_colored", "dark_clear", "custom"] as WatermarkColorPreset[]).map(
                (p) => (
                  <button
                    key={p}
                    type="button"
                    onClick={() => applyPreset(p)}
                    className={`rounded-full border px-2.5 py-0.5 text-[10px] font-medium ${
                      preset === p
                        ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                        : "border-[var(--border-default)] bg-[var(--bg-surface)]"
                    }`}
                  >
                    {p === "custom" ? "Custom" : PRESET_DEFAULTS[p].label}
                  </button>
                )
              )}
            </div>

            <div className="grid grid-cols-3 gap-2 text-[10px]">
              <label className="space-y-0.5">
                <span>RGB Max ({rgbThreshold})</span>
                <input
                  type="range"
                  min={60}
                  max={220}
                  value={rgbThreshold}
                  onChange={(e) => {
                    setPreset("custom");
                    setRgbThreshold(Number(e.target.value));
                  }}
                  className="w-full"
                />
              </label>
              <label className="space-y-0.5">
                <span>HSV Sat Max ({hsvSatMax})</span>
                <input
                  type="range"
                  min={10}
                  max={100}
                  value={hsvSatMax}
                  onChange={(e) => {
                    setPreset("custom");
                    setHsvSatMax(Number(e.target.value));
                  }}
                  className="w-full"
                />
              </label>
              <label className="space-y-0.5">
                <span>HSV Val Max ({hsvValMax})</span>
                <input
                  type="range"
                  min={80}
                  max={230}
                  value={hsvValMax}
                  onChange={(e) => {
                    setPreset("custom");
                    setHsvValMax(Number(e.target.value));
                  }}
                  className="w-full"
                />
              </label>
            </div>

            <div className="flex items-center justify-between gap-2 text-[10px]">
              <label className="inline-flex items-center gap-1.5">
                <input
                  type="checkbox"
                  checked={preserveDiagrams}
                  onChange={(e) => setPreserveDiagrams(e.target.checked)}
                />
                Preserve colored diagrams &amp; photos
              </label>
              <select
                value={combineMode}
                onChange={(e) => setCombineMode(e.target.value as ColorCombineMode)}
                className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-1.5 py-0.5"
              >
                <option value="intersection">Strict (RGB ∩ HSV)</option>
                <option value="union">Gentle (RGB ∪ HSV)</option>
                <option value="hsv_only">HSV Only</option>
                <option value="rgb_only">RGB Only</option>
              </select>
            </div>
          </div>
        )}

        {/* File & Folder Selection */}
        <div className="space-y-2">
          <div className="flex items-center justify-between gap-2">
            <button
              type="button"
              onClick={handlePickFiles}
              className="inline-flex items-center gap-1.5 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 hover:bg-[var(--bg-hover)]"
            >
              <FolderOpen className="h-3.5 w-3.5" />
              Select Files ({sourcePaths.length})
            </button>
            <button
              type="button"
              onClick={handlePickOutput}
              className="inline-flex items-center gap-1.5 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 hover:bg-[var(--bg-hover)]"
            >
              Output Folder
            </button>
          </div>
          {outputDir && (
            <p className="truncate font-mono text-[10px] text-[var(--text-muted)]">
              → {outputDir}
            </p>
          )}
        </div>

        {/* Progress Bar */}
        {busy && progress && (
          <div className="space-y-1">
            <div className="flex justify-between text-[10px]">
              <span className="truncate">{progress.current_filename}</span>
              <span className="font-mono">
                {progress.percent}% • ETA {progress.eta_seconds.toFixed(1)}s
              </span>
            </div>
            <div className="h-2 w-full overflow-hidden rounded-full bg-black/10">
              <div
                className="h-full rounded-full bg-[var(--accent-primary)] transition-all"
                style={{ width: `${progress.percent}%` }}
              />
            </div>
          </div>
        )}

        {error && (
          <div className="rounded border border-rose-300 bg-rose-50 px-3 py-1.5 text-rose-800">
            {error}
          </div>
        )}

        {report && (
          <div className="flex items-start gap-2 rounded border border-emerald-500/30 bg-emerald-500/10 p-2.5 text-emerald-700 dark:text-emerald-300">
            <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" />
            <div>
              <p className="font-semibold">
                Cleaned {report.succeeded} / {report.total_files} file(s) in{" "}
                {(report.total_elapsed_ms / 1000).toFixed(2)}s
              </p>
              {report.failed.length > 0 && (
                <p className="text-[10px] text-rose-600">{report.failed.join("; ")}</p>
              )}
            </div>
          </div>
        )}

        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded border border-[var(--border-default)] px-3 py-1.5"
          >
            Close
          </button>
          <button
            type="button"
            disabled={busy || sourcePaths.length === 0 || !outputDir}
            onClick={handleRun}
            className="inline-flex items-center gap-1.5 rounded bg-[var(--accent-primary)] px-3.5 py-1.5 font-medium text-[var(--text-on-accent)] disabled:opacity-50"
          >
            {busy ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Eraser className="h-3.5 w-3.5" />
            )}
            Start Cleaning
          </button>
        </div>
      </div>
    </div>
  );
};
