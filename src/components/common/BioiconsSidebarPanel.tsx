import React, { useEffect, useMemo, useRef, useState } from "react";
import { Check, ChevronDown, Copy, Lock, Microscope, Search } from "lucide-react";
import type { BioiconEntry, BioiconsManifest } from "@/lib/types";
import {
  formatBioiconAttribution,
  isPermissiveLicense,
  loadBioiconsManifest,
  shortLicenseBadge,
} from "@/modules/mindmap/bioiconsExcalidraw";

interface BioiconsSidebarPanelProps {
  onInsertIcon: (icon: BioiconEntry, options: { locked: boolean }) => Promise<void> | void;
  allowLockedUnderlay?: boolean;
  defaultCategory?: string;
}

type LicenseFilter = "all" | "permissive" | "cc-by";

const PAGE_SIZE = 60;

const STEM_FAVORITE_CATEGORIES = new Set([
  "Intracellular_components",
  "Cell_membrane",
  "Chemistry",
  "Lab_apparatus",
  "Genetics",
  "Human_physiology",
  "Microbiology",
  "Plants_Algae",
  "Nucleic_acids",
  "Neuroscience",
]);

function encodeSvgPath(relPath: string): string {
  return relPath
    .split("/")
    .map((segment) => encodeURIComponent(segment))
    .join("/");
}

export const BioiconsSidebarPanel: React.FC<BioiconsSidebarPanelProps> = ({
  onInsertIcon,
  allowLockedUnderlay = false,
  defaultCategory,
}) => {
  const [manifest, setManifest] = useState<BioiconsManifest | null | undefined>(undefined);
  const [rawSearch, setRawSearch] = useState("");
  const [search, setSearch] = useState("");
  const [selectedCategory, setSelectedCategory] = useState(defaultCategory ?? "all");
  const [categoryMenuOpen, setCategoryMenuOpen] = useState(false);
  const [licenseFilter, setLicenseFilter] = useState<LicenseFilter>("all");
  const [insertLocked, setInsertLocked] = useState(false);
  const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [insertingId, setInsertingId] = useState<string | null>(null);
  const sentinelRef = useRef<HTMLDivElement | null>(null);
  const statusTimerRef = useRef<number | null>(null);
  const categoryMenuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!categoryMenuOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      if (categoryMenuRef.current && !categoryMenuRef.current.contains(e.target as Node)) {
        setCategoryMenuOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setCategoryMenuOpen(false);
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [categoryMenuOpen]);

  useEffect(() => {
    let cancelled = false;
    loadBioiconsManifest().then((loaded) => {
      if (!cancelled) setManifest(loaded);
    });
    return () => {
      cancelled = true;
      if (statusTimerRef.current) window.clearTimeout(statusTimerRef.current);
    };
  }, []);

  useEffect(() => {
    if (!defaultCategory) {
      setSelectedCategory("all");
      return;
    }
    if (manifest?.categories.some((c) => c.id === defaultCategory)) {
      setSelectedCategory(defaultCategory);
    }
  }, [defaultCategory, manifest]);

  // Debounce search by 100ms
  useEffect(() => {
    const timer = window.setTimeout(() => {
      setSearch(rawSearch.trim().toLowerCase());
      setVisibleCount(PAGE_SIZE);
    }, 100);
    return () => window.clearTimeout(timer);
  }, [rawSearch]);

  const sortedCategories = useMemo(() => {
    if (!manifest) return { favorites: [], others: [] };
    const favorites = manifest.categories.filter((c) => STEM_FAVORITE_CATEGORIES.has(c.id));
    const others = manifest.categories
      .filter((c) => !STEM_FAVORITE_CATEGORIES.has(c.id))
      .sort((a, b) => a.label.localeCompare(b.label));
    return { favorites, others };
  }, [manifest]);

  const filteredIcons = useMemo(() => {
    if (!manifest) return [];
    const terms = search.split(/\s+/).filter(Boolean);

    return manifest.icons.filter((icon) => {
      if (selectedCategory !== "all" && icon.category !== selectedCategory) {
        return false;
      }
      if (licenseFilter === "permissive" && !isPermissiveLicense(icon.license)) {
        return false;
      }
      if (licenseFilter === "cc-by" && isPermissiveLicense(icon.license)) {
        return false;
      }
      if (terms.length > 0) {
        const haystack = `${icon.name} ${icon.categoryLabel} ${icon.author} ${icon.tags.join(" ")}`.toLowerCase();
        for (const term of terms) {
          if (!haystack.includes(term)) return false;
        }
      }
      return true;
    });
  }, [manifest, search, selectedCategory, licenseFilter]);

  const pageIcons = useMemo(
    () => filteredIcons.slice(0, visibleCount),
    [filteredIcons, visibleCount]
  );

  const hasMore = visibleCount < filteredIcons.length;

  useEffect(() => {
    if (!hasMore || !sentinelRef.current) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setVisibleCount((prev) => prev + PAGE_SIZE);
        }
      },
      { rootMargin: "160px" }
    );
    observer.observe(sentinelRef.current);
    return () => observer.disconnect();
  }, [hasMore, pageIcons.length]);

  const flashStatus = (msg: string) => {
    setStatusMessage(msg);
    if (statusTimerRef.current) window.clearTimeout(statusTimerRef.current);
    statusTimerRef.current = window.setTimeout(() => setStatusMessage(null), 2200);
  };

  const handleSelectIcon = async (icon: BioiconEntry) => {
    setInsertingId(icon.id);
    try {
      await onInsertIcon(icon, { locked: allowLockedUnderlay && insertLocked });
      flashStatus(`Inserted ${icon.name}`);
    } catch (err) {
      flashStatus(err instanceof Error ? err.message : "Insert failed");
    } finally {
      setInsertingId(null);
    }
  };

  const handleCopyAttribution = async (e: React.MouseEvent, icon: BioiconEntry) => {
    e.stopPropagation();
    const text = formatBioiconAttribution(icon);
    try {
      await navigator.clipboard.writeText(text);
      setCopiedId(icon.id);
      flashStatus("Copied attribution");
      window.setTimeout(() => {
        setCopiedId((prev) => (prev === icon.id ? null : prev));
      }, 1500);
    } catch {
      flashStatus(text);
    }
  };

  const selectedCategoryLabel = useMemo(() => {
    if (!manifest || selectedCategory === "all") {
      return `All Categories (${manifest ? manifest.totalIcons.toLocaleString("en-US") : "0"})`;
    }
    const found = manifest.categories.find((c) => c.id === selectedCategory);
    return found
      ? `${found.label} (${found.count.toLocaleString("en-US")})`
      : selectedCategory;
  }, [manifest, selectedCategory]);

  const handleChooseCategory = (categoryId: string) => {
    setSelectedCategory(categoryId);
    setVisibleCount(PAGE_SIZE);
    setCategoryMenuOpen(false);
  };

  if (manifest === undefined) {
    return (
      <div className="flex h-full items-center justify-center p-4 text-xs text-[var(--text-muted)]">
        Loading offline Bioicons catalog...
      </div>
    );
  }

  if (manifest === null) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-2 p-4 text-center text-xs">
        <Microscope className="h-7 w-7 text-[var(--text-muted)]" />
        <p className="font-semibold text-[var(--text-primary)]">Bioicons Pack Not Synced</p>
        <p className="text-[var(--text-secondary)]">
          Run <code className="rounded bg-[var(--bg-canvas)] px-1.5 py-0.5">npm run sync:bioicons</code>{" "}
          to populate the offline Bioicons pack.
        </p>
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col gap-2.5 overflow-hidden p-2.5 text-xs">
      {/* Search */}
      <div className="relative shrink-0">
        <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-[var(--text-muted)]" />
        <input
          type="search"
          value={rawSearch}
          onChange={(e) => setRawSearch(e.target.value)}
          placeholder={`Search ${manifest.totalIcons.toLocaleString("en-US")} icons (e.g. plant cell, flask)...`}
          className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] pl-8 pr-2.5 text-xs text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--border-focus)] focus:outline-none"
        />
      </div>

      {/* Category Picker (custom listbox avoids WebKit native <select> overflow/alignment bugs inside Excalidraw) */}
      <div className="shrink-0 space-y-2">
        <div ref={categoryMenuRef} className="relative">
          <button
            type="button"
            aria-label="Bioicons category"
            aria-haspopup="listbox"
            aria-expanded={categoryMenuOpen}
            onClick={() => setCategoryMenuOpen((open) => !open)}
            className="flex h-9 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 text-xs font-medium text-[var(--text-primary)] shadow-sm transition-colors hover:border-[var(--border-strong)] hover:bg-[var(--bg-hover)] focus-visible:border-[var(--border-focus)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]/20"
          >
            <span className="truncate">{selectedCategoryLabel}</span>
            <ChevronDown
              aria-hidden="true"
              className={`h-3.5 w-3.5 shrink-0 text-[var(--text-secondary)] transition-transform ${
                categoryMenuOpen ? "rotate-180" : ""
              }`}
            />
          </button>

          {categoryMenuOpen && (
            <div
              role="listbox"
              aria-label="Bioicons categories"
              className="absolute left-0 right-0 z-40 mt-1 max-h-64 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
            >
              <button
                type="button"
                role="option"
                aria-selected={selectedCategory === "all"}
                onClick={() => handleChooseCategory("all")}
                className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-left text-xs transition ${
                  selectedCategory === "all"
                    ? "bg-[var(--accent-subtle)] font-semibold text-[var(--accent-primary)]"
                    : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                }`}
              >
                <span className="truncate">
                  All Categories ({manifest.totalIcons.toLocaleString("en-US")})
                </span>
                {selectedCategory === "all" && <Check className="h-3.5 w-3.5 shrink-0" />}
              </button>

              {sortedCategories.favorites.length > 0 && (
                <>
                  <div className="mt-1 px-2.5 py-1 text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                    NCERT STEM Favorites
                  </div>
                  {sortedCategories.favorites.map((c) => {
                    const isSelected = selectedCategory === c.id;
                    return (
                      <button
                        key={c.id}
                        type="button"
                        role="option"
                        aria-selected={isSelected}
                        onClick={() => handleChooseCategory(c.id)}
                        className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-left text-xs transition ${
                          isSelected
                            ? "bg-[var(--accent-subtle)] font-semibold text-[var(--accent-primary)]"
                            : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                        }`}
                      >
                        <span className="truncate">{c.label}</span>
                        <span className="flex shrink-0 items-center gap-1.5 text-[10px] text-[var(--text-muted)]">
                          <span>{c.count.toLocaleString("en-US")}</span>
                          {isSelected && (
                            <Check className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                          )}
                        </span>
                      </button>
                    );
                  })}
                </>
              )}

              <div className="mt-1 px-2.5 py-1 text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                All Topics
              </div>
              {sortedCategories.others.map((c) => {
                const isSelected = selectedCategory === c.id;
                return (
                  <button
                    key={c.id}
                    type="button"
                    role="option"
                    aria-selected={isSelected}
                    onClick={() => handleChooseCategory(c.id)}
                    className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-left text-xs transition ${
                      isSelected
                        ? "bg-[var(--accent-subtle)] font-semibold text-[var(--accent-primary)]"
                        : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <span className="truncate">{c.label}</span>
                    <span className="flex shrink-0 items-center gap-1.5 text-[10px] text-[var(--text-muted)]">
                      <span>{c.count.toLocaleString("en-US")}</span>
                      {isSelected && (
                        <Check className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                      )}
                    </span>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {/* License Filter Pills */}
        <div className="flex flex-wrap items-center gap-1">
          {(
            [
              { id: "all", label: "All" },
              { id: "permissive", label: "CC0 / MIT / BSD" },
              { id: "cc-by", label: "CC-BY" },
            ] as const
          ).map((pill) => (
            <button
              key={pill.id}
              type="button"
              onClick={() => {
                setLicenseFilter(pill.id);
                setVisibleCount(PAGE_SIZE);
              }}
              className={`rounded-full px-2 py-0.5 text-[10px] font-medium transition ${
                licenseFilter === pill.id
                  ? "bg-[var(--accent-primary)] text-white"
                  : "border border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              {pill.label}
            </button>
          ))}
        </div>

        {/* Locked Underlay Toggle (DiagramEditorModal only) */}
        {allowLockedUnderlay && (
          <label className="flex cursor-pointer items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1 text-[11px] text-[var(--text-secondary)]">
            <input
              type="checkbox"
              checked={insertLocked}
              onChange={(e) => setInsertLocked(e.target.checked)}
              className="h-3.5 w-3.5 accent-[var(--accent-primary)]"
            />
            <Lock className="h-3 w-3 shrink-0" />
            <span className="truncate">Insert as locked background (Exam Callout Pins)</span>
          </label>
        )}
      </div>

      {/* Count + transient status */}
      <div className="flex shrink-0 items-center justify-between text-[10px] text-[var(--text-muted)]">
        <span>
          {filteredIcons.length.toLocaleString("en-US")} match
          {filteredIcons.length === 1 ? "" : "es"}
        </span>
        {statusMessage && (
          <span className="truncate font-medium text-[var(--accent-primary)]">
            {statusMessage}
          </span>
        )}
      </div>

      {/* Paginated 3-Column Icon Grid */}
      <div className="min-h-0 flex-1 overflow-y-auto pr-0.5">
        {pageIcons.length === 0 ? (
          <div className="py-8 text-center text-xs text-[var(--text-muted)]">
            No icons match your current filters.
          </div>
        ) : (
          <div className="grid grid-cols-3 gap-1.5">
            {pageIcons.map((icon) => {
              const badge = shortLicenseBadge(icon.license);
              const needsAttribution = !isPermissiveLicense(icon.license);
              const isInserting = insertingId === icon.id;
              return (
                <button
                  key={icon.id}
                  type="button"
                  disabled={isInserting}
                  onClick={() => void handleSelectIcon(icon)}
                  title={`${icon.name}\n${formatBioiconAttribution(icon)}`}
                  className="group relative flex flex-col items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-1.5 text-center transition hover:border-[var(--accent-primary)] hover:bg-[var(--accent-subtle)] disabled:opacity-60"
                >
                  <div className="flex h-12 w-full items-center justify-center rounded bg-white p-0.5">
                    <img
                      src={`/bioicons/svgs/${encodeSvgPath(icon.path)}`}
                      alt={icon.name}
                      loading="lazy"
                      decoding="async"
                      className="h-12 w-12 object-contain"
                    />
                  </div>
                  <span className="w-full truncate text-[10px] font-medium text-[var(--text-primary)]">
                    {icon.name}
                  </span>
                  <div className="flex w-full items-center justify-center gap-1">
                    <span className="rounded bg-[var(--bg-canvas)] px-1 py-px text-[9px] font-semibold text-[var(--text-secondary)]">
                      {badge}
                    </span>
                    {needsAttribution && (
                      <span
                        role="button"
                        tabIndex={0}
                        onClick={(e) => void handleCopyAttribution(e, icon)}
                        onKeyDown={(e) => {
                          if (e.key === "Enter" || e.key === " ") {
                            e.preventDefault();
                            void handleCopyAttribution(
                              e as unknown as React.MouseEvent,
                              icon
                            );
                          }
                        }}
                        title="Copy attribution"
                        className="inline-flex items-center justify-center rounded p-0.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--accent-primary)]"
                      >
                        {copiedId === icon.id ? (
                          <Check className="h-2.5 w-2.5 text-emerald-600" />
                        ) : (
                          <Copy className="h-2.5 w-2.5" />
                        )}
                      </span>
                    )}
                  </div>
                </button>
              );
            })}
          </div>
        )}

        {hasMore && (
          <div ref={sentinelRef} className="mt-2 flex justify-center pb-2">
            <button
              type="button"
              onClick={() => setVisibleCount((prev) => prev + PAGE_SIZE)}
              className="rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-1.5 text-[11px] font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
            >
              Load More ({filteredIcons.length - visibleCount} remaining)
            </button>
          </div>
        )}
      </div>
    </div>
  );
};
