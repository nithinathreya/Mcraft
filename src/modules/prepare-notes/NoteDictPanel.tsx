import React, { useCallback, useEffect, useState } from "react";
import {
  BookOpen,
  BookmarkPlus,
  History,
  Loader2,
  Plus,
  Quote,
  Search,
  BookPlus,
} from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";
import { sanitizeHtmlForRender } from "@/utils/sanitizeHtml";
import type {
  StarDictLookupEntry,
  StarDictPackRecord,
  StarDictSuggestion,
} from "@/lib/types";
import type { EditorThemePalette } from "./noteThemes";

interface NoteDictPanelProps {
  theme: EditorThemePalette;
  defaultLang: string;
  externalQuery?: string | null;
  onInsertAtCaret?: (text: string) => void;
  onInsertFootnote?: (headword: string, meaning: string, bookname: string) => void;
  onOpenPackManager?: () => void;
  onNotice: (msg: string) => void;
}

function conciseMeaning(plain: string): string {
  const oneLine = plain.replace(/\s+/g, " ").trim();
  if (oneLine.length <= 140) return oneLine;
  return `${oneLine.slice(0, 137).trimEnd()}…`;
}

export const NoteDictPanel: React.FC<NoteDictPanelProps> = ({
  theme,
  defaultLang,
  externalQuery,
  onInsertAtCaret,
  onInsertFootnote,
  onOpenPackManager,
  onNotice,
}) => {
  const [query, setQuery] = useState(externalQuery ?? "");
  const [langFilter, setLangFilter] = useState<string>("all");
  const [packs, setPacks] = useState<StarDictPackRecord[]>([]);
  const [suggestions, setSuggestions] = useState<StarDictSuggestion[]>([]);
  const [entries, setEntries] = useState<StarDictLookupEntry[]>([]);
  const [recent, setRecent] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [searched, setSearched] = useState(false);

  useEffect(() => {
    tauriApi.stardictListInstalledPacks().then(setPacks).catch(() => {});
  }, []);

  const runLookup = useCallback(
    async (term: string, lc?: string) => {
      const cleaned = term.trim();
      if (!cleaned) {
        setEntries([]);
        setSearched(false);
        return;
      }
      setBusy(true);
      setSearched(true);
      setSuggestions([]);
      try {
        const res = await tauriApi.stardictLookupWord(
          cleaned,
          (lc ?? langFilter) === "all" ? null : (lc ?? langFilter),
          15
        );
        setEntries(res);
        setRecent((prev) => [cleaned, ...prev.filter((w) => w !== cleaned)].slice(0, 15));
      } catch {
        setEntries([]);
      } finally {
        setBusy(false);
      }
    },
    [langFilter]
  );

  // Sync external selection lookup (⌘⇧D)
  useEffect(() => {
    if (externalQuery && externalQuery.trim()) {
      setQuery(externalQuery.trim());
      runLookup(externalQuery.trim());
    }
  }, [externalQuery, runLookup]);

  // Prefix autocomplete debounce
  useEffect(() => {
    const trimmed = query.trim();
    if (!trimmed || trimmed.length < 1) {
      setSuggestions([]);
      return;
    }
    let cancelled = false;
    const t = window.setTimeout(async () => {
      try {
        const res = await tauriApi.stardictSuggestHeadwords(
          trimmed,
          langFilter === "all" ? null : langFilter,
          8
        );
        if (!cancelled) setSuggestions(res);
      } catch {
        if (!cancelled) setSuggestions([]);
      }
    }, 120);
    return () => {
      cancelled = true;
      window.clearTimeout(t);
    };
  }, [query, langFilter]);

  const handleTeach = async (entry: StarDictLookupEntry) => {
    const lc = entry.lang_code || defaultLang || "kn";
    try {
      await tauriApi.indicLearnWord(lc, entry.phonetic_guide || "", entry.headword);
      onNotice(`Taught "${entry.headword}" to IME & Proofreader (${lc.toUpperCase()}).`);
    } catch {
      onNotice(`Failed to teach "${entry.headword}".`);
    }
  };

  const uniquePackLangs = Array.from(new Set(packs.filter((p) => p.enabled).map((p) => p.lang_code)));

  return (
    <div className="space-y-3 text-xs">
      <div className="flex items-center justify-between text-[10px]">
        <span className="inline-flex items-center gap-1 font-semibold opacity-80">
          <BookOpen className="h-3.5 w-3.5" style={{ color: theme.accent }} />
          Indic StarDict Reference
        </span>
        {onOpenPackManager && (
          <button
            type="button"
            onClick={onOpenPackManager}
            className="font-medium hover:underline"
            style={{ color: theme.accent }}
          >
            Manage Packs ({packs.length})
          </button>
        )}
      </div>

      {/* Search Form */}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          runLookup(query);
        }}
        className="space-y-1.5"
      >
        <div className="flex gap-1">
          <div className="relative flex-1 min-w-0">
            <Search className="pointer-events-none absolute left-2 top-1.5 h-3.5 w-3.5 opacity-50" />
            <input
              dir="auto"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Look up word (⌘⇧D)…"
              style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
              className="w-full rounded border py-1 pl-7 pr-2 text-[11px] outline-none"
            />
          </div>
          <button
            type="submit"
            disabled={busy}
            style={{ backgroundColor: theme.accent }}
            className="rounded px-2.5 py-1 text-[10px] font-medium text-white disabled:opacity-50"
          >
            {busy ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : "Go"}
          </button>
        </div>

        {uniquePackLangs.length > 0 && (
          <select
            value={langFilter}
            onChange={(e) => {
              setLangFilter(e.target.value);
              if (query.trim()) runLookup(query, e.target.value);
            }}
            style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
            className="w-full rounded border px-2 py-1 text-[10px]"
          >
            <option value="all">All Installed Packs ({packs.filter((p) => p.enabled).length})</option>
            {uniquePackLangs.map((lc) => (
              <option key={lc} value={lc}>
                {lc.toUpperCase()} only
              </option>
            ))}
          </select>
        )}
      </form>

      {/* Prefix Autocomplete */}
      {suggestions.length > 0 && entries.length === 0 && (
        <div
          style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
          className="rounded border p-1 space-y-0.5"
        >
          {suggestions.map((s) => (
            <button
              key={`${s.lang_code}_${s.headword}`}
              type="button"
              onClick={() => {
                setQuery(s.headword);
                runLookup(s.headword, s.lang_code);
              }}
              className="flex w-full items-center justify-between rounded px-2 py-1 text-left text-[11px] hover:bg-black/5"
            >
              <span dir="auto" className="truncate font-medium">
                {s.headword}
              </span>
              <span className="font-mono text-[9px] uppercase opacity-55">{s.lang_code}</span>
            </button>
          ))}
        </div>
      )}

      {/* No packs installed empty state */}
      {packs.length === 0 && (
        <div
          style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
          className="rounded border border-dashed p-3 text-center text-[11px] space-y-2"
        >
          <p className="opacity-75">
            No offline StarDict packs installed yet. Install <strong>indic-dict</strong> packs for
            Kannada, Hindi, Sanskrit, Tamil &amp; more.
          </p>
          {onOpenPackManager && (
            <button
              type="button"
              onClick={onOpenPackManager}
              style={{ backgroundColor: theme.accent }}
              className="rounded px-2.5 py-1 text-[10px] font-medium text-white"
            >
              Install StarDict Packs
            </button>
          )}
        </div>
      )}

      {/* Lookup Results */}
      {searched && !busy && entries.length === 0 && packs.length > 0 && (
        <p className="rounded border border-dashed p-2.5 text-center text-[11px] opacity-65" style={{ borderColor: theme.border }}>
          No entry found for &ldquo;{query}&rdquo;.
        </p>
      )}

      {entries.length > 0 && (
        <div className="space-y-2">
          {entries.map((entry, idx) => {
            const shortDef = conciseMeaning(entry.plain_text);
            return (
              <div
                key={`${entry.pack_id}_${entry.headword}_${idx}`}
                style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                className="rounded border p-2.5 space-y-1.5"
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <p dir="auto" className="text-xs font-bold">
                      {entry.headword}
                    </p>
                    {entry.phonetic_guide && (
                      <p className="font-mono text-[10px] opacity-65">/{entry.phonetic_guide}/</p>
                    )}
                  </div>
                  <div className="flex flex-col items-end gap-0.5 shrink-0">
                    <span className="rounded bg-black/5 px-1.5 py-0.5 text-[9px] font-medium opacity-75">
                      {entry.bookname}
                    </span>
                    {entry.matched_via !== "exact" && (
                      <span
                        className="rounded px-1.5 py-0.5 text-[8px] font-semibold uppercase"
                        style={{ backgroundColor: theme.accentSoft, color: theme.accent }}
                      >
                        {entry.matched_via === "stem_fallback" ? "stem" : "synonym"}
                      </span>
                    )}
                  </div>
                </div>

                {/* Definition HTML (sanitized by Rust ammonia) */}
                <div
                  dir="auto"
                  className="text-[11px] leading-relaxed opacity-90 [&_p]:mb-1 [&_b]:font-semibold [&_strong]:font-semibold [&_em]:italic"
                  dangerouslySetInnerHTML={{ __html: sanitizeHtmlForRender(entry.safe_html) }}
                />

                {/* Clickable synonyms */}
                {entry.synonyms.length > 0 && (
                  <div className="flex flex-wrap gap-1 pt-0.5">
                    {entry.synonyms.slice(0, 6).map((syn) => (
                      <button
                        key={syn}
                        type="button"
                        onClick={() => {
                          setQuery(syn);
                          runLookup(syn, entry.lang_code);
                        }}
                        className="rounded-full border px-1.5 py-0.5 text-[9px] hover:opacity-100 opacity-75"
                        style={{ borderColor: theme.border }}
                      >
                        {syn}
                      </button>
                    ))}
                  </div>
                )}

                {/* 1-Click Authoring Actions */}
                <div className="flex flex-wrap gap-1 border-t pt-1.5 text-[9px]" style={{ borderColor: theme.border }}>
                  {onInsertAtCaret && (
                    <button
                      type="button"
                      onClick={() => {
                        onInsertAtCaret(`${entry.headword} (${shortDef})`);
                        onNotice(`Inserted inline meaning for "${entry.headword}".`);
                      }}
                      className="inline-flex items-center gap-0.5 rounded border px-1.5 py-0.5 hover:bg-black/5"
                      style={{ borderColor: theme.border }}
                      title="Insert word (meaning) at cursor"
                    >
                      <Plus className="h-2.5 w-2.5" /> Meaning
                    </button>
                  )}
                  {onInsertFootnote && (
                    <button
                      type="button"
                      onClick={() => {
                        onInsertFootnote(entry.headword, shortDef, entry.bookname);
                        onNotice(`Added footnote for "${entry.headword}".`);
                      }}
                      className="inline-flex items-center gap-0.5 rounded border px-1.5 py-0.5 hover:bg-black/5"
                      style={{ borderColor: theme.border }}
                      title="Insert Markdown footnote [^n]"
                    >
                      <BookmarkPlus className="h-2.5 w-2.5" /> Footnote
                    </button>
                  )}
                  {onInsertAtCaret && (
                    <button
                      type="button"
                      onClick={() => {
                        onInsertAtCaret(
                          `\n> **${entry.headword}**${entry.phonetic_guide ? ` *(${entry.phonetic_guide})*` : ""}: ${shortDef} — *${entry.bookname}*\n`
                        );
                        onNotice(`Inserted glossary block for "${entry.headword}".`);
                      }}
                      className="inline-flex items-center gap-0.5 rounded border px-1.5 py-0.5 hover:bg-black/5"
                      style={{ borderColor: theme.border }}
                      title="Insert glossary blockquote"
                    >
                      <Quote className="h-2.5 w-2.5" /> Glossary
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => handleTeach(entry)}
                    className="inline-flex items-center gap-0.5 rounded border px-1.5 py-0.5 font-medium hover:bg-black/5"
                    style={{ borderColor: theme.border, color: theme.accent }}
                    title="Boost word to Position #1 in IME & Proofreader"
                  >
                    <BookPlus className="h-2.5 w-2.5" /> Teach
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Recent Lookups */}
      {recent.length > 0 && (
        <div className="space-y-1 border-t pt-2" style={{ borderColor: theme.border }}>
          <p className="flex items-center gap-1 text-[9px] font-semibold uppercase opacity-60">
            <History className="h-3 w-3" /> Recent Lookups
          </p>
          <div className="flex flex-wrap gap-1">
            {recent.map((w) => (
              <button
                key={w}
                type="button"
                onClick={() => {
                  setQuery(w);
                  runLookup(w);
                }}
                style={{ borderColor: theme.border }}
                className="rounded border px-1.5 py-0.5 text-[10px] hover:bg-black/5"
              >
                {w}
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
