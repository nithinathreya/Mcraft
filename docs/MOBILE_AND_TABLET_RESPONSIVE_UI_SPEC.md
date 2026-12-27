# MCraft Phone & Tablet Responsive UI/UX Optimization — Implementation Specification

> **Target Executor:** Google Antigravity (`agy`)  
> **Repository:** `/Users/shashank/Desktop/Mcraft`  
> **Scope:** Full-project mobile (`360px–639px`) and tablet (`640px–1023px`) UI/UX optimization across all 20 modules, `AppShell`, modals, canvases, and School LAN browser clients — with **zero regression** on Desktop (`>= 1024px`).  
> **Design & Compliance Guardrails:** Warm Archival Paper (`#F7F5F0`), Deep Chalkboard Green (`#1B5E4B`), `src/styles/tokens.css`, `src/__tests__/unslop_design_invariants.test.ts` (**zero** `Sparkles` icons, **zero** `indigo-*` or `purple-*` Tailwind classes), WCAG 2.2 touch targets (`>= 44px`), and DPDP Act 2023 zero-PII `localStorage`.

---

## 1. Full-Project Audit Summary (Current Bottlenecks Found)

A scan of `index.html`, `src/styles/tokens.css`, `src/components/`, and all 20 folders in `src/modules/` identified 8 systemic issues preventing clean phone and tablet usage (especially for teachers connecting over School LAN Wi-Fi on phones, iPads, and Android tablets):

1. **Viewport & Mobile Browser Chrome Clipping (`index.html` + 11 `h-screen` usages):**
   - `index.html` lacks `viewport-fit=cover`, `theme-color`, and PWA home-screen metadata.
   - 11 files (`App.tsx`, `AppShell.tsx`, `PrepareNotesView.tsx`, `LanConnectView.tsx`, `SetupWizard.tsx`, `ProfileSignInScreen.tsx`, `PresenterViewWindow.tsx`) use `h-screen` / `min-h-screen` / `w-screen` instead of dynamic viewport units (`h-[100dvh]`, `min-h-[100dvh]`, `w-full`), causing clipped footers when iOS Safari / Android Chrome URL bars or soft keyboards open.
2. **Desktop-Locked Navigation Chrome (`src/components/layout/AppShell.tsx`):**
   - `<header>` hardcodes `pl-20` (80px left padding for macOS traffic-light buttons) even on phones, tablets, and LAN web browsers.
   - `<aside>` is always rendered in-flow (`w-56` or `w-14`), consuming 60% of a `375px` phone screen. There is no mobile slide-over drawer or bottom tab bar, and `<main className="p-6">` wastes 48px horizontally on narrow phones.
   - Minor bug to fix simultaneously: `profileMenuOpen` in `AppShell.tsx` renders "Lock Vault" even when `isLanClient` is true.
3. **Touch Target Size & Coarse Pointer Ergonomics:**
   - Primary header buttons, toolbar icons, and dropdown triggers are `h-8 w-8` (`32px`) — below the `44px x 44px` minimum touch target on phones/tablets.
   - `text-xs` (`12px`) on `<input>` / `<select>` triggers automatic viewport zoom on iOS Safari when tapped.
4. **Mouse-Only Drag & Canvas Handlers (Only 1 `touch-none` in Entire Repo):**
   - Only `SignaturePadModal.tsx` uses `touch-none`.
   - Mouse-only `onMouseDown` handlers in `InteractiveSlideCanvas.tsx` (lines 776, 786), `PresenterViewWindow.tsx` (line 308), `IndicImeOverlay.tsx`, `SlashInsertMenu.tsx`, and `PdfAnnotationStudio.tsx` (`onMouseUp` text highlighting) do not work reliably with finger/stylus touch.
5. **Fixed Pixel Widths & Multi-Column Overflows:**
   - `SetupWizard.tsx` uses a fixed `w-[220px]` left `<aside>` plus `grid-cols-2`, `grid-cols-3`, and `grid-cols-12` rows that crush on `< 640px`.
   - 33 instances of `min-w-[180px]`–`min-w-[240px]` across `AttendanceView`, `DailyRollCallTab`, `StudentReportCardTab`, `ExamPrepStudioView`, `PyqVaultTab`, `TestsView`, `CoursesView`, `StudyPlanView`, `OcrGradingView`, `NewsFeedView`, `CustomReportBuilderView`, and `SettingsView` force horizontal overflow on narrow phones.
6. **Multi-Pane Studios Open Sidebars by Default on Mobile:**
   - `PrepareNotesView.tsx` initializes `showLibrary = true` (`NoteNavigatorDrawer` is fixed `w-[272px]`) and uses `h-[calc(100vh-3.5rem)]`, leaving `< 100px` for the editor on phones.
   - `PdfAnnotationStudio.tsx` initializes `zoom = 1.15` (~870px wide) instead of auto-fitting the container width.
7. **Unresponsive Data Tables (16 `<table>` Views):**
   - `TimetableView.tsx` (7-column weekly grid), `WeightedGradebookTab.tsx`, `ExamResultsVerificationPanel.tsx`, `AttendanceSummaryTab.tsx`, `FacultyAttendanceTab.tsx`, `SchoolLanHostPanel.tsx`, `TimetableReportsPanel.tsx`, `EomsSupportTab.tsx`, and `NotePlannerViews.tsx` need either a phone-native day/card layout or sticky-first-column horizontal scroll containers.
8. **Modals & Popovers Without Mobile Sheet Ergonomics:**
   - `CommandPalette.tsx` (`pt-[12vh]`, no horizontal margin) and 20+ `fixed inset-0` modals need responsive max-height (`max-h-[90dvh]`), internal scroll, safe-area padding, and bottom-sheet presentation on phones (`< sm`).

---

## 2. Target Breakpoint & Ergonomic System

Use standard Tailwind breakpoints consistently across the entire codebase:

| Tier | Viewport Width | Target Devices | Navigation Pattern | Content Padding |
| :--- | :--- | :--- | :--- | :--- |
| **Phone** | `< 640px` (`default`) | Android phones, iPhone SE/15/16 | Top compact bar + **Sticky Bottom Nav (5 tabs)** + **Slide-Over Drawer** | `p-3 pb-20` |
| **Small Tablet** | `640px–767px` (`sm:`) | Large phones landscape, 7–8" tablets | Top compact bar + **Sticky Bottom Nav** + **Slide-Over Drawer** | `p-4 pb-20` |
| **Tablet** | `768px–1023px` (`md:`) | iPad / Android 10–11" portrait & landscape | **Auto-Collapsed Icon Rail (`w-14`)** expanding as overlay drawer | `p-4` |
| **Desktop** | `>= 1024px` (`lg:`, `xl:`) | Laptops, macOS/Windows/Linux Tauri app | Existing collapsible sidebar (`w-56` / `w-14`) — **unchanged** | `p-6` |

---

## 3. Global Foundation (`index.html`, `src/styles/tokens.css`, `src/hooks/useViewport.ts`)

### 3.1 `index.html` & Offline PWA Manifest
1. Update viewport meta tag in `index.html`:
   ```html
   <meta name="viewport" content="width=device-width, initial-scale=1.0, viewport-fit=cover" />
   <meta name="theme-color" content="#F7F5F0" media="(prefers-color-scheme: light)" />
   <meta name="theme-color" content="#121514" media="(prefers-color-scheme: dark)" />
   <meta name="apple-mobile-web-app-capable" content="yes" />
   <meta name="apple-mobile-web-app-status-bar-style" content="default" />
   <meta name="mobile-web-app-capable" content="yes" />
   <link rel="manifest" href="/manifest.json" />
   ```
2. Create `public/manifest.json` (100% local, zero external URLs) so teachers opening MCraft over School LAN Wi-Fi on phones/iPads can tap **Add to Home Screen** for a full-screen app experience (`display: "standalone"`, `background_color: "#F7F5F0"`, `theme_color: "#1B5E4B"`).

### 3.2 `src/styles/tokens.css` — Safe Areas, Touch Ergonomics & Scrollbars
Add the following rules to `src/styles/tokens.css`:
- **Safe-Area Helpers:**
  ```css
  :root {
    --safe-top: env(safe-area-inset-top, 0px);
    --safe-bottom: env(safe-area-inset-bottom, 0px);
    --safe-left: env(safe-area-inset-left, 0px);
    --safe-right: env(safe-area-inset-right, 0px);
  }
  ```
- **Touch & Scroll Ergonomics:**
  ```css
  html, body {
    overscroll-behavior-y: contain;
    -webkit-tap-highlight-color: transparent;
  }
  button, a, [role="button"] {
    touch-action: manipulation;
  }
  .no-scrollbar::-webkit-scrollbar {
    display: none;
  }
  .no-scrollbar {
    -ms-overflow-style: none;
    scrollbar-width: none;
  }
  ```
- **Coarse Pointer Touch Targets & iOS Anti-Zoom (Does NOT alter Desktop mouse UI):**
  ```css
  @media (pointer: coarse) {
    input:not([type="checkbox"]):not([type="radio"]):not([type="range"]),
    select,
    textarea {
      font-size: max(16px, 1em);
    }
    .touch-target {
      min-height: 44px;
      min-width: 44px;
    }
  }
  ```
- **Dynamic Viewport Utility:** Replace `h-screen` / `min-h-screen` / `w-screen` across all 11 files with `h-[100dvh]` / `min-h-[100dvh]` / `w-full`.

### 3.3 Responsive Viewport Hook (`src/hooks/useViewport.ts` — New)
Create a lightweight hook using `window.matchMedia`:
```ts
export interface ViewportState {
  isPhone: boolean;     // < 640px
  isMobile: boolean;    // < 768px (phone + small tablet)
  isTablet: boolean;    // 768px .. 1023px
  isDesktop: boolean;   // >= 1024px
  isCoarsePointer: boolean; // (pointer: coarse)
}
export function useViewport(): ViewportState
```
Use this hook in `AppShell.tsx`, `PrepareNotesView.tsx`, `TimetableView.tsx`, `SlideStudioView.tsx`, `PdfAnnotationStudio.tsx`, and `MindMapView.tsx` to set smart initial defaults (e.g., closing secondary panes on mobile/tablet).

---

## 4. Adaptive AppShell & Mobile Navigation (`src/components/layout/`)

### 4.1 `src/components/layout/AppShell.tsx`
1. **Dynamic Left Padding (Reclaim 80px on Mobile/Tablet/Browser):**
   - Detect macOS Tauri desktop:
     ```ts
     const needsMacTrafficLightInset =
       isTauriRuntime() && typeof navigator !== "undefined" && /Macintosh/i.test(navigator.userAgent);
     ```
   - Apply `pl-20 pr-3` ONLY when `needsMacTrafficLightInset` is true; otherwise apply `px-2.5 sm:px-3 pt-[var(--safe-top)]`.
2. **Adaptive Top Bar (`h-12 md:h-12` with `touch-target` buttons on touch devices):**
   - Left: Drawer/Sidebar toggle (`Menu` icon on `< md`, `PanelLeftClose`/`PanelLeftOpen` on `>= md`), MCraft badge, and truncated school name (hidden on `< sm` to prevent crowding).
   - Center: On `< sm`, show a compact `Search` icon button (opens `CommandPalette`); on `>= sm`, show the full search bar trigger.
   - Right: School Wi-Fi pill (compact dot + count on `< md`), Language button (compact `EN`/`HI`/`KN` code on `< md`), Theme toggle, Profile Avatar menu.
   - **Bug Fix:** Inside `profileMenuOpen`, wrap the "Lock Vault" menuitem in `{!isLanClient && (...)}` so LAN teachers never see a broken local vault lock action.
3. **Three-Tier Navigation:**
   - **Desktop (`>= 1024px`):** Unchanged collapsible `<aside>` (`w-56` / `w-14`).
   - **Tablet (`768px–1023px`):** Default `sidebarCollapsed = true` (`w-14` icon rail); tapping expand opens the full labeled sidebar as a left overlay drawer (`fixed inset-y-0 left-0 z-40 w-64 shadow-xl`) with backdrop scrim so `<main>` never reflows abruptly.
   - **Phone (`< 768px`):**
     - Hide the in-flow `<aside>` (`hidden md:flex`).
     - Add a **Slide-Over Mobile Drawer** (`fixed inset-0 z-50 md:hidden`) showing the School Name header, Role badge, all RBAC-filtered module sections with `44px` row heights, and Settings/Preferences at the bottom. Selecting any module closes the drawer automatically.
     - Add a **Sticky Bottom Navigation Bar** (`fixed inset-x-0 bottom-0 z-30 flex md:hidden border-t border-[var(--border-subtle)] bg-[var(--bg-sidebar)] pb-[var(--safe-bottom)]`):
       - 5 role-aware tabs (`min-h-[56px]`, icon + 10px label):
         1. **Home** (`dashboard`)
         2. **Classes** (`courses`)
         3. **Roll Call** (`attendance`)
         4. **Timetable** (`timetable`)
         5. **More** (opens the Slide-Over Mobile Drawer, showing active indicator when current module is outside the primary 4).
       - Filter tabs through `canAccessModule(activeSession, id)` so restricted roles never see inaccessible tabs.
4. **Main Container Spacing:**
   - `<main className="min-w-0 flex-1 overflow-y-auto p-3 pb-20 sm:p-4 sm:pb-20 md:p-5 md:pb-5 lg:p-6">`
   - Wrap root container in `h-[100dvh] w-full` instead of `h-screen w-screen`.

### 4.2 `src/components/layout/CommandPalette.tsx`
- On `< sm`, add horizontal padding (`px-3 pt-4 sm:pt-[12vh]`) and cap results list to `max-h-[60dvh]` so mobile virtual keyboards never obscure the search results.
- Increase result row height to `py-2.5` on touch devices and hide keyboard-only footer hints (`↑↓ Navigate • ↵ Select`) on `< sm`.

---

## 5. Shared Responsive Primitives (`src/components/common/`)

Create two small reusable primitives to standardize mobile ergonomics across all 20 modules:

1. **`src/components/common/ResponsiveModal.tsx` (New):**
   - Renders as a **bottom sheet** (`items-end`, `rounded-t-[var(--radius-xl)] rounded-b-none`, `max-h-[92dvh]`, drag handle pill, `pb-[var(--safe-bottom)]`) on `< sm` (`< 640px`), and as a **centered dialog** (`sm:items-center sm:rounded-[var(--radius-xl)] sm:p-4`) on `>= sm`.
   - Includes sticky header (title + `44px` close button), scrollable body (`overflow-y-auto`), and optional sticky footer actions.
   - Adopt in `ConfirmDeleteModal.tsx`, `NoteGeneratorModal.tsx`, `NoteExportModal.tsx`, `BulkQuestionImportModal.tsx`, `StandaloneExportModal.tsx`, `WatermarkCleanerModal.tsx`, `EquationStampModal.tsx`, `WatermarkModal.tsx`, `SignaturePadModal.tsx`, `IndicDictionaryModal.tsx`, and `TimetableView` slot editor modal.
2. **`src/components/common/ResponsiveScrollTable.tsx` (New):**
   - Wraps wide tables in `overflow-x-auto -mx-3 px-3 sm:mx-0 sm:px-0` with subtle right-edge scroll fade indicator and optional sticky first column helper class (`.sticky-col`).

---

## 6. Auth, Onboarding & School LAN Connect (`src/modules/onboarding/`, `src/modules/auth/`)

1. **`src/modules/onboarding/SetupWizard.tsx`:**
   - Change outer container to `min-h-[100dvh] w-full p-3 sm:p-6`.
   - Change main card from `flex` to `flex flex-col md:flex-row`.
   - On `< md`, hide the vertical `w-[220px]` left `<aside>` and render a compact **Horizontal Stepper Header** (`Step X of 4 · Organization` with 4 progress segments + DPDP badge).
   - Change all form grids from `grid-cols-2` / `grid-cols-3` to `grid-cols-1 sm:grid-cols-2` / `grid-cols-1 sm:grid-cols-3`.
   - Change Step 4 "Add Staff Profile" row (`grid-cols-12`) to `grid-cols-1 sm:grid-cols-12` so inputs stack cleanly on phones.
   - Ensure footer Back/Continue buttons have `min-h-[44px]` on touch devices.
2. **`src/modules/auth/LanConnectView.tsx` & `src/modules/onboarding/ProfileSignInScreen.tsx`:**
   - Outer container: `min-h-[100dvh] w-full p-3 sm:p-6`; card padding `p-4 sm:p-7`.
   - Join Code & PIN inputs: `h-12` with `inputMode="numeric"` and `autoComplete="one-time-code"` for instant mobile numeric keypad.
   - Profile selection cards: `grid-cols-1 sm:grid-cols-2` with `min-h-[56px]` tap targets.

---

## 7. Module-by-Module Mobile & Tablet Optimization Plan (All 20 Modules)

### Group A — High-Frequency Daily Classroom Modules (Phone-First Priority)

1. **Attendance (`src/modules/attendance/`):**
   - `AttendanceView.tsx` & `DailyRollCallTab.tsx`:
     - Replace `min-w-[180px]` / `min-w-[220px]` with `w-full sm:w-auto sm:min-w-[180px]`.
     - Make student roll-call rows stack name/roll-no on top and full-width `P | A | L | E` segmented buttons (`min-h-[44px] flex-1`) below on `< sm` for fast one-handed thumb roll call.
     - Add a sticky bottom **"Save Attendance"** bar on `< sm` when unsaved changes exist.
   - `AttendanceSummaryTab.tsx`, `FacultyAttendanceTab.tsx`, `StudentReportCardTab.tsx`, `AttendancePolicyRosterTab.tsx`:
     - On `< md`, render summary & faculty attendance tables as stacked **Student/Faculty Summary Cards** (Name, Status badge, % Present, Action), keeping `<table>` on `>= md`.
     - In `AttendancePolicyRosterTab.tsx`, change `grid-cols-2` policy inputs to `grid-cols-1 sm:grid-cols-2`.

2. **Timetable (`src/modules/timetable/TimetableView.tsx`, `TimetableReportsPanel.tsx`, `TimetableProxyPanel.tsx`):**
   - **Phone Day-Agenda Mode (`< md`):** Add a sticky 6-day pill strip (`Mon | Tue | Wed | Thu | Fri | Sat`, defaulting to today's weekday) above a clean vertical timeline of period cards (`P1 07:50–08:30 · MATH · 10-A · R204`), with a small **"Full Week Grid"** toggle button if the teacher wants the horizontal matrix.
   - **Tablet & Desktop Matrix (`>= md`):** Keep the full weekly `<table>` inside `overflow-x-auto` with `sticky left-0 z-10 bg-[var(--bg-surface)]` on the `Period` column.
   - **Touch Drag Guard:** On coarse pointers, require a tap to edit slots (disable accidental immediate drag-on-scroll) and offer a clean **"Move / Swap Slot"** action inside the Edit Slot modal.
   - Make `TimetableReportsPanel.tsx` table horizontally scrollable with sticky first column.

3. **Academic Calendar (`src/modules/calendar/AcademicCalendarView.tsx`, `CalendarMonthGrid.tsx`):**
   - In `CalendarMonthGrid.tsx`: On `< sm`, render compact square day cells (`min-h-[48px]`) showing the day number + up to 3 color-coded event dots instead of truncated text chips; tapping any day selects it and displays its full event cards in a **Selected Day Agenda** panel directly below the calendar grid.
   - On `>= md`, keep the full multi-event cell preview.

4. **Dashboard (`src/modules/dashboard/DashboardView.tsx`):**
   - Ensure top KPI strip uses `grid-cols-2 lg:grid-cols-4` with compact padding (`p-3 sm:p-4`) and readable tabular figures.
   - Ensure quick-action buttons use `min-h-[44px]` and class-switcher dropdown never overflows `360px` (`w-full sm:w-auto sm:max-w-[200px]`).

5. **Classes, LMS & Gradebook (`src/modules/courses/`):**
   - `CoursesView.tsx`: Replace `min-w-[165px]` / `min-w-[220px]` toolbar inputs with `w-full sm:w-auto`. Make module/tab pills horizontally scrollable (`overflow-x-auto no-scrollbar`).
   - `WeightedGradebookTab.tsx` & `ExamResultsVerificationPanel.tsx`: Wrap wide grade tables in `ResponsiveScrollTable` with `sticky left-0 z-10` on the Student Name column and `min-h-[40px]` grade input cells.

### Group B — Studios, Editors, PDF & Canvas Modules (Tablet-First + Clean Phone Support)

6. **Prepare Notes Studio (`src/modules/prepare-notes/`):**
   - `PrepareNotesView.tsx`:
     - Replace `h-[calc(100vh-3.5rem)]` with `h-[calc(100dvh-7.5rem)] md:h-[calc(100dvh-4.5rem)]` and fullscreen `h-[100dvh] w-full`.
     - Initialize `showLibrary` to `window.innerWidth >= 1024` (closed on phones/tablets so the editor gets 100% width immediately).
     - On `< lg`, render `NoteNavigatorDrawer` (`w-[min(85vw,300px)]`) and `NoteInspector` (`w-[min(92vw,340px)]`) as fixed/absolute overlay drawers with a dimmed backdrop scrim; tapping a note auto-closes `NoteNavigatorDrawer` on `< lg`.
     - On `< lg`, restrict layout toggle to `Write` <-> `Preview` (hide cramped side-by-side `Split` mode).
   - `WordCraftHost.tsx`: Make the formatting toolbar horizontally scrollable (`overflow-x-auto no-scrollbar`) with `36px–40px` touch buttons; fix `onMouseDown` in `SelectionFormatBar.tsx` and `SlashInsertMenu.tsx` to `onPointerDown`.
   - `NoteGeneratorModal.tsx` & `NoteStudioModals.tsx`: Change `grid-cols-3` / `grid-cols-4` to `grid-cols-2 sm:grid-cols-3` / `grid-cols-2 sm:grid-cols-4`.

7. **PDF Annotation Studio & NCERT Hub (`src/components/pdf/`, `src/modules/ncert-hub/NcertHubView.tsx`):**
   - `PdfAnnotationStudio.tsx`:
     - Compute **Fit-to-Width zoom** automatically when `pdfDoc` loads or container resizes (`Math.max(0.45, Math.min(1.3, (containerWidth - 24) / naturalPageWidth))`) so pages fit phones (`360px`) and tablets (`768px`) without manual zooming. Add a 1-tap **"Fit"** button in the zoom bar.
     - Set `touch-none` on `surfaceRef` **only** when `tool` is a drawing/box tool (`pen`, `highlighter_stroke`, `box`, `circle`, `area_highlight`); keep `touch-pan-x touch-pan-y` in `select` and `highlight` modes so teachers can scroll pages with one finger.
     - Attach `onPointerUp={handleTextLayerMouseUp}` / `onTouchEnd={handleTextLayerMouseUp}` alongside `onMouseUp` so touch text selection creates highlights cleanly.
     - Clamp `inlinePrompt` popup to stay inside viewport bounds (`left: clamp(8px, ..., calc(100% - 232px))`).
   - `AnnotationToolbar.tsx`: Single-row horizontally scrollable touch strip (`overflow-x-auto no-scrollbar`) on `< lg` with `min-h-[40px] min-w-[40px]` tool buttons.
   - `NcertHubView.tsx`: Full-screen reader overlay uses `h-[100dvh]`; collapse chapter/notes sidebar into a slide-over drawer on `< lg`.

8. **Slide Studio (`src/modules/slideshow/`):**
   - `InteractiveSlideCanvas.tsx` (lines 776, 786) & `PresenterViewWindow.tsx` (line 308): Replace `onMouseDown` with `onPointerDown` + `setPointerCapture` + `touch-none` so moving/resizing slide elements and using the laser pointer work seamlessly on tablets/iPads.
   - `SlideStudioView.tsx`: On `< lg`, convert left slide-filmstrip into a horizontal scrollable bottom strip (`h-20 overflow-x-auto flex-row`) and move the right inspector panel into an on-demand slide-over sheet, giving the 16:9 slide canvas full width.
   - `SlideExportModal.tsx`: Change `grid-cols-2` / `grid-cols-3` to `grid-cols-1 sm:grid-cols-2` / `sm:grid-cols-3`.

9. **Mind Map Studio (`src/modules/mindmap/MindMapView.tsx`):**
   - Add `touch-none` on the canvas stage, implement unified Pointer Events pan + two-finger pinch-to-zoom, and place floating touch-friendly zoom/fit/add-node controls (`44px` buttons) at bottom-right above the mobile bottom nav.
   - Collapse inspector/style drawer to an overlay sheet on `< lg`.

10. **Tests, Exam Prep, OCR Grading, Study Plan, News Feed, Reports, EOMS, Settings & Classroom LAN:**
    - **OCR Grading (`OcrGradingView.tsx`):** Add mobile camera capture support (`<input type="file" accept="image/*,application/pdf" capture="environment" />`) in LAN browser mode so teachers can photograph answer sheets directly from their phone/tablet and submit them to the Host PC! Stack image preview and grading rubric vertically on `< lg`.
    - **Exam Prep (`ExamPrepStudioView.tsx`, `PyqVaultTab.tsx`, `PyqPdfCanvasViewer.tsx`):** Replace `min-w-[240px]` / `min-w-[200px]` filter controls with `w-full sm:w-auto sm:min-w-[...]`; fit PYQ PDF canvas to container width on phones/tablets.
    - **Tests (`TestsView.tsx`, `InteractiveQuizRunner.tsx`, `QuizSettingsDrawer.tsx`, `QuestionBankManager.tsx`):** Replace `min-w-[240px]` with `w-full sm:w-auto`; make `QuizSettingsDrawer` `w-full max-w-md` (`w-[min(100vw,420px)]`) and enlarge question-navigator pills in `InteractiveQuizRunner` to `h-10 min-w-[40px]` on touch devices.
    - **Study Plan (`StudyPlanView.tsx`), News Feed (`NewsFeedView.tsx`), Reports (`CustomReportBuilderView.tsx`):** Replace `min-w-[160px]`–`min-w-[180px]` filter inputs with `w-full sm:w-auto` and ensure filter rows wrap cleanly without overflow.
    - **Settings & School LAN Host (`SettingsView.tsx`, `RbacAndRolloverPanel.tsx`, `SchoolLanHostPanel.tsx`, `BackupAndDpdpPanel.tsx`):**
      - Make Settings category tabs horizontally scrollable (`overflow-x-auto no-scrollbar`) on `< lg`.
      - In `SchoolLanHostPanel.tsx`, render the Connected Teachers list as stacked cards on `< md` (showing Teacher Name, Role, Device, IP, Last Active, and full-width Revoke button) and keep the `<table>` on `>= md`.
    - **EOMS (`src/modules/eoms/`):** Make tab bar horizontally scrollable, wrap `EomsSupportTab.tsx` table in `ResponsiveScrollTable`, and size `EomsAuditTrailDrawer.tsx` to `w-[min(100vw,440px)]`.
    - **Indic IME (`IndicImeOverlay.tsx`):** Switch `onMouseDown` to `onPointerDown` and clamp candidate popup inside viewport edges so it never clips off-screen on narrow phones.
    - **Classroom LAN Modal (`ClassroomLanModal.tsx`):** Wrap in `ResponsiveModal` and center QR code cleanly on phones/tablets.

---

## 8. Phased Implementation Plan for Antigravity

Execute phases strictly in order, checking `npx tsc --noEmit` and Vitest gates after each phase.

### Phase 1: Global Viewport, Safe-Area CSS, PWA Manifest & `useViewport`
- **Files:** `index.html`, `public/manifest.json` (new), `src/styles/tokens.css`, `src/hooks/useViewport.ts` (new), `src/components/common/ResponsiveModal.tsx` (new), `src/components/common/ResponsiveScrollTable.tsx` (new).
- **Tasks:**
  1. Update `index.html` meta tags + create `public/manifest.json`.
  2. Add safe-area variables, `.no-scrollbar`, coarse-pointer `44px` touch targets, and iOS 16px input anti-zoom rules in `tokens.css`.
  3. Replace all 11 `h-screen` / `min-h-screen` / `w-screen` usages with `h-[100dvh]` / `min-h-[100dvh]` / `w-full`.
  4. Build `useViewport.ts`, `ResponsiveModal.tsx`, and `ResponsiveScrollTable.tsx`.
- **Gate:** `npx tsc --noEmit` passes.

### Phase 2: Adaptive `AppShell`, Mobile Bottom Nav, Slide-Over Drawer & Auth Screens
- **Files:** `src/components/layout/AppShell.tsx`, `src/components/layout/CommandPalette.tsx`, `src/modules/onboarding/SetupWizard.tsx`, `src/modules/onboarding/ProfileSignInScreen.tsx`, `src/modules/auth/LanConnectView.tsx`.
- **Tasks:**
  1. Conditional macOS `pl-20` inset; responsive top bar; hide `Lock Vault` in `profileMenuOpen` when `isLanClient` is true.
  2. Implement `< md` Slide-Over Navigation Drawer + 5-tab RBAC-filtered Mobile Bottom Navigation Bar + `md` auto-collapsed icon rail.
  3. Make `CommandPalette`, `SetupWizard`, `ProfileSignInScreen`, and `LanConnectView` fully phone/tablet responsive.
- **Gate:** `npm run build` passes; no horizontal overflow at `360px` on boot, login, and shell.

### Phase 3: High-Frequency Daily Classroom Modules (Phone-First)
- **Files:** `src/modules/attendance/*`, `src/modules/timetable/*`, `src/modules/calendar/*`, `src/modules/dashboard/DashboardView.tsx`, `src/modules/courses/*`.
- **Tasks:**
  1. Thumb-friendly Attendance roll-call rows + sticky Save bar + mobile summary cards.
  2. Timetable phone Day-Agenda view (`Mon–Sat` strip) + sticky-column tablet matrix + touch drag guard.
  3. Calendar compact dot-grid + Selected Day Agenda below on `< sm`.
  4. Gradebook & Exam Verification sticky-column `ResponsiveScrollTable` + filter wrapping.
- **Gate:** `npx tsc --noEmit` passes.

### Phase 4: Studios, PDF, Slides & Mind Map (Tablet-First + Touch Pointer Events)
- **Files:** `src/modules/prepare-notes/*`, `src/components/pdf/*`, `src/modules/ncert-hub/NcertHubView.tsx`, `src/modules/slideshow/*`, `src/modules/mindmap/MindMapView.tsx`, `src/components/indic/IndicImeOverlay.tsx`.
- **Tasks:**
  1. `PrepareNotesView`: default `showLibrary = false` on `< 1024px`, overlay drawers for Navigator & Inspector, scrollable formatting bar, `onPointerDown` fixes.
  2. `PdfAnnotationStudio`: Fit-to-Width auto-zoom, conditional `touch-none` for drawing tools, touch text-highlight support, scrollable `AnnotationToolbar`.
  3. `InteractiveSlideCanvas` & `PresenterViewWindow`: migrate `onMouseDown` to Pointer Events (`onPointerDown` + `setPointerCapture` + `touch-none`); responsive filmstrip/inspector on `< lg`.
  4. `MindMapView`: pointer pan + pinch-to-zoom + floating touch controls.
- **Gate:** `npm run build` passes.

### Phase 5: Remaining Modules, Modals & Mobile Camera Capture
- **Files:** `src/modules/ocr-grading/OcrGradingView.tsx`, `src/modules/exam-prep/*`, `src/modules/tests/*`, `src/modules/study-plan/StudyPlanView.tsx`, `src/modules/news-feed/NewsFeedView.tsx`, `src/modules/reports/CustomReportBuilderView.tsx`, `src/modules/settings/*`, `src/modules/eoms/*`, `src/modules/classroom-lan/ClassroomLanModal.tsx`.
- **Tasks:**
  1. Add mobile camera capture (`capture="environment"`) for LAN browser OCR grading uploads.
  2. Eliminate all fixed `min-w-[180px..240px]` mobile overflow triggers across remaining modules.
  3. Adopt `ResponsiveModal` for all dialogs and mobile card layout for `SchoolLanHostPanel` connected devices.
- **Gate:** `npm run build` passes.

### Phase 6: Automated Responsive Invariants & Multi-Viewport QA
- **Files:** `src/__tests__/responsive_layout_invariants.test.ts` (new).
- **Tasks:** Implement automated tests below and run full test suite.

---

## 9. Verification & QA Matrix

### A. Automated Tests (`npx vitest run`)
1. **`src/__tests__/responsive_layout_invariants.test.ts` (New):**
   - Static audit verifying **zero** raw `h-screen` or `w-screen` classes remain in `src/App.tsx`, `src/components/layout/AppShell.tsx`, `src/modules/auth/LanConnectView.tsx`, `src/modules/onboarding/SetupWizard.tsx`, and `src/modules/prepare-notes/PrepareNotesView.tsx` (must use `100dvh` / `w-full`).
   - Static audit verifying `index.html` includes `viewport-fit=cover` and `manifest.json`.
   - Static audit verifying **zero** mouse-only `onMouseDown` handlers remain in `InteractiveSlideCanvas.tsx` and `PresenterViewWindow.tsx` (replaced by `onPointerDown`).
   - Unit test verifying `useViewport` breakpoints (`360px` -> `isPhone: true, isMobile: true`, `768px` -> `isTablet: true`, `1280px` -> `isDesktop: true`).
2. **Existing Suites (Zero Regressions):**
   - `npx vitest run src/__tests__/unslop_design_invariants.test.ts` (confirms zero `Sparkles`, zero `indigo-*`, zero `purple-*`).
   - `npx vitest run` (all existing unit tests pass).
   - `npm run build` (clean production TypeScript + Vite bundle).

### B. Multi-Viewport Manual QA Checklist (Chrome DevTools + Real School Wi-Fi Device)
Test each viewport via School LAN Browser (`<host-ip>:8421`) and Desktop Tauri:
1. **Phone Portrait (`360x800` & `390x844`):**
   - Zero horizontal page scroll (`document.documentElement.scrollWidth <= window.innerWidth`) across all 20 modules.
   - Bottom nav clears iOS home indicator (`safe-area-inset-bottom`); tapping **More** opens slide-over drawer with all permitted modules.
   - Attendance roll call, Timetable Day-Agenda, Calendar dot-grid, and LAN Sign-In work one-handed without zooming or clipping.
2. **Tablet Portrait (`768x1024`) & Landscape (`1024x768`):**
   - Icon rail auto-collapses on `768px`, expanding cleanly as an overlay.
   - `PrepareNotesView`, `PdfAnnotationStudio` (pen/highlight touch), `SlideStudioView` (touch drag/resize), and `MindMapView` (pan/pinch) feel native on iPad/Android tablet.
3. **Desktop (`1440x900` macOS Tauri):**
   - Traffic-light `pl-20` inset preserved; sidebar, multi-pane studios, and desktop density (`h-8` controls) remain completely unchanged.
