import React from "react";
import { Bold, BookMarked, Code, Highlighter, Italic, Link2 } from "lucide-react";
import type { EditorThemePalette } from "./noteThemes";

interface SelectionFormatBarProps {
  theme: EditorThemePalette;
  visible: boolean;
  onWrap: (prefix: string, suffix: string, fallback?: string) => void;
  onLookupDict?: () => void;
  onPhoneticGuide?: () => void;
}

/**
 * Contextual floating format bar shown only when text is actively selected.
 */
export const SelectionFormatBar: React.FC<SelectionFormatBarProps> = ({
  theme,
  visible,
  onWrap,
  onLookupDict,
  onPhoneticGuide,
}) => {
  if (!visible) return null;
  return (
    <div
      style={{
        backgroundColor: theme.paneBg,
        borderColor: theme.border,
        color: theme.text,
      }}
      className="fixed bottom-12 left-1/2 -translate-x-1/2 z-40 flex items-center gap-0.5 rounded-full border px-2 py-1 shadow-xl backdrop-blur-md text-xs"
      onPointerDown={(e) => e.preventDefault()}
    >
      <button type="button" onClick={() => onWrap("**", "**")} className="rounded-full p-1.5 hover:bg-black/10" title="Bold">
        <Bold className="h-3.5 w-3.5" />
      </button>
      <button type="button" onClick={() => onWrap("*", "*")} className="rounded-full p-1.5 hover:bg-black/10" title="Italic">
        <Italic className="h-3.5 w-3.5" />
      </button>
      <button type="button" onClick={() => onWrap("==", "==", "highlight")} className="rounded-full p-1.5 hover:bg-black/10" title="Highlight">
        <Highlighter className="h-3.5 w-3.5" />
      </button>
      <button type="button" onClick={() => onWrap("`", "`", "code")} className="rounded-full p-1.5 hover:bg-black/10" title="Code">
        <Code className="h-3.5 w-3.5" />
      </button>
      <button type="button" onClick={() => onWrap("[[", "]]", "Note")} className="rounded-full p-1.5 hover:bg-black/10" title="Wiki-Link">
        <Link2 className="h-3.5 w-3.5" />
      </button>
      {onPhoneticGuide && (
        <button
          type="button"
          onClick={onPhoneticGuide}
          className="rounded-full px-2 py-1 text-[10px] font-medium hover:bg-black/10"
          title="Phonetic Guide"
        >
          ABC
        </button>
      )}
      {onLookupDict && (
        <button
          type="button"
          onClick={onLookupDict}
          className="inline-flex items-center gap-1 rounded-full px-2 py-1 text-[10px] font-medium text-emerald-600 hover:bg-emerald-500/10"
          title="Look up in StarDict (⌘⇧D)"
        >
          <BookMarked className="h-3 w-3" /> Dict
        </button>
      )}
    </div>
  );
};
