import React, { useEffect, useImperativeHandle, useMemo, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  Bold,
  ChevronLeft,
  ChevronRight,
  ClipboardPaste,
  Code,
  Columns2,
  Eye,
  FileText,
  Highlighter,
  Italic,
  Link2,
  List,
  Loader2,
  MessageSquare,
  Quote,
  Search,
  ShieldCheck,
  Sigma,
  Table2,
  X,
} from "lucide-react";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type { IndicCandidate, PreparedNoteRecord, ProofingIssue } from "@/lib/types";
import { IndicImeOverlay } from "@/components/indic/IndicImeOverlay";
import { fallbackTransliterate, isRtlLanguage } from "./notesBridge";
import { buildLineHighlightSegments, groupIssuesByLine } from "./proofHighlight";
import type { EditorThemePalette, EditorTypographySettings } from "./noteThemes";
import { SmartPasteModal, TableBuilderModal } from "./NoteStudioModals";
import { NoteRichPreview } from "./NoteRichPreview";
import { SelectionFormatBar } from "./SelectionFormatBar";
import { SLASH_COMMANDS, SlashInsertMenu } from "./SlashInsertMenu";
import { JsxGraphStudioModal } from "@/components/jsxgraph/JsxGraphStudioModal";

export interface WordCraftHostHandle {
  jumpToLine: (line: number) => void;
  toggleFind: () => void;
  getSelectedText: () => string;
  insertAtCaret: (text: string, appendFooter?: string) => void;
  setRightPane: (pane: "none" | "preview" | "split") => void;
}

interface WordCraftHostProps {
  noteId: string;
  noteTitle: string;
  noteUpdatedAt: string;
  allNotes: PreparedNoteRecord[];
  openTabIds: string[];
  theme: EditorThemePalette;
  typography: EditorTypographySettings;
  webHostAvailable: boolean;
  markdown: string;
  pageCount: number;
  previewPath: string | null;
  previewPage: number;
  activeScheme: string;
  imeEnabled: boolean;
  busy: boolean;
  proofIssueCount?: number;
  proofIssues?: ProofingIssue[];
  onOpenProof?: () => void;
  onSelectTab: (id: string) => void;
  onCloseTab: (id: string) => void;
  onMarkdownChange: (next: string) => void;
  onChangePreviewPage: (page: number) => void;
  onRefreshPreview: () => void;
  onSelectionReverse?: (selectedText: string) => void;
  onLearnedWord?: (word: string) => void;
  onLookupDict?: (word: string) => void;
  onRightPaneChange?: (pane: "none" | "preview" | "split") => void;
  onEditorTyping?: () => void;
}

export const WordCraftHost = React.forwardRef<WordCraftHostHandle, WordCraftHostProps>(
  (
    {
      noteId,
      noteTitle,
      noteUpdatedAt,
      allNotes,
      openTabIds,
      theme,
      typography,
      webHostAvailable,
      markdown,
      pageCount,
      previewPath,
      previewPage,
      activeScheme,
      imeEnabled,
      busy,
      proofIssueCount = 0,
      proofIssues = [],
      onOpenProof,
      onSelectTab,
      onCloseTab,
      onMarkdownChange,
      onChangePreviewPage,
      onRefreshPreview,
      onSelectionReverse,
      onLearnedWord,
      onLookupDict,
      onRightPaneChange,
      onEditorTyping,
    },
    ref
  ) => {
    const textareaRef = useRef<HTMLTextAreaElement | null>(null);
    const backdropRef = useRef<HTMLDivElement | null>(null);
    const issuesByLine = useMemo(() => groupIssuesByLine(proofIssues), [proofIssues]);
    const spellingCount = useMemo(
      () => proofIssues.filter((i) => i.kind === "spelling").length,
      [proofIssues]
    );
    const grammarCount = proofIssues.length - spellingCount;
    const [rightPane, setRightPane] = useState<"none" | "preview" | "split">("none");
    const [previewMode, setPreviewMode] = useState<"live" | "print">("live");
    const [hasSelection, setHasSelection] = useState(false);
    const [slashOpen, setSlashOpen] = useState(false);
    const [slashIdx, setSlashIdx] = useState(0);

    const updateRightPane = (next: "none" | "preview" | "split") => {
      setRightPane(next);
      onRightPaneChange?.(next);
      if (next === "split" && !splitNoteId) {
        const other = allNotes.find((n) => n.id !== noteId && !n.payload.trashed);
        if (other) setSplitNoteId(other.id);
      }
    };
    const [splitNoteId, setSplitNoteId] = useState<string>("");
    const [splitMarkdown, setSplitMarkdown] = useState<string>("");

    // Indic IME state
    const [imeBuffer, setImeBuffer] = useState("");
    const [candidates, setCandidates] = useState<IndicCandidate[]>([]);
    const [activeCandIdx, setActiveCandIdx] = useState(0);

    // Find & Replace state
    const [showFind, setShowFind] = useState(false);
    const [findQuery, setFindQuery] = useState("");
    const [replaceQuery, setReplaceQuery] = useState("");
    const [wholeWord, setWholeWord] = useState(false);
    const [caseSensitive, setCaseSensitive] = useState(false);
    const [globalMode, setGlobalMode] = useState(false);

    // Inline modals
    const [showTable, setShowTable] = useState(false);
    const [showSmartPaste, setShowSmartPaste] = useState(false);
    const [showJsxGraph, setShowJsxGraph] = useState(false);

    useImperativeHandle(ref, () => ({
      jumpToLine: (line: number) => {
        const el = textareaRef.current;
        if (!el) return;
        const lines = markdown.split("\n");
        let offset = 0;
        for (let i = 0; i < Math.min(lines.length, Math.max(0, line - 1)); i++) {
          offset += lines[i].length + 1;
        }
        el.focus();
        el.setSelectionRange(offset, offset);
        const approxRow = Math.max(0, line - 4) * typography.fontSize * typography.lineSpacing;
        el.scrollTop = approxRow;
      },
      toggleFind: () => setShowFind((p) => !p),
      setRightPane: (pane) => updateRightPane(pane),
      getSelectedText: () => {
        const el = textareaRef.current;
        if (!el) return "";
        const start = el.selectionStart ?? 0;
        const end = el.selectionEnd ?? 0;
        return start < end ? markdown.slice(start, end).trim() : "";
      },
      insertAtCaret: (textToInsert: string, appendFooter?: string) => {
        if (!appendFooter) {
          insertAtCaret(textToInsert);
          return;
        }
        const el = textareaRef.current;
        const start = el?.selectionStart ?? markdown.length;
        const end = el?.selectionEnd ?? markdown.length;
        const withInline = markdown.slice(0, start) + textToInsert + markdown.slice(end);
        const next = `${withInline.trimEnd()}\n\n${appendFooter.trim()}`;
        onMarkdownChange(next);
        if (el) {
          requestAnimationFrame(() => {
            el.focus();
            const pos = start + textToInsert.length;
            el.setSelectionRange(pos, pos);
          });
        }
      },
    }));

    // Load secondary note when split view active
    useEffect(() => {
      if (rightPane !== "split" || !splitNoteId) return;
      tauriApi
        .readPreparedNoteMarkdown(splitNoteId)
        .then(setSplitMarkdown)
        .catch(() => setSplitMarkdown(""));
    }, [rightPane, splitNoteId]);

    // Query pure-Rust MIT Indic IME + SQLCipher indic_lexicon on keystroke debounce
    useEffect(() => {
      if (!imeEnabled || activeScheme === "en" || !imeBuffer.trim()) {
        setCandidates([]);
        setActiveCandIdx(0);
        return;
      }
      let cancelled = false;
      const timer = window.setTimeout(async () => {
        try {
          const res = await tauriApi.indicTransliterate(activeScheme, imeBuffer, 9);
          if (!cancelled) {
            if (res.length > 0) {
              setCandidates(res);
            } else {
              const fb = await fallbackTransliterate(imeBuffer, activeScheme);
              if (!cancelled) setCandidates(fb);
            }
            setActiveCandIdx(0);
          }
        } catch {
          const fb = await fallbackTransliterate(imeBuffer, activeScheme);
          if (!cancelled) {
            setCandidates(fb);
            setActiveCandIdx(0);
          }
        }
      }, 35);
      return () => {
        cancelled = true;
        window.clearTimeout(timer);
      };
    }, [imeBuffer, activeScheme, imeEnabled]);

    useEffect(() => {
      setImeBuffer("");
      setCandidates([]);
    }, [noteId, activeScheme, imeEnabled]);

    const insertAtCaret = (textToInsert: string) => {
      const el = textareaRef.current;
      if (!el) {
        onMarkdownChange(markdown + textToInsert);
        return;
      }
      const start = el.selectionStart ?? markdown.length;
      const end = el.selectionEnd ?? markdown.length;
      const next = markdown.slice(0, start) + textToInsert + markdown.slice(end);
      onMarkdownChange(next);
      requestAnimationFrame(() => {
        el.focus();
        const pos = start + textToInsert.length;
        el.setSelectionRange(pos, pos);
      });
    };

    const wrapSelection = (before: string, after: string, fallback = "text") => {
      const el = textareaRef.current;
      if (!el) {
        onMarkdownChange(markdown + `${before}${fallback}${after}`);
        return;
      }
      const start = el.selectionStart ?? markdown.length;
      const end = el.selectionEnd ?? markdown.length;
      const sel = markdown.slice(start, end) || fallback;
      const next = markdown.slice(0, start) + before + sel + after + markdown.slice(end);
      onMarkdownChange(next);
      requestAnimationFrame(() => {
        el.focus();
        el.setSelectionRange(start + before.length, start + before.length + sel.length);
      });
    };

    const commitCandidate = (word: string, trailing = " ") => {
      const romanKey = imeBuffer.trim();
      insertAtCaret(word + trailing);
      if (activeScheme !== "en") {
        tauriApi.indicLearnWord(activeScheme, romanKey, word).catch(() => {});
        onLearnedWord?.(word);
      }
      setImeBuffer("");
      setCandidates([]);
      setActiveCandIdx(0);
    };

    const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
      if (!imeEnabled || activeScheme === "en") return;
      if (e.metaKey || e.ctrlKey || e.altKey) return;

      if (/^[a-zA-Z~_^]$/.test(e.key)) {
        e.preventDefault();
        setImeBuffer((b) => b + e.key);
        return;
      }
      if (!imeBuffer) return;

      if (e.key === "Backspace") {
        e.preventDefault();
        setImeBuffer((b) => b.slice(0, -1));
      } else if (e.key === "Escape") {
        e.preventDefault();
        insertAtCaret(imeBuffer);
        setImeBuffer("");
        setCandidates([]);
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        setActiveCandIdx((i) => Math.min(Math.max(0, candidates.length - 1), i + 1));
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        setActiveCandIdx((i) => Math.max(0, i - 1));
      } else if (e.key === " " || e.key === "Enter") {
        e.preventDefault();
        const picked = candidates[activeCandIdx]?.word ?? imeBuffer;
        commitCandidate(picked, e.key === "Enter" ? "\n" : " ");
      } else if (/^[1-9]$/.test(e.key)) {
        const idx = Number(e.key) - 1;
        if (candidates[idx]) {
          e.preventDefault();
          commitCandidate(candidates[idx].word, " ");
        }
      }
    };

    const findRegex = useMemo(() => {
      if (!findQuery) return null;
      const escaped = findQuery.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      const pat = wholeWord ? `\\b${escaped}\\b` : escaped;
      return new RegExp(pat, caseSensitive ? "g" : "gi");
    }, [findQuery, wholeWord, caseSensitive]);

    const matchCount = useMemo(() => {
      if (!findRegex) return 0;
      return (markdown.match(findRegex) || []).length;
    }, [markdown, findRegex]);

    const globalHits = useMemo(() => {
      if (!globalMode || !findQuery.trim()) return [];
      const q = findQuery.toLowerCase();
      return allNotes
        .filter((n) => !n.payload.trashed)
        .filter(
          (n) =>
            n.payload.title.toLowerCase().includes(q) ||
            (n.payload.preview_snippet || "").toLowerCase().includes(q)
        )
        .slice(0, 10);
    }, [globalMode, findQuery, allNotes]);

    const stats = useMemo(() => {
      const clean = markdown.replace(/%%[\s\S]*?%%/g, "").replace(/\+\+[\s\S]*?\+\+/g, "");
      const words = clean.trim() ? clean.trim().split(/\s+/).length : 0;
      const chars = clean.length;
      const sentences = (clean.match(/[.!?।]/g) || []).length || (words > 0 ? 1 : 0);
      const readMin = (words / 200).toFixed(1);
      return { words, chars, sentences, readMin };
    }, [markdown]);

    if (webHostAvailable) {
      return (
        <div className="h-full w-full overflow-hidden rounded border bg-white">
          <iframe
            src="/notes-engine/index.html?host=parent"
            title="MCraft Prepare Notes Canvas"
            className="h-full w-full border-0"
            allow="fullscreen; clipboard-read; clipboard-write"
          />
        </div>
      );
    }

    const previewUrl =
      previewPath && isTauriRuntime() ? `${convertFileSrc(previewPath)}?t=${Date.now()}` : null;

    return (
      <div
        style={{ backgroundColor: theme.canvasBg, color: theme.text }}
        className="flex h-full min-h-0 flex-col"
      >
        {/* Conditional Multi-Tab Strip (hidden for single-note sessions) */}
        {openTabIds.length > 1 && (
        <div
          style={{ backgroundColor: theme.sidebarBg, borderColor: theme.border }}
          className="flex items-center gap-1 overflow-x-auto border-b px-2 py-1 text-[11px]"
        >
          {openTabIds.map((tid) => {
            const rec = allNotes.find((n) => n.id === tid);
            if (!rec) return null;
            const active = tid === noteId;
            return (
              <div
                key={tid}
                onClick={() => onSelectTab(tid)}
                style={{
                  backgroundColor: active ? theme.paneBg : "transparent",
                  borderColor: active ? theme.border : "transparent",
                  color: active ? theme.text : theme.muted,
                }}
                className="group flex max-w-[180px] cursor-pointer items-center gap-1.5 rounded-t border px-2.5 py-1"
              >
                <span className="truncate font-medium">{rec.payload.title}</span>
                {openTabIds.length > 1 && (
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onCloseTab(tid);
                    }}
                    className="opacity-50 hover:opacity-100"
                  >
                    <X className="h-3 w-3" />
                  </button>
                )}
              </div>
            );
          })}
          <div className="ml-auto flex items-center gap-1 shrink-0">
            <button
              type="button"
              onClick={() => setRightPane((p) => (p === "preview" ? "none" : "preview"))}
              style={{
                backgroundColor: rightPane === "preview" ? theme.accentSoft : "transparent",
                color: rightPane === "preview" ? theme.accent : theme.muted,
              }}
              className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[10px] font-medium"
              title="Toggle WordCraft Print Preview"
            >
              <Eye className="h-3 w-3" /> Print View
            </button>
            <button
              type="button"
              onClick={() => {
                updateRightPane(rightPane === "split" ? "none" : "split");
              }}
              style={{
                backgroundColor: rightPane === "split" ? theme.accentSoft : "transparent",
                color: rightPane === "split" ? theme.accent : theme.muted,
              }}
              className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[10px] font-medium"
              title="Side-by-Side Split View"
            >
              <Columns2 className="h-3 w-3" /> Split
            </button>
          </div>
        </div>
        )}

        {/* Formatting Toolbar */}
        {typography.showToolbar && (
          <div
            style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
            className="flex flex-wrap items-center gap-1 border-b px-2.5 py-1 text-[11px]"
          >
            <button type="button" onClick={() => wrapSelection("# ", "", "Heading")} className="rounded px-1.5 py-0.5 font-bold hover:bg-black/5">H1</button>
            <button type="button" onClick={() => wrapSelection("## ", "", "Subheading")} className="rounded px-1.5 py-0.5 font-bold hover:bg-black/5">H2</button>
            <button type="button" onClick={() => wrapSelection("**", "**")} className="rounded p-1 hover:bg-black/5" title="Bold"><Bold className="h-3.5 w-3.5" /></button>
            <button type="button" onClick={() => wrapSelection("*", "*")} className="rounded p-1 hover:bg-black/5" title="Italic"><Italic className="h-3.5 w-3.5" /></button>
            <button type="button" onClick={() => wrapSelection("`", "`", "code")} className="rounded p-1 hover:bg-black/5" title="Inline Code"><Code className="h-3.5 w-3.5" /></button>
            <button type="button" onClick={() => wrapSelection("> ", "", "Quote")} className="rounded p-1 hover:bg-black/5" title="Quote"><Quote className="h-3.5 w-3.5" /></button>
            <button type="button" onClick={() => wrapSelection("- ", "", "Item")} className="rounded p-1 hover:bg-black/5" title="Bullet List"><List className="h-3.5 w-3.5" /></button>
            <button type="button" onClick={() => wrapSelection("==", "==", "highlight")} className="rounded p-1 hover:bg-black/5" title="Highlight"><Highlighter className="h-3.5 w-3.5" /></button>
            <button type="button" onClick={() => wrapSelection("%%", "%%", "comment")} className="rounded p-1 hover:bg-black/5" title="Inline Comment (stripped on export)"><MessageSquare className="h-3.5 w-3.5" /></button>
            <button type="button" onClick={() => wrapSelection("[[", "]]", "Note Title")} className="rounded p-1 hover:bg-black/5" title="Wiki-Link"><Link2 className="h-3.5 w-3.5" /></button>
            <button type="button" onClick={() => insertAtCaret("\n$$\nE = mc^2\n$$\n")} className="rounded p-1 hover:bg-black/5" title="LaTeX Equation"><Sigma className="h-3.5 w-3.5" /></button>
            <button type="button" onClick={() => setShowTable(true)} className="rounded p-1 hover:bg-black/5" title="Insert Table"><Table2 className="h-3.5 w-3.5" /></button>
            <button type="button" onClick={() => setShowSmartPaste(true)} className="rounded p-1 hover:bg-black/5" title="Smart Paste"><ClipboardPaste className="h-3.5 w-3.5" /></button>
            <button type="button" onClick={() => setShowFind((p) => !p)} className="rounded p-1 hover:bg-black/5" title="Find & Replace (Cmd/Ctrl+F)"><Search className="h-3.5 w-3.5" /></button>
            {onOpenProof && (
              <button
                type="button"
                onClick={onOpenProof}
                style={{
                  borderColor: proofIssueCount > 0 ? theme.accent : theme.border,
                  color: proofIssueCount > 0 ? theme.accent : theme.text,
                  backgroundColor: proofIssueCount > 0 ? theme.accentSoft : "transparent",
                }}
                className="inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[10px] font-medium hover:opacity-85"
                title="Open Harper Offline Grammar Checker"
              >
                <ShieldCheck className="h-3 w-3" />
                Harper{proofIssueCount > 0 ? ` (${proofIssueCount})` : ""}
              </button>
            )}
            {onSelectionReverse && (
              <button
                type="button"
                onClick={() => {
                  const el = textareaRef.current;
                  if (!el) return;
                  const sel = el.value.slice(el.selectionStart, el.selectionEnd).trim();
                  if (sel) onSelectionReverse(sel);
                }}
                style={{ borderColor: theme.border }}
                className="ml-auto rounded border px-2 py-0.5 text-[10px] hover:bg-black/5"
                title="Convert selected Indic text to phonetic English guide"
              >
                Phonetic Guide
              </button>
            )}
          </div>
        )}

        {/* Find & Replace Bar */}
        {showFind && (
          <div
            style={{ backgroundColor: theme.sidebarBg, borderColor: theme.border }}
            className="space-y-1.5 border-b px-3 py-2 text-[11px]"
          >
            <div className="flex flex-wrap items-center gap-1.5">
              <input
                autoFocus
                value={findQuery}
                onChange={(e) => setFindQuery(e.target.value)}
                placeholder="Find…"
                style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                className="w-40 rounded border px-2 py-1 outline-none"
              />
              <input
                value={replaceQuery}
                onChange={(e) => setReplaceQuery(e.target.value)}
                placeholder="Replace with…"
                style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                className="w-40 rounded border px-2 py-1 outline-none"
              />
              <span className="font-mono text-[10px] opacity-70">{matchCount} hits</span>
              <label className="inline-flex items-center gap-1 text-[10px]">
                <input type="checkbox" checked={wholeWord} onChange={(e) => setWholeWord(e.target.checked)} /> Whole
              </label>
              <label className="inline-flex items-center gap-1 text-[10px]">
                <input type="checkbox" checked={caseSensitive} onChange={(e) => setCaseSensitive(e.target.checked)} /> Case
              </label>
              <label className="inline-flex items-center gap-1 text-[10px]">
                <input type="checkbox" checked={globalMode} onChange={(e) => setGlobalMode(e.target.checked)} /> Global
              </label>
              <button
                type="button"
                disabled={!findRegex}
                onClick={() => {
                  if (findRegex) onMarkdownChange(markdown.replace(findRegex, replaceQuery));
                }}
                style={{ backgroundColor: theme.accent }}
                className="rounded px-2 py-1 text-[10px] font-medium text-white disabled:opacity-40"
              >
                Replace All
              </button>
              <button type="button" onClick={() => setShowFind(false)} className="ml-auto">
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
            {globalMode && globalHits.length > 0 && (
              <div className="flex flex-wrap gap-1">
                {globalHits.map((g) => (
                  <button
                    key={g.id}
                    type="button"
                    onClick={() => onSelectTab(g.id)}
                    style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                    className="rounded-full border px-2 py-0.5 text-[10px] hover:opacity-80"
                  >
                    {g.payload.title}
                  </button>
                ))}
              </div>
            )}
          </div>
        )}

        {/* Live Pure-Rust Indic Candidate Strip */}
        {imeEnabled && activeScheme !== "en" && imeBuffer && (
          <div className="px-3 pt-2">
            <IndicImeOverlay
              langCode={activeScheme}
              buffer={imeBuffer}
              candidates={candidates}
              activeIndex={activeCandIdx}
              onPick={(w) => commitCandidate(w, " ")}
              onCancel={() => {
                insertAtCaret(imeBuffer);
                setImeBuffer("");
                setCandidates([]);
              }}
            />
          </div>
        )}

        {/* Editor Canvas + Optional Right Pane */}
        <div
          className={`grid flex-1 min-h-0 ${
            rightPane === "none" ? "grid-cols-1" : "grid-cols-1 lg:grid-cols-2"
          }`}
        >
          {/* Main Centered Column Canvas with Grammarly-style Red/Blue Wavy Underlines */}
          <div className="relative flex flex-1 min-h-0 justify-center overflow-hidden">
            {/* Scroll-synced mirrored underline backdrop (transparent text, crisp wavy lines) */}
            <div
              ref={backdropRef}
              aria-hidden="true"
              dir={isRtlLanguage(activeScheme) ? "rtl" : "auto"}
              style={{
                maxWidth: `${typography.columnWidth}px`,
                fontSize: `${typography.fontSize}px`,
                lineHeight: typography.lineSpacing,
                color: "transparent",
                fontFamily: typography.monospace
                  ? "var(--font-mono)"
                  : "var(--font-sans)",
                paddingTop: typography.typewriterMode ? "28vh" : "24px",
                paddingBottom: typography.typewriterMode ? "42vh" : "48px",
              }}
              className="pointer-events-none absolute inset-y-0 left-1/2 h-full w-full -translate-x-1/2 overflow-hidden whitespace-pre-wrap break-words px-6 select-none"
            >
              {markdown.split("\n").map((lineText, idx) => {
                const lineIss = issuesByLine.get(idx + 1);
                if (!lineIss || lineIss.length === 0) {
                  return (
                    <React.Fragment key={idx}>
                      {lineText || "\u200b"}
                      {"\n"}
                    </React.Fragment>
                  );
                }
                const segs = buildLineHighlightSegments(lineText, lineIss);
                return (
                  <React.Fragment key={idx}>
                    {segs.map((seg, si) =>
                      seg.tone ? (
                        <span
                          key={si}
                          style={{
                            textDecorationLine: "underline",
                            textDecorationStyle: "wavy",
                            textDecorationThickness: "1.5px",
                            textUnderlineOffset: "3px",
                            textDecorationColor:
                              seg.tone === "spelling" ? "#DC2626" : "#2563EB",
                            backgroundColor:
                              seg.tone === "spelling"
                                ? "rgba(220, 38, 38, 0.08)"
                                : "rgba(37, 99, 235, 0.08)",
                            borderRadius: "2px",
                          }}
                        >
                          {seg.text}
                        </span>
                      ) : (
                        <React.Fragment key={si}>{seg.text}</React.Fragment>
                      )
                    )}
                    {"\n"}
                  </React.Fragment>
                );
              })}
            </div>

            <textarea
              ref={textareaRef}
              spellCheck={false}
              dir={isRtlLanguage(activeScheme) ? "rtl" : "auto"}
              value={markdown}
              onScroll={(e) => {
                if (backdropRef.current) {
                  backdropRef.current.scrollTop = e.currentTarget.scrollTop;
                }
              }}
              onChange={(e) => {
                const val = e.target.value;
                onMarkdownChange(val);
                onEditorTyping?.();
                const pos = e.target.selectionStart ?? val.length;
                const before = pos > 0 ? val[pos - 1] : "";
                const prev = pos > 1 ? val[pos - 2] : "\n";
                if (before === "/" && (prev === "\n" || prev === " " || pos === 1)) {
                  setSlashOpen(true);
                  setSlashIdx(0);
                } else if (slashOpen) {
                  setSlashOpen(false);
                }
              }}
              onSelect={(e) => {
                const el = e.currentTarget;
                setHasSelection((el.selectionEnd ?? 0) > (el.selectionStart ?? 0));
              }}
              onKeyDown={(e) => {
                if (slashOpen) {
                  if (e.key === "ArrowDown") {
                    e.preventDefault();
                    setSlashIdx((i) => (i + 1) % SLASH_COMMANDS.length);
                    return;
                  }
                  if (e.key === "ArrowUp") {
                    e.preventDefault();
                    setSlashIdx((i) => (i - 1 + SLASH_COMMANDS.length) % SLASH_COMMANDS.length);
                    return;
                  }
                  if (e.key === "Escape") {
                    e.preventDefault();
                    setSlashOpen(false);
                    return;
                  }
                  if (e.key === "Enter") {
                    e.preventDefault();
                    const cmd = SLASH_COMMANDS[slashIdx];
                    const el = textareaRef.current;
                    if (el && el.selectionStart > 0 && markdown[el.selectionStart - 1] === "/") {
                      const next = markdown.slice(0, el.selectionStart - 1) + markdown.slice(el.selectionStart);
                      onMarkdownChange(next);
                    }
                    setSlashOpen(false);
                    if (cmd.id === "h1") wrapSelection("# ", "", "Heading");
                    else if (cmd.id === "h2") wrapSelection("## ", "", "Subheading");
                    else if (cmd.id === "bullet") wrapSelection("- ", "", "Item");
                    else if (cmd.id === "quote") wrapSelection("> ", "", "Quote");
                    else if (cmd.id === "latex") insertAtCaret("\n$$\nE = mc^2\n$$\n");
                    else if (cmd.id === "jsxgraph") setShowJsxGraph(true);
                    else if (cmd.id === "table") setShowTable(true);
                    else if (cmd.id === "comment") wrapSelection("%%", "%%", "comment");
                    else if (cmd.id === "paste") setShowSmartPaste(true);
                    else if (cmd.id === "wikilink") wrapSelection("[[", "]]", "Note Title");
                    return;
                  }
                }
                handleKeyDown(e);
              }}
              style={{
                maxWidth: `${typography.columnWidth}px`,
                fontSize: `${typography.fontSize}px`,
                lineHeight: typography.lineSpacing,
                color: theme.text,
                fontFamily: typography.monospace
                  ? "var(--font-mono)"
                  : "var(--font-sans)",
                paddingTop: typography.typewriterMode ? "28vh" : "24px",
                paddingBottom: typography.typewriterMode ? "42vh" : "48px",
              }}
              placeholder={
                imeEnabled && activeScheme !== "en"
                  ? `Type phonetically in ${activeScheme.toUpperCase()} (e.g. namaste, namaskara)… Space/1–9 to commit, Esc for English.`
                  : `Start writing "${noteTitle}"… Supports headings, tables, LaTeX $$...$$, [[Wiki-Links]], %%comments%%, and ==highlights==.`
              }
              className="relative z-10 h-full w-full resize-none bg-transparent px-6 outline-none"
            />
          </div>

          {/* Right Pane: Live KaTeX Preview / Print Layout Preview */}
          {rightPane === "preview" && (
            <div
              style={{ borderColor: theme.border, backgroundColor: theme.sidebarBg }}
              className="flex flex-col min-h-0 border-l overflow-hidden"
            >
              <div
                style={{ borderColor: theme.border }}
                className="flex items-center justify-between gap-2 border-b px-3 py-1.5 text-[11px]"
              >
                <div className="flex items-center gap-1">
                  <div
                    className="flex rounded border p-0.5 text-[10px] font-medium"
                    style={{ borderColor: theme.border, backgroundColor: theme.paneBg }}
                  >
                    <button
                      type="button"
                      onClick={() => setPreviewMode("live")}
                      className="rounded px-2 py-0.5 transition"
                      style={{
                        backgroundColor: previewMode === "live" ? theme.accentSoft : "transparent",
                        color: previewMode === "live" ? theme.accent : theme.muted,
                      }}
                    >
                      Live
                    </button>
                    <button
                      type="button"
                      onClick={() => setPreviewMode("print")}
                      className="rounded px-2 py-0.5 transition"
                      style={{
                        backgroundColor: previewMode === "print" ? theme.accentSoft : "transparent",
                        color: previewMode === "print" ? theme.accent : theme.muted,
                      }}
                    >
                      Print
                    </button>
                  </div>
                  <span className="hidden sm:inline opacity-65 text-[10px]">
                    {previewMode === "live" ? "KaTeX Equations" : "WordCraft DOCX"}
                  </span>
                </div>
                {previewMode === "print" && (
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      disabled={previewPage <= 1}
                      onClick={() => onChangePreviewPage(Math.max(1, previewPage - 1))}
                      className="rounded border px-1 disabled:opacity-40"
                      style={{ borderColor: theme.border }}
                    >
                      <ChevronLeft className="h-3 w-3" />
                    </button>
                    <span className="font-mono text-[10px]">
                      p.{previewPage}/{Math.max(1, pageCount)}
                    </span>
                    <button
                      type="button"
                      disabled={previewPage >= pageCount}
                      onClick={() => onChangePreviewPage(Math.min(pageCount, previewPage + 1))}
                      className="rounded border px-1 disabled:opacity-40"
                      style={{ borderColor: theme.border }}
                    >
                      <ChevronRight className="h-3 w-3" />
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={onRefreshPreview}
                      style={{ backgroundColor: theme.accent }}
                      className="rounded px-2 py-0.5 text-[10px] font-medium text-white disabled:opacity-50"
                    >
                      Refresh
                    </button>
                  </div>
                )}
              </div>
              {previewMode === "live" ? (
                <div className="flex-1 min-h-0 overflow-hidden">
                  <NoteRichPreview
                    title={noteTitle}
                    markdown={markdown}
                    theme={theme}
                    typography={typography}
                  />
                </div>
              ) : (
                <div className="relative flex flex-1 min-h-0 items-start justify-center overflow-auto p-4">
                  {busy && (
                    <div className="absolute right-3 top-3 inline-flex items-center gap-1 rounded-full border bg-white px-2.5 py-1 text-[10px] text-zinc-800 shadow">
                      <Loader2 className="h-3 w-3 animate-spin" /> Rendering…
                    </div>
                  )}
                  {previewUrl ? (
                    <img
                      src={previewUrl}
                      alt={`Page ${previewPage}`}
                      className="w-full max-w-xl rounded border bg-white shadow-md"
                    />
                  ) : (
                    <div className="flex h-full flex-col items-center justify-center text-center text-xs opacity-60">
                      <FileText className="mb-2 h-8 w-8 opacity-40" />
                      <p>Save or click <strong>Refresh</strong> to render Print Preview.</p>
                    </div>
                  )}
                </div>
              )}
            </div>
          )}

          {/* Right Pane: Split View (Secondary Note) */}
          {rightPane === "split" && (
            <div
              style={{ borderColor: theme.border, backgroundColor: theme.paneBg }}
              className="flex flex-col min-h-0 border-l overflow-hidden"
            >
              <div
                style={{ borderColor: theme.border, backgroundColor: theme.sidebarBg }}
                className="flex items-center gap-2 border-b px-3 py-1.5 text-[11px]"
              >
                <span className="font-medium opacity-75">Split Note:</span>
                <select
                  value={splitNoteId}
                  onChange={(e) => setSplitNoteId(e.target.value)}
                  style={{ backgroundColor: theme.paneBg, borderColor: theme.border, color: theme.text }}
                  className="flex-1 rounded border px-2 py-0.5 text-[11px] outline-none"
                >
                  {allNotes
                    .filter((n) => !n.payload.trashed)
                    .map((n) => (
                      <option key={n.id} value={n.id}>
                        {n.payload.title}
                      </option>
                    ))}
                </select>
              </div>
              <textarea
                value={splitMarkdown}
                onChange={(e) => {
                  const val = e.target.value;
                  setSplitMarkdown(val);
                  if (splitNoteId) {
                    tauriApi.savePreparedNoteMarkdown(splitNoteId, val).catch(() => {});
                  }
                }}
                style={{
                  fontSize: `${Math.max(12, typography.fontSize - 1)}px`,
                  lineHeight: typography.lineSpacing,
                  color: theme.text,
                }}
                className="flex-1 resize-none bg-transparent p-5 outline-none"
              />
            </div>
          )}
        </div>

        {/* Bottom Status Bar */}
        <footer
          style={{ backgroundColor: theme.sidebarBg, borderColor: theme.border, color: theme.muted }}
          className="flex items-center justify-between border-t px-3 py-1 text-[10px]"
        >
          <span>
            {stats.words} words • {stats.chars} chars • {stats.sentences} sentences • ~{stats.readMin} min read
          </span>
          <span className="flex items-center gap-2">
            {onOpenProof && (
              <button
                type="button"
                onClick={onOpenProof}
                className="inline-flex items-center gap-1.5 hover:underline"
                title="Open Spell & Grammar Check (Red = spelling, Blue = grammar/style)"
              >
                <ShieldCheck className="h-3 w-3" />
                {proofIssueCount > 0 ? (
                  <span className="inline-flex items-center gap-1.5">
                    {spellingCount > 0 && (
                      <span className="inline-flex items-center gap-1 font-medium text-red-600 dark:text-red-400">
                        <span className="h-1.5 w-1.5 rounded-full bg-red-600 dark:bg-red-400" />
                        {spellingCount} spelling
                      </span>
                    )}
                    {grammarCount > 0 && (
                      <span className="inline-flex items-center gap-1 font-medium text-blue-600 dark:text-blue-400">
                        <span className="h-1.5 w-1.5 rounded-full bg-blue-600 dark:bg-blue-400" />
                        {grammarCount} grammar
                      </span>
                    )}
                  </span>
                ) : (
                  <span>Spell &amp; Grammar: Clean</span>
                )}
              </button>
            )}
            {imeEnabled && activeScheme !== "en" && (
              <span style={{ color: theme.accent }} className="font-mono font-bold">
                IME: {activeScheme.toUpperCase()} ON (⌘⇧L)
              </span>
            )}
            <span>Edited {noteUpdatedAt.slice(0, 16).replace("T", " ")}</span>
          </span>
        </footer>

        <SelectionFormatBar
          theme={theme}
          visible={hasSelection && !typography.showToolbar}
          onWrap={(p, s, fb) => wrapSelection(p, s, fb)}
          onPhoneticGuide={
            onSelectionReverse
              ? () => {
                  const el = textareaRef.current;
                  if (!el) return;
                  const sel = el.value.slice(el.selectionStart, el.selectionEnd).trim();
                  if (sel) onSelectionReverse(sel);
                }
              : undefined
          }
          onLookupDict={
            onLookupDict
              ? () => {
                  const el = textareaRef.current;
                  if (!el) return;
                  const sel = el.value.slice(el.selectionStart, el.selectionEnd).trim();
                  if (sel) onLookupDict(sel);
                }
              : undefined
          }
        />

        <SlashInsertMenu
          theme={theme}
          open={slashOpen}
          activeIndex={slashIdx}
          onClose={() => setSlashOpen(false)}
          onSelect={(id) => {
            const el = textareaRef.current;
            if (el && el.selectionStart > 0 && markdown[el.selectionStart - 1] === "/") {
              const next = markdown.slice(0, el.selectionStart - 1) + markdown.slice(el.selectionStart);
              onMarkdownChange(next);
            }
            setSlashOpen(false);
            if (id === "h1") wrapSelection("# ", "", "Heading");
            else if (id === "h2") wrapSelection("## ", "", "Subheading");
            else if (id === "bullet") wrapSelection("- ", "", "Item");
            else if (id === "quote") wrapSelection("> ", "", "Quote");
            else if (id === "latex") insertAtCaret("\n$$\nE = mc^2\n$$\n");
            else if (id === "jsxgraph") setShowJsxGraph(true);
            else if (id === "table") setShowTable(true);
            else if (id === "comment") wrapSelection("%%", "%%", "comment");
            else if (id === "paste") setShowSmartPaste(true);
            else if (id === "wikilink") wrapSelection("[[", "]]", "Note Title");
          }}
        />

        {showTable && (
          <TableBuilderModal
            onInsert={(tbl) => insertAtCaret(tbl)}
            onClose={() => setShowTable(false)}
          />
        )}
        {showSmartPaste && (
          <SmartPasteModal
            onInsert={(txt) => insertAtCaret(txt)}
            onClose={() => setShowSmartPaste(false)}
          />
        )}
        <JsxGraphStudioModal
          open={showJsxGraph}
          onClose={() => setShowJsxGraph(false)}
          onSave={(result) => {
            const jsonBlock = `\n\`\`\`jsxgraph\n${JSON.stringify(result.spec)}\n\`\`\`\n`;
            insertAtCaret(jsonBlock);
            setRightPane("preview");
          }}
        />
      </div>
    );
  }
);
WordCraftHost.displayName = "WordCraftHost";
