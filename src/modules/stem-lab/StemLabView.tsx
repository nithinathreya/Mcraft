import React, { useMemo, useRef, useState } from "react";
import {
  Compass,
  Copy,
  Download,
  FileQuestion,
  Image as ImageIcon,
  Pencil,
  Search,
  Check,
  Grid,
  Move,
  Trash2,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import {
  JsxGraphBoard,
  type JsxGraphBoardHandle,
} from "@/components/jsxgraph/JsxGraphBoard";
import { JsxGraphStudioModal } from "@/components/jsxgraph/JsxGraphStudioModal";
import { NCERT_JSXGRAPH_PRESETS, PRESET_TIERS } from "@/components/jsxgraph/ncertPresets";
import type { JsxGraphSpec } from "@/components/jsxgraph/jsxgraphSpec";

interface SavedConstruction {
  id: string;
  title: string;
  spec: JsxGraphSpec;
  savedAt: string;
}

const STORAGE_KEY = "mcraft_stem_constructions_v1";

function loadSavedConstructions(): SavedConstruction[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as SavedConstruction[];
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function saveConstructionsToStore(items: SavedConstruction[]) {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(items));
  } catch {
    // ignore storage errors
  }
}

export const StemLabView: React.FC = () => {
  const [tier, setTier] = useState<string>("all");
  const [search, setSearch] = useState("");
  const [activeSpec, setActiveSpec] = useState<JsxGraphSpec>(NCERT_JSXGRAPH_PRESETS[5].spec);
  const [editingSavedId, setEditingSavedId] = useState<string | null>(null);
  const [savedList, setSavedList] = useState<SavedConstruction[]>(() => loadSavedConstructions());
  const [studioOpen, setStudioOpen] = useState(false);
  const [studioInitialTab, setStudioInitialTab] = useState<"graph" | "question">("graph");
  const [copiedJson, setCopiedJson] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const boardRef = useRef<JsxGraphBoardHandle | null>(null);

  const filteredPresets = useMemo(() => {
    const q = search.trim().toLowerCase();
    return NCERT_JSXGRAPH_PRESETS.filter((p) => {
      if (tier !== "all" && p.tier !== tier) return false;
      if (!q) return true;
      return (
        p.spec.title.toLowerCase().includes(q) ||
        p.shortDesc.toLowerCase().includes(q) ||
        (p.spec.ncert_chapter_hint ?? "").toLowerCase().includes(q) ||
        p.spec.subject.toLowerCase().includes(q)
      );
    });
  }, [tier, search]);

  const flash = (msg: string) => {
    setStatusMsg(msg);
    window.setTimeout(() => setStatusMsg(null), 2200);
  };

  const handleSaveConstruction = (spec: JsxGraphSpec) => {
    const existingIdx = editingSavedId
      ? savedList.findIndex((item) => item.id === editingSavedId)
      : -1;
    let next: SavedConstruction[];
    if (existingIdx >= 0) {
      const updated: SavedConstruction = {
        ...savedList[existingIdx],
        title: spec.title,
        spec,
        savedAt: new Date().toLocaleDateString(),
      };
      next = savedList.map((item, i) => (i === existingIdx ? updated : item));
      flash(`Updated "${spec.title}"`);
    } else {
      const newId = `stem_${Date.now()}`;
      const entry: SavedConstruction = {
        id: newId,
        title: spec.title,
        spec,
        savedAt: new Date().toLocaleDateString(),
      };
      next = [entry, ...savedList];
      setEditingSavedId(newId);
      flash(`Saved "${spec.title}"`);
    }
    setSavedList(next);
    saveConstructionsToStore(next);
    setActiveSpec(spec);
  };

  const handleDeleteSaved = (id: string) => {
    const next = savedList.filter((item) => item.id !== id);
    setSavedList(next);
    saveConstructionsToStore(next);
    if (editingSavedId === id) setEditingSavedId(null);
  };

  const handleExportSvg = () => {
    const svg = boardRef.current?.exportSvg();
    if (!svg) return;
    const blob = new Blob([svg], { type: "image/svg+xml" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${(activeSpec.title || "stem-lab").replace(/[^a-z0-9_-]/gi, "_")}.svg`;
    a.click();
    URL.revokeObjectURL(url);
    flash("Exported SVG");
  };

  const handleExportPng = async () => {
    const url = await boardRef.current?.exportPngDataUrl(2);
    if (!url) return;
    const a = document.createElement("a");
    a.href = url;
    a.download = `${(activeSpec.title || "stem-lab").replace(/[^a-z0-9_-]/gi, "_")}.png`;
    a.click();
    flash("Exported 2x PNG");
  };

  const handleCopyJson = async () => {
    const text = JSON.stringify(activeSpec, null, 2);
    try {
      await navigator.clipboard.writeText(text);
      setCopiedJson(true);
      flash("Copied JSON Spec");
      window.setTimeout(() => setCopiedJson(false), 1800);
    } catch {
      flash("Clipboard unavailable");
    }
  };

  return (
    <div className="flex h-[calc(100dvh-8.5rem)] flex-col gap-3 md:h-[calc(100dvh-5.5rem)]">
      <SurfaceCard className="flex shrink-0 flex-wrap items-center justify-between gap-2 px-4 py-3">
        <div>
          <h1 className="text-base font-semibold tracking-tight text-[var(--text-primary)]">
            Interactive STEM Lab (2D/3D)
          </h1>
          <p className="text-xs text-[var(--text-secondary)]">
            Offline JSXGraph classroom explorations for NCERT Class 6–12 Math, Calculus &amp; Physics (zero-eval CSP-safe)
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {statusMsg && (
            <span className="rounded-full bg-[var(--accent-subtle)] px-2.5 py-1 text-[11px] font-medium text-[var(--accent-primary)]">
              {statusMsg}
            </span>
          )}
          <button
            type="button"
            onClick={() => {
              setStudioInitialTab("question");
              setStudioOpen(true);
            }}
            className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--accent-primary)] bg-[var(--accent-subtle)] px-3 text-xs font-semibold text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-white"
          >
            <FileQuestion className="h-3.5 w-3.5" /> Create Question &amp; Graph
          </button>
          <button
            type="button"
            onClick={() => {
              setStudioInitialTab("graph");
              setStudioOpen(true);
            }}
            className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-semibold text-white hover:bg-[var(--accent-primary-hover)]"
          >
            <Pencil className="h-3.5 w-3.5" /> Open in Studio Editor
          </button>
        </div>
      </SurfaceCard>

      <div className="grid min-h-0 flex-1 grid-cols-1 gap-3 lg:grid-cols-12">
        {/* Left Sidebar: Presets & Saved Library */}
        <aside className="flex min-h-0 flex-col gap-2.5 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3 lg:col-span-3">
          <div className="relative">
            <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-[var(--text-muted)]" />
            <input
              type="search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search NCERT presets..."
              className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] pl-8 pr-2.5 text-xs focus:border-[var(--border-focus)] focus:outline-none"
            />
          </div>

          <div className="flex flex-wrap gap-1">
            {PRESET_TIERS.map((t) => (
              <button
                key={t.id}
                type="button"
                onClick={() => setTier(t.id)}
                className={`rounded-full px-2 py-0.5 text-[10px] font-medium transition ${
                  tier === t.id
                    ? "bg-[var(--accent-primary)] text-white"
                    : "border border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                }`}
              >
                {t.label}
              </button>
            ))}
          </div>

          <div className="space-y-1.5">
            <div className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              NCERT &amp; JEE Presets ({filteredPresets.length})
            </div>
            {filteredPresets.map((p) => {
              const isActive = activeSpec.title === p.spec.title;
              return (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => {
                    setEditingSavedId(null);
                    setActiveSpec(JSON.parse(JSON.stringify(p.spec)) as JsxGraphSpec);
                  }}
                  className={`w-full rounded-[var(--radius-sm)] border px-2.5 py-2 text-left transition ${
                    isActive
                      ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)]"
                      : "border-[var(--border-subtle)] bg-[var(--bg-canvas)] hover:bg-[var(--bg-hover)]"
                  }`}
                >
                  <div className="flex items-center justify-between gap-1 text-xs font-semibold text-[var(--text-primary)]">
                    <span className="truncate">{p.spec.title}</span>
                    <span className="rounded bg-[var(--bg-surface)] px-1.5 py-0.5 text-[9px] uppercase text-[var(--text-muted)]">
                      {p.spec.mode}
                    </span>
                  </div>
                  <div className="mt-0.5 text-[11px] text-[var(--text-secondary)]">
                    {p.shortDesc}
                  </div>
                  {p.spec.ncert_chapter_hint && (
                    <div className="mt-0.5 text-[10px] text-[var(--text-muted)]">
                      {p.spec.ncert_chapter_hint}
                    </div>
                  )}
                </button>
              );
            })}
          </div>

          {savedList.length > 0 && (
            <div className="mt-2 space-y-1.5 border-t border-[var(--border-subtle)] pt-2">
              <div className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                Saved Constructions ({savedList.length})
              </div>
              {savedList.map((item) => (
                <div
                  key={item.id}
                  className="flex items-center justify-between gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                >
                  <button
                    type="button"
                    onClick={() => {
                      setEditingSavedId(item.id);
                      setActiveSpec(JSON.parse(JSON.stringify(item.spec)) as JsxGraphSpec);
                    }}
                    className={`min-w-0 flex-1 truncate text-left font-medium hover:text-[var(--accent-primary)] ${
                      editingSavedId === item.id ? "text-[var(--accent-primary)] font-semibold" : ""
                    }`}
                  >
                    {item.title}
                  </button>
                  <button
                    type="button"
                    onClick={() => handleDeleteSaved(item.id)}
                    aria-label="Delete construction"
                    className="text-rose-600 hover:opacity-80"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </div>
              ))}
            </div>
          )}
        </aside>

        {/* Main Stage */}
        <section className="flex min-h-0 flex-col gap-2 lg:col-span-9">
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs">
            <div className="flex min-w-0 flex-wrap items-center gap-2">
              <Compass className="h-4 w-4 text-[var(--accent-primary)]" />
              <span className="truncate font-semibold text-[var(--text-primary)]">
                {activeSpec.title}
              </span>
              {activeSpec.grade_range && (
                <span className="rounded bg-[var(--accent-subtle)] px-2 py-0.5 text-[10px] font-medium text-[var(--accent-primary)]">
                  {activeSpec.grade_range}
                </span>
              )}
              {activeSpec.ncert_chapter_hint && (
                <span className="hidden text-[11px] text-[var(--text-muted)] xl:inline">
                  {activeSpec.ncert_chapter_hint}
                </span>
              )}
            </div>

            <div className="flex flex-wrap items-center gap-1.5">
              <button
                type="button"
                onClick={() =>
                  setActiveSpec((prev) => ({ ...prev, grid: !prev.grid }))
                }
                className={`inline-flex h-7 items-center gap-1 rounded border px-2 text-[11px] font-medium ${
                  activeSpec.grid
                    ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                    : "border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-secondary)]"
                }`}
              >
                <Grid className="h-3 w-3" /> Grid
              </button>
              <button
                type="button"
                onClick={() =>
                  setActiveSpec((prev) => ({ ...prev, axis: !prev.axis }))
                }
                className={`inline-flex h-7 items-center gap-1 rounded border px-2 text-[11px] font-medium ${
                  activeSpec.axis
                    ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                    : "border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-secondary)]"
                }`}
              >
                <Move className="h-3 w-3" /> Axes
              </button>
              <button
                type="button"
                onClick={handleExportSvg}
                className="inline-flex h-7 items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
              >
                <Download className="h-3 w-3" /> Export SVG
              </button>
              <button
                type="button"
                onClick={() => void handleExportPng()}
                className="inline-flex h-7 items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
              >
                <ImageIcon className="h-3 w-3" /> Export 2x PNG
              </button>
              <button
                type="button"
                onClick={() => void handleCopyJson()}
                className="inline-flex h-7 items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
              >
                {copiedJson ? (
                  <Check className="h-3 w-3 text-emerald-600" />
                ) : (
                  <Copy className="h-3 w-3" />
                )}
                Copy JSON
              </button>
            </div>
          </div>

          <JsxGraphBoard
            ref={boardRef}
            spec={activeSpec}
            displayMode="interactive"
            interactive
            showToolbar
            stopPropagation={false}
            height="100%"
            className="min-h-[420px] flex-1"
          />
        </section>
      </div>

      <JsxGraphStudioModal
        open={studioOpen}
        onClose={() => setStudioOpen(false)}
        initialSpec={activeSpec}
        initialTab={studioInitialTab}
        allowSaveToQuestionBank
        onSave={(result) => handleSaveConstruction(result.spec)}
        onQuestionSaved={() => flash("Saved question & graph to Question Bank!")}
      />
    </div>
  );
};
