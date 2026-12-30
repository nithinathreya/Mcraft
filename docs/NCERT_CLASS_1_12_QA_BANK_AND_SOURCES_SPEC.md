# MCraft: Class 1–12 NCERT Textbook Catalog, Excalidraw STEM Diagram Q&A Bank & Sources Spec

> **Purpose:** Complete Class 1–12 NCERT subject/textbook matrix (updated for **NCF-FS 2022** & **NCF-SE 2023**), verified open-source GitHub/Hugging Face/Kaggle Q&A and scientific SVG datasets, an **Excalidraw-powered Math, Chemistry & Biology Diagram Authoring & Rendering System** (reusing MCraft's bundled `@excalidraw/excalidraw@^0.18.1`), a curated cross-grade seed Q&A bank, and exact MCraft target files for **Google Antigravity (`agy`)**.
> **Scope & Copyright Note:** Per NCERT's official copyright notice on `ncert.nic.in`, verbatim NCERT textbook PDFs cannot be bundled inside software packages without written permission. MCraft should **link/fetch on user action**, normalize Q&A pairs into MCraft's encrypted SQLCipher `questions` table (`src-tauri/src/domain/test_exam.rs`), and ship only original, competency-based seed questions, Excalidraw STEM stencil libraries, procedural vector geometry, and MIT/CC0-licensed scientific SVG diagrams.

---

## 1. Verified Open-Source Datasets & GitHub Repositories

### A. Structured NCERT Q&A & MCQ Datasets (JSON / JSONL / Parquet / CSV)

| Source | URL | Coverage & Size | Format | Best Use in MCraft |
|---|---|---|---|---|
| **FoundryAILabs / `k12-indian-curriculum-4.9m`** (Hugging Face) | `https://huggingface.co/datasets/FoundryAILabs/k12-indian-curriculum-4.9m` | **4,904,936 Q&A pairs** covering CBSE/NCERT K–12 across **12 Indian languages** | Hugging Face Dataset | Primary multilingual bulk-import source for Classes 1–12 Q&A bank (user-initiated subset import). |
| **KadamParth / `Ncert_dataset`** (Hugging Face) | `https://huggingface.co/datasets/KadamParth/Ncert_dataset` | NCERT Q&A pairs with `Easy / Medium / Hard` difficulty tags | Hugging Face Dataset | Quick difficulty-tagged conceptual Q&A seed import. |
| **KadamParth / `NCERT_Chemistry_11th`, `NCERT_Chemistry_12th`, `NCERT_Biology_12th`** | `https://huggingface.co/datasets/KadamParth/NCERT_Chemistry_12th` (`_Chemistry_11th`, `_Biology_12th`) | Senior secondary chapter-wise NCERT Chemistry & Biology Q&A | Hugging Face Dataset | High-accuracy Class 11–12 PCB conceptual bank. |
| **`neural-arun/neet-bot`** (GitHub) | `https://github.com/neural-arun/neet-bot` | **20,195 JSON/JSONL** questions by subject & NTA/NCERT chapter (incl. 4,524 Physics, 4,392 Chemistry) | JSON / JSONL | Import directly into `question_banks` for Class 11–12 NEET/JEE chapter practice. |
| **`srigalibe/NCERT_India_Grade_Mathematics`** (GitHub) | `https://github.com/srigalibe/NCERT_India_Grade_Mathematics` | Grades **6–12 Mathematics** exercises + **Exemplar Problems with Answers** | Text / Grade folders | Structured Grade 6–12 Maths & Exemplar answer-key seeding. |
| **`dhananjay-234/shikshaedge-data`** + Kaggle dataset | `https://github.com/dhananjay-234/shikshaedge-app` · `https://www.kaggle.com/datasets/dhananjayyyyyy/shikshaedge-ncert-curriculum-dataset` | Class **1–12 NCERT Q&A** in **English, Hindi, Marathi** (built for offline Ollama tutors) | Pipeline / Kaggle | Multilingual Foundational & Middle-stage Q&A bank + offline Ollama reference. |
| **`Samkarya/online-exam-questions`** (GitHub) | `https://github.com/Samkarya/online-exam-questions` | Open-source structured JSON database of exam questions | JSON | Schema reference & extra MCQ import source. |

### B. Open-Licensed Biology, Chemistry & Scientific SVG Libraries (MIT / CC0 / CC-BY)

| Source | URL | License | Best Use in MCraft |
|---|---|---|---|
| **Bioicons** (`duerrsimon/bioicons`) | `https://github.com/duerrsimon/bioicons` · `https://bioicons.com` | **MIT / CC0 / CC-BY** (per-icon metadata) | Clean, publication-grade vector SVGs for cells, organelles, DNA, tissues, organs, and chemistry lab apparatus (usable as locked Excalidraw canvas underlays or standalone templates). Filter strictly to `CC0` / `MIT` before bundling. |
| **Wikimedia Commons Scientific SVGs** | `https://commons.wikimedia.org/wiki/Category:Biology_diagrams` | **CC0 / Public Domain** (verify per file) | High-detail anatomical base SVGs (human heart, nephron, stomata, flower L.S., reflex arc) stripped of embedded text so teachers can annotate them in Excalidraw or overlay localized callout pins. |

### C. Textbook Catalogs, Chapter Indexes & Fetchers

| Source | URL | Coverage | Notes |
|---|---|---|---|
| **Official NCERT Textbooks Portal** | `https://ncert.nic.in/textbook.php` · `https://ncert.nic.in/list-publication.php?ln=en` | Official Classes I–XII PDFs (English, Hindi, Urdu + new NCF 2026–27 catalogue) | Authoritative source of truth. Respect watermark/redistribution terms. |
| **`aayushdutt/ncert-downloader`** (GitHub) | `https://github.com/aayushdutt/ncert-downloader` | Interactive/CLI NCERT PDF downloader for Classes 1–12+ with `data.json` catalog | Reference blueprint for MCraft's user-triggered chapter downloader & `ncert_books` catalog updater (skips ~185 unpublished entries out of 1,114 catalog entries). |
| **`hatchedland/ncert-mcp`** (GitHub) | `https://github.com/hatchedland/ncert-mcp` | Grades **7–12** (14 subjects, 145 chapters, 875+ prerequisite edges, Bloom's tagging) | Clean blueprint for prerequisite curriculum graphs & CBSE-pattern paper assembly. |
| **`manisoni28/books`** (GitHub) | `https://github.com/manisoni28/books` | Legacy `books.json` & `solutions/` JSON catalog | Reference for legacy textbook JSON mapping (cross-check against new NCF editions below). |
| **`manjunath5496/NCERT-Books`** (GitHub) | `https://github.com/manjunath5496/NCERT-Books` | Direct PDF index covering NCERT Textbooks & Exemplar Problems (Classes 6–12) | Useful reference list for Exemplar availability. |
| **Gist: `dufferzafar`** | `https://gist.github.com/dufferzafar/b579a6ccbf3a2b321ff9a6e5d377757a` | Direct NCERT PDF download links (Classes 1–8 legacy) | Historical URL mapping reference. |

> **License Verification Rule for `agy`:** Before committing any third-party dataset or SVG asset into MCraft's git repo, inspect the upstream `LICENSE` file. For non-MIT or restricted datasets, provide an **on-demand user import button** inside MCraft instead of bundling raw data.

---

## 2. Complete Class 1–12 NCERT Subject & Textbook Catalog (2026–27 Editions)

Aligned with **NEP 2020** stages (*Foundational → Preparatory → Middle → Secondary*), **NCF-FS 2022**, and **NCF-SE 2023**. Note that old chapter numbering for Classes 1–8 does **not** match the new NCF textbooks.

| Class | NEP Stage | Subject | Current Official Textbook (2026–27) | Replaced Legacy Title(s) |
|---|---|---|---|---|
| **1** | Foundational | English | *Mridang* (Class 1) | *Marigold 1*, *Raindrops 1* |
| **1** | Foundational | Hindi | *Sarangi* (सारंगी 1) | *Rimjhim 1* |
| **1** | Foundational | Mathematics | *Joyful Mathematics* (Class 1) / *Anandmay Ganit* | *Math-Magic 1* |
| **2** | Foundational | English | *Mridang* (Class 2) | *Marigold 2*, *Raindrops 2* |
| **2** | Foundational | Hindi | *Sarangi* (सारंगी 2) | *Rimjhim 2* |
| **2** | Foundational | Mathematics | *Joyful Mathematics* (Class 2) | *Math-Magic 2* |
| **3** | Preparatory | English | *Santoor* (Class 3) | *Marigold 3* |
| **3** | Preparatory | Hindi | *Veena* (वीणा 3) | *Rimjhim 3* |
| **3** | Preparatory | Mathematics | *Maths Mela* (Class 3) | *Math-Magic 3* |
| **3** | Preparatory | EVS (*The World Around Us*) | *Our Wondrous World* (Class 3) | *Looking Around 3* |
| **4** | Preparatory | English | *Santoor* (Class 4) | *Marigold 4* |
| **4** | Preparatory | Hindi | *Veena* (वीणा 4) | *Rimjhim 4* |
| **4** | Preparatory | Mathematics | *Maths Mela* (Class 4) | *Math-Magic 4* |
| **4** | Preparatory | EVS (*The World Around Us*) | *Our Wondrous World* (Class 4) | *Looking Around 4* |
| **5** | Preparatory | English | *Santoor* (Class 5) | *Marigold 5* |
| **5** | Preparatory | Hindi | *Veena* (वीणा 5) | *Rimjhim 5* |
| **5** | Preparatory | Mathematics | *Maths Mela* (Class 5) | *Math-Magic 5* |
| **5** | Preparatory | EVS (*The World Around Us*) | *Our Wondrous World* (Class 5) | *Looking Around 5* |
| **6** | Middle | English | *Poorvi* (Class 6) | *Honeysuckle*, *A Pact with the Sun* |
| **6** | Middle | Hindi | *Malhar* (मल्हार 6) | *Vasant 1*, *Durva 1*, *Bal Ramkatha* |
| **6** | Middle | Sanskrit | *Deepakam* (दीपकम् 6) | *Ruchira 1* |
| **6** | Middle | Mathematics | *Ganita Prakash* (Class 6) | *Mathematics 6* |
| **6** | Middle | Science | *Curiosity* (Class 6) / *Jigyasa* | *Science 6* |
| **6** | Middle | Social Science | *Exploring Society: India and Beyond* (Class 6) | *Our Pasts I*, *The Earth Our Habitat*, *SPL I* |
| **6** | Middle | Arts / PE / Vocational | *Kriti*, *Khel Yatra*, *Kaushal Bodh* | — (new NCF additions) |
| **7** | Middle | English | *Poorvi* (Class 7) | *Honeycomb*, *An Alien Hand* |
| **7** | Middle | Hindi | *Malhar* (मल्हार 7) | *Vasant 2*, *Bal Mahabharat Katha* |
| **7** | Middle | Sanskrit | *Deepakam* (दीपकम् 7) | *Ruchira 2* |
| **7** | Middle | Mathematics | *Ganita Prakash* (Class 7, Parts 1 & 2) | *Mathematics 7* |
| **7** | Middle | Science | *Curiosity* (Class 7) / *Jigyasa* | *Science 7* |
| **7** | Middle | Social Science | *Exploring Society: India and Beyond* (Class 7, Parts 1 & 2) | *Our Pasts II*, *Our Environment*, *SPL II* |
| **7** | Middle | Arts / PE / Vocational | *Kriti*, *Khel Yatra*, *Kaushal Bodh* | — |
| **8** | Middle | English | *Poorvi* (Class 8) | *Honeydew*, *It So Happened* |
| **8** | Middle | Hindi | *Malhar* (मल्हार 8) | *Vasant 3*, *Bharat Ki Khoj* |
| **8** | Middle | Sanskrit | *Deepakam* (दीपकम् 8) | *Ruchira 3* |
| **8** | Middle | Mathematics | *Ganita Prakash* (Class 8, Parts 1 & 2) | *Mathematics 8* |
| **8** | Middle | Science | *Curiosity* (Class 8) / *Jigyasa* | *Science 8* |
| **8** | Middle | Social Science | *Exploring Society: India and Beyond* (Class 8, Parts 1 & 2) | *Our Pasts III*, *Resources & Development*, *SPL III* |
| **8** | Middle | Arts / PE / Vocational | *Kriti*, *Khel Yatra*, *Kaushal Bodh* | — |
| **9** | Secondary | English | *Beehive*, *Moments* (*check 2026–27 NCF transition notes*) | *Words and Expressions I* |
| **9** | Secondary | Hindi | *Kshitij 1*, *Kritika 1* / *Sparsh 1*, *Sanchayan 1* | — |
| **9** | Secondary | Sanskrit | *Shemushi 1* | — |
| **9** | Secondary | Mathematics | *Mathematics* (Class 9) + *Exemplar* | — |
| **9** | Secondary | Science | *Science* (Class 9) + *Exemplar* | — |
| **9** | Secondary | Social Science | *India & the Contemporary World I*, *Contemporary India I*, *Democratic Politics I*, *Economics* | — |
| **9** | Secondary | ICT / Health & PE | *ICT Textbook*, *Health and Physical Education* | — |
| **10** | Secondary | English | *First Flight*, *Footprints Without Feet*, *Words and Expressions II* | — |
| **10** | Secondary | Hindi | *Kshitij 2*, *Kritika 2* / *Sparsh 2*, *Sanchayan 2* | — |
| **10** | Secondary | Sanskrit | *Shemushi 2* | — |
| **10** | Secondary | Mathematics | *Mathematics* (Class 10) + *Exemplar* | — |
| **10** | Secondary | Science | *Science* (Class 10) + *Exemplar* | — |
| **10** | Secondary | Social Science | *India & the Contemporary World II*, *Contemporary India II*, *Democratic Politics II*, *Understanding Economic Development* | — |
| **11** | Senior Secondary | Physics | *Physics Part 1 & Part 2* + *Exemplar* | — |
| **11** | Senior Secondary | Chemistry | *Chemistry Part 1 & Part 2* + *Exemplar* | — |
| **11** | Senior Secondary | Biology | *Biology* (Class 11) + *Exemplar* | — |
| **11** | Senior Secondary | Mathematics | *Mathematics* (Class 11) + *Exemplar* | — |
| **11** | Senior Secondary | CS / IP | *Computer Science*, *Informatics Practices* | — |
| **11** | Senior Secondary | Commerce | *Accountancy (Parts 1 & 2)*, *Business Studies*, *Indian Economic Development*, *Statistics for Economics* | — |
| **11** | Senior Secondary | Humanities | *Themes in World History*, *Fundamentals of Physical Geography*, *India: Physical Environment*, *Indian Constitution at Work*, *Political Theory*, *Introducing Sociology*, *Understanding Society*, *Psychology* | — |
| **11** | Senior Secondary | Languages | *Hornbill*, *Snapshots*, *Woven Words* (Eng); *Aroh 1*, *Vitan 1*, *Antra 1* (Hin); *Bhaswati 1* (Skt) | — |
| **12** | Senior Secondary | Physics | *Physics Part 1 & Part 2* + *Exemplar* | — |
| **12** | Senior Secondary | Chemistry | *Chemistry Part 1 & Part 2* + *Exemplar* | — |
| **12** | Senior Secondary | Biology | *Biology* (Class 12) + *Exemplar* | — |
| **12** | Senior Secondary | Mathematics | *Mathematics Part 1 & Part 2* + *Exemplar* | — |
| **12** | Senior Secondary | CS / IP | *Computer Science*, *Informatics Practices* | — |
| **12** | Senior Secondary | Commerce | *Accountancy (Parts 1 & 2)*, *Business Studies (Parts 1 & 2)*, *Introductory Microeconomics*, *Introductory Macroeconomics* | — |
| **12** | Senior Secondary | Humanities | *Themes in Indian History (Parts 1–3)*, *Fundamentals of Human Geography*, *India: People and Economy*, *Contemporary World Politics*, *Politics in India Since Independence*, *Indian Society*, *Social Change and Development in India*, *Psychology* | — |
| **12** | Senior Secondary | Languages | *Flamingo*, *Vistas*, *Kaleidoscope* (Eng); *Aroh 2*, *Vitan 2*, *Antra 2* (Hin); *Bhaswati 2* (Skt) | — |

---

## 3. Excalidraw-First Math, Chemistry & Biology Diagram Representation Standard

MCraft already bundles **`@excalidraw/excalidraw@^0.18.1`** (MIT licensed) and **`@excalidraw/mermaid-to-excalidraw@^3.6.0`** inside `src/modules/mindmap/`. Instead of forcing teachers to write raw JSON coordinates or attach blurry screenshots, **Excalidraw is the unified interactive diagram studio** for **Math (Geometry & Graphs)**, **Chemistry (Organic/Inorganic structures, Reaction Schemes & Lab Apparatus)**, and **Biology (Cells, Organs & Labelled Anatomy)** — while still supporting declarative `GeometryDrawingSpec` and `BiologyDiagramSpec` for programmatic bulk seeding and zero-latency offline rendering.

### A. Unified `QuestionDiagram` Schema (Backward-Compatible on `QuestionPayload`)

Add two optional fields to `QuestionPayload` in `src-tauri/src/domain/test_exam.rs` (both `#[serde(default)]` so existing SQLCipher rows remain 100% compatible):
- `pub diagram: Option<QuestionDiagram>` — Rendered with the question stem.
- `pub solution_diagram: Option<QuestionDiagram>` — Optional annotated diagram shown only in **Answer Key / Instant Feedback / Review Mistakes** mode.

```ts
export type QuestionDiagram =
  | ExcalidrawDiagramSpec
  | GeometryDrawingSpec
  | BiologyDiagramSpec
  | RawSvgDiagramSpec
  | VaultImageDiagramSpec;

/**
 * 1. Primary Interactive Excalidraw Diagram (Math, Chemistry, Biology, Physics)
 *    - Teachers draw/edit directly in `<Excalidraw />` inside `DiagramEditorModal`.
 *    - Saves BOTH the editable scene (`scene_elements`) AND pre-rendered sanitized SVGs
 *      (`question_svg`, `solution_svg`) via `exportToSvg(...)` on Save so Quiz Runner,
 *      PDF Export, Standalone HTML Export, and QuML Export render instantly offline
 *      without mounting an Excalidraw canvas on every question card.
 */
export interface ExcalidrawDiagramSpec {
  kind: "excalidraw";
  subject: "math" | "chemistry" | "biology" | "physics";
  diagram_version: 1;
  alt_text: string;                          // Mandatory screen-reader & CWSN accessibility text
  caption?: string;
  scene_elements: unknown[];                 // Native ExcalidrawElement[]; supports `customData` exam tags (see §3.B)
  app_state?: {
    viewBackgroundColor?: string;
    gridSize?: number | null;
  };
  files_manifest?: Record<string, string>;   // Optional vault relpaths for embedded base SVG/PNG underlays (mirrors MindMapPayload)
  question_svg: string;                      // Sanitized SVG snapshot: hides `answer_only` elements & masks `callout_label` to pins (A/B/C/D)
  solution_svg?: string;                     // Sanitized SVG snapshot: reveals all `answer_only` constructions & full labels
}

/** 2. Declarative Euclidean Geometry / Coordinate Graph (Seeded / Bulk-Imported; 1-click convertible to Excalidraw) */
export interface GeometryDrawingSpec {
  kind: "geometry";
  viewBox: [number, number, number, number]; // e.g. [0, 0, 320, 220]
  alt_text: string;
  caption?: string;
  show_grid?: boolean;
  points: Array<{
    id: string;                              // e.g. "A", "B", "C", "O"
    x: number;
    y: number;
    label?: string;
    label_offset?: [number, number];
    show_dot?: boolean;
  }>;
  primitives: Array<
    | { type: "segment"; from: string; to: string; style?: "solid" | "dashed" | "ray" | "line"; ticks?: 1 | 2 | 3; parallel_arrows?: 1 | 2; label?: string; answer_only?: boolean }
    | { type: "polygon"; vertices: string[]; fill?: string; stroke?: string }
    | { type: "circle"; center: string; radius: number; label?: string; style?: "solid" | "dashed" }
    | { type: "angle_arc"; vertex: string; from: string; to: string; radius?: number; right_angle?: boolean; label?: string; answer_only?: boolean }
    | { type: "axes"; origin: [number, number]; x_range: [number, number]; y_range: [number, number]; x_label?: string; y_label?: string }
    | { type: "curve"; points: Array<[number, number]>; label?: string; style?: "solid" | "dashed" }
  >;
}

/** 3. Layered Biology / Anatomy Diagram with Exam-Mode Callout Pins (1-click convertible to Excalidraw) */
export interface BiologyDiagramSpec {
  kind: "biology";
  template_id?: string;                      // Built-in MIT/CC0 template, e.g. "bio_stomata_open_closed" | "bio_mitochondria" | "bio_flower_ls" | "bio_human_heart" | "bio_nephron" | "bio_plant_cell" | "bio_reflex_arc" | "bio_transcription_unit"
  base_svg?: string;
  base_image_relpath?: string;
  viewBox: [number, number, number, number];
  alt_text: string;
  caption?: string;
  label_mode: "labeled" | "blank_letters" | "blank_numbers";
  callouts: Array<{
    pin: string;                             // e.g. "A", "B", "1", "2"
    anchor: [number, number];
    label_pos: [number, number];
    label: string;                           // English canonical term (e.g. "Guard cell")
    label_i18n?: Record<string, string>;     // e.g. { "hi": "द्वार कोशिका", "kn": "ರಕ್ಷಕ ಕೋಶ" }
    hide_in_question?: boolean;
  }>;
}

/** 4. Sanitized Inline SVG Fallback */
export interface RawSvgDiagramSpec {
  kind: "svg";
  svg_markup: string;                        // Strictly sanitized server-side (zero <script>, <foreignObject>, on*, external href)
  alt_text: string;
  caption?: string;
}

/** 5. Encrypted Vault Image Fallback (Legacy / Teacher-Uploaded Diagrams) */
export interface VaultImageDiagramSpec {
  kind: "vault_image";
  image_relpath: string;
  alt_text: string;
  caption?: string;
}
```

### B. Excalidraw Exam-Layer Metadata (`customData`) & Dual-Snapshot Export

Every Excalidraw element natively supports a `customData?: Record<string, unknown>` bag that survives undo/redo, copy/paste, and serialization. MCraft attaches lightweight exam metadata so **one single Excalidraw drawing** powers **Question Mode**, **Solution Mode**, and **Print Mode**:

```ts
export interface McraftExcalidrawCustomData {
  mcraftRole?: "answer_only" | "callout_label" | "locked_underlay";
  pin?: string;                              // e.g. "A", "B", "C", "D" (shown in Question Mode when mcraftRole === "callout_label")
  label_i18n?: Record<string, string>;       // Optional localized solution label (e.g. { hi: "द्वार कोशिका" })
}
```

When a teacher clicks **Save Diagram** in `DiagramEditorModal.tsx`, the frontend runs `exportExamSvgSnapshots(elements, appState, files, activeLang)` using Excalidraw's built-in `exportToSvg(...)`:
1. **`question_svg` pass (in-memory cloned elements, never mutating the editable scene):**
   - Drops any element with `customData?.mcraftRole === "answer_only"` (e.g. hidden construction lines, solved angle values, electron-flow answer arrows).
   - For any text/labeled shape with `customData?.mcraftRole === "callout_label"` and a `pin`, replaces its visible text with the circled pin token (e.g. `(A)`, `(B)`, `(C)`, `(D)`).
   - Exports with `exportWithDarkMode: false`, `exportBackground: false`, `exportPadding: 16`.
2. **`solution_svg` pass:**
   - Keeps all `answer_only` elements (highlighted in accent emerald `#059669` or `#1B5E4B`).
   - Renders full labels on `callout_label` elements (resolving `label_i18n[activeLang] ?? originalText` with pin prefix, e.g. `A: Guard cell`).
   - Exports with `exportWithDarkMode: false`, `exportBackground: false`, `exportPadding: 16`.
3. **Rust Sanitization Gate:** Before persisting to SQLCipher, `src-tauri/src/engines/diagram_svg.rs` validates and sanitizes both `question_svg` and `solution_svg` (stripping `<script>`, `<foreignObject>`, `on*` handlers, `javascript:` URIs, and external `http(s)://` `<image>` links).

### C. Built-In Excalidraw STEM Stencil Library (`stemDiagramLibrary.ts`)

Extend MCraft's existing `convertToExcalidrawElements` pattern in `src/modules/mindmap/indianCurriculumLibrary.ts` by creating **`src/modules/mindmap/stemDiagramLibrary.ts`** with three subject-filtered Excalidraw stencil packs (all 100% offline, vector-crisp, and MIT-compatible):

1. **Math Geometry & Graphs Pack (`buildMathGeometryLibrary()`):**
   - **Right Triangle ($\triangle ABC$ with 90° square)** — pre-grouped with vertex labels `A, B, C` and editable side/hypotenuse text.
   - **Parallel Lines + Transversal ($l \parallel m$)** — parallel chevrons + angle arc markers (`x`, `y`).
   - **Circle + Tangent + Radius ($OT \perp PT$)** — centre `O`, right-angle square at point of contact `T`, external point `P`.
   - **Isosceles / Equilateral Triangle** — equal-side tick marks (`|` / `||`).
   - **Cartesian Coordinate Axes ($X/Y$ with origin & grid ticks)** — upgraded from existing `mcraft_lib_axes`.
   - **3D Mensuration Solids** — Cylinder ($r, h$), Right Circular Cone ($r, h, l$), Frustum, Cuboid, Prism (dashed hidden back edges).
   - **Number Line & Angle Protractor Arc** — for Class 6–9 integers, rational numbers, and lines/angles.

2. **Chemistry Pack (`buildChemistryLibrary()`):**
   - **Organic Rings:**
     - **Benzene Ring (Kekulé)** — regular hexagon + 3 alternating inner double bonds.
     - **Benzene Ring (Resonance)** — regular hexagon + inscribed aromatic circle.
     - **Cyclohexane & Cyclopentane Rings** — clean regular polygons for Class 11–12 organic mechanisms.
   - **Bonds & Functional Groups:**
     - Single (`—`), Double (`=`), Triple (`≡`) covalent bond connectors.
     - **Wedge (solid triangle)** & **Dash (hashed)** 3D stereochemistry bonds (Class 12 Haloalkanes/Biomolecules).
     - Functional group badges (`-OH`, `-COOH`, `-CHO`, `-NH₂`, `-NO₂`, `-X`) and **Lewis Electron-Dot Pair (`:`)** markers.
   - **Reaction & Thermodynamics Elements:**
     - **Reaction Arrow with Conditions** (`→` with editable `Δ / Catalyst` above and `Reagent` below).
     - **Reversible Equilibrium Arrows (`⇌`)** (Class 11 Chemical Equilibrium).
     - **Activation Energy / Enthalpy Profile Curve** ($E_a$ with & without catalyst, Class 12 Chemical Kinetics).
   - **NCERT Lab Apparatus & Atomic Models:**
     - **Beaker**, **Conical (Erlenmeyer) Flask**, **Round-Bottom Flask**, **Test Tube + Holder**, **Bunsen Burner**.
     - **Electrolysis / Daniell Cell Setup** — dual beakers / trough, anode (`+`), cathode (`-`), salt bridge, external battery & bulb (Class 10 & Class 12 Electrochemistry).
     - **Simple Distillation & Titration Burette/Pipette Stand**.
     - **Bohr Atomic Shells (`K, L, M, N`)** — concentric dashed orbits around nucleus (`p⁺, n⁰`) with draggable electron dots.

3. **Biology Pack (`buildBiologyLibrary()`):**
   - **Exam Callout Pin + Leader Arrow (`A`, `B`, `C`, `D`)** — pre-tagged with `customData: { mcraftRole: "callout_label", pin: "A" }` so teachers just drag a pin onto any organelle and type the answer label!
   - **Editable Schematic Stencils (pure Excalidraw shapes):**
     - **Plant Cell** (double cell wall, large central vacuole, nucleus, chloroplasts, mitochondria).
     - **Animal Cell** (plasma membrane, nucleus, ER, Golgi, mitochondria).
     - **Open & Closed Stomata** (bean-shaped guard cells, stomatal pore, epidermal cells).
     - **Mitochondrion L.S.** (outer membrane, folded inner cristae, matrix) & **Chloroplast** (grana stacks, stroma).
     - **Human Heart Schematic** (4 chambers: RA, RV, LA, LV, septum, pulmonary/systemic vessels with blue/red flow arrows).
     - **Nephron Schematic** (Bowman's capsule, glomerulus, PCT, Loop of Henle, DCT, collecting duct).
     - **Reflex Arc Flow** (Receptor → Sensory neuron → Spinal cord relay → Motor neuron → Effector).
     - **Flower L.S.** (petals, sepals, stamen/anther, pistil/ovary/ovule).
     - **DNA Transcription Unit** ($3' \to 5'$ template strand, $5' \to 3'$ coding strand, Promoter, Structural gene, Terminator).
   - **1-Click High-Detail MIT/CC0 SVG Underlay (`src/assets/diagrams/biology/`):** Teachers can also drop any clean MIT/CC0 anatomical SVG as a locked Excalidraw background image (`api.addFiles(...)` + `locked: true`) and draw custom Excalidraw arrows & exam callout pins directly on top.

### D. Teacher Authoring UX inside `DiagramEditorModal.tsx`

- Built on `src/components/common/ResponsiveModal.tsx` (full-bleed studio modal, `92vw × 88vh`) reusing `src/modules/mindmap/mindmapTheme.css` and `mapToCanvasLocale(language)`.
- **Top Studio Bar:**
  1. **Subject Library Tabs:** `Math` | `Chemistry` | `Biology` | `All STEM` — swaps the Excalidraw Library sidebar (`canvasApi.updateLibrary(...)`) to the matching NCERT stencil pack while preserving any custom stencils the teacher saved.
  2. **Exam Layer Buttons (acting on currently selected Excalidraw elements):**
     - **Mark as Answer-Only** — tags selected elements with `customData.mcraftRole = "answer_only"` and applies a subtle dashed emerald indicator in the editor (hidden in `question_svg`, shown in `solution_svg`).
     - **Mark as Blank Pin (A/B/C/D)** — tags selected text/label element with `customData.mcraftRole = "callout_label"` and auto-assigns the next letter pin (`A`, `B`, `C`, ...) plus optional Hindi/regional `label_i18n`.
  3. **Insert Template / Import from Mind Map:** Drop a locked Biology/Chemistry base SVG underlay, convert a declarative `GeometryDrawingSpec` / `BiologyDiagramSpec` into editable Excalidraw elements, or import a scene from MCraft's existing `mind_maps` vault.
  4. **Live Mode Preview Toggle:** `Edit Canvas` | `Preview Question` | `Preview Solution` | `Preview Print (B&W)` before clicking **Save to Question**.

### E. Rendering, Theme & Print Rules

1. **Zero-Overhead Display (`QuestionDiagramRenderer.tsx`):**
   - For `kind: "excalidraw"`, renders `question_svg` (in `mode="question"`) or `solution_svg ?? question_svg` (in `mode="solution"`) directly as responsive inline SVG with click-to-zoom lightbox — **never** mounting heavy `<Excalidraw />` instances inside quiz lists or tables.
   - Provides an optional **"Edit in Excalidraw"** action button (in `TestsView.tsx` / `QuestionBankManager.tsx`) that re-opens `DiagramEditorModal.tsx` hydrated with `scene_elements` for lossless re-editing.
   - For `kind: "geometry"` and `kind: "biology"`, compiles deterministically via `diagram_svg.rs` (and supports 1-click **"Customize in Excalidraw"** conversion).
2. **Dark/Light Theme & Print Adaptation:**
   - Excalidraw SVGs are exported in crisp light-mode colors (`exportWithDarkMode: false`) and displayed on a clean paper-white rounded card (`bg-white p-3 rounded-lg border`) in dark UI themes so Chemistry bond colors, Biology organelle fills, and printouts always stay legible and consistent.
   - In `mode="print"`, applies high-contrast monochrome stroke normalization for black-and-white school photocopiers in **PDF (`pdf_exporter.rs`)**, **One-Click Exam Generator (`one_click_exam_generator.rs`)**, and **Standalone HTML (`standalone_quiz_html.rs`)**.

---

## 4. Canonical Seed Q&A Bank (Original Competency-Based Samples: Classes 1–12)

These original Q&A items map directly to MCraft's `QuestionPayload` (`src-tauri/src/domain/test_exam.rs`) so every grade from **1 to 12** has immediate offline seed coverage — including **Excalidraw-editable Math, Chemistry, and Biology diagrams** (per NCF-FS 2022, Classes 1–2 items are designed for oral/observation activities).

### Class 1 (`Mridang`, `Sarangi`, `Joyful Mathematics`)
- **Q1 (Maths — *Joyful Mathematics*, Ch. 4: Making 10) [Easy | Remember | 1m]**
  - *Question:* Meena has 6 mangoes. How many more mangoes does she need to make 10?
  - *Options:* A) 3 · B) 4 · C) 5 · D) 6
  - *Answer:* **B (4)** — $6 + 4 = 10$.
- **Q2 (English — *Mridang*, Unit 1) [Easy | Understand | 1m]**
  - *Question:* Which word rhymes with "cat"?
  - *Options:* A) dog · B) sun · C) mat · D) cup
  - *Answer:* **C (mat)**.
- **Q3 (Hindi — *Sarangi*, इकाई 1: परिवार) [Easy | Understand | 1m]**
  - *Question:* 'मीना का परिवार' पाठ के आधार पर अपने परिवार के किन्हीं दो सदस्यों के नाम लिखिए।
  - *Answer:* *(Oral / observation)* जैसे: माता-पिता, दादा-दादी, भाई-बहन।

### Class 2 (`Mridang`, `Sarangi`, `Joyful Mathematics`)
- **Q1 (Maths — *Joyful Mathematics*, Place Value) [Easy | Apply | 1m]**
  - *Question:* How many tens and ones are in the number 47?
  - *Options:* A) 7 tens, 4 ones · B) 4 tens, 7 ones · C) 40 tens, 7 ones · D) 4 tens, 70 ones
  - *Answer:* **B (4 tens, 7 ones)** — $40 + 7 = 47$.
- **Q2 (English — *Mridang*) [Easy | Apply | 1m]**
  - *Question:* Choose the correct plural of "leaf".
  - *Options:* A) leafs · B) leaves · C) leafes · D) leav
  - *Answer:* **B (leaves)**.
- **Q3 (Hindi — *Sarangi*) [Easy | Understand | 1m]**
  - *Question:* नीचे दिए गए शब्दों में से संज्ञा शब्द चुनिए: चलना, विद्यालय, मीठा, धीरे।
  - *Answer:* **विद्यालय** (यह एक स्थान का नाम है)।

### Class 3 (`Santoor`, `Veena`, `Maths Mela`, `Our Wondrous World`)
- **Q1 (Maths — *Maths Mela*) [Easy | Apply | 2m]**
  - *Question:* A box holds 6 pencils. How many pencils are there in 7 such boxes?
  - *Answer:* $6 \times 7 = 42$ pencils.
- **Q2 (EVS — *Our Wondrous World*) [Easy | Understand | 2m]**
  - *Question:* Why should we turn off the tap while brushing our teeth?
  - *Answer:* Turning off the tap saves clean freshwater from going down the drain unused.
- **Q3 (English — *Santoor*) [Easy | Apply | 1m]**
  - *Question:* Identify the adjective in: *"The clever crow drank water from the pot."*
  - *Answer:* **clever**.

### Class 4 (`Santoor`, `Veena`, `Maths Mela`, `Our Wondrous World`)
- **Q1 (Maths — *Maths Mela* — Geometry Diagram) [Medium | Apply | 2m]**
  - *Diagram (`geometry` / Excalidraw-editable):* Square $ABCD$ with equal-side tick marks (`ticks: 1`) and side $AB$ labelled $12\text{ m}$.
  - *Question:* Find the perimeter of the square garden $ABCD$ shown in the figure.
  - *Answer:* $\text{Perimeter} = 4 \times 12\text{ m} = 48\text{ m}$.
- **Q2 (EVS — *Our Wondrous World*) [Easy | Understand | 2m]**
  - *Question:* Why are roots essential for a plant? Give two functions.
  - *Answer:* (1) Anchor the plant in soil. (2) Absorb water and dissolved minerals.
- **Q3 (Hindi — *Veena*) [Medium | Understand | 2m]**
  - *Question:* 'पर्यावरण संरक्षण' से आप क्या समझते हैं? एक दैनिक उदाहरण दीजिए।
  - *Answer:* प्रकृति और प्राकृतिक संसाधनों को सुरक्षित रखना (उदा. कपड़े के थैले का उपयोग, पौधरोपण)।

### Class 5 (`Santoor`, `Veena`, `Maths Mela`, `Our Wondrous World`)
- **Q1 (Maths — *Maths Mela*) [Medium | Apply | 2m]**
  - *Question:* Express $\frac{3}{4}$ as a percentage.
  - *Answer:* $\frac{3}{4} \times 100\% = 75\%$.
- **Q2 (EVS — *Our Wondrous World*) [Medium | Analyze | 2m]**
  - *Question:* How do seeds disperse by wind? Give one example.
  - *Answer:* Light seeds with wing/hair-like tufts float on air currents (e.g., **dandelion**, **drumstick**).
- **Q3 (English — *Santoor*) [Medium | Apply | 1m]**
  - *Question:* Rewrite in simple past tense: *"Riya writes a letter to her grandmother."*
  - *Answer:* *"Riya **wrote** a letter to her grandmother."*

### Class 6 (`Poorvi`, `Malhar`, `Deepakam`, `Ganita Prakash`, `Curiosity`, `Exploring Society`)
- **Q1 (Maths — *Ganita Prakash*, Ch. 2: Lines & Angles — Geometry Diagram) [Easy | Understand | 1m]**
  - *Diagram (`geometry` / Excalidraw-editable):* Ray $OA$ horizontal right, ray $OB$ at $135^\circ$, angle arc labelled $135^\circ$.
  - *Question:* Classify $\angle AOB = 135^\circ$ shown in the figure.
  - *Options:* A) Acute · B) Right · C) Obtuse · D) Reflex
  - *Answer:* **C (Obtuse)** — Strictly between $90^\circ$ and $180^\circ$.
- **Q2 (Science — *Curiosity* — Biology Diagram) [Medium | Understand | 2m]**
  - *Diagram (`biology` / Excalidraw-editable, `template_id: "bio_flower_ls"`, `label_mode: "blank_letters"`):* Pins `A` (Petal), `B` (Sepal), `C` (Stamen), `D` (Pistil).
  - *Question:* Identify the labelled parts **A, B, C, D** in the longitudinal section of a flower.
  - *Answer:* **A:** Petal · **B:** Sepal · **C:** Stamen · **D:** Pistil.
- **Q3 (Social Science — *Exploring Society: India and Beyond*) [Medium | Understand | 2m]**
  - *Question:* Why are latitudes and longitudes drawn as a grid on a globe?
  - *Answer:* They form a coordinate system to locate any place on Earth; longitudes also determine local and standard time.

### Class 7 (`Poorvi`, `Malhar`, `Deepakam`, `Ganita Prakash`, `Curiosity`, `Exploring Society`)
- **Q1 (Science — *Curiosity*, Ch. 2: Acids, Bases & Salts) [Easy | Remember | 1m]**
  - *Question:* What colour does red litmus paper turn in soap solution?
  - *Options:* A) Stays red · B) Turns blue · C) Turns yellow · D) Colourless
  - *Answer:* **B (Turns blue)** — Soap solution is basic.
- **Q2 (Maths — *Ganita Prakash*, Parallel & Intersecting Lines — Geometry Diagram) [Medium | Apply | 2m]**
  - *Diagram (`geometry` / Excalidraw-editable):* Two parallel lines $l \parallel m$ (`parallel_arrows: 1`) cut by transversal $t$, showing interior angle $68^\circ$ and unknown co-interior angle $x$ (`answer_only` overlay reveals $112^\circ$).
  - *Question:* In the given figure, $l \parallel m$ and $t$ is a transversal. Find the value of $x$.
  - *Answer:* Co-interior angles sum to $180^\circ \Rightarrow x = 180^\circ - 68^\circ = 112^\circ$.
- **Q3 (Social Science — *Exploring Society*, Ch. 7: Gupta Era) [Medium | Understand | 3m]**
  - *Question:* Why is the Gupta period noted for science, literature, and art? Name two key contributors.
  - *Answer:* Political stability and royal patronage fostered advances in astronomy, mathematics, and Sanskrit literature (e.g., **Aryabhata**, **Kalidasa**).

### Class 8 (`Poorvi`, `Malhar`, `Deepakam`, `Ganita Prakash`, `Curiosity`, `Exploring Society`)
- **Q1 (Maths — *Ganita Prakash Part 2*, Ch. 2: Baudhayana–Pythagoras Theorem — Geometry Diagram) [Medium | Apply | 2m]**
  - *Diagram (`geometry` / Excalidraw-editable):* Right triangle $\triangle ABC$ with right-angle square at $B$, $AB = 6\text{ cm}$, $BC = 8\text{ cm}$, hypotenuse $AC = ?$ (`answer_only` overlay reveals $10\text{ cm}$).
  - *Question:* In right-angled $\triangle ABC$ with $\angle B = 90^\circ$, $AB = 6\text{ cm}$ and $BC = 8\text{ cm}$. Find $AC$.
  - *Answer:* $AC = \sqrt{6^2 + 8^2} = \sqrt{100} = 10\text{ cm}$.
- **Q2 (Science — *Curiosity*, Ch. 6: Pressure, Winds & Cyclones) [Medium | Analyze | 2m]**
  - *Question:* Why do school bags have wide straps instead of thin strings?
  - *Answer:* Since $P = \frac{F}{A}$, wider straps increase area $A$, reducing pressure on the shoulders.
- **Q3 (Social Science — *Exploring Society*, Ch. 4: Colonial Era) [Medium | Analyze | 3m]**
  - *Question:* How did colonial tariff policy affect Indian handloom weavers?
  - *Answer:* Heavy duties on Indian exports to Britain paired with duty-free British machine-made cloth collapsed Indian handloom livelihoods.

### Class 9 (`Mathematics`, `Science`, `Social Science`, `English`, `Hindi`)
- **Q1 (Science — Chemistry: Structure of Atom — Excalidraw Chemistry Diagram) [Easy | Apply | 2m]**
  - *Diagram (`excalidraw`, `subject: "chemistry"`):* Bohr atomic shell stencil (`K, L, M` shells) for Sodium ($\text{Na}, Z = 11$) with `callout_label` pins on `K=2`, `L=8`, and `M=1` valence electron.
  - *Question:* Identify the electron distribution in shells **K, L, M** shown in the Bohr model of Sodium ($Z = 11$) and state its valency.
  - *Answer:* $K = 2, L = 8, M = 1$; Valency = **1**.
- **Q2 (Maths — Polynomials) [Medium | Apply | 2m]**
  - *Question:* Find the remainder when $p(x) = x^3 - 3x^2 + 2x + 5$ is divided by $(x - 2)$.
  - *Answer:* $p(2) = 8 - 12 + 4 + 5 = 5$.
- **Q3 (Science — Biology: Fundamental Unit of Life — Biology Diagram) [Easy | Remember | 2m]**
  - *Diagram (`biology` / Excalidraw-editable, `template_id: "bio_plant_cell"`, `label_mode: "blank_letters"`):* Pins `A` (Cell wall), `B` (Central vacuole), `C` (Chloroplast), `D` (Nucleus).
  - *Question:* Identify organelles **A–D** in the plant cell diagram and state one function of **C**.
  - *Answer:* **A:** Cell wall · **B:** Central vacuole · **C:** Chloroplast (site of photosynthesis) · **D:** Nucleus.

### Class 10 (`Mathematics`, `Science`, `Social Science`, `First Flight`)
- **Q1 (Science — Biology: Life Processes — Biology Diagram) [Medium | Understand | 2m]**
  - *Diagram (`biology` / Excalidraw-editable, `template_id: "bio_stomata_open_closed"`, `label_mode: "blank_letters"`):* Pins `A` (Guard cell), `B` (Stomatal pore), `C` (Chloroplast), `D` (Epidermal cell).
  - *Question:* Identify parts **A, B, C, D** in the open stomatal apparatus and explain how **A** regulates the opening of **B**.
  - *Answer:* **A:** Guard cell · **B:** Stomatal pore · **C:** Chloroplast · **D:** Epidermal cell. Water intake makes guard cells turgid, opening the pore; water loss makes them flaccid, closing it.
- **Q2 (Science — Chemistry: Chemical Reactions / Electrolysis — Excalidraw Chemistry Diagram) [Medium | Understand | 3m]**
  - *Diagram (`excalidraw`, `subject: "chemistry"`):* Electrolysis of Water apparatus built from MCraft's Excalidraw Chemistry stencil pack (trough, 6V battery, inverted test tubes over anode & cathode) with `callout_label` pins `A` (Oxygen gas at Anode, $1\text{ vol}$) and `B` (Hydrogen gas at Cathode, $2\text{ vol}$).
  - *Question:* In the given electrolysis of water apparatus, identify the gases collected at electrodes **A** (anode) and **B** (cathode). Why is the volume of gas at **B** double that at **A**?
  - *Answer:* **A:** $\text{O}_2$ (anode) · **B:** $\text{H}_2$ (cathode). From $2\text{H}_2\text{O}(l) \xrightarrow{\text{electricity}} 2\text{H}_2(g) + \text{O}_2(g)$, hydrogen and oxygen are produced in a $2:1$ molar/volume ratio.
- **Q3 (Maths — Circles — Geometry Diagram) [Medium | Apply | 3m]**
  - *Diagram (`geometry` / Excalidraw-editable):* Circle centered at $O$, tangent $PT$ touching circle at $T$, radius $OT$ with right-angle square at $T$, $OP = 13\text{ cm}$, $OT = 5\text{ cm}$, find $PT$.
  - *Question:* From an external point $P$ at distance $13\text{ cm}$ from centre $O$ of a circle of radius $5\text{ cm}$, tangent $PT$ is drawn. Find $PT$.
  - *Answer:* Since $OT \perp PT$, $PT = \sqrt{13^2 - 5^2} = \sqrt{144} = 12\text{ cm}$.
- **Q4 (Social Science — Political Science: Power Sharing) [Medium | Evaluate | 3m]**
  - *Question:* State one prudential reason and one moral reason why power sharing is desirable in a democracy.
  - *Answer:* **Prudential:** Reduces social conflict and ensures stability. **Moral:** Citizens have a democratic right to be consulted on governance.

### Class 11 (`Physics`, `Chemistry`, `Biology`, `Mathematics`, `Commerce`, `Humanities`)
- **Q1 (Biology — Cell: The Unit of Life — Biology Diagram) [Medium | Understand | 2m]**
  - *Diagram (`biology` / Excalidraw-editable, `template_id: "bio_mitochondria"`, `label_mode: "blank_letters"`):* Pins `A` (Outer membrane), `B` (Inner membrane), `C` (Cristae), `D` (Matrix).
  - *Question:* Identify **A, B, C, D** in the longitudinal section of a mitochondrion. Why are infoldings **C** functionally important?
  - *Answer:* **A:** Outer membrane · **B:** Inner membrane · **C:** Cristae · **D:** Matrix. Cristae greatly increase surface area for oxidative phosphorylation (ATP synthesis).
- **Q2 (Chemistry — Hydrocarbons — Excalidraw Chemistry Diagram) [Medium | Apply | 2m]**
  - *Diagram (`excalidraw`, `subject: "chemistry"`):* Benzene ring (Kekulé stencil) + reaction arrow ($\text{Conc. HNO}_3 + \text{Conc. H}_2\text{SO}_4,\; 323\text{–}333\text{ K}$) $\to$ Nitrobenzene (`answer_only` product badge `-NO₂`).
  - *Question:* Predict the major product of nitration of benzene shown in the reaction scheme and name the attacking electrophile.
  - *Answer:* **Nitrobenzene** ($\text{C}_6\text{H}_5\text{NO}_2$); attacking electrophile is the **nitronium ion** ($\text{NO}_2^+$).
- **Q3 (Physics — Laws of Motion) [Medium | Apply | 2m]**
  - *Question:* State Newton's second law for constant mass and define its SI unit.
  - *Answer:* $\vec{F} = m\vec{a}$; $1\text{ N} = 1\text{ kg}\cdot\text{m/s}^2$.
- **Q4 (Mathematics — Limits & Derivatives) [Medium | Apply | 2m]**
  - *Question:* Evaluate $\lim_{x \to 0} \frac{\sin(5x)}{x}$.
  - *Answer:* $5$.

### Class 12 (`Physics`, `Chemistry`, `Biology`, `Mathematics`, `Economics`, `Accountancy`)
- **Q1 (Biology — Molecular Basis of Inheritance — Biology Diagram) [Medium | Understand | 3m]**
  - *Diagram (`biology` / Excalidraw-editable, `template_id: "bio_transcription_unit"`, `label_mode: "blank_letters"`):* Pins `A` (Promoter, $5'$ end of coding strand), `B` (Structural gene), `C` (Terminator, $3'$ end), `D` (Template strand $3' \to 5'$).
  - *Question:* Identify **A–D** in the schematic transcription unit and distinguish between the template and coding strands.
  - *Answer:* **A:** Promoter · **B:** Structural gene · **C:** Terminator · **D:** Template strand ($3' \to 5'$). RNA polymerase reads the template strand; the coding strand ($5' \to 3'$) matches the mRNA sequence (with T instead of U).
- **Q2 (Chemistry — Electrochemistry — Excalidraw Chemistry Diagram) [Medium | Analyze | 3m]**
  - *Diagram (`excalidraw`, `subject: "chemistry"`):* Daniell Cell ($\text{Zn}|\text{Zn}^{2+} \| \text{Cu}^{2+}|\text{Cu}$) drawn with Excalidraw Electrolysis/Galvanic cell stencil, with `callout_label` pins on Anode (`Zn`), Cathode (`Cu`), Salt Bridge (`KCl`), and `answer_only` electron-flow arrow (`e⁻` from Zn to Cu).
  - *Question:* In the given galvanic cell diagram, identify the anode, cathode, and direction of electron flow in the external circuit. State one function of the salt bridge.
  - *Answer:* **Anode:** $\text{Zn}$ (oxidation) · **Cathode:** $\text{Cu}$ (reduction) · **Electrons:** flow from $\text{Zn} \to \text{Cu}$. Salt bridge completes the circuit and maintains electrical neutrality.
- **Q3 (Physics — Electrostatics) [Medium | Apply | 2m]**
  - *Question:* Two charges $+q$ and $+4q$ are separated by $r$. Where is the net electric field zero?
  - *Answer:* At distance $\frac{r}{3}$ from $+q$ along the line joining them.
- **Q4 (Mathematics — Integrals) [Medium | Apply | 2m]**
  - *Question:* Evaluate $\int_0^1 (3x^2 + 2x)\,dx$.
  - *Answer:* $[x^3 + x^2]_0^1 = 2$.
- **Q5 (Economics — Macroeconomics: Money & Banking) [Medium | Analyze | 3m]**
  - *Question:* How does an RBI Cash Reserve Ratio (CRR) hike affect money supply?
  - *Answer:* Higher CRR locks more bank deposits as reserves, reducing lendable funds and lowering money supply.

---

## 5. Exact Target Files for Antigravity (`agy`) Implementation

### Backend (Rust / Tauri v2)

| Action | Exact File Path | What to Implement |
|---|---|---|
| **MODIFY** | `src-tauri/src/domain/ncert.rs` | Add `#[serde(default)]` fields `edition: Option<String>` (`"ncf_2023"` / `"legacy"`), `replaced_titles: Vec<String>`, and `qa_source_url: Option<String>` to `NcertBookPayload`. |
| **MODIFY** | `src-tauri/src/domain/test_exam.rs` | Add typed `QuestionDiagram` enum (`ExcalidrawDiagramSpec`, `GeometryDrawingSpec`, `BiologyDiagramSpec`, `RawSvgDiagramSpec`, `VaultImageDiagramSpec`) and optional `#[serde(default)] pub diagram: Option<QuestionDiagram>` + `pub solution_diagram: Option<QuestionDiagram>` to `QuestionPayload`. |
| **CREATE** | `src-tauri/src/engines/diagram_svg.rs` | Unified SVG resolver & sanitizer: (1) sanitizes `ExcalidrawDiagramSpec` `question_svg` & `solution_svg` and normalizes strokes for `mode="print"`, (2) deterministically compiles `GeometryDrawingSpec` (arcs, right-angle squares, tick marks, parallel chevrons, `answer_only` toggle) and `BiologyDiagramSpec` (MIT/CC0 template lookup + localized leader-line callouts + blank-pin exam mode), (3) strips `<script>`, `<foreignObject>`, `on*`, `javascript:`, and external `http(s)://` `<image>` links. |
| **CREATE** | `src-tauri/src/engines/ncert_qa_importer.rs` | Streaming JSON / JSONL / CSV importer supporting MCraft canonical JSON (with `excalidraw` / `geometry` / `biology` diagrams), `KadamParth`/`FoundryAILabs` Q&A, `neural-arun/neet-bot`, and `srigalibe` Maths/Exemplar. Deduplicates via SHA-256 hash of `(grade_level, normalized_stem)`. |
| **MODIFY** | `src-tauri/src/engines/mod.rs` | Export `pub mod diagram_svg;` and `pub mod ncert_qa_importer;`. |
| **MODIFY** | `src-tauri/src/engines/demo_seeder.rs` | Seed updated **Class 1–12 NCF 2026–27 textbook catalog** (Section 2) + **diagram-rich seed Q&A bank** (Section 4, including Math, Chemistry & Biology diagrams) idempotently on fresh vaults. |
| **MODIFY** | `src-tauri/src/engines/question_parser.rs` | Reuse KaTeX & Indic Unicode normalization helpers inside `ncert_qa_importer.rs`. |
| **MODIFY** | `src-tauri/src/engines/quml_codec.rs` | Preserve `diagram` and `solution_diagram` (both editable Excalidraw scene and sanitized SVG snapshots) during QuML JSON export/import. |
| **MODIFY** | `src-tauri/src/engines/standalone_quiz_html.rs` | Embed sanitized offline SVG markup from `diagram_svg.rs` (`question_svg` in stem; `solution_svg` in answer review) inside exported standalone HTML quizzes. |
| **MODIFY** | `src-tauri/src/engines/pdf_exporter.rs` & `src-tauri/src/engines/one_click_exam_generator.rs` | Render `mode="print"` vector/high-DPI diagrams inline with questions and full labelled/solution diagrams in the paired Answer Key PDF. |
| **MODIFY** | `src-tauri/src/commands/mindmap_ncert_news_cmd.rs` | Add Tauri commands: `import_ncert_qa_bundle(file_path, format_hint, dry_run)`, `list_ncert_qa_coverage()`, `render_question_diagram_svg(diagram, mode, lang_code)`, and `sanitize_excalidraw_diagram_svgs(question_svg, solution_svg)`. |
| **MODIFY** | `src-tauri/src/lib.rs` | Register the new commands inside `tauri::generate_handler![...]`. |

### Frontend (React 18 / TypeScript)

| Action | Exact File Path | What to Implement |
|---|---|---|
| **CREATE** | `src/modules/mindmap/stemDiagramLibrary.ts` | Subject-organized Excalidraw stencil library builders (`buildMathGeometryLibrary()`, `buildChemistryLibrary()`, `buildBiologyLibrary()`, `buildAllStemDiagramLibrary()`) using `convertToExcalidrawElements` from `@excalidraw/excalidraw`, covering all Section 3.C stencils + pre-tagged `callout_label` pin groups. |
| **MODIFY** | `src/modules/mindmap/indianCurriculumLibrary.ts` | Merge missing STEM stencil IDs from `stemDiagramLibrary.ts` into `loadOrSeedCurriculumLibrary()` so both Mind Map Studio and Question Diagram Studio get Math, Chemistry, and Biology stencils without overwriting user-saved stencils. |
| **CREATE** | `src/assets/diagrams/biology/` | MIT/CC0 clean base SVG templates (`bio_plant_cell.svg`, `bio_animal_cell.svg`, `bio_stomata_open_closed.svg`, `bio_human_heart.svg`, `bio_nephron.svg`, `bio_reflex_arc.svg`, `bio_mitochondria.svg`, `bio_flower_ls.svg`, `bio_transcription_unit.svg`) usable both by `BiologyDiagramSpec` and as locked Excalidraw underlays. |
| **CREATE** | `src/components/common/DiagramEditorModal.tsx` | Full-featured **Excalidraw STEM Diagram Studio** built on `src/components/common/ResponsiveModal.tsx` + `<Excalidraw />` (`mindmapTheme.css`). Includes: Subject Stencil Switcher (`Math | Chemistry | Biology | All STEM`), **"Mark as Answer-Only"** & **"Mark as Blank Pin (A/B/C/D)"** toolbar actions, **"Insert Base SVG Underlay"**, **"Import from Mind Map"**, **"Preview Question / Solution / Print"**, and dual `exportToSvg(...)` snapshot generation + Rust sanitization on Save. |
| **CREATE** | `src/components/common/QuestionDiagramRenderer.tsx` | Lightweight display component rendering `ExcalidrawDiagramSpec` (`question_svg` / `solution_svg` on clean paper-white card with click-to-zoom lightbox + optional **"Edit in Excalidraw"** button), `GeometryDrawingSpec`, `BiologyDiagramSpec`, `RawSvgDiagramSpec`, and `VaultImageDiagramSpec`. |
| **MODIFY** | `src/lib/types.ts` | Add `QuestionDiagram`, `ExcalidrawDiagramSpec`, `McraftExcalidrawCustomData`, `GeometryDrawingSpec`, `BiologyDiagramSpec`, `RawSvgDiagramSpec`, `VaultImageDiagramSpec`, `NcertQaCoverageRow`, and `NcertQaImportSummary`. |
| **MODIFY** | `src/lib/tauriApi.ts` | Add `importNcertQaBundle(...)`, `listNcertQaCoverage()`, `renderQuestionDiagramSvg(...)`, and `sanitizeExcalidrawDiagramSvgs(...)`. |
| **MODIFY** | `src/modules/tests/InteractiveQuizRunner.tsx` | Render `<QuestionDiagramRenderer mode="question" />` inside the question card and `<QuestionDiagramRenderer mode="solution" />` inside the Instant Feedback / Review Mistakes block. |
| **MODIFY** | `src/modules/tests/TestsView.tsx` | Add **"Draw Diagram in Excalidraw (Math / Chem / Bio)"** button opening `<DiagramEditorModal />` when authoring/editing a question, plus **"Edit in Excalidraw"** on existing diagrams and print-preview rendering. |
| **MODIFY** | `src/modules/tests/QuestionBankManager.tsx` | Add **Class 1–12 × Subject Coverage Matrix** (using `src/components/common/ResponsiveScrollTable.tsx`) plus a **Has Diagram** filter chip (filtering by `Math / Chem / Bio` diagrams). |
| **MODIFY** | `src/modules/tests/BulkQuestionImportModal.tsx` | Add **"Import NCERT Dataset (JSON/JSONL/CSV)"** tab with curated links to Section 1 sources, diagram validation summary, and dry-run preview. |
| **MODIFY** | `src/modules/ncert-hub/NcertHubView.tsx` | Show **NCF 2026–27 vs. Legacy** badge per textbook and **"Chapter Q&A Bank"** button linking directly to practice in `InteractiveQuizRunner`. |
| **MODIFY** | `src/modules/exam-prep/PyqVaultTab.tsx` | Add quick filter chip separating **NCERT Textbook Q&A** from **Board/JEE/NEET PYQs**. |

---

## 6. Canonical Import JSON Examples (Excalidraw Chemistry + Math Geometry + Biology)

```json
{
  "schema": "mcraft_ncert_qa_v1",
  "source_name": "MCraft Seed Bank",
  "edition": "ncf_2023",
  "items": [
    {
      "grade_level": 10,
      "subject_code": "SCI",
      "book_title": "Science (Class 10)",
      "ncert_chapter_id": "ncert_10_sci_ch01",
      "question_type": "short_answer",
      "difficulty": "medium",
      "blooms_level": "understand",
      "language_code": "en",
      "marks": 3.0,
      "stem": "In the given electrolysis of water apparatus, identify gases **A** (at anode) and **B** (at cathode) and explain their volume ratio.",
      "options": [],
      "answer_key": "A: Oxygen (O2), B: Hydrogen (H2); 2:1 volume ratio (H2:O2)",
      "explanation": "$2\\text{H}_2\\text{O}(l) \\xrightarrow{\\text{electricity}} 2\\text{H}_2(g) + \\text{O}_2(g)$ produces twice the volume of hydrogen at the cathode compared to oxygen at the anode.",
      "tags": ["ncert_10", "electrolysis", "chemistry_excalidraw"],
      "diagram": {
        "kind": "excalidraw",
        "subject": "chemistry",
        "diagram_version": 1,
        "alt_text": "Electrolysis of water apparatus with 6V battery, anode test tube labelled A, and cathode test tube labelled B",
        "caption": "Electrolysis of Water (NCERT Class 10 Activity 1.7)",
        "scene_elements": [
          { "id": "trough", "type": "rectangle", "x": 60, "y": 110, "width": 220, "height": 110, "strokeColor": "#1e293b", "backgroundColor": "#e0f2fe", "fillStyle": "solid" },
          { "id": "anode_label", "type": "text", "x": 85, "y": 42, "text": "O2 (Anode)", "fontSize": 14, "customData": { "mcraftRole": "callout_label", "pin": "A", "label_i18n": { "hi": "ऑक्सीजन (एनोड)" } } },
          { "id": "cathode_label", "type": "text", "x": 195, "y": 42, "text": "H2 (Cathode)", "fontSize": 14, "customData": { "mcraftRole": "callout_label", "pin": "B", "label_i18n": { "hi": "हाइड्रोजन (कैथोड)" } } },
          { "id": "ratio_hint", "type": "text", "x": 115, "y": 235, "text": "Volume Ratio H2 : O2 = 2 : 1", "fontSize": 13, "strokeColor": "#059669", "customData": { "mcraftRole": "answer_only" } }
        ],
        "app_state": { "viewBackgroundColor": "#ffffff", "gridSize": 20 },
        "files_manifest": {},
        "question_svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 340 260\"><!-- Auto-generated by Excalidraw exportToSvg with A/B pins & answer_only hidden --></svg>",
        "solution_svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 340 260\"><!-- Auto-generated by Excalidraw exportToSvg with O2/H2 & 2:1 ratio revealed --></svg>"
      }
    },
    {
      "grade_level": 8,
      "subject_code": "MATH",
      "book_title": "Ganita Prakash (Part 2)",
      "ncert_chapter_id": "ncert_8_math_part2_ch02",
      "question_type": "short_answer",
      "difficulty": "medium",
      "blooms_level": "apply",
      "language_code": "en",
      "marks": 2.0,
      "stem": "In right-angled $\\triangle ABC$ with $\\angle B = 90^\\circ$, $AB = 6\\text{ cm}$ and $BC = 8\\text{ cm}$. Find $AC$.",
      "options": [],
      "answer_key": "10 cm",
      "explanation": "$AC = \\sqrt{6^2 + 8^2} = \\sqrt{36 + 64} = 10\\text{ cm}$.",
      "tags": ["ncf_se_2023", "baudhayana_pythagoras", "geometry_diagram"],
      "diagram": {
        "kind": "geometry",
        "viewBox": [0, 0, 280, 200],
        "alt_text": "Right triangle ABC right-angled at B with AB = 6 cm and BC = 8 cm",
        "points": [
          { "id": "A", "x": 60, "y": 40, "label": "A", "label_offset": [-14, -4] },
          { "id": "B", "x": 60, "y": 160, "label": "B", "label_offset": [-14, 14] },
          { "id": "C", "x": 220, "y": 160, "label": "C", "label_offset": [10, 14] }
        ],
        "primitives": [
          { "type": "segment", "from": "A", "to": "B", "label": "6 cm" },
          { "type": "segment", "from": "B", "to": "C", "label": "8 cm" },
          { "type": "segment", "from": "A", "to": "C", "label": "?" },
          { "type": "segment", "from": "A", "to": "C", "label": "10 cm", "answer_only": true },
          { "type": "angle_arc", "vertex": "B", "from": "A", "to": "C", "right_angle": true }
        ]
      }
    },
    {
      "grade_level": 10,
      "subject_code": "SCI",
      "book_title": "Science (Class 10)",
      "ncert_chapter_id": "ncert_10_sci_ch05",
      "question_type": "short_answer",
      "difficulty": "medium",
      "blooms_level": "understand",
      "language_code": "en",
      "marks": 2.0,
      "stem": "Identify parts A, B, C, and D in the given stomatal apparatus diagram.",
      "options": [],
      "answer_key": "A: Guard cell, B: Stomatal pore, C: Chloroplast, D: Epidermal cell",
      "explanation": "Guard cells swell when turgid to open the stomatal pore for gas exchange and transpiration.",
      "tags": ["ncert_10", "life_processes", "biology_diagram"],
      "diagram": {
        "kind": "biology",
        "template_id": "bio_stomata_open_closed",
        "viewBox": [0, 0, 360, 220],
        "alt_text": "Open stomatal apparatus with four labelled callout pins A, B, C, and D",
        "label_mode": "blank_letters",
        "callouts": [
          { "pin": "A", "anchor": [150, 110], "label_pos": [30, 60], "label": "Guard cell", "label_i18n": { "hi": "द्वार कोशिका" }, "hide_in_question": true },
          { "pin": "B", "anchor": [180, 110], "label_pos": [290, 60], "label": "Stomatal pore", "label_i18n": { "hi": "रंध्र छिद्र" }, "hide_in_question": true },
          { "pin": "C", "anchor": [158, 130], "label_pos": [30, 175], "label": "Chloroplast", "label_i18n": { "hi": "हरितलवक" }, "hide_in_question": true },
          { "pin": "D", "anchor": [225, 145], "label_pos": [285, 175], "label": "Epidermal cell", "label_i18n": { "hi": "बाह्यत्वचा कोशिका" }, "hide_in_question": true }
        ]
      }
    }
  ]
}
```

---

## 7. Verification & Acceptance Criteria

1. **Rust Unit Tests (`cargo test --offline --manifest-path src-tauri/Cargo.toml --lib`):**
   - **Excalidraw & Raw SVG Sanitizer (`diagram_svg.rs`):** Preserves valid Excalidraw `<svg>` paths/text while stripping `<script>`, `<foreignObject>`, `onload=`, `javascript:`, and external `https://` `<image>` links.
   - **Geometry SVG Compiler (`diagram_svg.rs`):** Produces valid SVG for triangles, right-angle squares, parallel lines, and circle tangents; omits `answer_only` overlays in `mode="question"` and includes them in `mode="solution"`.
   - **Biology Callout Compiler (`diagram_svg.rs`):** Renders only pin letters (`A, B, C, D`) in `mode="question"` when `hide_in_question: true`, and reveals localized labels (`label_i18n`) in `mode="solution"`.
   - **Importer & Deduplication (`ncert_qa_importer.rs`):** Re-importing the same JSON/JSONL creates `0` duplicates and preserves KaTeX + Indic Unicode + `excalidraw`/`geometry`/`biology` diagram payloads.
   - **QuML Round-Trip (`quml_codec.rs`):** Preserves `diagram` (including `scene_elements`, `question_svg`, `solution_svg`) and `solution_diagram` across export → import.
2. **Frontend Check:** `npm run typecheck`, `npm run test`, and `npm run build` pass with zero errors.
3. **Excalidraw Studio & Visual Smoke Check:**
   - Open `DiagramEditorModal` from `TestsView` → switch between **Math**, **Chemistry**, and **Biology** stencil tabs and drop a **Right Triangle**, **Benzene Ring / Electrolysis Cell**, and **Plant Cell + Callout Pin (`A`)** onto the canvas.
   - Tag an element as **Answer-Only** and a text label as **Blank Pin (`A`)** → Save → verify `question_svg` hides the answer and shows `(A)`, while `solution_svg` reveals both.
   - Re-open the saved diagram via **"Edit in Excalidraw"** → confirm all shapes, arrows, and `customData` tags reload losslessly.
   - Export a test containing Math, Chemistry, and Biology Excalidraw diagrams to **PDF** and **Standalone HTML** → confirm all diagrams render crisply offline in monochrome print and interactive review modes.
