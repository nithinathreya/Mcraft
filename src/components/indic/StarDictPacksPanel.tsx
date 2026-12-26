import React, { useCallback, useEffect, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  CheckCircle2,
  Download,
  FolderOpen,
  HardDrive,
  Loader2,
  ScanSearch,
  Trash2,
  Upload,
} from "lucide-react";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type { StarDictCatalogItem, StarDictPackRecord } from "@/lib/types";
import { formatNoteError } from "@/modules/prepare-notes/notesBridge";

interface StarDictPacksPanelProps {
  activeLang: string;
  onNotice: (msg: string) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export const StarDictPacksPanel: React.FC<StarDictPacksPanelProps> = ({
  activeLang,
  onNotice,
}) => {
  const [installed, setInstalled] = useState<StarDictPackRecord[]>([]);
  const [catalog, setCatalog] = useState<StarDictCatalogItem[]>([]);
  const [filterLang, setFilterLang] = useState<string>(
    activeLang && activeLang !== "en" ? activeLang : "all"
  );
  const [importLang, setImportLang] = useState<string>(
    activeLang && activeLang !== "en" ? activeLang : "kn"
  );
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    try {
      const [inst, cat] = await Promise.all([
        tauriApi.stardictListInstalledPacks(),
        tauriApi.stardictListCatalog(),
      ]);
      setInstalled(inst);
      setCatalog(cat);
    } catch (err) {
      setError(formatNoteError(err));
    }
  }, []);

  useEffect(() => {
    loadAll();
  }, [loadAll]);

  const handleInstall = async (item: StarDictCatalogItem) => {
    setBusyId(item.id);
    setError(null);
    try {
      const rec = await tauriApi.stardictInstallPack(item.id);
      await loadAll();
      onNotice(
        `Installed "${rec.bookname}" (${rec.word_count.toLocaleString()} headwords). Proofreader cache refreshed.`
      );
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusyId(null);
    }
  };

  const handleToggle = async (
    pack: StarDictPackRecord,
    enabled: boolean,
    proofreadEnabled: boolean
  ) => {
    setBusyId(pack.id);
    setError(null);
    try {
      await tauriApi.stardictTogglePack({
        packId: pack.id,
        enabled,
        proofreadEnabled,
      });
      await loadAll();
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusyId(null);
    }
  };

  const handleRemove = async (pack: StarDictPackRecord) => {
    setBusyId(pack.id);
    setError(null);
    try {
      await tauriApi.stardictRemovePack(pack.id);
      await loadAll();
      onNotice(`Removed StarDict pack "${pack.bookname}".`);
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusyId(null);
    }
  };

  const handleImportArchive = async () => {
    if (!isTauriRuntime()) return;
    try {
      const picked = await openDialog({
        multiple: false,
        filters: [
          {
            name: "StarDict Pack (.tar.gz, .tgz, .ifo)",
            extensions: ["gz", "tgz", "ifo"],
          },
        ],
      });
      if (!picked || typeof picked !== "string") return;
      setBusyId("import_file");
      setError(null);
      const rec = await tauriApi.stardictImportLocalPack({
        sourcePath: picked,
        langCode: importLang,
        targetLangCode: "en",
      });
      await loadAll();
      onNotice(
        `Imported "${rec.bookname}" (${rec.word_count.toLocaleString()} headwords) for ${rec.lang_code.toUpperCase()}.`
      );
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusyId(null);
    }
  };

  const handleImportFolder = async () => {
    if (!isTauriRuntime()) return;
    try {
      const picked = await openDialog({
        directory: true,
        multiple: false,
      });
      if (!picked || typeof picked !== "string") return;
      setBusyId("import_folder");
      setError(null);
      const rec = await tauriApi.stardictImportLocalPack({
        sourcePath: picked,
        langCode: importLang,
        targetLangCode: "en",
      });
      await loadAll();
      onNotice(
        `Indexed "${rec.bookname}" (${rec.word_count.toLocaleString()} headwords) from local folder.`
      );
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusyId(null);
    }
  };

  const handleScanSystem = async () => {
    setBusyId("scan_sys");
    setError(null);
    try {
      const found = await tauriApi.stardictScanSystemPacks();
      await loadAll();
      onNotice(
        found.length > 0
          ? `Discovered and indexed ${found.length} system StarDict pack(s).`
          : "No StarDict packs found in /usr/share/dictionaries or /usr/share/stardict/dic."
      );
    } catch (err) {
      setError(formatNoteError(err));
    } finally {
      setBusyId(null);
    }
  };

  const uniqueLangs = Array.from(new Set(catalog.map((c) => c.lang_code))).sort();
  const filteredCatalog =
    filterLang === "all" ? catalog : catalog.filter((c) => c.lang_code === filterLang);

  return (
    <div className="flex flex-1 flex-col gap-3 overflow-y-auto pr-1 text-xs">
      {/* Offline Import & System Scan */}
      <div className="flex flex-wrap items-center gap-2 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5">
        <select
          value={importLang}
          onChange={(e) => setImportLang(e.target.value)}
          className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1 text-[11px]"
          title="Language code for imported local pack"
        >
          {["kn", "hi", "sa", "ta", "te", "ml", "bn", "mr", "gu", "pa", "or", "ur", "as", "ne", "en"].map(
            (lc) => (
              <option key={lc} value={lc}>
                {lc.toUpperCase()}
              </option>
            )
          )}
        </select>
        <button
          type="button"
          disabled={busyId !== null}
          onClick={handleImportArchive}
          className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 hover:bg-[var(--bg-hover)] disabled:opacity-50"
        >
          {busyId === "import_file" ? (
            <Loader2 className="h-3.5 w-3.5 animate-spin" />
          ) : (
            <Upload className="h-3.5 w-3.5" />
          )}
          Import .tar.gz / .ifo
        </button>
        <button
          type="button"
          disabled={busyId !== null}
          onClick={handleImportFolder}
          className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 hover:bg-[var(--bg-hover)] disabled:opacity-50"
        >
          <FolderOpen className="h-3.5 w-3.5" />
          Import Folder
        </button>
        <button
          type="button"
          disabled={busyId !== null}
          onClick={handleScanSystem}
          className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 hover:bg-[var(--bg-hover)] disabled:opacity-50"
          title="Scan /usr/share/dictionaries and /usr/share/stardict/dic"
        >
          {busyId === "scan_sys" ? (
            <Loader2 className="h-3.5 w-3.5 animate-spin" />
          ) : (
            <ScanSearch className="h-3.5 w-3.5" />
          )}
          Scan System
        </button>
      </div>

      {error && (
        <div className="rounded border border-rose-300 bg-rose-50 px-3 py-1.5 text-xs text-rose-800">
          {error}
        </div>
      )}

      {/* Installed Packs */}
      <div className="space-y-1.5">
        <div className="flex items-center justify-between">
          <span className="text-[11px] font-semibold uppercase tracking-wide text-[var(--text-secondary)] flex items-center gap-1">
            <HardDrive className="h-3.5 w-3.5" />
            Installed Offline Packs ({installed.length})
          </span>
        </div>
        {installed.length === 0 ? (
          <p className="rounded border border-dashed border-[var(--border-default)] p-3 text-center text-[11px] text-[var(--text-muted)]">
            No StarDict packs installed yet. Install from the <strong>indic-dict</strong> catalog
            below or import a local <code>.tar.gz</code> / <code>.ifo</code> folder for 100%
            offline proofreading &amp; definitions.
          </p>
        ) : (
          <div className="space-y-1.5">
            {installed.map((pack) => (
              <div
                key={pack.id}
                className="flex flex-wrap items-center justify-between gap-2 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-2"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="rounded bg-[var(--accent-primary)]/15 px-1.5 py-0.5 font-mono text-[9px] font-semibold uppercase text-[var(--accent-primary)]">
                      {pack.lang_code} → {pack.target_lang_code}
                    </span>
                    <span className="truncate font-semibold">{pack.bookname}</span>
                  </div>
                  <p className="text-[10px] text-[var(--text-muted)]">
                    {pack.word_count.toLocaleString()} words • {formatBytes(pack.disk_bytes)} •{" "}
                    {pack.repo_source}
                  </p>
                </div>
                <div className="flex items-center gap-3 text-[10px]">
                  <label className="inline-flex items-center gap-1 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={pack.enabled}
                      disabled={busyId === pack.id}
                      onChange={(e) =>
                        handleToggle(pack, e.target.checked, pack.proofread_enabled)
                      }
                    />
                    Lookup
                  </label>
                  <label className="inline-flex items-center gap-1 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={pack.proofread_enabled}
                      disabled={busyId === pack.id || !pack.enabled}
                      onChange={(e) => handleToggle(pack, pack.enabled, e.target.checked)}
                    />
                    Proofread
                  </label>
                  <button
                    type="button"
                    disabled={busyId === pack.id}
                    onClick={() => handleRemove(pack)}
                    className="rounded p-1 text-rose-500 hover:bg-rose-500/10"
                    title="Remove pack"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Browse indic-dict Catalog */}
      <div className="space-y-2 border-t border-[var(--border-subtle)] pt-3">
        <div className="flex items-center justify-between gap-2">
          <span className="text-[11px] font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
            indic-dict Official Catalog
          </span>
          <select
            value={filterLang}
            onChange={(e) => setFilterLang(e.target.value)}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1 text-[11px]"
          >
            <option value="all">All Languages ({catalog.length})</option>
            {uniqueLangs.map((lc) => (
              <option key={lc} value={lc}>
                {lc.toUpperCase()}
              </option>
            ))}
          </select>
        </div>

        <div className="space-y-1.5">
          {filteredCatalog.map((item) => (
            <div
              key={item.id}
              className="flex items-start justify-between gap-3 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] p-2.5"
            >
              <div className="min-w-0 flex-1 space-y-0.5">
                <div className="flex items-center gap-1.5">
                  <span className="rounded bg-[var(--bg-hover)] px-1.5 py-0.5 font-mono text-[9px] font-semibold uppercase">
                    {item.lang_code} → {item.target_lang_code}
                  </span>
                  <span className="truncate font-semibold">{item.title}</span>
                  <span className="font-mono text-[10px] text-[var(--text-muted)]">
                    ~{item.approx_size_mb} MB
                  </span>
                </div>
                <p className="text-[10px] text-[var(--text-muted)]">{item.description}</p>
                <p className="text-[9px] text-[var(--text-muted)] opacity-80">
                  {item.repo_source} • {item.license_label}
                </p>
              </div>
              {item.installed ? (
                <span className="inline-flex shrink-0 items-center gap-1 rounded bg-emerald-500/15 px-2 py-1 text-[10px] font-semibold text-emerald-700 dark:text-emerald-300">
                  <CheckCircle2 className="h-3 w-3" /> Installed
                </span>
              ) : (
                <button
                  type="button"
                  disabled={busyId !== null}
                  onClick={() => handleInstall(item)}
                  className="inline-flex shrink-0 items-center gap-1 rounded bg-[var(--accent-primary)] px-2.5 py-1 text-[10px] font-medium text-[var(--text-on-accent)] disabled:opacity-50"
                >
                  {busyId === item.id ? (
                    <Loader2 className="h-3 w-3 animate-spin" />
                  ) : (
                    <Download className="h-3 w-3" />
                  )}
                  Install
                </button>
              )}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
