import type { BioiconEntry, BioiconsManifest } from "@/lib/types";

interface ExcalidrawFileLike {
  id: string;
  mimeType: string;
  dataURL: string;
  created: number;
}

export interface BioiconsCanvasApi {
  addFiles: (files: unknown[]) => void;
  getAppState: () => unknown;
  getSceneElements: () => readonly unknown[];
  getFiles: () => Record<string, unknown>;
  updateScene: (sceneData: unknown) => void;
}

let manifestPromise: Promise<BioiconsManifest | null> | null = null;
const svgDataUrlCache = new Map<string, string>();

/**
 * Loads and caches `/bioicons/manifest.json` from the offline public bundle.
 * Returns `null` cleanly if Bioicons has not been synced yet.
 */
export function loadBioiconsManifest(): Promise<BioiconsManifest | null> {
  if (!manifestPromise) {
    manifestPromise = fetch("/bioicons/manifest.json")
      .then(async (res) => {
        if (!res.ok) return null;
        const data = (await res.json()) as BioiconsManifest;
        if (!data || !Array.isArray(data.icons)) return null;
        return data;
      })
      .catch(() => null);
  }
  return manifestPromise;
}

/**
 * Deterministic short FNV-1a hex file ID prefixed with `bioicon_`.
 * Re-inserting the same icon reuses one binary file entry.
 */
export function bioiconFileId(iconId: string): string {
  let hash = 0x811c9dc5;
  for (let i = 0; i < iconId.length; i += 1) {
    hash ^= iconId.charCodeAt(i);
    hash = Math.imul(hash, 0x01000193);
  }
  return `bioicon_${(hash >>> 0).toString(16).padStart(8, "0")}`;
}

/**
 * UTF-8-safe SVG string to base64 data URL encoder (avoids deprecated `unescape`).
 */
export function svgTextToDataUrl(svgText: string): string {
  const bytes = new TextEncoder().encode(svgText);
  let binary = "";
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    const chunk = bytes.subarray(i, i + chunkSize);
    binary += String.fromCharCode(...chunk);
  }
  return `data:image/svg+xml;base64,${btoa(binary)}`;
}

async function fetchBioiconDataUrl(relativePath: string): Promise<string> {
  const cached = svgDataUrlCache.get(relativePath);
  if (cached) return cached;

  const encodedPath = relativePath
    .split("/")
    .map((segment) => encodeURIComponent(segment))
    .join("/");
  const res = await fetch(`/bioicons/svgs/${encodedPath}`);
  if (!res.ok) {
    throw new Error(`Failed to load Bioicon SVG (${res.status}): ${relativePath}`);
  }
  const svgText = await res.text();
  const dataURL = svgTextToDataUrl(svgText);
  svgDataUrlCache.set(relativePath, dataURL);
  return dataURL;
}

/**
 * Inserts a Bioicons SVG as a crisp native Excalidraw `image` element at viewport center.
 * Stores `customData.bioiconPath` for lossless SQLite re-hydration on re-open.
 */
export async function insertBioiconIntoCanvas(
  api: BioiconsCanvasApi,
  icon: BioiconEntry,
  options?: { locked?: boolean; targetWidth?: number }
): Promise<void> {
  const dataURL = await fetchBioiconDataUrl(icon.path);
  const fileId = bioiconFileId(icon.id);
  const locked = Boolean(options?.locked);

  const filePayload: ExcalidrawFileLike = {
    id: fileId,
    mimeType: "image/svg+xml",
    dataURL,
    created: Date.now(),
  };
  api.addFiles([filePayload]);

  const appState = (api.getAppState() ?? {}) as {
    zoom?: { value?: number };
    scrollX?: number;
    scrollY?: number;
    width?: number;
    height?: number;
  };
  const zoom = appState.zoom?.value || 1;
  const centerX = -(appState.scrollX ?? 0) + (appState.width || 800) / (2 * zoom);
  const centerY = -(appState.scrollY ?? 0) + (appState.height || 600) / (2 * zoom);

  const width = options?.targetWidth ?? (locked ? 340 : 160);
  const ratio = icon.aspectRatio > 0.1 && icon.aspectRatio < 10 ? icon.aspectRatio : 1;
  const height = Math.max(40, Math.round(width / ratio));

  const elementId = `el_${fileId}_${Date.now()}_${Math.floor(Math.random() * 1000)}`;
  const imageEl = {
    id: elementId,
    type: "image",
    x: Math.round(centerX - width / 2),
    y: Math.round(centerY - height / 2),
    width,
    height,
    angle: 0,
    strokeColor: "transparent",
    backgroundColor: "transparent",
    fillStyle: "solid",
    strokeWidth: 1,
    strokeStyle: "solid",
    roughness: 0,
    opacity: 100,
    groupIds: [],
    frameId: null,
    roundness: null,
    seed: Math.floor(Math.random() * 100000),
    version: 1,
    versionNonce: Math.floor(Math.random() * 100000),
    isDeleted: false,
    boundElements: null,
    updated: Date.now(),
    link: null,
    locked,
    fileId,
    index: null,
    status: "saved",
    scale: [1, 1],
    customData: {
      ...(locked ? { mcraftRole: "locked_underlay" as const } : {}),
      bioiconId: icon.id,
      bioiconName: icon.name,
      bioiconCategory: icon.category,
      bioiconAuthor: icon.author,
      bioiconLicense: icon.license,
      bioiconPath: icon.path,
    },
  };

  const current = api.getSceneElements();
  const nextElements = locked ? [imageEl, ...current] : [...current, imageEl];
  api.updateScene({
    elements: nextElements,
    appState: {
      selectedElementIds: locked ? {} : { [elementId]: true },
    },
  });
}

/**
 * Re-hydrates missing `bioicon_*` binary files from `/bioicons/svgs/...`
 * using `customData.bioiconPath` stored on Excalidraw elements.
 */
export async function hydrateBioiconFilesForElements(
  api: BioiconsCanvasApi,
  elements: readonly Record<string, unknown>[]
): Promise<void> {
  if (!Array.isArray(elements) || elements.length === 0) return;
  const existingFiles = api.getFiles() ?? {};
  const needed = new Map<string, string>(); // fileId -> bioiconPath

  for (const el of elements) {
    if (!el || el.isDeleted || el.type !== "image") continue;
    const fileId = typeof el.fileId === "string" ? el.fileId : "";
    const cd = el.customData as Record<string, unknown> | undefined;
    const bioiconPath = typeof cd?.bioiconPath === "string" ? cd.bioiconPath : "";
    if (!fileId || !bioiconPath || existingFiles[fileId] || needed.has(fileId)) {
      continue;
    }
    needed.set(fileId, bioiconPath);
  }

  if (needed.size === 0) return;

  const loaded = await Promise.all(
    Array.from(needed.entries()).map(async ([fileId, bioiconPath]) => {
      try {
        const dataURL = await fetchBioiconDataUrl(bioiconPath);
        return {
          id: fileId,
          mimeType: "image/svg+xml",
          dataURL,
          created: Date.now(),
        } satisfies ExcalidrawFileLike;
      } catch {
        return null;
      }
    })
  );

  const valid = loaded.filter((f): f is ExcalidrawFileLike => f !== null);
  if (valid.length > 0) {
    api.addFiles(valid);
  }
}

function formatLicenseLabel(license: string): string {
  const lower = license.toLowerCase();
  if (lower === "cc-0") return "CC0";
  if (lower === "mit") return "MIT";
  if (lower === "bsd") return "BSD";
  return license.toUpperCase();
}

/**
 * Formats a concise human-readable attribution line for an icon.
 */
export function formatBioiconAttribution(icon: BioiconEntry): string {
  const authorLabel = icon.author.replace(/[_-]+/g, " ").trim() || icon.author;
  return `"${icon.name}" by ${authorLabel} (${formatLicenseLabel(icon.license)}) via Bioicons`;
}

export function isPermissiveLicense(license: string): boolean {
  const lower = license.toLowerCase();
  return lower === "cc-0" || lower === "mit" || lower === "bsd";
}

export function shortLicenseBadge(license: string): string {
  const lower = license.toLowerCase();
  if (lower === "cc-0") return "CC0";
  if (lower === "mit") return "MIT";
  if (lower === "bsd") return "BSD";
  if (lower.startsWith("cc-by-sa")) return "CC-BY-SA";
  if (lower.startsWith("cc-by")) return "CC-BY";
  return license.toUpperCase();
}
