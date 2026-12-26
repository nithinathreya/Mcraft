<p align="center">
  <img src="src-tauri/icons/icon.png" alt="MCraft Icon" width="128" height="128" />
</p>

<h1 align="center">MCraft</h1>
<p align="center">
  <strong>Local-First, Offline-First Indian Teacher LMS, Curriculum Hub &amp; Classroom Operations Suite</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/TypeScript-3178C6?style=flat-square&logo=typescript&logoColor=white" alt="TypeScript" />
  <img src="https://img.shields.io/badge/React_18-20232A?style=flat-square&logo=react&logoColor=61DAFB" alt="React 18" />
  <img src="https://img.shields.io/badge/Python-3776AB?style=flat-square&logo=python&logoColor=white" alt="Python" />
  <img src="https://img.shields.io/badge/SQL_(SQLCipher)-003B57?style=flat-square&logo=sqlite&logoColor=white" alt="SQL SQLCipher" />
  <img src="https://img.shields.io/badge/CSS-1572B6?style=flat-square&logo=css3&logoColor=white" alt="CSS" />
  <img src="https://img.shields.io/badge/HTML-E34F26?style=flat-square&logo=html5&logoColor=white" alt="HTML" />
  <img src="https://img.shields.io/badge/Shell-4EAA25?style=flat-square&logo=gnu-bash&logoColor=white" alt="Shell" />
  <img src="https://img.shields.io/badge/Tauri_v2-24C8D8?style=flat-square&logo=tauri&logoColor=white" alt="Tauri v2" />
  <img src="https://img.shields.io/badge/License-MIT-1B5E4A?style=flat-square" alt="MIT License" />
</p>

---

## Overview

MCraft is a privacy-first desktop workspace crafted for Indian schools, teachers, and educators (CBSE, CISCE, State Boards, UTs, JEE Main/Advanced, and NEET UG). All school records, student data, lesson notes, question banks, and annotated PDFs stay **locally encrypted on-device** with **zero cloud lock-in** and DPDP Act 2023 controls.

## Key Features

### Workspace & Classroom Operations
- **Dashboard** — Quick launchpad, class-scoped analytics, daily timetable glance, and instant Vault/Theme/Language controls.
- **Classes & LMS** — Class rosters, students, assignments, gradebook, forums, and encrypted record management.
- **Attendance Studio** — Daily roll call, below-75% attendance alerts, and photo-assisted attendance workflows.
- **Timetable Studio** — 8-period KVS/CBSE constraint-based timetable generator, conflict detector, teacher/class/room views, proxy/substitution assignments, room utilization, print & `.ics` / CSV exports.
- **Academic Calendar** — Multi-holiday-per-date Indian national & state holiday sync, full-year view, and term summary KPIs.
- **Classroom LAN Server** — Local offline sharing for classroom quizzes and materials without internet access.

### Curriculum, Notes & Visual Studio
- **Study Plans** — Structured chapter-wise lesson planning and curriculum tracking.
- **Prepare Notes (Note Studio)** — Rich text editor (TipTap + WordCraft integration), KaTeX math preview, offline English grammar & spell-checking (Harper), and Indic transliteration.
- **Mind Maps & Whiteboard** — Interactive visual brainstorming powered by Excalidraw and React Flow (`@xyflow/react`) with Mermaid-to-Excalidraw support.
- **Slide Show Studio** — DeckCraft-powered presentation builder with fullscreen editing, live presenter window, and Reveal.js-style classroom presentation workflows.
- **NCERT Hub (Classes 1–12)** — Offline PDF viewing, **Clean Reading** & **Text Layout** modes (zoom-invariant CSS scaling, non-overlapping row geometry), highlighting, ink/shape annotations, Indic legacy font repair, and StarDict multilingual dictionaries.
- **Board News Feed** — Aggregated RSS/Atom circulars and updates from Indian education boards.

### Assessment, Exam Prep & OCR
- **All-India Exam Prep Studio** — Covers **43 boards/exams** (7 national/competitive + 28 states + 8 UTs) with official blueprints (`cbse_80m`, `jee_main_300m`, `jee_adv_180m`, `neet_ug_720m`, `bihar_omr_100m`, `upmsp_70m`, `rapid_30min`).
- **One-Click Exam Paper Generator** — Stratified non-repeating paper assembly with randomized A–D option shuffling, paired Answer Key & Marking Scheme, PDF/OMR bundle export, and **Send to Test Maker**.
- **PYQ Vault & Direct PDF Fetching** — Direct official **NTA Downloads** sync (JEE Main & NEET UG), **Fetch PDF-Git** integration (`ALL-PYQ-Papers` and `boards10.github.io`), non-destructive automatic watermark removal, in-app `pdf.js` canvas viewing with annotations, and automatic question ingestion.
- **Test Maker & Interactive Quiz Runner** — Custom question bank, KaTeX math authoring (`∑ KaTeX` toolbar + live preview), CBT/quiz runner, print preview, and export.
- **Spot Evaluation & OCR Grading** — Blind-coded answer-sheet evaluation workbench with PDF annotation overlay and CWSN/dyslexia spacing options.
- **Mirage Vision OCR (22 MB Local Model)** — One-click cross-platform installer in **Settings** (macOS/Windows/Linux) that sets up Poppler (`pdftoppm`), `~/.mcraft/venvs/mirage-ocr`, `cactus-compute` (`CACTUS_TELEMETRY=0`), and the local Mirage vision model for layout-aware, column-sorted, KaTeX-enhanced OCR with watermark suppression.

### Security, Compliance & Reports
- **Encrypted SQLCipher Vault** — AES-256 database encryption, Argon2id key derivation, OS keychain integration, encrypted `VACUUM INTO` hot backups, and vault audit logs.
- **DPDP Act 2023 Controls** — Student data dossier JSON export, PII anonymization, local RBAC profiles, and academic year promotion/archive wizard.
- **ISO 21001 EOMS Audit & Custom Reports** — Quality hub, readiness checks, custom report builder, and CSV/PDF/ICS exports.
- **22 Scheduled Indian Languages + English** — Multilingual interface with RTL auto-mirroring (Urdu/Kashmiri/Sindhi) and offline StarDict Indic dictionaries.
- **Optional Local AI Gateway** — Connects to a local **Ollama** endpoint (`http://127.0.0.1:11434`) only when explicitly enabled.

---

## Tech Stack

| Layer | Technologies |
|---|---|
| Desktop Shell | Tauri v2, Rust (2021 edition), Tokio |
| Frontend | React 18, TypeScript, Vite 5, Tailwind CSS, Zustand, Framer Motion, Lucide |
| Database & Security | SQLite + SQLCipher (`rusqlite` + `bundled-sqlcipher`), Argon2id, AES-GCM, OS Keyring |
| PDF, Math & OCR | `pdfjs-dist`, `pdf-lib`, `lopdf`, `printpdf`, `image`/`imageproc`, KaTeX, Poppler (`pdftoppm`), Mirage (`cactus-compute`), IndicPhotoOCR |
| Editors & Visuals | TipTap, ProseMirror, Excalidraw, React Flow, DeckCraft, WordCraft |
| Grammar & Languages | `harper-core`, `Rust_Grammar`, `i18next`, StarDict Indic dictionaries |

---

## Getting Started

### Prerequisites
- **Node.js** 18+ and `npm`
- **Rust** (stable toolchain via `rustup`)
- **Platform build tools** required by [Tauri v2](https://v2.tauri.app/start/prerequisites/) (Xcode CLT on macOS, MSVC Build Tools + WebView2 on Windows, `webkit2gtk` + `libssl` on Linux)
- *(Optional)* **Python 3** & **Poppler (`pdftoppm`)** — automatically configured by the one-click **Install Mirage Vision Model** button in **Settings**

### Development
```bash
npm install
npm run tauri dev
```

### Verification & Tests
```bash
npm run typecheck
npm run test
npm run build
cargo test --offline --manifest-path src-tauri/Cargo.toml --lib
```

### Production Build
```bash
npm run tauri build
```

---

## Open-Source Attributions

See [CONTRIBUTIONS.md](CONTRIBUTIONS.md) for the complete list of open-source GitHub repositories, Rust crates, npm packages, and datasets used in MCraft.
