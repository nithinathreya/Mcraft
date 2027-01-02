# MCraft: JSXGraph Interactive 2D/3D Math, Geometry & Physics Integration (`agy` Implementation Spec)

> **Purpose:** Integrate **`https://github.com/jsxgraph/jsxgraph.git`** (`jsxgraph@^1.14.4`, dual-licensed **MIT** / LGPL-3.0) across MCraft to unlock **interactive 2D/3D geometry, calculus, vector/slope fields, physics simulations, and Moodle STACK-style auto-graded graphical math questions** — 100% offline-first, strictly compliant with Tauri v2's zero-`unsafe-eval` CSP, and wired into **Question Bank / Exam Prep, Slide Studio (Live Projector), Prepare Notes, Mind Map Studio, and a dedicated Interactive STEM Lab**.
> **Target Tooling:** Google Antigravity (`agy`) targeting `/Users/shashank/Desktop/Mcraft` (Tauri v2 + Rust + SQLCipher + Vite 5 + React 18 + TypeScript + KaTeX 0.16 + Excalidraw 0.18).

---

## 1. Architectural Principles & Non-Negotiable Constraints

1. **MIT License Compatibility:**
   - Upstream `https://github.com/jsxgraph/jsxgraph.git` is dual-licensed under **MIT (`LICENSE.MIT`)** or LGPL-3.0. Elect the **MIT License**, install `jsxgraph@^1.14.4` via npm (`npm install jsxgraph`), and record attribution in `CONTRIBUTIONS.md`.
2. **Strict Tauri v2 CSP Compliance — Zero `eval()` / Zero `new Function()`:**
   - `src-tauri/tauri.conf.json` enforces `"csp": "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' asset: blob: data:; connect-src 'self'"`.
   - **NEVER** weaken the CSP with `'unsafe-eval'`, and **NEVER** execute untrusted JavaScript or `board.jc.parse(...)` JS-compilation mode on imported JSON constructions (which would break CSP and create an XSS vector across School LAN / Moodle / NCERT imports).
   - Instead, execute all constructions through a **Declarative JSON Construction Schema (`JsxGraphSpec`)** paired with a **pure TypeScript recursive-descent Safe Math Evaluator (`safeMathEval.ts`)** that compiles expressions like `a * sin(b * x + c)` or `sin(x) * cos(y)` into safe closures `(vars) => number` passed directly to `board.create(...)` / `view3d.create(...)`.
3. **Zero Startup Bundle Bloat (`vite.config.ts`):**
   - Isolate `jsxgraph` into its own lazy Rollup chunk (`vendor-jsxgraph`) and exclude it from `modulePreload` (matching `vendor-excalidraw`, `vendor-katex`, `vendor-pdfjs`).
   - Bundle `jsxgraph/distrib/jsxgraph.css` locally inside the lazy-loaded `JsxGraphBoard.tsx` component (never via CDN).
4. **Dual-Mode Rendering (Live Interactive + Print-Ready Sanitized SVG):**
   - Interactive screens (Classroom Lab, Slide Present Mode, Note Preview, Digital Quizzes) render the live draggable JSXGraph board with KaTeX math labels (`useKatex: true`).
   - Printouts, exam PDFs, monochrome photocopier previews, slide thumbnails, and Excalidraw insertions use sanitized static SVG snapshots exported via `XMLSerializer` on `board.renderer.svgRoot` and processed through Rust `src-tauri/src/engines/diagram_svg.rs`.
5. **Hidden-Container & Resize Safety:**
   - Always size containers via `ResizeObserver` calling `board.resizeContainer(w, h)` and clean up boards with `JXG.JSXGraph.freeBoard(board)` on unmount to prevent memory leaks and zero-dimension renders inside modals/tabs.

---

## 2. Step-by-Step Implementation Plan

### Step 1: Install JSXGraph & Configure Lazy Chunking

- **MODIFY:** `package.json` — add `"jsxgraph": "^1.14.4"` to `dependencies` and run `npm install`.
- **MODIFY:** `vite.config.ts`:
  - In `build.modulePreload.resolveDependencies`, also exclude `!d.includes("vendor-jsxgraph")` and `!d.includes("StemLabView")`.
  - In `build.rollupOptions.output.manualChunks(id)`, add:
    ```ts
    if (id.includes("/node_modules/jsxgraph/")) {
      return "vendor-jsxgraph";
    }
    ```
- **MODIFY:** `CONTRIBUTIONS.md` — add JSXGraph (`https://github.com/jsxgraph/jsxgraph`, MIT License) to the third-party acknowledgments table.

---

### Step 2: Build the CSP-Safe Math Evaluator & Declarative Construction Schema

- **CREATE:** `src/components/jsxgraph/safeMathEval.ts`
  - Pure TypeScript tokenizer + recursive-descent parser (zero `eval`, zero `Function`, zero prototype access).
  - Supported syntax:
    - Numbers (integers, decimals, scientific notation `1e-3`), parentheses `(...)`.
    - Operators with standard precedence & right-associative exponentiation: `+`, `-`, `*`, `/`, `^`, unary `-` / `+`, implicit multiplication (`2x`, `3(x+1)`, `2sin(x)`).
    - Constants: `pi`, `e`, `tau`.
    - Safe math functions: `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `sinh`, `cosh`, `tanh`, `sqrt`, `cbrt`, `abs`, `ln`, `log`, `log10`, `log2`, `exp`, `floor`, `ceil`, `round`, `sign`, `min`, `max`, `pow`.
    - Variables bound from a `Record<string, number>` (e.g., `x`, `y`, `t`, and live slider names `a`, `b`, `c`, `r`, `u`, `theta`, `n`).
  - Exports:
    - `compileMathExpr(expr: string): { ok: true; fn: (vars: Record<string, number>) => number; astVars: string[] } | { ok: false; error: string }`
    - `evaluateMathExpr(expr: string, vars?: Record<string, number>): number`
  - Security guardrails: reject expressions > 512 chars, nesting depth > 24, or any forbidden identifier (`__proto__`, `constructor`, `prototype`, `window`, `document`, `eval`, `Function`).

- **CREATE:** `src/components/jsxgraph/jsxgraphSpec.ts`
  - Defines the versioned, JSON-serializable `JsxGraphSpec` and auto-grading check types:
    ```ts
    export type JsxGraphMode = "2d" | "3d";

    export type JsxGraphElementSpec =
      | {
          id: string;
          type: "slider";
          from: [number, number];
          to: [number, number];
          range: [number, number, number]; // [min, initial, max]
          name: string;                    // variable name bound into safeMathEval, e.g. "a"
          snapWidth?: number;
          precision?: number;
          color?: string;
        }
      | {
          id: string;
          type: "point";
          coords: [number | string, number | string]; // numbers or safeMathEval exprs
          name?: string;
          fixed?: boolean;
          snapToGrid?: boolean;
          color?: string;
          size?: number;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "glider";
          coords: [number, number];
          on: string; // parent element id
          name?: string;
          color?: string;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "segment" | "line" | "ray" | "arrow";
          from: string; // point id
          to: string;   // point id
          name?: string;
          color?: string;
          dash?: number;
          strokeWidth?: number;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "circle";
          center: string;           // point id
          radius: number | string;  // number, point id, or safeMathEval expr
          color?: string;
          fillColor?: string;
          fillOpacity?: number;
          dash?: number;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "polygon";
          vertices: string[];
          fillColor?: string;
          fillOpacity?: number;
          strokeColor?: string;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "angle";
          points: [string, string, string]; // [P1, vertex, P2]
          name?: string;
          radius?: number;
          color?: string;
          showValue?: boolean;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "midpoint" | "perpendicular" | "parallel" | "bisector" | "tangent";
          parents: string[];
          name?: string;
          color?: string;
          dash?: number;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "functiongraph";
          expr: string; // in terms of x and slider names
          domain?: [number | string, number | string];
          name?: string;
          color?: string;
          strokeWidth?: number;
          dash?: number;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "curve";
          xExpr: string; // in terms of t and slider names
          yExpr: string;
          tRange: [number | string, number | string];
          name?: string;
          color?: string;
          strokeWidth?: number;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "integral" | "riemannsum";
          curveId: string;
          from: number | string;
          to: number | string;
          bins?: number | string; // for riemannsum (number or slider name)
          riemannType?: "left" | "right" | "middle" | "upper" | "lower" | "trapezoidal";
          color?: string;
          fillOpacity?: number;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "slopefield" | "vectorfield";
          dxExpr?: string; // for vectorfield
          dyExpr: string;  // dy/dx for slopefield, vy for vectorfield
          xBounds?: [number, number, number]; // [min, steps, max]
          yBounds?: [number, number, number];
          color?: string;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "tapemeasure";
          from: [number, number];
          to: [number, number];
          name?: string;
          precision?: number;
        }
      | {
          id: string;
          type: "text";
          coords: [number | string, number | string];
          text: string;          // supports KaTeX \( ... \) and dynamic {{expr}} tokens
          useKatex?: boolean;
          fontSize?: number;
          color?: string;
          fixed?: boolean;
          answer_only?: boolean;
        }
      // ── 3D Elements (mounted on `view3d` when mode === "3d") ──
      | {
          id: string;
          type: "point3d";
          coords: [number | string, number | string, number | string];
          name?: string;
          color?: string;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "line3d" | "plane3d";
          point: [number | string, number | string, number | string];
          dir1: [number | string, number | string, number | string];
          dir2?: [number | string, number | string, number | string]; // plane3d
          color?: string;
          fillOpacity?: number;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "sphere3d";
          center: [number | string, number | string, number | string];
          radius: number | string;
          color?: string;
          fillOpacity?: number;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "functiongraph3d";
          zExpr: string; // in terms of x, y, and slider names
          xRange: [number, number];
          yRange: [number, number];
          stepsU?: number;
          stepsV?: number;
          color?: string;
          answer_only?: boolean;
        }
      | {
          id: string;
          type: "curve3d";
          xExpr: string;
          yExpr: string;
          zExpr: string;
          tRange: [number, number];
          color?: string;
          strokeWidth?: number;
          answer_only?: boolean;
        };

    export type JsxGraphGradingCheck =
      | {
          id: string;
          label: string;
          kind: "point_near";
          elementId: string;
          target: [number, number];
          tolerance: number;
        }
      | {
          id: string;
          label: string;
          kind: "slider_value";
          elementId: string;
          target: number;
          tolerance: number;
        }
      | {
          id: string;
          label: string;
          kind: "distance_between";
          fromId: string;
          toId: string;
          target: number;
          tolerance: number;
        }
      | {
          id: string;
          label: string;
          kind: "angle_deg";
          points: [string, string, string];
          targetDeg: number;
          toleranceDeg: number;
        }
      | {
          id: string;
          label: string;
          kind: "point_on_function";
          elementId: string;
          expr: string;
          tolerance: number;
        };

    export interface JsxGraphSpec {
      version: 1;
      title: string;
      subject: "math" | "physics" | "statistics" | "chemistry";
      grade_range?: string;          // e.g. "Class 9–10", "Class 11–12 / JEE"
      ncert_chapter_hint?: string;   // e.g. "Class 10 Ch. 10 Circles"
      mode: JsxGraphMode;
      boundingBox: [number, number, number, number]; // [xMin, yMax, xMax, yMin]
      axis?: boolean;
      grid?: boolean;
      keepAspectRatio?: boolean;
      showNavigation?: boolean;
      // Optional 3D view box for mode === "3d"
      view3dBounds?: {
        xRange: [number, number];
        yRange: [number, number];
        zRange: [number, number];
        az?: number;
        el?: number;
      };
      elements: JsxGraphElementSpec[];
      grading_checks?: JsxGraphGradingCheck[];
    }
    ```
  - Also export `evaluateJsxGraphResponse(spec, stateSnapshot)` returning `{ passed: boolean; scorePct: number; results: Array<{ id: string; label: string; passed: boolean; actual: string }> }` for deterministic Moodle STACK-style graphical auto-grading.

---

### Step 3: Build the Core Lazy `<JsxGraphBoard />` Component & SVG/PNG Exporter

- **CREATE:** `src/components/jsxgraph/JsxGraphBoard.tsx`
- **Responsibilities:**
  1. Dynamically imports `jsxgraph` and `jsxgraph/distrib/jsxgraph.css` (`import("jsxgraph")`) inside `useEffect` so the main bundle never pays for JSXGraph until a board actually mounts.
  2. Initializes `JXG.JSXGraph.initBoard(containerId, { boundingbox, axis, grid, keepaspectratio, showCopyright: false, showNavigation, renderer: "svg", pan: { enabled: interactive }, zoom: { enabled: interactive, wheel: interactive } })`.
  3. Enables KaTeX rendering (`JXG.Options.text.useKatex = true`) using MCraft's already-installed `katex@^0.16.47` (`window.katex = katex` set lazily before board creation so JSXGraph renders crisp offline math formulas inside labels without MathJax or network requests).
  4. Executes `spec.elements` in declaration order:
     - Skips elements with `answer_only: true` when `displayMode === "question"`.
     - Highlights `answer_only: true` elements in `#059669` (emerald) when `displayMode === "solution"` (and `#111827` dashed in `displayMode === "print"`).
     - Builds live `getSliderVars()` helper reading `slider.Value()` so dependent `point`, `functiongraph`, `curve`, `integral`, `riemannsum`, `functiongraph3d`, and `text` (`{{expr}}` template substitution) update in real time at 60fps as teachers/students drag sliders or vertices.
  5. Exposes an imperative `JsxGraphBoardHandle` via `useImperativeHandle`:
     - `exportSvg(): string` — serializes `board.renderer.svgRoot` via `XMLSerializer`, strips transient cursor/highlight overlays, ensures `xmlns` and explicit `viewBox="0 0 <w> <h>"`, and returns clean standalone SVG markup.
     - `exportPngDataUrl(scale?: number): Promise<string>` — draws serialized SVG onto an offscreen `<canvas>` at 2x scale for crisp raster export.
     - `resetBoard(): void` — re-initializes all points/sliders to initial coordinates/values.
     - `getStateSnapshot(): Record<string, { x?: number; y?: number; value?: number }>` — returns current coordinates/slider values for auto-grading (`evaluateJsxGraphResponse`) or saving teacher adjustments.
  6. Includes a compact floating toolbar (optional `showToolbar` prop): **Reset**, **Zoom In/Out**, **Fullscreen**, **Check Answer** (when `spec.grading_checks?.length` and `displayMode === "assessment"`), and **Export SVG / PNG**.
  7. Stops pointer/mouse/touch propagation on the board container when embedded inside slides or Excalidraw overlays so dragging a point never accidentally advances a slide.

---

### Step 4: Curate 18+ Offline NCERT Class 6–12 & JEE/NEET Interactive Presets

- **CREATE:** `src/components/jsxgraph/ncertPresets.ts`
- Provide ready-to-use, classroom-tested `JsxGraphSpec` presets grouped by curriculum tier:
  1. **Class 6–8 Math:**
     - `ncert_triangle_angle_sum` — Draggable $\triangle ABC$ with live $\angle A + \angle B + \angle C = 180^\circ$ verification.
     - `ncert_parallel_transversal` — Parallel lines cut by draggable transversal showing corresponding & alternate interior angles.
     - `ncert_pythagoras_squares` — Interactive right triangle showing $a^2 + b^2 = c^2$ live areas.
  2. **Class 9–10 Math:**
     - `ncert_circle_central_angle` — Draggable chord & circumference point proving $\angle AOB = 2\angle ACB$.
     - `ncert_linear_pair_solver` — Sliders for $a_1x + b_1y = c_1$ and $a_2x + b_2y = c_2$ showing unique/infinite/no solution geometry.
     - `ncert_quadratic_parabola` — $y = ax^2 + bx + c$ with live vertex, discriminant $\Delta = b^2 - 4ac$, and real roots.
     - `ncert_trig_unit_circle` — Glider on unit circle tracing $\sin\theta$ and $\cos\theta$ waves live.
     - `ncert_coordinate_section` — Section formula & midpoint interactive segment with tape measure.
  3. **Class 11–12 Math (NCERT & JEE):**
     - `ncert_conic_sections` — Unified conic explorer (eccentricity $e$ slider morphing circle $\to$ ellipse $\to$ parabola $\to$ hyperbola with foci & directrix).
     - `ncert_derivative_tangent` — Interactive $f(x)$ with draggable point $P(x_0, f(x_0))$, secant-to-tangent slider $h \to 0$, and live slope $f'(x_0)$.
     - `ncert_riemann_integral` — Definite integral $\int_a^b f(x)\,dx$ with adjustable bounds $a, b$ and partition slider $n$ (Riemann rectangles vs exact area).
     - `ncert_diff_eq_slopefield` — Interactive slope field (`slopefield`) for $\frac{dy}{dx} = f(x, y)$ with draggable initial-condition point.
     - `ncert_lpp_feasible_region` — Class 12 Linear Programming corner-point feasible polygon & sliding objective line $Z = ax + by$.
     - `ncert_3d_vectors_plane` — **`view3d`** 3D coordinate space with draggable vectors, dot/cross product normal, and intersecting `plane3d`.
     - `ncert_3d_surface_explorer` — **`view3d`** 3D surface $z = a\sin(x)\cos(y)$ + `sphere3d` with orbit camera & parameter slider.
  4. **Class 11–12 Physics (NCERT & JEE/NEET):**
     - `ncert_projectile_motion` — Sliders for initial velocity $u$, launch angle $\theta$, and gravity $g$, plotting $y(x)$ with live Range $R$, Max Height $H$, and Time of Flight $T$.
     - `ncert_shm_wave_superposition` — Two harmonic waves $y_1, y_2$ + live resultant wave $y_1 + y_2$ with amplitude/frequency/phase sliders (constructive vs destructive interference).
     - `ncert_ray_optics_lens` — Convex/concave lens principal ray diagram (draggable object position $u$, focal length slider $f$, live real/virtual image $v$ & magnification $m$).
     - `ncert_electric_vectorfield` — 2D electrostatic `vectorfield` around movable point charges.

---

### Step 5: Build the Visual Authoring Studio Modal (`JsxGraphStudioModal.tsx`)

- **CREATE:** `src/components/jsxgraph/JsxGraphStudioModal.tsx`
- Reusable modal (wrapping MCraft's `ResponsiveModal`) invoked from **Question Diagram Studio**, **Slide Studio**, **Prepare Notes**, **Mind Map Studio**, and **STEM Lab**.
- **Layout:**
  - **Left Pane:** Preset Gallery (filterable by Class 6–8, Class 9–10, Class 11–12 Math, Physics, 3D) + Element Builder (1-click Add Slider, Function $y=f(x)$, Point, Segment, Circle, Polygon, Angle, Integral/Riemann Sum, Slope/Vector Field, KaTeX Label, or 3D Surface/Sphere/Plane).
  - **Center Stage:** Live `<JsxGraphBoard />` with tab switcher: **Interactive Edit** | **Question Preview** (hides `answer_only` elements) | **Solution Preview** (reveals `answer_only`) | **Print B&W Preview**.
  - **Right Inspector:** Edit selected element properties (formula expression with live `compileMathExpr` validation badge, bounds, color, KaTeX label, `answer_only` toggle, and optional `grading_checks` rules for interactive assessment questions). Also includes a collapsible **JSON Spec Editor** tab for power users / copy-pasting constructions.
  - **Footer Actions:** `"Save Interactive Diagram"` (captures `spec`, `question_svg`, and `solution_svg` via `boardRef.current.exportSvg()` in both question and solution modes and returns them to the caller!).

---

### Step 6: Deep Integration Across MCraft Modules

#### 6A. Question Bank, NCERT Q&A & Exam Prep (Frontend + Rust Backend)

- **MODIFY `src/lib/types.ts`:**
  - Add `JsxGraphDiagramSpec`:
    ```ts
    export interface JsxGraphDiagramSpec {
      kind: "jsxgraph";
      subject: "math" | "physics" | "statistics" | "chemistry";
      diagram_version: 1;
      alt_text: string;
      caption?: string | null;
      jsxgraph_spec: JsxGraphSpec;
      question_svg: string;
      solution_svg?: string | null;
      interactive_in_quiz?: boolean;
    }
    ```
  - Add `JsxGraphDiagramSpec` to the `QuestionDiagram` union.
  - Add optional `jsxgraphSpec?: JsxGraphSpec` to `McraftExcalidrawCustomData`.

- **MODIFY `src-tauri/src/domain/test_exam.rs`:**
  - Add `JsxGraphDiagramSpec` struct:
    ```rust
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct JsxGraphDiagramSpec {
        pub subject: String,
        #[serde(default = "default_diagram_version")]
        pub diagram_version: u32,
        pub alt_text: String,
        #[serde(default)]
        pub caption: Option<String>,
        pub jsxgraph_spec: serde_json::Value,
        pub question_svg: String,
        #[serde(default)]
        pub solution_svg: Option<String>,
        #[serde(default)]
        pub interactive_in_quiz: Option<bool>,
    }
    ```
  - Add `JsxGraph(JsxGraphDiagramSpec)` variant to `QuestionDiagram` enum and update `alt_text()` and `subject_hint()`.

- **MODIFY `src-tauri/src/engines/diagram_svg.rs`:**
  - Handle `QuestionDiagram::JsxGraph(spec)` in `render_question_diagram_svg(...)`: select `solution_svg` (if `mode == "solution"` and non-empty) else `question_svg`, pass through `sanitize_svg_markup`, and apply `normalize_svg_for_print` when `mode == "print"`.
  - Add unit test `jsxgraph_diagram_sanitizes_and_normalizes_for_print`.

- **MODIFY `src/components/common/QuestionDiagramRenderer.tsx`:**
  - Recognize `diagram.kind === "jsxgraph"` with badge `${diagram.subject} • JSXGraph Interactive`.
  - Render the fast pre-baked SVG by default for list/print performance, and provide an inline **"Interact Live"** toggle button (or auto-mount live `<JsxGraphBoard />` when `diagram.interactive_in_quiz` is true during practice/quiz mode, including the **"Check Answer"** auto-grader if `grading_checks` exist).

- **MODIFY `src/components/common/DiagramEditorModal.tsx`:**
  - Add a **"JSXGraph Plot"** button next to `"Bioicons"` in the studio toolbar.
  - Clicking it opens `JsxGraphStudioModal`; on save, encodes the exported SVG as `data:image/svg+xml;base64,...`, inserts it into Excalidraw at viewport center with `customData: { jsxgraphSpec }`, and allows re-opening the JSXGraph editor if a user selects a JSXGraph image element!

#### 6B. Slide Studio & Live Projector Presenter (`src/modules/slideshow/`)

- **MODIFY `src/modules/slideshow/slideBridge.ts`:**
  - Add `"jsxgraph"` to `SlideElement["kind"]`, plus optional `jsxgraph_spec?: JsxGraphSpec | null` and `jsxgraph_fallback_svg?: string | null`.
  - Update `irToMarkdownDraft` to emit `<!-- mcraft:jsxgraph ... -->` comments for round-trip preservation.
- **MODIFY `src-tauri/src/engines/slideshow_engine.rs`:**
  - Add `#[serde(default)] pub jsxgraph_spec: Option<serde_json::Value>` and `#[serde(default)] pub jsxgraph_fallback_svg: Option<String>` to the Rust `SlideElement` struct so SQLCipher slide decks and exports persist JSXGraph elements seamlessly without breaking existing decks.
- **MODIFY `src/modules/slideshow/SlideStageRenderer.tsx`:**
  - Add `if (el.kind === "jsxgraph")` branch:
    - In `mode === "present"` or `mode === "kiosk"`: render live interactive `<JsxGraphBoard spec={el.jsxgraph_spec} interactive showToolbar />` so the teacher can drag vertices, move sliders, and orbit 3D surfaces **live on the classroom projector**.
    - In `mode === "edit"` / `"thumbnail"` / `"scroll"`: render the crisp cached `jsxgraph_fallback_svg` (with an `"Interactive JSXGraph"` corner badge) so thumbnail strips and canvas drag-and-drop stay instant.
- **MODIFY `src/modules/slideshow/SlideStudioView.tsx`:**
  - Add **"Interactive Graph (JSXGraph)"** button in the Insert toolbar opening `JsxGraphStudioModal` and inserting a new `kind: "jsxgraph"` element onto the active slide (and allowing double-click to edit an existing `jsxgraph` element).

#### 6C. Prepare Notes Studio (`src/modules/prepare-notes/`)

- **MODIFY `src/modules/prepare-notes/SlashInsertMenu.tsx`:**
  - Add `{ id: "jsxgraph", label: "Interactive Graph", hint: "2D/3D JSXGraph", icon: Compass }` to `SLASH_COMMANDS`.
- **MODIFY `src/modules/prepare-notes/PrepareNotesView.tsx`:**
  - Handle `"jsxgraph"` slash command (and toolbar button) by opening `JsxGraphStudioModal` and inserting a fenced ```` ```jsxgraph\n<compact JSON>\n``` ```` block into the note markdown.
- **MODIFY `src/modules/prepare-notes/NoteRichPreview.tsx`:**
  - Detect ```` ```jsxgraph ```` fenced blocks and render an interactive `<JsxGraphBoard />` preview card with a quick **Edit Graph** button (and static SVG fallback for print/export).

#### 6D. Mind Map Studio (`src/modules/mindmap/MindMapView.tsx`)

- **MODIFY `src/modules/mindmap/MindMapView.tsx`:**
  - Add a **"Math Plot"** button next to `"Bioicons"` in the toolbar (and narrow-screen Tools menu) that opens `JsxGraphStudioModal` and drops the exported vector SVG onto the Excalidraw canvas via `canvasApi.addFiles(...)` + `image` element with `customData.jsxgraphSpec`.

#### 6E. Dedicated Interactive STEM Lab Module (`src/modules/stem-lab/StemLabView.tsx`)

- **CREATE:** `src/modules/stem-lab/StemLabView.tsx`
  - Full-screen classroom teaching workspace featuring:
    - **NCERT Class 6–12 & JEE/NEET Preset Browser** (searchable by grade, subject, chapter, 2D/3D).
    - **Full-Viewport Interactive Board** with live parameter sliders, KaTeX formula readout, fullscreen projector mode, and coordinate grid/axes toggles.
    - **Saved Constructions Library** persisted in SQLCipher using MCraft's existing `JsonDocument<T>` repository pattern (entity type `"stem_construction"` via `tauriApi` CRUD or `save_entity_doc` / `list_entity_docs` — reuse existing generic JSON document storage so zero destructive schema migrations are needed, or add a lightweight `stem_constructions` table in `src-tauri/src/storage/migrations.rs` matching existing conventions).
    - **1-Click Cross-Module Actions:** *"Export SVG"*, *"Export 2x PNG"*, *"Copy JSON Spec"*, and *"Open in Studio Editor"*.
- **MODIFY:** `src/store/appStore.ts` — add `"stem-lab"` to `ModuleId`.
- **MODIFY:** `src/App.tsx` — lazy-load `StemLabView` and add `case "stem-lab": return <StemLabView />;`.
- **MODIFY:** `src/components/layout/AppShell.tsx` & `src/components/layout/CommandPalette.tsx` — add `"STEM Lab (2D/3D)"` navigation item (accessible to all teaching roles in `src/lib/rbac.ts`).

---

## 3. Exact Target Files Summary for Antigravity (`agy`)

| Action | Exact File Path | Purpose |
|---|---|---|
| **MODIFY** | `package.json`, `vite.config.ts`, `CONTRIBUTIONS.md` | Install `jsxgraph@^1.14.4` (MIT), isolate `vendor-jsxgraph` lazy chunk excluded from `modulePreload`, add MIT attribution. |
| **CREATE** | `src/components/jsxgraph/safeMathEval.ts` | Zero-`eval`, CSP-safe recursive-descent math expression parser & evaluator with slider variable bindings. |
| **CREATE** | `src/components/jsxgraph/jsxgraphSpec.ts` | Versioned `JsxGraphSpec` JSON schema (2D + 3D `view3d`), `answer_only` layering, and `evaluateJsxGraphResponse` auto-grader. |
| **CREATE** | `src/components/jsxgraph/JsxGraphBoard.tsx` | Lazy-loaded JSXGraph React component with KaTeX labels, `ResizeObserver`, fullscreen/reset toolbar, and SVG/PNG snapshot exporter. |
| **CREATE** | `src/components/jsxgraph/ncertPresets.ts` | 18+ offline NCERT Class 6–12 & JEE/NEET 2D/3D Math & Physics interactive constructions. |
| **CREATE** | `src/components/jsxgraph/JsxGraphStudioModal.tsx` | Visual authoring modal (presets, element builder, live Question/Solution/Print previews, auto-grading check editor, JSON tab). |
| **MODIFY** | `src/lib/types.ts` | Add `JsxGraphDiagramSpec` to `QuestionDiagram` union and `jsxgraphSpec` to `McraftExcalidrawCustomData`. |
| **MODIFY** | `src-tauri/src/domain/test_exam.rs`, `src-tauri/src/engines/diagram_svg.rs` | Add Rust `QuestionDiagram::JsxGraph` variant, SVG sanitization, print B&W normalization, and unit tests. |
| **MODIFY** | `src/components/common/QuestionDiagramRenderer.tsx`, `src/components/common/DiagramEditorModal.tsx` | Live interactive toggle + quiz auto-grading in `QuestionDiagramRenderer`; `"JSXGraph Plot"` insertion in `DiagramEditorModal`. |
| **MODIFY** | `src/modules/slideshow/slideBridge.ts`, `SlideStageRenderer.tsx`, `SlideStudioView.tsx`, `src-tauri/src/engines/slideshow_engine.rs` | Add `kind: "jsxgraph"` slide elements (live interactive in Present/Kiosk mode, cached SVG in thumbnails/edit/export). |
| **MODIFY** | `src/modules/prepare-notes/SlashInsertMenu.tsx`, `PrepareNotesView.tsx`, `NoteRichPreview.tsx` | Add `/jsxgraph` slash insert and live ```` ```jsxgraph ```` fenced block rendering in Prepare Notes. |
| **MODIFY** | `src/modules/mindmap/MindMapView.tsx` | Add `"Math Plot (JSXGraph)"` toolbar trigger inserting scalable SVG plots into Excalidraw Mind Maps. |
| **CREATE** | `src/modules/stem-lab/StemLabView.tsx` | Full-screen classroom Interactive Math & Physics Lab with NCERT presets and saved constructions. |
| **MODIFY** | `src/store/appStore.ts`, `src/App.tsx`, `src/components/layout/AppShell.tsx`, `src/components/layout/CommandPalette.tsx` | Wire `"stem-lab"` module into lazy routing, sidebar navigation, and command palette. |
| **CREATE** | `src/__tests__/jsxgraph_engine.test.ts` | Vitest unit tests for `safeMathEval` (math accuracy + XSS/CSP injection rejection), `evaluateJsxGraphResponse`, and all NCERT presets. |

---

## 4. Verification & Acceptance Criteria

1. **CSP & Security Audit:**
   - Confirm `src-tauri/tauri.conf.json` CSP remains **strictly unchanged** (no `'unsafe-eval'`, no external CDN domains).
   - Confirm zero occurrences of `eval(`, `new Function(`, or `.jc.parse(` in `src/components/jsxgraph/**`.
2. **Automated Tests:**
   - `npm run test` passes, including all new tests in `src/__tests__/jsxgraph_engine.test.ts` (expression evaluation, prototype/XSS rejection, auto-grading tolerance checks, and preset schema validation).
   - `cargo test --offline --manifest-path src-tauri/Cargo.toml --lib` passes, including `jsxgraph_diagram_sanitizes_and_normalizes_for_print`.
3. **Typecheck & Bundle Discipline:**
   - `npm run typecheck` and `npm run build` pass with zero errors.
   - Verify `dist/assets/vendor-jsxgraph-*.js` is emitted as a separate lazy chunk and is **not** preloaded in `dist/index.html`.
4. **End-to-End Interactive Smoke Checks:**
   - **STEM Lab:** Open **STEM Lab (2D/3D)** → launch *Quadratic Parabola*, *Projectile Motion*, and *3D Surface Explorer* → drag sliders/points and orbit 3D view smoothly with live KaTeX formulas rendered offline.
   - **Question Diagram & Print:** Insert a JSXGraph diagram with an `answer_only` tangent/solution layer into a question → verify **Question**, **Solution**, **Print B&W**, and **Interact Live** modes all work cleanly.
   - **Slides & Notes & Mind Map:** Embed a JSXGraph element on a Slide and verify dragging sliders works live in **Present** mode without advancing the slide; insert `/jsxgraph` in **Prepare Notes** and verify live preview; insert a JSXGraph plot into **Mind Map Studio** and verify crisp SVG scaling.
