import React, { useCallback, useEffect, useState } from "react";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import {
  BookOpen,
  Download,
  Languages,
  Loader2,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type {
  IndicCandidate,
  IndicLanguageInfo,
  JsonDocument,
  NcertBookPayload,
} from "@/lib/types";
import { formatNoteError } from "@/modules/prepare-notes/notesBridge";
import { StarDictPacksPanel } from "./StarDictPacksPanel";

interface IndicDictionaryModalProps {
  initialLang: string;
  initialTab?: "lexicon" | "stardict";
  onClose: () => void;
  onNotice: (msg: string) => void;
}

export const IndicDictionaryModal: React.FC<IndicDictionaryModalProps> = ({
  initialLang,
  initialTab = "lexicon",
  onClose,
  onNotice,
}) => {
  const [modalTab, setModalTab] = useState<"lexicon" | "stardict">(initialTab);
  const [langCode, setLangCode] = useState(initialLang === "en" ? "hi" : initialLang);
  const [languages, setLanguages] = useState<IndicLanguageInfo[]>([]);
  const [learned, setLearned] = useState<IndicCandidate[]>([]);
  const [books, setBooks] = useState<JsonDocument<NcertBookPayload>[]>([]);
  const [selectedBookId, setSelectedBookId] = useState("");
  const [newRoman, setNewRoman] = useState("");
  const [newWord, setNewWord] = useState("");
  const [revInput, setRevInput] = useState("");
  const [revOutput, setRevOutput] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadData = useCallback(async (lc: string) => {
    try {
      const [list, words, ncert] = await Promise.all([
        tauriApi.indicListLanguages(),
        tauriApi.indicRecentLearned(lc, 1, 100),
        tauriApi.listNcertBooks(),
      ]);
      setLanguages(list);
      setLearned(words);
      setBooks(ncert);
      if (ncert[0]) setSelectedBookId((prev) => prev || ncert[0].id);
    } catch (err) {
      setError(formatNoteError(err));
    }
  }, []);

  useEffect(() => {
    loadData(langCode);
  }, [langCode, loadData]);

  const handleLearn = async () => {
    if (!newWord.trim()) return;
    setBusy(true);
    setError(null);
    try {
      await tauriApi.indicLearnWord(langCode, newRoman.trim(), newWord.trim());
      setNewRoman("");
      setNewWord("");
      await loadData(langCode);
      onNotice(`Saved "${newWord.trim()}" into encrypted SQLCipher dictionary (${langCode.toUpperCase()}).`);
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleUnlearn = async (word: string) => {
    setBusy(true);
    setError(null);
    try {
      await tauriApi.indicUnlearnWord(langCode, word);
      await loadData(langCode);
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleReverse = async () => {
    if (!revInput.trim()) return;
    setError(null);
    try {
      const res = await tauriApi.indicReverseTransliterate(langCode, revInput.trim());
      setRevOutput(res);
    } catch (err) {
      setError(formatNoteError(err));
    }
  };

  const handleImportGlossary = async () => {
    if (!isTauriRuntime()) return;
    try {
      const picked = await openDialog({
        multiple: false,
        filters: [{ name: "MCraft Indic Glossary (.tsv, .json)", extensions: ["tsv", "json"] }],
      });
      if (!picked || typeof picked !== "string") return;
      setBusy(true);
      const count = await tauriApi.indicImportGlossary(langCode, picked);
      await loadData(langCode);
      onNotice(`Imported ${count} entries into ${langCode.toUpperCase()} SQLCipher lexicon.`);
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleExportGlossary = async () => {
    if (!isTauriRuntime()) return;
    try {
      const picked = await saveDialog({
        defaultPath: `mcraft_${langCode}_glossary.tsv`,
        filters: [
          { name: "TSV Glossary", extensions: ["tsv"] },
          { name: "JSON Glossary", extensions: ["json"] },
        ],
      });
      if (!picked || typeof picked !== "string") return;
      setBusy(true);
      const count = await tauriApi.indicExportGlossary(langCode, picked);
      onNotice(`Exported ${count} learned words → ${picked}`);
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleTrainFromNcert = async () => {
    if (!selectedBookId) return;
    setBusy(true);
    setError(null);
    try {
      const n = await tauriApi.indicTrainFromNcertBook(langCode, selectedBookId);
      await loadData(langCode);
      onNotice(`Trained ${langCode.toUpperCase()} lexicon with ${n} terms from NCERT book.`);
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div className="flex max-h-[88vh] w-full max-w-2xl flex-col rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl space-y-4 overflow-hidden">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-base font-semibold flex items-center gap-1.5">
              <Languages className="h-4 w-4 text-[var(--accent-primary)]" />
              Personal Indic Dictionary &amp; Pronunciation Studio
            </h2>
            <p className="text-xs text-[var(--text-muted)]">
              Clean-room pure-Rust MIT engine + StarDict offline packs + SQLCipher AES-256 lexicon
            </p>
          </div>
          <button type="button" onClick={onClose} className="rounded p-1 hover:bg-[var(--bg-hover)]">
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* 2-Tab Switcher */}
        <div className="flex gap-1 border-b border-[var(--border-subtle)] text-xs">
          <button
            type="button"
            onClick={() => setModalTab("lexicon")}
            className={`border-b-2 px-3 py-1.5 font-medium transition ${
              modalTab === "lexicon"
                ? "border-[var(--accent-primary)] text-[var(--accent-primary)]"
                : "border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]"
            }`}
          >
            Personal Lexicon &amp; Pronunciation
          </button>
          <button
            type="button"
            onClick={() => setModalTab("stardict")}
            className={`border-b-2 px-3 py-1.5 font-medium transition ${
              modalTab === "stardict"
                ? "border-[var(--accent-primary)] text-[var(--accent-primary)]"
                : "border-transparent text-[var(--text-muted)] hover:text-[var(--text-primary)]"
            }`}
          >
            Offline StarDict Packs (indic-dict)
          </button>
        </div>

        {modalTab === "stardict" ? (
          <StarDictPacksPanel activeLang={langCode} onNotice={onNotice} />
        ) : (
        <>

        <div className="flex flex-wrap items-center gap-2 text-xs">
          <select
            value={langCode}
            onChange={(e) => setLangCode(e.target.value)}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
          >
            {languages.map((l) => (
              <option key={l.code} value={l.code}>
                {l.native_name} — {l.name} ({l.code}) • {l.learned_count} saved
              </option>
            ))}
          </select>
          <button
            type="button"
            disabled={busy}
            onClick={handleImportGlossary}
            className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] px-2.5 py-1.5 hover:bg-[var(--bg-hover)]"
          >
            <Upload className="h-3.5 w-3.5" /> Import Glossary
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={handleExportGlossary}
            className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] px-2.5 py-1.5 hover:bg-[var(--bg-hover)]"
          >
            <Download className="h-3.5 w-3.5" /> Export Glossary
          </button>
        </div>

        {/* Train from NCERT Book */}
        <div className="flex flex-wrap items-center gap-2 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5 text-xs">
          <BookOpen className="h-4 w-4 text-[var(--accent-primary)]" />
          <select
            value={selectedBookId}
            onChange={(e) => setSelectedBookId(e.target.value)}
            className="flex-1 min-w-44 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
          >
            {books.map((b) => (
              <option key={b.id} value={b.id}>
                Class {b.payload.grade_level} — {b.payload.book_title} ({b.payload.language_code})
              </option>
            ))}
          </select>
          <button
            type="button"
            disabled={busy || !selectedBookId}
            onClick={handleTrainFromNcert}
            className="rounded bg-[var(--accent-primary)] px-3 py-1 font-medium text-[var(--text-on-accent)] disabled:opacity-50"
          >
            Train from NCERT
          </button>
        </div>

        {/* Reverse Transliteration */}
        <div className="space-y-1.5 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5 text-xs">
          <span className="font-medium text-[var(--text-secondary)]">
            Reverse Transliterate (Indic → Phonetic English Guide)
          </span>
          <div className="flex gap-2">
            <input
              dir="auto"
              value={revInput}
              onChange={(e) => setRevInput(e.target.value)}
              placeholder="Paste Indic text (e.g. नमस्ते, ಕನ್ನಡ, മലയാളം)…"
              className="flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1"
            />
            <button
              type="button"
              onClick={handleReverse}
              className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-1 hover:bg-[var(--bg-hover)]"
            >
              Convert
            </button>
          </div>
          {revOutput && (
            <p className="font-mono text-xs text-[var(--accent-primary)]">{revOutput}</p>
          )}
        </div>

        {/* Teach custom term */}
        <div className="flex flex-wrap gap-2 text-xs">
          <input
            value={newRoman}
            onChange={(e) => setNewRoman(e.target.value)}
            placeholder="Roman trigger (optional, e.g. prakash)"
            className="w-48 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
          />
          <input
            dir="auto"
            value={newWord}
            onChange={(e) => setNewWord(e.target.value)}
            placeholder="Teach Indic term to boost to Position #1…"
            className="flex-1 min-w-44 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
          />
          <button
            type="button"
            disabled={busy || !newWord.trim()}
            onClick={handleLearn}
            className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-3 py-1.5 font-medium text-[var(--text-on-accent)] disabled:opacity-50"
          >
            {busy && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
            Learn Word
          </button>
        </div>

        {error && (
          <div className="rounded border border-rose-300 bg-rose-50 px-3 py-1.5 text-xs text-rose-800">
            {error}
          </div>
        )}

        {/* Learned words list */}
        <div className="flex-1 overflow-y-auto rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2">
          {learned.length === 0 ? (
            <p className="p-4 text-center text-xs text-[var(--text-muted)]">
              No custom learned words yet for <strong>{langCode.toUpperCase()}</strong>. Start typing
              with <strong>⌘⇧L</strong> or click <strong>Train from NCERT</strong> above.
            </p>
          ) : (
            <div className="flex flex-wrap gap-1.5">
              {learned.map((w) => (
                <span
                  key={`${w.word}_${w.source}`}
                  className="inline-flex items-center gap-1.5 rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                >
                  <span>{w.word}</span>
                  <span className="font-mono text-[9px] text-[var(--text-muted)]">{w.weight}</span>
                  <button
                    type="button"
                    onClick={() => handleUnlearn(w.word)}
                    className="text-rose-500 hover:text-rose-700"
                    title="Unlearn word"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </span>
              ))}
            </div>
          )}
        </div>
        </>
        )}
      </div>
    </div>
  );
};
