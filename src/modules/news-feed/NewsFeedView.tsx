import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { RefreshCw, Star, ExternalLink, Plus, Search, Trash2, MapPin, ChevronDown, Check } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { openExternalUrl, tauriApi } from "@/lib/tauriApi";
import type { BoardFeedSource, BoardNewsPayload, JsonDocument } from "@/lib/types";

interface CustomSource {
  id: string;
  name: string;
  url: string;
}

const REGIONS = [
  "All Regions",
  "Central",
  "North",
  "South",
  "East",
  "West",
  "Northeast",
  "Union Territories",
] as const;

export const NewsFeedView: React.FC = () => {
  const [tier, setTier] = useState<"all" | "central" | "state" | "bookmarked">("all");
  const [selectedRegion, setSelectedRegion] = useState<string>("All Regions");
  const [selectedStateCode, setSelectedStateCode] = useState<string>("ALL");
  const [viewMode, setViewMode] = useState<"statewise" | "feed">("statewise");
  const [search, setSearch] = useState("");
  const [showCustomFeedForm, setShowCustomFeedForm] = useState(false);
  const [openFilterMenu, setOpenFilterMenu] = useState<"tier" | "region" | "state" | null>(null);

  const [sources, setSources] = useState<BoardFeedSource[]>([]);
  const [items, setItems] = useState<JsonDocument<BoardNewsPayload>[]>([]);
  const [customSources, setCustomSources] = useState<CustomSource[]>([]);
  const [loading, setLoading] = useState(true);
  const [selectedId, setSelectedId] = useState<string>("");
  const [refreshing, setRefreshing] = useState(false);
  const [refreshToast, setRefreshToast] = useState<string | null>(null);
  const [customName, setCustomName] = useState("");
  const [customUrl, setCustomUrl] = useState("");
  const toastTimerRef = useRef<number | null>(null);

  const hydrate = useCallback(async () => {
    const [srcList, news, custom] = await Promise.all([
      tauriApi.listBoardSources(),
      tauriApi.listBoardNews(),
      tauriApi.getAppSetting<CustomSource[]>("custom_board_sources"),
    ]);
    setSources(srcList);
    setItems(news);
    setSelectedId((prev) =>
      news.length > 0 && !news.some((n) => n.id === prev) ? news[0].id : prev
    );
    if (custom) setCustomSources(custom);
  }, []);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    hydrate()
      .catch(() => {})
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
      if (toastTimerRef.current !== null) window.clearTimeout(toastTimerRef.current);
    };
  }, [hydrate]);

  const stateOptions = useMemo(() => {
    const map = new Map<string, string>();
    for (const s of sources) {
      if (s.state_code && s.state_name) map.set(s.state_code, s.state_name);
    }
    for (const i of items) {
      if (i.payload.state_code && i.payload.state_name) {
        map.set(i.payload.state_code, i.payload.state_name);
      }
    }
    return Array.from(map.entries()).sort((a, b) => a[1].localeCompare(b[1]));
  }, [sources, items]);

  const filtered = useMemo(() => {
    return items.filter((i) => {
      if (tier === "central" && i.payload.board_tier !== "central") return false;
      if (tier === "state" && i.payload.board_tier !== "state") return false;
      if (tier === "bookmarked" && i.payload.is_bookmarked !== 1) return false;
      if (selectedRegion !== "All Regions" && (i.payload.region ?? "Central") !== selectedRegion) {
        return false;
      }
      if (selectedStateCode !== "ALL" && i.payload.state_code !== selectedStateCode) {
        return false;
      }
      if (search.trim()) {
        const q = search.toLowerCase();
        return (
          i.payload.title.toLowerCase().includes(q) ||
          i.payload.board_code.toLowerCase().includes(q) ||
          (i.payload.state_name ?? "").toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [items, tier, selectedRegion, selectedStateCode, search]);

  // Group filtered items state-wise
  const groupedByState = useMemo(() => {
    const groups = new Map<string, { stateName: string; region: string; items: JsonDocument<BoardNewsPayload>[] }>();
    for (const doc of filtered) {
      const key = doc.payload.state_code || "CENTRAL";
      const stateName =
        doc.payload.state_name || (doc.payload.board_tier === "central" ? "Central Boards (All India)" : key);
      const region = doc.payload.region || "Central";
      if (!groups.has(key)) {
        groups.set(key, { stateName, region, items: [] });
      }
      groups.get(key)!.items.push(doc);
    }
    return Array.from(groups.entries()).sort((a, b) => {
      if (a[0] === "CENTRAL") return -1;
      if (b[0] === "CENTRAL") return 1;
      return a[1].stateName.localeCompare(b[1].stateName);
    });
  }, [filtered]);

  const selected = filtered.find((i) => i.id === selectedId) ?? filtered[0];

  const handleRefresh = async (stateCode?: string) => {
    setRefreshing(true);
    try {
      const count = await tauriApi.refreshBoardNews(
        undefined,
        stateCode && stateCode !== "ALL" ? stateCode : undefined
      );
      await hydrate();
      setRefreshToast(
        count > 0
          ? `Fetched ${count} live circular(s) from official portals.`
          : "Offline/Portal cache synced. Click any State card to open its official portal."
      );
      if (toastTimerRef.current !== null) window.clearTimeout(toastTimerRef.current);
      toastTimerRef.current = window.setTimeout(() => setRefreshToast(null), 3500);
    } finally {
      setRefreshing(false);
    }
  };

  const handleToggleBookmark = async (doc: JsonDocument<BoardNewsPayload>) => {
    const nextVal = doc.payload.is_bookmarked ? 0 : 1;
    await tauriApi.toggleBookmarkNews(doc.id, nextVal);
    setItems((prev) =>
      prev.map((x) =>
        x.id === doc.id ? { ...x, payload: { ...x.payload, is_bookmarked: nextVal } } : x
      )
    );
  };

  const handleAddCustomSource = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!customName.trim() || !customUrl.trim()) return;
    const next = [
      ...customSources,
      { id: `src_${Date.now()}`, name: customName.trim(), url: customUrl.trim() },
    ];
    setCustomSources(next);
    await tauriApi.setAppSetting("custom_board_sources", next);
    setCustomName("");
    setCustomUrl("");
  };

  const handleDeleteCustomSource = async (id: string) => {
    const next = customSources.filter((s) => s.id !== id);
    setCustomSources(next);
    await tauriApi.setAppSetting("custom_board_sources", next);
  };

  return (
    <div className="space-y-4">
      {/* Compact Header Card */}
      <div className="flex flex-col gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2.5 shadow-sm">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="min-w-0">
            <h1 className="truncate text-base font-semibold tracking-tight">Board News</h1>
            <p className="hidden truncate text-[11px] text-[var(--text-secondary)] sm:block">
              Central Boards, 28 States &amp; 8 Union Territories
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-1.5 text-xs">
            <div className="flex rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-0.5 font-medium">
              <button
                type="button"
                onClick={() => setViewMode("statewise")}
                className={`rounded-[var(--radius-sm)] px-2.5 py-1 transition ${
                  viewMode === "statewise"
                    ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                Directory
              </button>
              <button
                type="button"
                onClick={() => setViewMode("feed")}
                className={`rounded-[var(--radius-sm)] px-2.5 py-1 transition ${
                  viewMode === "feed"
                    ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                Reader
              </button>
            </div>

            <button
              type="button"
              onClick={() => setShowCustomFeedForm((v) => !v)}
              className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
              title="Add custom State / District / School Feed"
            >
              <Plus className="h-3.5 w-3.5" />
              <span className="hidden md:inline">Custom Feed</span>
            </button>

            <button
              type="button"
              onClick={() => handleRefresh(selectedStateCode)}
              className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${refreshing ? "animate-spin" : ""}`} />
              <span>{selectedStateCode !== "ALL" ? selectedStateCode : "Refresh"}</span>
            </button>
          </div>
        </div>

        {/* Tidy Filter Bar (custom vertically-centered dropdowns, zero native arrow quirks) */}
        <div className="flex flex-wrap items-center gap-1.5 border-t border-[var(--border-subtle)] pt-2">
          {/* Board Tier Dropdown */}
          <div className="relative">
            <button
              type="button"
              aria-label="Filter by Board Tier"
              aria-haspopup="listbox"
              aria-expanded={openFilterMenu === "tier"}
              onClick={() => setOpenFilterMenu(openFilterMenu === "tier" ? null : "tier")}
              className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            >
              <span>
                {tier === "all"
                  ? "All Boards"
                  : tier === "central"
                  ? "Central"
                  : tier === "state"
                  ? "States & UTs"
                  : "Bookmarked"}
              </span>
              <ChevronDown
                className={`h-3.5 w-3.5 text-[var(--text-muted)] transition-transform ${
                  openFilterMenu === "tier" ? "rotate-180" : ""
                }`}
              />
            </button>
            {openFilterMenu === "tier" && (
              <>
                <div className="fixed inset-0 z-20" onClick={() => setOpenFilterMenu(null)} />
                <div
                  role="listbox"
                  className="absolute start-0 z-30 mt-1.5 w-44 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                >
                  {(
                    [
                      ["all", "All Boards"],
                      ["central", "Central"],
                      ["state", "States & UTs"],
                      ["bookmarked", "Bookmarked"],
                    ] as const
                  ).map(([val, label]) => (
                    <button
                      key={val}
                      type="button"
                      role="option"
                      aria-selected={tier === val}
                      onClick={() => {
                        setTier(val);
                        setOpenFilterMenu(null);
                      }}
                      className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                        tier === val
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span>{label}</span>
                      {tier === val && <Check className="h-3.5 w-3.5" />}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>

          {/* Region Dropdown */}
          <div className="relative">
            <button
              type="button"
              aria-label="Filter by Region"
              aria-haspopup="listbox"
              aria-expanded={openFilterMenu === "region"}
              onClick={() => setOpenFilterMenu(openFilterMenu === "region" ? null : "region")}
              className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            >
              <span>{selectedRegion}</span>
              <ChevronDown
                className={`h-3.5 w-3.5 text-[var(--text-muted)] transition-transform ${
                  openFilterMenu === "region" ? "rotate-180" : ""
                }`}
              />
            </button>
            {openFilterMenu === "region" && (
              <>
                <div className="fixed inset-0 z-20" onClick={() => setOpenFilterMenu(null)} />
                <div
                  role="listbox"
                  className="absolute start-0 z-30 mt-1.5 w-48 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                >
                  {REGIONS.map((r) => (
                    <button
                      key={r}
                      type="button"
                      role="option"
                      aria-selected={selectedRegion === r}
                      onClick={() => {
                        setSelectedRegion(r);
                        setSelectedStateCode("ALL");
                        setOpenFilterMenu(null);
                      }}
                      className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                        selectedRegion === r
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span>{r}</span>
                      {selectedRegion === r && <Check className="h-3.5 w-3.5" />}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>

          {/* State / UT Dropdown */}
          <div className="relative">
            <button
              type="button"
              aria-label="Filter by State or UT"
              aria-haspopup="listbox"
              aria-expanded={openFilterMenu === "state"}
              onClick={() => setOpenFilterMenu(openFilterMenu === "state" ? null : "state")}
              className="inline-flex h-8 max-w-[180px] items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            >
              <span className="truncate">
                {selectedStateCode === "ALL"
                  ? loading
                    ? "All States…"
                    : `All States (${stateOptions.length})`
                  : stateOptions.find(([c]) => c === selectedStateCode)?.[1] ?? selectedStateCode}
              </span>
              <ChevronDown
                className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                  openFilterMenu === "state" ? "rotate-180" : ""
                }`}
              />
            </button>
            {openFilterMenu === "state" && (
              <>
                <div className="fixed inset-0 z-20" onClick={() => setOpenFilterMenu(null)} />
                <div
                  role="listbox"
                  className="absolute start-0 z-30 mt-1.5 max-h-64 w-60 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                >
                  <button
                    type="button"
                    role="option"
                    aria-selected={selectedStateCode === "ALL"}
                    onClick={() => {
                      setSelectedStateCode("ALL");
                      setOpenFilterMenu(null);
                    }}
                    className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                      selectedStateCode === "ALL"
                        ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                        : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <span>All States &amp; UTs ({stateOptions.length})</span>
                    {selectedStateCode === "ALL" && <Check className="h-3.5 w-3.5" />}
                  </button>
                  {stateOptions.map(([code, name]) => (
                    <button
                      key={code}
                      type="button"
                      role="option"
                      aria-selected={selectedStateCode === code}
                      onClick={() => {
                        setSelectedStateCode(code);
                        setOpenFilterMenu(null);
                      }}
                      className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                        selectedStateCode === code
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span className="truncate">
                        {name} ({code})
                      </span>
                      {selectedStateCode === code && <Check className="h-3.5 w-3.5 shrink-0" />}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>

          <div className="relative min-w-[160px] flex-1">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search boards or circulars…"
              className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] pl-8 pr-2.5 text-xs focus:border-[var(--border-focus)] focus:outline-none"
            />
          </div>
        </div>
      </div>

      {refreshToast && (
        <div className="rounded-[var(--radius-md)] bg-[var(--status-info-bg)] px-4 py-2 text-xs font-medium text-[var(--status-info)]">
          {refreshToast}
        </div>
      )}

      {/* Collapsible Custom Board / School Source */}
      {(showCustomFeedForm || customSources.length > 0) && (
        <SurfaceCard className="space-y-2 p-3">
          {showCustomFeedForm && (
            <form onSubmit={handleAddCustomSource} className="flex flex-wrap gap-2 text-xs">
              <input
                value={customName}
                onChange={(e) => setCustomName(e.target.value)}
                placeholder="Feed name (State / District / School)…"
                className="h-8 w-full flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 sm:w-auto sm:min-w-[180px]"
              />
              <input
                value={customUrl}
                onChange={(e) => setCustomUrl(e.target.value)}
                placeholder="https://…"
                className="h-8 w-full flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 sm:w-auto sm:min-w-[180px]"
              />
              <button
                type="submit"
                className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 font-medium text-[var(--text-on-accent)]"
              >
                <Plus className="h-3.5 w-3.5" /> Save Feed
              </button>
            </form>
          )}
          {customSources.length > 0 && (
            <div className="flex flex-wrap gap-1.5 text-xs">
              {customSources.map((s) => (
                <span
                  key={s.id}
                  className="inline-flex items-center gap-1.5 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-0.5"
                >
                  {s.name}
                  <button
                    type="button"
                    onClick={() => handleDeleteCustomSource(s.id)}
                    className="text-[var(--status-danger)]"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </span>
              ))}
            </div>
          )}
        </SurfaceCard>
      )}

      {loading ? (
        <div className="space-y-4" aria-busy="true">
          <div className="h-6 w-48 rounded bg-[var(--bg-hover)]" />
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
            {Array.from({ length: 6 }, (_, i) => (
              <div
                key={i}
                className="h-[144px] rounded-[var(--radius-lg)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
              >
                <div className="flex items-center justify-between">
                  <div className="h-4 w-16 rounded bg-[var(--bg-hover)]" />
                  <div className="h-4 w-4 rounded bg-[var(--bg-hover)]" />
                </div>
                <div className="mt-3 h-4 w-5/6 rounded bg-[var(--bg-hover)]" />
                <div className="mt-2 h-3.5 w-full rounded bg-[var(--bg-hover)]" />
                <div className="mt-4 flex items-center justify-between border-t border-[var(--border-subtle)] pt-2.5">
                  <div className="h-3 w-20 rounded bg-[var(--bg-hover)]" />
                  <div className="h-3 w-24 rounded bg-[var(--bg-hover)]" />
                </div>
              </div>
            ))}
          </div>
        </div>
      ) : viewMode === "statewise" ? (
        <div className="space-y-6">
          {groupedByState.map(([code, group]) => (
            <div key={code} className="space-y-3">
              <div className="flex items-center justify-between border-b border-[var(--border-subtle)] pb-1.5">
                <div className="flex items-center gap-2">
                  <MapPin className="h-4 w-4 text-[var(--accent-primary)]" />
                  <h2 className="text-sm font-semibold">{group.stateName}</h2>
                  <span className="rounded bg-[var(--bg-hover)] px-2 py-0.5 text-[10px] font-medium text-[var(--text-muted)]">
                    {group.region}
                  </span>
                </div>
                {code !== "CENTRAL" && (
                  <button
                    onClick={() => handleRefresh(code)}
                    className="text-xs font-medium text-[var(--accent-primary)] hover:underline"
                  >
                    Fetch Live {code}
                  </button>
                )}
              </div>

              <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
                {group.items.map((item) => (
                  <SurfaceCard key={item.id} interactive className="flex flex-col justify-between p-4">
                    <div>
                      <div className="flex items-center justify-between text-xs">
                        <span className="rounded bg-[var(--bg-active)] px-2 py-0.5 font-semibold text-[var(--accent-primary)]">
                          {item.payload.board_code}
                        </span>
                        <button
                          onClick={() => handleToggleBookmark(item)}
                          className="text-[var(--status-warning)]"
                        >
                          <Star className={`h-3.5 w-3.5 ${item.payload.is_bookmarked ? "fill-current" : ""}`} />
                        </button>
                      </div>
                      <h3 className="mt-2 text-sm font-semibold">{item.payload.title}</h3>
                      <p className="mt-1 line-clamp-2 text-xs text-[var(--text-secondary)]">
                        {item.payload.summary_text}
                      </p>
                    </div>
                    <div className="mt-3 flex items-center justify-between border-t border-[var(--border-subtle)] pt-2.5 text-xs">
                      <span className="text-[var(--text-muted)]">{item.payload.published_at}</span>
                      <button
                        type="button"
                        onClick={() => openExternalUrl(item.payload.circular_url)}
                        className="inline-flex items-center gap-1 font-medium text-[var(--accent-primary)] hover:underline"
                      >
                        Open Portal <ExternalLink className="h-3 w-3" />
                      </button>
                    </div>
                  </SurfaceCard>
                ))}
              </div>
            </div>
          ))}
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-6 lg:grid-cols-12">
          <div className="space-y-3 lg:col-span-5">
            {filtered.map((item) => (
              <SurfaceCard
                key={item.id}
                interactive
                onClick={() => setSelectedId(item.id)}
                className={`cursor-pointer p-4 ${
                  selected?.id === item.id ? "border-[var(--accent-primary)]" : ""
                }`}
              >
                <div className="flex items-center justify-between text-xs">
                  <span className="rounded bg-[var(--bg-active)] px-2 py-0.5 font-semibold text-[var(--accent-primary)]">
                    {item.payload.state_name || item.payload.board_code}
                  </span>
                  <span className="text-[var(--text-muted)]">{item.payload.published_at}</span>
                </div>
                <h3 className="mt-2 text-sm font-semibold">{item.payload.title}</h3>
              </SurfaceCard>
            ))}
          </div>

          <SurfaceCard className="p-6 lg:col-span-7">
            {selected ? (
              <div className="space-y-4">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold uppercase tracking-wider text-[var(--accent-primary)]">
                    {selected.payload.state_name} • {selected.payload.board_name}
                  </span>
                  <button
                    onClick={() => handleToggleBookmark(selected)}
                    className="text-[var(--status-warning)]"
                  >
                    <Star className={`h-4 w-4 ${selected.payload.is_bookmarked ? "fill-current" : ""}`} />
                  </button>
                </div>
                <h2 className="text-xl font-semibold">{selected.payload.title}</h2>
                <p className="text-sm leading-relaxed text-[var(--text-secondary)]">
                  {selected.payload.summary_text}
                </p>
                <button
                  type="button"
                  onClick={() => openExternalUrl(selected.payload.circular_url)}
                  className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--border-default)] px-4 py-2 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  Open Official Circular <ExternalLink className="h-3.5 w-3.5" />
                </button>
              </div>
            ) : (
              <div className="py-12 text-center text-sm text-[var(--text-muted)]">
                Select a circular to read its details.
              </div>
            )}
          </SurfaceCard>
        </div>
      )}
    </div>
  );
};
