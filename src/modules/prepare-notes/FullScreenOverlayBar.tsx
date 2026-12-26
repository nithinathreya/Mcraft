import React from "react";
import {
  ArrowLeft,
  Expand,
  Languages,
  PanelRight,
  Shrink,
} from "lucide-react";
import type { EditorThemePalette } from "./noteThemes";

interface FullScreenOverlayBarProps {
  theme: EditorThemePalette;
  visible: boolean;
  noteTitle: string;
  wordCount: number;
  activeScheme: string;
  imeEnabled: boolean;
  isNativeFullscreen: boolean;
  canToggleNative: boolean;
  onExit: () => void;
  onToggleIme: () => void;
  onToggleInspector: () => void;
  onToggleNativeFullscreen: () => void;
  onHoverEnter: () => void;
  onHoverLeave: () => void;
}

/**
 * Auto-hiding Full-Screen hover chrome + dimmed bottom-right status pill.
 * Keeps full keyboard/pointer escape paths visible with zero lockout.
 */
export const FullScreenOverlayBar: React.FC<FullScreenOverlayBarProps> = ({
  theme,
  visible,
  noteTitle,
  wordCount,
  activeScheme,
  imeEnabled,
  isNativeFullscreen,
  canToggleNative,
  onExit,
  onToggleIme,
  onToggleInspector,
  onToggleNativeFullscreen,
  onHoverEnter,
  onHoverLeave,
}) => {
  const langLabel = imeEnabled && activeScheme !== "en" ? activeScheme.toUpperCase() : "EN";

  return (
    <>
      {/* Top 48px Hover Activation Zone */}
      <div
        onMouseEnter={onHoverEnter}
        onMouseLeave={onHoverLeave}
        className="fixed inset-x-0 top-0 z-[70] h-12"
        style={{ pointerEvents: "auto" }}
      >
        <div
          data-tauri-drag-region
          style={{
            backgroundColor: theme.sidebarBg,
            borderColor: theme.border,
            color: theme.text,
          }}
          className={`flex h-12 items-center justify-between gap-3 border-b pl-20 pr-4 shadow-md backdrop-blur-md transition-all duration-200 ${
            visible
              ? "translate-y-0 opacity-100"
              : "-translate-y-2 pointer-events-none opacity-0"
          }`}
        >
          <button
            type="button"
            onClick={onExit}
            className="inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium hover:bg-black/5"
            title="Exit Full Screen (Esc / F11)"
            aria-label="Exit Full Screen"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            Exit Full Screen
          </button>

          <span className="truncate text-xs font-semibold opacity-85 max-w-[40vw]">
            {noteTitle || "Untitled Note"}
          </span>

          <div className="flex items-center gap-1.5 text-xs">
            <button
              type="button"
              onClick={onToggleIme}
              style={{
                backgroundColor: imeEnabled && activeScheme !== "en" ? theme.accent : theme.paneBg,
                color: imeEnabled && activeScheme !== "en" ? "#FFFFFF" : theme.text,
                borderColor: theme.border,
              }}
              className="inline-flex items-center gap-1 rounded border px-2 py-1 text-[11px] font-medium"
              title="Toggle Indic Phonetic IME (⌘⇧L)"
            >
              <Languages className="h-3 w-3" />
              {langLabel}
            </button>
            <button
              type="button"
              onClick={onToggleInspector}
              style={{ borderColor: theme.border, backgroundColor: theme.paneBg }}
              className="rounded border p-1.5 hover:bg-black/5"
              title="Toggle Inspector (⌘I)"
              aria-label="Toggle Inspector"
            >
              <PanelRight className="h-3.5 w-3.5" />
            </button>
            {canToggleNative && (
              <button
                type="button"
                onClick={onToggleNativeFullscreen}
                style={{ borderColor: theme.border, backgroundColor: theme.paneBg }}
                className="inline-flex items-center gap-1 rounded border px-2 py-1 text-[11px] font-medium hover:bg-black/5"
                title="Toggle Native OS Full Screen"
              >
                {isNativeFullscreen ? (
                  <Shrink className="h-3.5 w-3.5" />
                ) : (
                  <Expand className="h-3.5 w-3.5" />
                )}
                {isNativeFullscreen ? "Restore" : "OS Full"}
              </button>
            )}
          </div>
        </div>
      </div>

      {/* Minimal Bottom-Right Status Pill */}
      <button
        type="button"
        onClick={onExit}
        style={{
          backgroundColor: theme.paneBg,
          borderColor: theme.border,
          color: theme.text,
        }}
        className="fixed bottom-4 right-5 z-[70] rounded-full border px-3 py-1 text-[11px] font-medium shadow-sm opacity-30 hover:opacity-95 transition-opacity"
        title="Click or press Esc to exit Full Screen"
      >
        {wordCount} words • {langLabel} • Esc to exit
      </button>
    </>
  );
};
