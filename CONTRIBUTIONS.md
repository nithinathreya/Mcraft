# Open-Source Attributions & Contributions

MCraft is built on the shoulders of open-source software, datasets, and educational repositories. This file documents the GitHub repositories, Rust crates, frontend packages, and local AI/OCR tools used across the project.

---

## 1. Directly Referenced & Integrated GitHub Repositories

### Education, PYQ Archives & Indic OCR
| Repository | Purpose in MCraft |
|---|---|
| [Bhashini-IITJ/IndicPhotoOCR](https://github.com/Bhashini-IITJ/IndicPhotoOCR) | Offline Indic-script photo/document OCR bridge (`vendor/indic-photo-ocr`) |
| [Shabber10/ALL-PYQ-Papers](https://github.com/Shabber10/ALL-PYQ-Papers) | Direct PDF fetching (**Fetch PDF-Git**) for CBSE, ICSE, JEE Main/Adv, NEET UG, and State Board PYQs |
| [boards10/boards10.github.io](https://github.com/boards10/boards10.github.io) | Direct Class 10 CBSE previous-year question paper PDF source |
| [Eeman1113/rust_grammar](https://github.com/Eeman1113/rust_grammar) | Rust grammar checking crate (`Rust_Grammar` pinned in `src-tauri/Cargo.toml`) |

### StarDict Indic Dictionaries (`indic-dict`)
Used by MCraft's pure-Rust offline dictionary engine (`src-tauri/src/engines/stardict/`) for multilingual lookup and Indic reading proofreading:
- [indic-dict/stardict-index](https://github.com/indic-dict/stardict-index)
- [indic-dict/stardict-assamese](https://github.com/indic-dict/stardict-assamese)
- [indic-dict/stardict-bengali](https://github.com/indic-dict/stardict-bengali)
- [indic-dict/stardict-gujarati](https://github.com/indic-dict/stardict-gujarati)
- [indic-dict/stardict-hindi](https://github.com/indic-dict/stardict-hindi)
- [indic-dict/stardict-kannada](https://github.com/indic-dict/stardict-kannada)
- [indic-dict/stardict-malayalam](https://github.com/indic-dict/stardict-malayalam)
- [indic-dict/stardict-marathi](https://github.com/indic-dict/stardict-marathi)
- [indic-dict/stardict-nepali](https://github.com/indic-dict/stardict-nepali)
- [indic-dict/stardict-oriya](https://github.com/indic-dict/stardict-oriya)
- [indic-dict/stardict-panjabi](https://github.com/indic-dict/stardict-panjabi)
- [indic-dict/stardict-sanskrit](https://github.com/indic-dict/stardict-sanskrit)
- [indic-dict/stardict-tamil](https://github.com/indic-dict/stardict-tamil)
- [indic-dict/stardict-telugu](https://github.com/indic-dict/stardict-telugu)
- [indic-dict/stardict-urdu](https://github.com/indic-dict/stardict-urdu)

### Vendored Subprojects (`vendor/`)
- `vendor/deckcraft` — Presentation slide engine & CLI integration
- `vendor/wordcraft` — Document authoring engine & CLI integration
- `vendor/npm-pdfreader` — PDF text extraction reference utilities
- `vendor/mirage-ocr` — Local Python JSONL bridge for **Cactus Compute Mirage** (`cactus-compute`, Apache-2.0)
- `vendor/indic-photo-ocr` — Local Python bridge for **IndicPhotoOCR**

---

## 2. Core Rust Crates (`src-tauri/Cargo.toml`)

| Crate / Upstream | Role |
|---|---|
| [tauri-apps/tauri](https://github.com/tauri-apps/tauri) (`tauri`, `tauri-build`, plugins: `dialog`, `fs`, `shell`, `opener`, `notification`) | Cross-platform desktop application shell & IPC |
| [tokio-rs/tokio](https://github.com/tokio-rs/tokio) | Async runtime |
| [serde-rs/serde](https://github.com/serde-rs/serde) & [serde-rs/json](https://github.com/serde-rs/json) | Serialization & JSON processing |
| [rusqlite/rusqlite](https://github.com/rusqlite/rusqlite) (`bundled-sqlcipher`) | SQLite + SQLCipher AES-256 encrypted database |
| [sfackler/r2d2](https://github.com/sfackler/r2d2) & `r2d2_sqlite` | Connection pooling |
| [RustCrypto/password-hashes](https://github.com/RustCrypto/password-hashes) (`argon2`), [RustCrypto/hashes](https://github.com/RustCrypto/hashes) (`sha2`), [RustCrypto/AEADs](https://github.com/RustCrypto/AEADs) (`aes-gcm`) | Password hashing, hashing & authenticated encryption |
| [hwchen/keyring-rs](https://github.com/hwchen/keyring-rs) | OS native keychain integration |
| [rust-ammonia/ammonia](https://github.com/rust-ammonia/ammonia) | HTML sanitization |
| [Automattic/harper](https://github.com/Automattic/harper) (`harper-core`) | Offline English grammar & spell checking |
| [seanmonstar/reqwest](https://github.com/seanmonstar/reqwest) | HTTP client (Rustls TLS) |
| [rust-scraper/scraper](https://github.com/rust-scraper/scraper) | HTML parsing for official exam portals |
| [feed-rs/feed-rs](https://github.com/feed-rs/feed-rs) | RSS/Atom news feed parsing |
| [hoodie/icalendar-rs](https://github.com/hoodie/icalendar-rs) | `.ics` calendar export |
| [servo/rust-url](https://github.com/servo/rust-url) & [ramosbugs/oauth2-rs](https://github.com/ramosbugs/oauth2-rs) | URL & OAuth2 handling |
| [image-rs/image](https://github.com/image-rs/image) & [image-rs/imageproc](https://github.com/image-rs/imageproc) | Image decoding & OCR preprocessing |
| [J-F-Liu/lopdf](https://github.com/J-F-Liu/lopdf) | Structural PDF parsing & non-destructive watermark cleaning |
| [fschutt/printpdf](https://github.com/fschutt/printpdf) | Exam paper, answer key & OMR PDF generation |
| [rust-lang/regex](https://github.com/rust-lang/regex), [dguo/strsim-rs](https://github.com/dguo/strsim-rs), [unicode-rs/unicode-normalization](https://github.com/unicode-rs/unicode-normalization) | Pattern matching, fuzzy similarity & Unicode normalization |
| [rust-lang/flate2-rs](https://github.com/rust-lang/flate2-rs), [alexcrichton/tar-rs](https://github.com/alexcrichton/tar-rs), [zip-rs/zip2](https://github.com/zip-rs/zip2) | Archive decompression (StarDict & bundles) |
| [chronotope/chrono](https://github.com/chronotope/chrono), [uuid-rs/uuid](https://github.com/uuid-rs/uuid), [dtolnay/thiserror](https://github.com/dtolnay/thiserror), [dtolnay/anyhow](https://github.com/dtolnay/anyhow), [rust-random/rand](https://github.com/rust-random/rand), [KokaKiwi/rust-hex](https://github.com/KokaKiwi/rust-hex) | Core Rust utilities |

---

## 3. Core Frontend & Build Packages (`package.json`)

| Package / Upstream | Role |
|---|---|
| [facebook/react](https://github.com/facebook/react) (`react`, `react-dom`) | UI framework |
| [microsoft/TypeScript](https://github.com/microsoft/TypeScript) | Static typing |
| [vitejs/vite](https://github.com/vitejs/vite) & [vitejs/vite-plugin-react](https://github.com/vitejs/vite-plugin-react) | Build tool & dev server |
| [tailwindlabs/tailwindcss](https://github.com/tailwindlabs/tailwindcss), `autoprefixer`, `postcss` | Styling system |
| [pmndrs/zustand](https://github.com/pmndrs/zustand) | Client state management |
| [lucide-icons/lucide](https://github.com/lucide-icons/lucide) | Icon library |
| [motiondivision/motion](https://github.com/motiondivision/motion) (`framer-motion`) | Animations & transitions |
| [i18next/i18next](https://github.com/i18next/i18next) & [i18next/react-i18next](https://github.com/i18next/react-i18next) | Multilingual i18n (English + 22 scheduled Indian languages) |
| [KaTeX/KaTeX](https://github.com/KaTeX/KaTeX) | Fast math equation typesetting across PDF viewers, Test Maker & Exam Prep |
| [mozilla/pdf.js](https://github.com/mozilla/pdf.js) (`pdfjs-dist`) | In-app PDF rendering & text layer |
| [Hopding/pdf-lib](https://github.com/Hopding/pdf-lib) | Client-side PDF annotation export & merging |
| [excalidraw/excalidraw](https://github.com/excalidraw/excalidraw) & [excalidraw/mermaid-to-excalidraw](https://github.com/excalidraw/mermaid-to-excalidraw) | Mind map & whiteboard canvas |
| [jsxgraph/jsxgraph](https://github.com/jsxgraph/jsxgraph) (`jsxgraph`, MIT License) | Interactive 2D/3D geometry, calculus, vector fields, physics simulations & auto-graded graphical questions |
| [ueberdosis/tiptap](https://github.com/ueberdosis/tiptap) (`@tiptap/react`, `@tiptap/starter-kit`) | Rich text note editor |
| [xyflow/xyflow](https://github.com/xyflow/xyflow) (`@xyflow/react`) | Node/flow diagrams |
| [vitest-dev/vitest](https://github.com/vitest-dev/vitest) | Unit testing |

---

## 4. Optional On-Device Tools & External Utilities
- **Mirage Vision OCR (`cactus-compute`, Apache-2.0)** — Optional ~22 MB local vision/layout OCR model installed via Settings with `CACTUS_TELEMETRY=0`.
- **Poppler (`pdftoppm`)** — PDF-to-PNG rasterizer installed via Homebrew (macOS), WinGet/Chocolatey/Scoop (Windows), or `apt`/`dnf`/`pacman`/`zypper`/`apk` (Linux).
- **Ollama** — Optional local LLM server (`http://127.0.0.1:11434`), disabled by default unless enabled in Settings.
- **Indian Holiday Calendar API** (`calendar-api-d7a8.onrender.com`) — Live sync source for Indian national and state holidays.

---

*If you add a new open-source dependency or dataset to MCraft, please update this file with its repository URL and role.*
