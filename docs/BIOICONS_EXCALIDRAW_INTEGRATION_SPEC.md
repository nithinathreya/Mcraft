# MCraft: Bioicons Full Library Integration for Excalidraw (`agy` Implementation Spec)

> **Purpose:** Bundle and wire **all icons from `https://github.com/duerrsimon/bioicons.git`** (~2,700+ biology, chemistry, lab apparatus, genetics, microbiology, neuroscience, and physiology SVGs) directly into **both** Excalidraw canvases in MCraft — **Mind Map Studio (`src/modules/mindmap/MindMapView.tsx`)** and **Question STEM Diagram Studio (`src/components/common/DiagramEditorModal.tsx`)** — 100% offline-first, with zero JS bundle bloat and full license attribution.
> **Target Tooling:** Google Antigravity (`agy`) targeting `/Users/shashank/Desktop/Mcraft` (Tauri v2 + Vite 5 + React 18 + TypeScript + `@excalidraw/excalidraw@^0.18.1`).

---

## 1. Architecture & Why We Do NOT Dump 2,700 SVGs into JS or `libraryItems`

1. **Upstream Repository Structure (`https://github.com/duerrsimon/bioicons.git`):**
   - Icons live on disk at `static/icons/<license>/<category>/<author>/<icon_name>.svg`.
   - Author profiles live in `static/icons/authors.json`.
   - **Important Upstream Gotcha (Issue #372):** Upstream `static/icons/icons.json` has broken/unindexed entries that do not match the files on disk. Our sync script **must walk `static/icons/` directly on the filesystem** and enrich author URLs from `static/icons/authors.json` so **100% of icons** are indexed with zero broken paths.
2. **Zero Bundle / Memory Bloat (`public/bioicons/`):**
   - Do **not** statically `import` Bioicons SVGs into TypeScript or push all ~2,700 icons into Excalidraw's `libraryItems` (`mindmap_shape_library` setting). Doing so would exceed Vite's `chunkSizeWarningLimit: 5000` (`vite.config.ts`) and freeze Excalidraw's IndexedDB/SQLite state.
   - Instead, place sanitized SVGs + a compact `manifest.json` in **`public/bioicons/`**. Vite copies `public/` verbatim into `dist/bioicons/` with **zero JS bundle overhead**, Tauri v2 embeds `dist/` offline automatically (`frontendDist: "../dist"` in `src-tauri/tauri.conf.json`), and MCraft's CSP (`img-src 'self' asset: blob: data:; connect-src 'self'`) already permits local `/bioicons/...` fetches and `<img>` previews with zero CSP changes.
3. **Native Excalidraw `<Sidebar>` + On-Demand Vector Insertion:**
   - Mount a native Excalidraw `<Sidebar name="mcraft-bioicons">` inside both `MindMapView.tsx` and `DiagramEditorModal.tsx`.
   - Clicking an icon lazily fetches `/bioicons/svgs/<path>`, registers it once via `excalidrawApi.addFiles(...)` using a deterministic `fileId`, and drops a crisp, infinitely scalable `image` element (`image/svg+xml`) at the current viewport center.
   - **Zero-Bloat Re-Hydration:** Store `customData.bioiconPath` on inserted elements so `DiagramEditorModal.tsx` can deterministically re-hydrate `bioicon_*` files from `/bioicons/svgs/...` on re-open without bloating SQLCipher `questions` rows with duplicated base64 SVG blobs.
4. **License & Attribution Compliance:**
   - Upstream Bioicons includes icons under `cc-0`, `mit`, `bsd`, `cc-by-3.0`, `cc-by-4.0`, `cc-by-sa-3.0`, and `cc-by-sa-4.0`.
   - By default, `scripts/sync-bioicons.mjs` imports **all** icons, preserves exact per-icon `license`, `author`, and `authorUrl` metadata in `manifest.json`, displays a license badge + attribution tooltip in the Excalidraw sidebar, provides a 1-click **"Copy Attribution"** button for CC-BY icons, and generates `public/bioicons/ATTRIBUTION.md`.
   - Support an optional CLI flag `--permissive-only` (only `cc-0`, `mit`, `bsd`) if a strict MIT/CC0-only distribution build is ever needed.

---

## 2. Step-by-Step Implementation Plan

### Step 1: Create Build-Time Bioicons Ingestion & Sanitization Script

- **CREATE:** `scripts/sync-bioicons.mjs`
- **MODIFY:** `package.json` — add `"sync:bioicons": "node scripts/sync-bioicons.mjs"` under `"scripts"`.

**Exact behavior of `scripts/sync-bioicons.mjs`:**
1. Accept optional flags:
   - `--local-dir <path>`: Read from an already-cloned local Bioicons repo instead of cloning.
   - `--permissive-only`: Optional filter restricting output to `cc-0`, `mit`, and `bsd` directories.
2. If `--local-dir` is not passed, shallow-clone `https://github.com/duerrsimon/bioicons.git` (`git clone --depth 1`) into a temp directory (`os.tmpdir()/mcraft-bioicons-sync-<timestamp>`) and clean it up in a `finally` block.
3. Read `static/icons/authors.json` (map author folder name → `{ name, url }`).
4. Recursively walk `static/icons/<license>/<category>/<author>/*.svg` directly on disk:
   - Sanitize each SVG string:
     - Strip `<script>...</script>`, `<foreignObject>...</foreignObject>`, `<iframe>/<object>/<embed>`, inline `on[a-z]+=...` event handlers, `javascript:` URIs, and external `https?://` `href`/`xlink:href` references.
   - Extract `viewBox="minX minY w h"` to compute `aspectRatio = Number((w / h).toFixed(4))` (fallback to parsing root `width`/`height` attributes, or `1.0` if missing). If `viewBox` is missing but `width`/`height` exist, inject `viewBox="0 0 <w> <h>"` so Excalidraw scales the SVG cleanly.
   - Write sanitized SVG to `public/bioicons/svgs/<license>/<category>/<author>/<filename>.svg`.
   - Generate deterministic slug `id` (e.g. `${license}/${category}/${author}/${basename}`), human-readable `name` (replacing `_` and `-` with spaces), and lowercase `tags` array (tokenized from `name`, `category`, and `author`).
5. Write `public/bioicons/manifest.json`:
   ```ts
   export interface BioiconEntry {
     id: string;            // e.g. "cc-0/Cell_biology/Servier/mitochondria"
     name: string;          // e.g. "Mitochondria"
     category: string;      // e.g. "Cell_biology"
     categoryLabel: string; // e.g. "Cell biology"
     license: string;       // e.g. "cc-0" | "mit" | "cc-by-4.0" | "cc-by-3.0" | "cc-by-sa-4.0" | "bsd"
     author: string;        // e.g. "Servier"
     authorUrl?: string;    // from authors.json if present
     path: string;          // relative to /bioicons/svgs/, e.g. "cc-0/Cell_biology/Servier/mitochondria.svg"
     aspectRatio: number;   // width / height from viewBox
     tags: string[];        // search keywords
   }

   export interface BioiconsManifest {
     version: 1;
     sourceRepo: "https://github.com/duerrsimon/bioicons";
     syncedAt: string;      // ISO timestamp
     totalIcons: number;
     categories: Array<{ id: string; label: string; count: number }>;
     licenses: Array<{ id: string; count: number }>;
     icons: BioiconEntry[];
   }
   ```
6. Write `public/bioicons/ATTRIBUTION.md` listing total icon count, per-license counts, and all credited authors with links from `authors.json`.
7. **Run `npm run sync:bioicons`** after creating the script so `public/bioicons/manifest.json` and all SVGs are populated and verified locally.

---

### Step 2: Create Shared Excalidraw Bioicons Utility

- **CREATE:** `src/modules/mindmap/bioiconsExcalidraw.ts`

**Exports & Responsibilities:**
1. `loadBioiconsManifest(): Promise<BioiconsManifest | null>`
   - Caches the fetched `/bioicons/manifest.json` in a module-level promise.
   - Returns `null` cleanly (never throws unhandled errors) if `public/bioicons/manifest.json` has not been synced yet, allowing the UI to display a clear `"Run npm run sync:bioicons to populate the offline Bioicons pack"` state.
2. `bioiconFileId(iconId: string): string`
   - Deterministic short FNV-1a hex hash prefixed with `bioicon_` (e.g. `bioicon_9f3c2a1b`) so inserting the same icon multiple times reuses a single Excalidraw binary file entry.
3. `svgTextToDataUrl(svgText: string): string`
   - UTF-8-safe base64 encoder (`TextEncoder` → binary string → `btoa`, avoiding deprecated `unescape`) returning `data:image/svg+xml;base64,...`.
4. `insertBioiconIntoCanvas(api, icon, options?: { locked?: boolean; targetWidth?: number }): Promise<void>`
   - Fetches `/bioicons/svgs/${icon.path}` (cached in an in-memory `Map<string, string>` of SVG data URLs so repeat clicks are instant).
   - Registers the file via `api.addFiles([{ id: fileId, mimeType: "image/svg+xml", dataURL, created: Date.now() }])`.
   - Computes viewport center from `api.getAppState()`:
     ```ts
     const zoom = appState.zoom?.value || 1;
     const centerX = -appState.scrollX + (appState.width || 800) / (2 * zoom);
     const centerY = -appState.scrollY + (appState.height || 600) / (2 * zoom);
     ```
   - Computes dimensions preserving aspect ratio:
     ```ts
     const width = options?.targetWidth ?? (options?.locked ? 340 : 160);
     const ratio = icon.aspectRatio > 0.1 && icon.aspectRatio < 10 ? icon.aspectRatio : 1;
     const height = Math.max(40, Math.round(width / ratio));
     ```
   - Appends (or prepends at bottom z-index when `options?.locked === true`) a native Excalidraw `image` element with `customData`:
     ```ts
     customData: {
       ...(options?.locked ? { mcraftRole: "locked_underlay" } : {}),
       bioiconId: icon.id,
       bioiconName: icon.name,
       bioiconCategory: icon.category,
       bioiconAuthor: icon.author,
       bioiconLicense: icon.license,
       bioiconPath: icon.path,
     }
     ```
   - Updates the scene via `api.updateScene({ elements, appState: { selectedElementIds: options?.locked ? {} : { [el.id]: true } } })`.
5. `hydrateBioiconFilesForElements(api, elements: readonly Record<string, unknown>[]): Promise<void>`
   - Scans `elements` for `type === "image"` items having `customData?.bioiconPath` and `fileId` not yet present in `api.getFiles()`.
   - Fetches all missing `/bioicons/svgs/${bioiconPath}` files in parallel and calls `api.addFiles(loadedFiles)`.
   - Guarantees lossless re-editing of Bioicons in `DiagramEditorModal.tsx` without bloating SQLite rows!
6. `formatBioiconAttribution(icon: BioiconEntry): string`
   - Returns concise attribution string (e.g. `"Mitochondria" by Servier (CC-BY 3.0) via Bioicons`).

---

### Step 3: Build Reusable High-Performance Bioicons Sidebar Panel

- **CREATE:** `src/components/common/BioiconsSidebarPanel.tsx`

**Props:**
```ts
interface BioiconsSidebarPanelProps {
  onInsertIcon: (icon: BioiconEntry, options: { locked: boolean }) => Promise<void> | void;
  allowLockedUnderlay?: boolean; // true in DiagramEditorModal, false in MindMapView
  defaultCategory?: string;      // e.g. "Chemistry" or "Cell_biology" based on active subject
}
```

**UI & Performance Features:**
1. **Instant Search Box:** Debounced (100ms) search matching `name`, `categoryLabel`, `author`, and `tags` (multi-word AND matching so `"plant cell"` or `"flask chemistry"` narrows immediately).
2. **Filter Strip:**
   - **Category Dropdown / Chips:** `All (<N>)` + all categories from `manifest.categories` sorted by count/alphabetically (highlighting NCERT STEM favorites like `Cell_biology`, `Chemistry`, `Lab_apparatus`, `Genetics`, `Human_physiology`, `Microbiology`, `Plant_biology`, `Neuroscience`, `Nucleic_acids`).
   - **License Filter Pills:** `All` | `CC0 / MIT / BSD` | `CC-BY`.
   - **Locked Underlay Checkbox** (when `allowLockedUnderlay={true}`): *"Insert as locked background (for Exam Callout Pins)"*.
3. **Paginated 3-Column Icon Grid (60 icons per page + Load More / IntersectionObserver):**
   - Renders each icon card with `<img src={`/bioicons/svgs/${icon.path}`} alt={icon.name} loading="lazy" decoding="async" className="h-12 w-12 object-contain" />`, truncated name, and compact license pill (`CC0`, `MIT`, `CC-BY`).
   - Clicking a card calls `onInsertIcon(icon, { locked })` and shows a brief `"Inserted <name>"` toast/status line.
   - Hover / secondary small icon button copies attribution text (`formatBioiconAttribution(icon)`) to clipboard for CC-BY icons.
4. **Empty / Unsynced Guard:** If `manifest` is `null`, renders a clean instruction card telling the developer/user to run `npm run sync:bioicons`.

---

### Step 4: Wire Directly into BOTH Excalidraw Studios

1. **MODIFY `src/modules/mindmap/MindMapView.tsx`:**
   - Import `Microscope` from `lucide-react`, `BioiconsSidebarPanel` from `@/components/common/BioiconsSidebarPanel`, and `{ hydrateBioiconFilesForElements, insertBioiconIntoCanvas }` from `./bioiconsExcalidraw`.
   - Add a **"Bioicons"** button in the top desktop toolbar (right next to `Curriculum Links`) AND in the narrow-window Tools dropdown calling `canvasApi?.toggleSidebar({ name: "mcraft-bioicons" })`.
   - Inside `<Excalidraw>`, add a second native `<Sidebar>` right after `<Sidebar name="mcraft-curriculum">`:
     ```tsx
     <Sidebar name="mcraft-bioicons">
       <Sidebar.Header>
         <span className="text-xs font-semibold">Bioicons Science Library</span>
       </Sidebar.Header>
       <BioiconsSidebarPanel
         onInsertIcon={(icon) => {
           if (canvasApi) void insertBioiconIntoCanvas(canvasApi, icon, { locked: false });
         }}
       />
     </Sidebar>
     ```
   - In the hydration effect (once `canvasApi` and `hydratedElements` are ready), call `void hydrateBioiconFilesForElements(canvasApi, hydratedElements as Record<string, unknown>[])` as a fallback in case any Bioicon file is missing from `files_data_urls`.
   - Note: `persistCurrentMap` in `MindMapView.tsx` already reads `canvasApi.getFiles()` and persists new files into SQLCipher/vault via `tauriApi.saveMindmapBundle(...)`, so Bioicons inserted on Mind Maps save, reload, and export to PNG/SVG/JSON automatically.

2. **MODIFY `src/components/common/DiagramEditorModal.tsx`:**
   - Import `Microscope` from `lucide-react`, `Sidebar` from `@excalidraw/excalidraw`, `BioiconsSidebarPanel` from `@/components/common/BioiconsSidebarPanel`, and `{ hydrateBioiconFilesForElements, insertBioiconIntoCanvas }` from `@/modules/mindmap/bioiconsExcalidraw`.
   - Add a **"Bioicons"** toggle button in the top studio toolbar next to `Base SVG` calling `excalidrawApi?.toggleSidebar({ name: "mcraft-bioicons" })`.
   - Mount `<Sidebar name="mcraft-bioicons">` inside `<Excalidraw>` with `allowLockedUnderlay={true}` and `defaultCategory={subject === "chemistry" ? "Chemistry" : undefined}`.
   - In the modal hydration `useEffect` (when `open && excalidrawApi`), call `void hydrateBioiconFilesForElements(excalidrawApi, initialElements as Record<string, unknown>[])` so previously saved Bioicon diagrams reload with every SVG image intact when clicking **"Edit in Excalidraw"**.
   - Also update `McraftExcalidrawCustomData` in `src/lib/types.ts` to include the optional Bioicon metadata fields (`bioiconId?`, `bioiconName?`, `bioiconCategory?`, `bioiconAuthor?`, `bioiconLicense?`, `bioiconPath?`).

3. **MODIFY `src-tauri/src/engines/diagram_svg.rs` (Test Verification):**
   - `sanitize_svg_markup` already permits inline `data:image/svg+xml;base64,...` on `<image>` elements while stripping `https?://`, `javascript:`, `<script>`, `<foreignObject>`, and `on*`.
   - Add a dedicated unit test `sanitize_preserves_embedded_bioicon_data_url` verifying that `<image href="data:image/svg+xml;base64,..." />` emitted by Excalidraw `exportToSvg(...)` passes through `sanitize_svg_markup` and `normalize_svg_for_print` intact.

---

## 3. Exact Target Files Summary for Antigravity (`agy`)

| Action | Exact File Path | Purpose |
|---|---|---|
| **CREATE** | `scripts/sync-bioicons.mjs` | Clones `https://github.com/duerrsimon/bioicons.git`, walks `static/icons/<license>/<category>/<author>/*.svg`, sanitizes SVGs, computes `viewBox` aspect ratios, and writes `public/bioicons/svgs/**`, `public/bioicons/manifest.json`, and `public/bioicons/ATTRIBUTION.md`. |
| **MODIFY** | `package.json` | Add `"sync:bioicons": "node scripts/sync-bioicons.mjs"` script. |
| **GENERATED** | `public/bioicons/manifest.json`, `public/bioicons/ATTRIBUTION.md`, `public/bioicons/svgs/**` | Offline-bundled Bioicons SVG assets & searchable metadata index (copied by Vite to `dist/bioicons/` with zero JS chunk bloat). |
| **CREATE** | `src/modules/mindmap/bioiconsExcalidraw.ts` | Manifest loader, UTF-8-safe SVG→dataURL encoder, deterministic `fileId` generator, viewport-centered Excalidraw `image` inserter, attribution formatter, and lossless `hydrateBioiconFilesForElements` helper. |
| **CREATE** | `src/components/common/BioiconsSidebarPanel.tsx` | Fast searchable, category- and license-filterable, paginated 3-column Bioicons picker designed to live inside Excalidraw's `<Sidebar name="mcraft-bioicons">`. |
| **MODIFY** | `src/lib/types.ts` | Add `BioiconEntry`, `BioiconsManifest`, and optional `bioicon*` fields on `McraftExcalidrawCustomData`. |
| **MODIFY** | `src/modules/mindmap/MindMapView.tsx` | Add `"Bioicons"` toolbar/menu trigger, `<Sidebar name="mcraft-bioicons">`, and `hydrateBioiconFilesForElements` call on load. |
| **MODIFY** | `src/components/common/DiagramEditorModal.tsx` | Add `"Bioicons"` toolbar trigger, `<Sidebar name="mcraft-bioicons">` with `allowLockedUnderlay={true}`, and `hydrateBioiconFilesForElements` on modal open. |
| **MODIFY** | `src-tauri/src/engines/diagram_svg.rs` | Add unit test confirming Excalidraw-exported `<image href="data:image/svg+xml;base64,..." />` survives `sanitize_svg_markup` and `normalize_svg_for_print`. |

---

## 4. Verification & Acceptance Criteria

1. **Asset Sync Check (`npm run sync:bioicons`):**
   - Exits `0`, logs total synced SVG count (expected ~2,500–2,800+ icons from `duerrsimon/bioicons`), produces `public/bioicons/manifest.json` with zero broken paths, and writes `public/bioicons/ATTRIBUTION.md`.
   - Spot-check 5 random entries in `manifest.json` → corresponding SVG exists under `public/bioicons/svgs/`, contains valid `viewBox`, and contains zero `<script>` / `<foreignObject>` tags.
2. **Rust Unit Tests (`cargo test --offline --manifest-path src-tauri/Cargo.toml --lib`):**
   - New `sanitize_preserves_embedded_bioicon_data_url` test passes alongside all existing `diagram_svg.rs` tests.
3. **Frontend Build & Bundle Check:**
   - `npm run typecheck`, `npm run test`, and `npm run build` pass with zero errors.
   - Verify `dist/bioicons/manifest.json` exists after `npm run build` and JS chunk sizes in `dist/assets/` remain unchanged (no Bioicons SVGs bundled into JS).
4. **End-to-End Excalidraw Smoke Check:**
   - **Mind Map Studio (`MindMapView`):** Click **Bioicons** → search `"mitochondria"` and `"beaker"` → click both → verify both render crisply at viewport center, resize cleanly as vectors, persist across page reload, and export cleanly via **Export SVG** / **Export PNG**.
   - **Question Diagram Studio (`DiagramEditorModal`):** Click **Bioicons** → enable *"Insert as locked background"* → insert a Bioicon (e.g., heart, DNA, or distillation flask) → drag Exam Callout Pins (`A`, `B`, `C`) on top → Save to Question → verify `Question` vs `Solution` vs `Print B&W` previews render the Bioicon crisply → click **Edit in Excalidraw** and confirm the Bioicon re-hydrates immediately with zero missing image placeholders.
