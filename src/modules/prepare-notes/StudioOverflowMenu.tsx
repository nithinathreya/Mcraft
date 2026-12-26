import React from "react";
import {
  BookMarked,
  Download,
  MoreHorizontal,
  Pause,
  Play,
  RotateCcw,
  Save,
  FilePlus2,
  Timer,
  Type,
  Upload,
} from "lucide-react";
import {
  EDITOR_THEME_LIST,
  type EditorThemeId,
  type EditorThemePalette,
  type EditorTypographySettings,
} from "./noteThemes";

interface StudioOverflowMenuProps {
  open: boolean;
  onToggle: () => void;
  onClose: () => void;
  theme: EditorThemePalette;
  typography: EditorTypographySettings;
  onUpdateTypography: (patch: Partial<EditorTypographySettings>) => void;
  sprintSecondsLeft: number;
  sprintRunning: boolean;
  sprintDelta: number;
  currentWords: number;
  onStartSprint: (minutes: number) => void;
  onToggleSprintRun: () => void;
  onResetSprint: () => void;
  onOpenDict: () => void;
  onNewDraft: () => void;
  onImport: () => void;
  onSaveNow: () => void;
  onExport: () => void;
  hasActiveNote: boolean;
  engineMeta?: string | null;
}

/**
 * Clean grouped `⋯` Studio Menu replacing ~12 scattered header controls.
 */
export const StudioOverflowMenu: React.FC<StudioOverflowMenuProps> = ({
  open,
  onToggle,
  onClose,
  theme,
  typography,
  onUpdateTypography,
  sprintSecondsLeft,
  sprintRunning,
  sprintDelta,
  onStartSprint,
  onToggleSprintRun,
  onResetSprint,
  onOpenDict,
  onNewDraft,
  onImport,
  onSaveNow,
  onExport,
  hasActiveNote,
  engineMeta,
}) => {
  return (
    <div className="relative">
      <button
        type="button"
        onClick={onToggle}
        style={{ borderColor: theme.border, backgroundColor: theme.paneBg }}
        className="rounded-md border p-1.5 hover:bg-black/5"
        aria-label="Studio Menu"
        title="Studio Menu (Theme, Typography, Sprint, Import, Dictionary)"
      >
        <MoreHorizontal className="h-4 w-4" />
      </button>

      {open && (
        <>
          <div className="fixed inset-0 z-30" onClick={onClose} />
          <div
            style={{ backgroundColor: theme.paneBg, borderColor: theme.border, color: theme.text }}
            className="absolute right-0 top-9 z-40 w-72 rounded-xl border p-3 shadow-2xl space-y-3 text-[11px]"
          >
            {/* Theme */}
            <div className="space-y-1">
              <div className="text-[10px] font-semibold uppercase tracking-wide opacity-60">Theme</div>
              <select
                value={typography.themeId}
                onChange={(e) => onUpdateTypography({ themeId: e.target.value as EditorThemeId })}
                style={{ backgroundColor: theme.sidebarBg, borderColor: theme.border, color: theme.text }}
                className="w-full rounded-md border px-2 py-1 text-[11px] outline-none"
              >
                {EDITOR_THEME_LIST.map((th) => (
                  <option key={th.id} value={th.id}>
                    {th.label}
                  </option>
                ))}
              </select>
            </div>

            {/* Typography */}
            <div className="space-y-1.5 border-t pt-2" style={{ borderColor: theme.border }}>
              <div className="flex items-center gap-1 text-[10px] font-semibold uppercase tracking-wide opacity-60">
                <Type className="h-3 w-3" /> Typography (Aa)
              </div>
              <label className="block space-y-0.5">
                <span className="flex justify-between"><span>Font Size</span><span>{typography.fontSize}px</span></span>
                <input
                  type="range"
                  min={12}
                  max={24}
                  value={typography.fontSize}
                  onChange={(e) => onUpdateTypography({ fontSize: Number(e.target.value) })}
                  className="w-full"
                />
              </label>
              <label className="block space-y-0.5">
                <span className="flex justify-between"><span>Column Width</span><span>{typography.columnWidth}px</span></span>
                <input
                  type="range"
                  min={520}
                  max={960}
                  step={20}
                  value={typography.columnWidth}
                  onChange={(e) => onUpdateTypography({ columnWidth: Number(e.target.value) })}
                  className="w-full"
                />
              </label>
              <label className="block space-y-0.5">
                <span className="flex justify-between"><span>Line Spacing</span><span>{typography.lineSpacing.toFixed(2)}</span></span>
                <input
                  type="range"
                  min={1.2}
                  max={2.0}
                  step={0.05}
                  value={typography.lineSpacing}
                  onChange={(e) => onUpdateTypography({ lineSpacing: Number(e.target.value) })}
                  className="w-full"
                />
              </label>
              <div className="flex flex-wrap gap-3 pt-1">
                <label className="inline-flex items-center gap-1">
                  <input
                    type="checkbox"
                    checked={typography.showToolbar}
                    onChange={(e) => onUpdateTypography({ showToolbar: e.target.checked })}
                  />
                  Pin Toolbar
                </label>
                <label className="inline-flex items-center gap-1">
                  <input
                    type="checkbox"
                    checked={typography.typewriterMode}
                    onChange={(e) => onUpdateTypography({ typewriterMode: e.target.checked })}
                  />
                  Typewriter
                </label>
                <label className="inline-flex items-center gap-1">
                  <input
                    type="checkbox"
                    checked={typography.monospace}
                    onChange={(e) => onUpdateTypography({ monospace: e.target.checked })}
                  />
                  Mono
                </label>
              </div>
            </div>

            {/* Sprint Timer */}
            <div className="space-y-1.5 border-t pt-2" style={{ borderColor: theme.border }}>
              <div className="flex items-center justify-between text-[10px] font-semibold uppercase tracking-wide opacity-60">
                <span className="inline-flex items-center gap-1"><Timer className="h-3 w-3" /> Sprint Timer</span>
                {sprintSecondsLeft > 0 && (
                  <span className="font-mono text-[var(--accent-primary)]">
                    {Math.floor(sprintSecondsLeft / 60)}:{String(sprintSecondsLeft % 60).padStart(2, "0")} (+{sprintDelta}w)
                  </span>
                )}
              </div>
              <div className="flex gap-1">
                {[15, 25, 45].map((m) => (
                  <button
                    key={m}
                    type="button"
                    onClick={() => onStartSprint(m)}
                    style={{ borderColor: theme.border }}
                    className="flex-1 rounded border py-1 hover:bg-black/5"
                  >
                    {m}m
                  </button>
                ))}
                <button
                  type="button"
                  onClick={onToggleSprintRun}
                  style={{ borderColor: theme.border }}
                  className="rounded border px-2 py-1 hover:bg-black/5"
                  title={sprintRunning ? "Pause" : "Resume"}
                >
                  {sprintRunning ? <Pause className="h-3 w-3" /> : <Play className="h-3 w-3" />}
                </button>
                <button
                  type="button"
                  onClick={onResetSprint}
                  style={{ borderColor: theme.border }}
                  className="rounded border px-2 py-1 hover:bg-black/5"
                  title="Reset Timer"
                >
                  <RotateCcw className="h-3 w-3" />
                </button>
              </div>
            </div>

            {/* Quick Actions */}
            <div className="grid grid-cols-2 gap-1 border-t pt-2" style={{ borderColor: theme.border }}>
              <button
                type="button"
                onClick={() => { onNewDraft(); onClose(); }}
                style={{ borderColor: theme.border }}
                className="inline-flex items-center gap-1.5 rounded border px-2 py-1.5 hover:bg-black/5"
              >
                <FilePlus2 className="h-3.5 w-3.5 text-[var(--accent-primary)]" /> Draft Note
              </button>
              <button
                type="button"
                onClick={() => { onImport(); onClose(); }}
                style={{ borderColor: theme.border }}
                className="inline-flex items-center gap-1.5 rounded border px-2 py-1.5 hover:bg-black/5"
              >
                <Upload className="h-3.5 w-3.5" /> Import Doc
              </button>
              <button
                type="button"
                onClick={() => { onOpenDict(); onClose(); }}
                style={{ borderColor: theme.border }}
                className="inline-flex items-center gap-1.5 rounded border px-2 py-1.5 hover:bg-black/5"
              >
                <BookMarked className="h-3.5 w-3.5 text-emerald-500" /> Dictionary
              </button>
              {hasActiveNote && (
                <>
                  <button
                    type="button"
                    onClick={() => { onSaveNow(); onClose(); }}
                    style={{ borderColor: theme.border }}
                    className="inline-flex items-center gap-1.5 rounded border px-2 py-1.5 hover:bg-black/5"
                  >
                    <Save className="h-3.5 w-3.5" /> Save Now
                  </button>
                  <button
                    type="button"
                    onClick={() => { onExport(); onClose(); }}
                    style={{ borderColor: theme.border }}
                    className="col-span-2 inline-flex items-center justify-center gap-1.5 rounded border px-2 py-1.5 hover:bg-black/5 font-medium"
                  >
                    <Download className="h-3.5 w-3.5" /> Export Note
                  </button>
                </>
              )}
            </div>

            {engineMeta && (
              <div className="text-[10px] text-center opacity-60 pt-1">{engineMeta}</div>
            )}
          </div>
        </>
      )}
    </div>
  );
};
