# MCraft × Sunbird ED: Indian Education Standards Upgrade Specification

> **Purpose:** Exact, file-targeted engineering specification for **Google Antigravity (`agy`)** to execute inside `/Users/shashank/Desktop/Mcraft`.
> **Source Benchmark:** Sunbird ED GitBook (`https://ed.sunbird.org` — *Capabilities*, *Product & Developer's Guide*, *Manage Learn*, *Portal Component Architecture*, and *Releases 7.x–9.0 SPARK*).
> **Target Architecture:** Local-first, offline-first **Rust + Tauri v2 + React 18 + TypeScript + SQLCipher** (continuing from `LATEST_SCHEMA_VERSION = 20` in `src-tauri/src/storage/migrations.rs`).
> **License Constraint:** Strictly **MIT-compatible** clean-room implementation. Zero external cloud lock-in, zero AGPL/GPL dependencies.

---

## 1. Strategic Mapping: What to Adopt vs. What to Skip

Sunbird ED powers **DIKSHA** (NCERT / Ministry of Education, India) and national-scale learning portals. Its *functional capabilities and data standards* fit Indian schools directly; its *cloud microservices stack* (Kubernetes, Cassandra, Kafka, Flink, Keycloak, Elasticsearch, Druid) is intentionally **out of scope** for MCraft's encrypted single-node desktop + Classroom LAN architecture.

| Sunbird ED Capability / Block | MCraft Adaptation | Priority | Primary Target Files (Existing) |
|---|---|---|---|
| **Dual Framework Taxonomy** (*Knowlg* — Organisational vs. Target Frameworks, Board/Medium/Grade/Subject, Categories, Personas, Program Tags) | Cross-board mapping across NCERT books, courses, study plans, tests, and exam papers. | **P0** | `src/modules/ncert-hub/NcertHubView.tsx`, `src/modules/courses/CoursesView.tsx`, `src/modules/study-plan/StudyPlanView.tsx`, `src/modules/exam-prep/SyllabusMatrixTab.tsx`, `src/modules/tests/QuestionBankManager.tsx` |
| **Phygital Discovery / DIAL Codes** (*Knowlg* — QR codes linking physical textbooks/worksheets to digital assets) | Offline alphanumeric DIAL codes + printable QR sheets reusing `src/lib/localQrSvg.ts` and LAN host server `:8421`. | **P0** | `src/lib/localQrSvg.ts`, `src/components/layout/CommandPalette.tsx`, `src-tauri/src/engines/school_lan_host.rs`, `src/modules/ncert-hub/NcertHubView.tsx`, `src/modules/exam-prep/ExamPrepStudioView.tsx` |
| **Organised Collections & Course Batches** (*Knowlg* / *Lern* — Trackable vs. Non-Trackable collections, nested folders, cohorts/batches) | Nested Unit → Chapter → Topic → Asset trees + term-bound student batches & NEP 2020 50-hour teacher CPD cohorts. | **P0** | `src/modules/courses/CoursesView.tsx`, `src/modules/courses/CompletionProgressStrip.tsx`, `src-tauri/src/engines/completion_engine.rs`, `src-tauri/src/commands/lms_v2_cmd.rs` |
| **Versatile Question Bank & QuML** (*InQuiry* — Question Set Editor/Player, configurable timers/hints/modes) | QuML-compatible JSON import/export + configurable player modes (`practice`, `assessment`, `quiz`, `worksheet`, `survey`, `observation`). | **P1** | `src-tauri/src/engines/quiz_engine.rs`, `src-tauri/src/engines/question_parser.rs`, `src/modules/tests/BulkQuestionImportModal.tsx`, `src/modules/tests/InteractiveQuizRunner.tsx`, `src/modules/tests/QuizSettingsDrawer.tsx`, `src/modules/tests/StandaloneExportModal.tsx` |
| **Verifiable Credentials & Learner Passbook** (*Sunbird RC* — Completion & Merit certificates, QR verification, unified learning footprint) | Ed25519-signed offline SVG/PDF certificates + LAN `/verify/:cert_code` endpoint + Learner Passbook drawer. | **P1** | `src-tauri/src/engines/pdf_exporter.rs`, `src-tauri/src/engines/school_lan_host.rs`, `src/modules/courses/ExamResultsVerificationPanel.tsx`, `src/modules/courses/CoursesView.tsx` |
| **Manage Learn** (*Programs, Projects, Surveys, Observation with/without Rubric, Observation-led Improvement Projects*) | School improvement programs, task checklists with evidence, rubrics, and closed-loop ISO 21001 EOMS CAPA linkage. | **P1** | `src/modules/eoms/EomsQualityHubView.tsx`, `src/modules/eoms/EomsImprovementTab.tsx`, `src-tauri/src/engines/iso21001_eoms.rs`, `src-tauri/src/engines/rubric_engine.rs`, `src-tauri/src/commands/eoms_cmd.rs` |
| **Local Observability & Telemetry** (*Obsrv* — `START`, `INTERACT`, `IMPRESSION`, `ASSESS`, `END`, `SHARE` events) | DPDP Act 2023-compliant, ring-buffered local SQLCipher `telemetry_events` table powering offline reports & item analysis. | **P2** | `src/modules/reports/CustomReportBuilderView.tsx`, `src/modules/settings/BackupAndDpdpPanel.tsx`, `src/modules/dashboard/DashboardView.tsx` |
| **Asset Sourcing & 2-Level Review** (*CoKreat* — Draft → Review → Publish workflow across contributors) | Internal department co-creation (`draft → submitted → dept_review → admin_review → published`) with RBAC checks. | **P2** | `src/lib/rbac.ts`, `src-tauri/src/commands/onboarding_rbac_cmd.rs`, `src/modules/staff-collab/StaffCollabView.tsx`, `src/modules/staff-collab/StaffChatTab.tsx` |
| **Form Config Engine** (*SB-Forms* — declarative JSON-driven UI forms) | Lightweight declarative form renderer (`formConfig`) using existing `ResponsiveModal.tsx` & `SurfaceCard.tsx`. | **P2** | `src/components/common/ResponsiveModal.tsx`, `src/components/common/SurfaceCard.tsx`, `src/modules/eoms/EomsQualityHubView.tsx` |
| **Guided Multi-Channel Bot** (*Sunbird UCI* — predefined & free-flowing conversation flows) | Offline deterministic decision-tree study/FAQ bot (+ optional bridge to `ollama_provider.rs` / `ai_gateway.rs`). | **P3** | `src-tauri/src/engines/ai_gateway.rs`, `src-tauri/src/engines/ollama_provider.rs`, `src-tauri/src/engines/school_lan_host.rs`, `src/components/layout/AppShell.tsx` |
| *Cloud Infrastructure (Kafka, Cassandra, Keycloak, K8s, Flink, Obsrv Cluster)* | **Explicitly skipped.** MCraft uses SQLCipher, OS Keychain, Argon2id, local Classroom LAN, and optional Cloudflare Edge sync. | **Skip** | — |

---

## 2. Database Schema Migration (`V021_SUNBIRD_ED_STANDARDS_SQL`)

**Target File to Edit:** `src-tauri/src/storage/migrations.rs`
- Add `const V021_SUNBIRD_ED_STANDARDS_SQL: &str = r#" ... "#;` immediately after `V020_EDGE_COLLAB_CACHE_SQL`.
- Bump `pub const LATEST_SCHEMA_VERSION: i64 = 20;` → `21`.
- Add the `if effective_version < 21` block inside `run_migrations(pool: &DbPool)` inserting `'v021_sunbird_ed_standards'` into `schema_migrations`.

```sql
-- V021_SUNBIRD_ED_STANDARDS_SQL

-- 1. Dual Taxonomy Frameworks & Cross-Board Tagging (Organisational vs Target Frameworks)
CREATE TABLE IF NOT EXISTS taxonomy_mappings (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    entity_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.entity_type')) STORED,
    entity_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.entity_id')) STORED,
    primary_category TEXT GENERATED ALWAYS AS (json_extract(payload, '$.primary_category')) STORED,
    audience_type TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.audience_type'), 'student')) STORED,
    org_board TEXT GENERATED ALWAYS AS (json_extract(payload, '$.organisational_framework.board')) STORED,
    org_medium TEXT GENERATED ALWAYS AS (json_extract(payload, '$.organisational_framework.medium')) STORED,
    org_grade TEXT GENERATED ALWAYS AS (json_extract(payload, '$.organisational_framework.grade')) STORED,
    org_subject TEXT GENERATED ALWAYS AS (json_extract(payload, '$.organisational_framework.subject')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_taxonomy_entity
    ON taxonomy_mappings(entity_type, entity_id);
CREATE INDEX IF NOT EXISTS idx_taxonomy_filter
    ON taxonomy_mappings(org_board, org_medium, org_grade, org_subject, primary_category);

-- 2. Phygital DIAL Codes (Offline QR Linking: Physical Material -> Digital Asset)
CREATE TABLE IF NOT EXISTS dial_codes (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.code')) STORED,
    target_entity_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.target_entity_type')) STORED,
    target_entity_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.target_entity_id')) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'active')) STORED,
    scan_count INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.scan_count') AS INTEGER), 0)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_dial_code_unique ON dial_codes(code);
CREATE INDEX IF NOT EXISTS idx_dial_target ON dial_codes(target_entity_type, target_entity_id);

-- 3. Organised Collections & Trackable Course Batches (Cohorts)
CREATE TABLE IF NOT EXISTS content_collections (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    collection_kind TEXT GENERATED ALWAYS AS (json_extract(payload, '$.collection_kind')) STORED,
    is_trackable INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.is_trackable') AS INTEGER), 0)) STORED,
    review_status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.review_status'), 'draft')) STORED,
    owner_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.owner_id')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_collections_lookup
    ON content_collections(collection_kind, is_trackable, review_status);

CREATE TABLE IF NOT EXISTS course_batches (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    collection_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.collection_id')) STORED,
    batch_status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'open')) STORED,
    start_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.start_date')) STORED,
    end_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.end_date')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_course_batches_lookup
    ON course_batches(collection_id, batch_status, start_date);

-- 4. Verifiable Credentials (Ed25519 Signed Completion & Merit Certificates)
CREATE TABLE IF NOT EXISTS issued_credentials (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    cert_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.cert_code')) STORED,
    credential_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.credential_type')) STORED,
    recipient_type TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.recipient_type'), 'student')) STORED,
    recipient_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.recipient_id')) STORED,
    source_batch_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.source_batch_id')) STORED,
    issued_at TEXT GENERATED ALWAYS AS (json_extract(payload, '$.issued_at')) STORED,
    revoked INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.revoked') AS INTEGER), 0)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_credentials_code ON issued_credentials(cert_code);
CREATE INDEX IF NOT EXISTS idx_credentials_recipient ON issued_credentials(recipient_type, recipient_id, revoked);

-- 5. Manage Learn: Programs, Improvement Projects, Surveys & Rubric Observations
CREATE TABLE IF NOT EXISTS ml_programs (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    program_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.program_code')) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'active')) STORED,
    start_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.start_date')) STORED,
    end_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.end_date')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ml_projects (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    program_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.program_id')) STORED,
    linked_observation_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.linked_observation_id')) STORED,
    owner_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.owner_id')) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'not_started')) STORED,
    due_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.due_date')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_ml_projects_lookup ON ml_projects(program_id, status, owner_id);

CREATE TABLE IF NOT EXISTS ml_observations_surveys (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    entry_kind TEXT GENERATED ALWAYS AS (json_extract(payload, '$.entry_kind')) STORED,
    program_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.program_id')) STORED,
    subject_teacher_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_teacher_id')) STORED,
    has_rubric INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.has_rubric') AS INTEGER), 0)) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'draft')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_ml_obs_lookup ON ml_observations_surveys(entry_kind, program_id, status);

-- 6. Asset Sourcing & Two-Level Review Queue (CoKreat Pattern)
CREATE TABLE IF NOT EXISTS sourcing_reviews (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    entity_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.entity_type')) STORED,
    entity_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.entity_id')) STORED,
    stage TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.stage'), 'submitted')) STORED,
    contributor_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.contributor_id')) STORED,
    reviewer_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.reviewer_id')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sourcing_reviews_stage ON sourcing_reviews(stage, entity_type, updated_at DESC);

-- 7. Declarative Form Configs (SB-Forms Pattern)
CREATE TABLE IF NOT EXISTS form_configs (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    form_key TEXT GENERATED ALWAYS AS (json_extract(payload, '$.form_key')) STORED,
    module_scope TEXT GENERATED ALWAYS AS (json_extract(payload, '$.module_scope')) STORED,
    is_active INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.is_active') AS INTEGER), 1)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_form_configs_key ON form_configs(form_key);

-- 8. Local DPDP-Compliant Telemetry Ring Buffer (Obsrv Envelope Pattern)
CREATE TABLE IF NOT EXISTS telemetry_events (
    id TEXT PRIMARY KEY,
    eid TEXT NOT NULL,
    actor_hash TEXT NOT NULL,
    module_id TEXT NOT NULL,
    object_type TEXT,
    object_id TEXT,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    edata_json TEXT NOT NULL CHECK (json_valid(edata_json)),
    ets INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_telemetry_time ON telemetry_events(ets DESC, eid, module_id);
CREATE INDEX IF NOT EXISTS idx_telemetry_object ON telemetry_events(object_type, object_id, eid);

-- 9. Deterministic Offline Chatbot Flows (UCI Pattern)
CREATE TABLE IF NOT EXISTS chatbot_flows (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    flow_key TEXT GENERATED ALWAYS AS (json_extract(payload, '$.flow_key')) STORED,
    audience_type TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.audience_type'), 'student')) STORED,
    is_active INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.is_active') AS INTEGER), 1)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_chatbot_flows_key ON chatbot_flows(flow_key);
```

---

## 3. Cargo Dependencies (`src-tauri/Cargo.toml`)

Already present (reuse — do **not** duplicate): `rusqlite` (bundled-sqlcipher), `serde`, `serde_json`, `uuid`, `chrono`, `thiserror`, `anyhow`, `sha2`, `hex`, `rand`, `argon2`, `aes-gcm`, `keyring`, `printpdf`, `lopdf`, `regex`, `zip`, `flate2`.

Only add for **Phase 5 (Ed25519 offline certificates)**:
- `ed25519-dalek = { version = "2", features = ["rand_core"] }` (BSD-3-Clause, MIT-compatible)
- `base64 = "0.22"` (MIT/Apache-2.0)

> **Frontend QR Reuse:** Do **not** install a new npm QR library. MCraft already ships an offline SVG QR generator at `src/lib/localQrSvg.ts`.

---

## 4. Phase-by-Phase Specification with Exact Target Files

### Shared Foundation (Do First Before Any Phase)

| Action | Exact File Path | What to Do |
|---|---|---|
| **MODIFY** | `src-tauri/src/storage/migrations.rs` | Append `V021_SUNBIRD_ED_STANDARDS_SQL`, bump `LATEST_SCHEMA_VERSION = 21`, execute in `run_migrations`. |
| **CREATE** | `src-tauri/src/domain/sunbird.rs` | Define serde structs: `TaxonomyMappingPayload`, `FrameworkRef`, `DialCodePayload`, `ContentCollectionPayload`, `CollectionNode`, `CourseBatchPayload`, `IssuedCredentialPayload`, `MlProgramPayload`, `MlProjectPayload`, `MlObservationSurveyPayload`, `SourcingReviewPayload`, `FormConfigPayload`, `FormFieldConfig`, `TelemetryEventInput`, `ChatbotFlowPayload`. |
| **MODIFY** | `src-tauri/src/domain/mod.rs` | Add `pub mod sunbird;`. |
| **CREATE** | `src-tauri/src/commands/sunbird_cmd.rs` | Implement all IPC commands across Phases 1–10 using `DbPool` from `AppState` (`src-tauri/src/state.rs`). |
| **MODIFY** | `src-tauri/src/commands/mod.rs` | Add `pub mod sunbird_cmd;`. |
| **MODIFY** | `src-tauri/src/lib.rs` | Register every new `commands::sunbird_cmd::*` handler inside `tauri::generate_handler![...]`. |
| **MODIFY** | `src/lib/types.ts` | Add TypeScript interfaces mirroring `src-tauri/src/domain/sunbird.rs`. |
| **MODIFY** | `src/lib/tauriApi.ts` | Add typed `tauriApi.*` wrapper methods matching `sunbird_cmd.rs` commands (plus safe mock/fallback handling for non-Tauri browser preview). |
| **MODIFY** | `src/i18n/config.ts` | Add English translation keys for new tabs, modals, and badges (keeping RTL support intact for `ur`/`ks`/`sd`). |

> **Important directory note:** MCraft stores shared components in **`src/components/common/`** (there is **no** `src/components/shared/` directory). Place all new shared modals/badges/renderers in `src/components/common/`.

---

### Phase 1 (P0): Dual Taxonomy Framework & Cross-Board Discovery

**Goal:** Separate a content asset's source **Organisational Framework** (e.g., `NCERT / English / Grade 9 / Science`) from its **Target Frameworks** (`CBSE`, `KA_KSEAB`, `TN_SCERT`, etc.) with `audience_type`, `primary_category`, `additional_categories[]`, and `program_tags[]`.

**Exact Files to Create:**
- `src/components/common/TaxonomyChipBar.tsx` — Compact pill display for Organisational + Target boards, primary category, and program tags.
- `src/components/common/TaxonomyTagModal.tsx` — Built on `src/components/common/ResponsiveModal.tsx`; edits `organisational_framework`, multi-select `target_frameworks[]`, `audience_type`, `primary_category`, `additional_categories[]`, and `program_tags[]`.

**Exact Files to Modify:**
- `src-tauri/src/commands/sunbird_cmd.rs` — Add `upsert_taxonomy_mapping`, `get_taxonomy_mapping`, `search_by_taxonomy` (querying both `org_*` generated columns and `json_each(payload, '$.target_frameworks')`). Also sync searchable tags into `global_search_fts`.
- `src-tauri/src/engines/demo_seeder.rs` — Optionally seed default NCERT ↔ CBSE / State Board mappings matching `organization_profile.board_code`.
- `src/modules/ncert-hub/NcertHubView.tsx` — Render `<TaxonomyChipBar />`, add **Cross-Board Target Filter**, and attach `<TaxonomyTagModal />` per book/chapter.
- `src/modules/study-plan/StudyPlanView.tsx` — Attach taxonomy chip & tag editor button to each study plan card.
- `src/modules/courses/CoursesView.tsx` — Show taxonomy tags on course modules and collections.
- `src/modules/exam-prep/SyllabusMatrixTab.tsx` — Surface cross-board target mapping alongside `syllabus_chapters`.
- `src/modules/tests/QuestionBankManager.tsx` — Filter question banks by `primary_category` and `program_tags`.

---

### Phase 2 (P0): Offline Phygital DIAL Codes (QR-Linked Textbooks & Worksheets)

**Goal:** Generate deterministic, unambiguous offline alphanumeric DIAL codes (`MC-<BOARD2><GRADE2>-<SUBJ3>-<SHORT4>`, e.g., `MC-CB10-SCI-4F9A`) linking physical textbooks/worksheets to digital assets via QR codes.

**Exact Files to Create:**
- `src-tauri/src/engines/dial_qr.rs` — Pure-Rust DIAL code generator (alphabet excludes `0/O/1/I`), collision-safe DB check, and validation helpers.
- `src/components/common/DialCodeBadge.tsx` — Renders the short code pill + copy button + QR preview popover using **`src/lib/localQrSvg.ts`**.
- `src/components/common/QrStickerSheetModal.tsx` — Built on `src/components/common/ResponsiveModal.tsx`; generates a printable A4 sticker grid (SVG/print CSS) with `mcraft://dial/<code>` and LAN URL `http://<host-ip>:8421/dial/<code>`.

**Exact Files to Modify:**
- `src-tauri/src/engines/mod.rs` — Add `pub mod dial_qr;`.
- `src-tauri/src/commands/sunbird_cmd.rs` — Add `generate_dial_code`, `resolve_dial_code` (increments `scan_count` and logs `INTERACT` telemetry event), `list_dial_codes`, `revoke_dial_code`.
- `src-tauri/src/engines/school_lan_host.rs` — Add HTTP route `GET /dial/:code` returning an offline mobile-friendly landing page redirecting into the linked resource/quiz in the browser LAN client.
- `src/components/layout/CommandPalette.tsx` — Detect `MC-...` DIAL code input inside `Ctrl/Cmd+K` search and jump straight to the target module/asset.
- `src/modules/ncert-hub/NcertHubView.tsx` — Add **"DIAL QR"** button and **"Print QR Sheet"** action for chapters.
- `src/modules/exam-prep/ExamPrepStudioView.tsx` — Embed optional DIAL code QR onto exported exam/answer-key sheets.
- `src/modules/prepare-notes/PrepareNotesView.tsx` *(check exact entry file in `src/modules/prepare-notes/` before editing)* — Add DIAL badge button in note toolbar.
- `src/modules/slideshow/SlideStudioView.tsx` *(check exact entry file in `src/modules/slideshow/` before editing)* — Add DIAL badge button for presenter decks.

---

### Phase 3 (P0): Organised Collections & Trackable Course Batches

**Goal:** Support nested `Unit → Chapter → Topic → Asset` hierarchies marked either **Non-Trackable** (`textbook`, `playlist`) or **Trackable** (`course`, `cpd_training`, `bridge_course`), plus cohort **Batches** that auto-log teacher hours into the existing NEP 2020 50-hour CPD tracker (`educator_competencies`).

**Exact Files to Create:**
- `src/modules/courses/CollectionsTab.tsx` — Hierarchy tree builder (create/reorder/link existing NCERT books, notes, slides, mind maps, tests, SCORM packages), Trackable toggle, Dual Taxonomy button, and DIAL code button.
- `src/modules/courses/CourseBatchesTab.tsx` — Manage cohorts (`open` / `invite_only`, dates, mentors, enrolled students/teachers, `completion_rule`, `merit_rule`), built with `src/components/common/ResponsiveScrollTable.tsx`.

**Exact Files to Modify:**
- `src-tauri/src/engines/completion_engine.rs` — Reuse/extend completion percentage calculator so `course_batches` evaluate `min_progress_percent` and `min_score_percent` consistently.
- `src-tauri/src/commands/sunbird_cmd.rs` — Add `upsert_content_collection`, `list_content_collections`, `delete_content_collection`, `upsert_course_batch`, `enroll_batch_learners`, `list_course_batches`, `evaluate_batch_completion` (auto-writes to `educator_competencies` when a teacher finishes a `cpd_training` batch).
- `src/modules/courses/CoursesView.tsx` — Add **Collections** and **Batches** sub-tabs alongside existing tabs (`ClassForumTab`, `WeightedGradebookTab`, etc.).
- `src/modules/courses/CompletionProgressStrip.tsx` — Display active batch progress when viewing a trackable collection.
- `src/modules/eoms/EomsSupportTab.tsx` — Reflect teacher CPD hours auto-logged from completed `cpd_training` batches.

---

### Phase 4 (P1): QuML-Aligned Question Bank & Configurable Question Set Player

**Goal:** Enable bidirectional **QuML (Question Markup Language)** JSON import/export (DIKSHA/NCERT/SCERT ecosystem) and configurable Question Set player modes.

**Exact Files to Create:**
- `src-tauri/src/engines/quml_codec.rs` — Converts MCraft questions (`mcq_single`, `mcq_multi`, `numerical`, `subjective`, `match`, `assertion_reason`) ↔ QuML JSON, preserving **KaTeX**, **Indic Unicode**, `blooms_level`, `competency_code`, and `ncert_chapter_id`, with row-level validation errors.

**Exact Files to Modify:**
- `src-tauri/src/engines/mod.rs` — Add `pub mod quml_codec;`.
- `src-tauri/src/engines/quiz_engine.rs` — Respect new optional `player_config` fields: `mode` (`practice | assessment | quiz | worksheet | survey | observation`), `max_attempts`, `time_limit_sec`, `show_hints`, `show_solutions` (`immediate | after_submit | never`), `show_feedback`, `shuffle_questions`, `shuffle_options`, `allow_skip`, `navigation` (`free | sequential`), `negative_marking_ratio`.
- `src-tauri/src/commands/sunbird_cmd.rs` — Add `export_quml_question_set`, `import_quml_question_set`.
- `src/modules/tests/BulkQuestionImportModal.tsx` — Add **"Import QuML JSON"** tab/option calling `import_quml_question_set`.
- `src/modules/tests/StandaloneExportModal.tsx` — Add **"Export QuML JSON"** button calling `export_quml_question_set`.
- `src/modules/tests/QuizSettingsDrawer.tsx` — Add mode selector + `show_hints`, `show_solutions`, `show_feedback`, `allow_skip`, `navigation` controls.
- `src/modules/tests/InteractiveQuizRunner.tsx` — Render hints toggle, immediate vs. deferred solutions, sequential/free navigation, and emit local `ASSESS` telemetry events on submit.

---

### Phase 5 (P1): Verifiable Credentials (Ed25519 Offline) & Learner Passbook

**Goal:** Issue rule-based **Completion Certificates** and **Merit Certificates** (e.g., ≥ 70% score) signed offline with Ed25519 (no blockchain), printable with a verification QR code, plus a unified **Learner Passbook**.

**Exact Files to Create:**
- `src-tauri/src/engines/credentials_signer.rs` — Generates/loads school Ed25519 keypair (private key stored securely via `keyring` / encrypted vault settings), signs W3C-inspired JSON proof payloads, verifies offline signatures + revocation status, and renders SVG certificate markup.
- `src/modules/courses/LearnerPassbookDrawer.tsx` — Built on `src/components/common/ResponsiveModal.tsx`; displays earned Completion/Merit certificates (PDF/SVG print + offline verify), badges (`badges` table), and competency milestones (`student_competencies` table) with NEP 2020 HPC JSON/PDF export.

**Exact Files to Modify:**
- `src-tauri/Cargo.toml` — Add `ed25519-dalek` and `base64`.
- `src-tauri/src/engines/mod.rs` — Add `pub mod credentials_signer;`.
- `src-tauri/src/engines/pdf_exporter.rs` — Add helper to export certificate SVG/layout to printable PDF.
- `src-tauri/src/commands/sunbird_cmd.rs` — Add `ensure_school_signing_key`, `export_issuer_public_key`, `issue_credential`, `verify_credential`, `revoke_credential`, `get_learner_passbook`.
- `src-tauri/src/engines/school_lan_host.rs` — Add HTTP route `GET /verify/:cert_code` serving an offline verification card (Valid / Revoked / Invalid Signature).
- `src/modules/courses/ExamResultsVerificationPanel.tsx` — Add **"Issue Merit / Completion Certificate"** actions and quick verify dialog.
- `src/modules/courses/CoursesView.tsx` — Add **"Learner Passbook"** trigger button on student/teacher profile rows.
- `src/modules/settings/BackupAndDpdpPanel.tsx` — Add **School Signing Key** status card + **"Export Public Key JSON"** button.

---

### Phase 6 (P1): Manage Learn (Programs, Projects, Surveys & Rubric Observations)

**Goal:** Bring Sunbird ED's highest-impact school governance vertical (*Programs, Projects, Surveys, Observations with/without Rubrics, Observation-led Improvement Projects*) directly inside MCraft's ISO 21001 EOMS hub.

**Exact Files to Create:**
- `src/modules/eoms/ManageLearnTab.tsx` — Sub-tabs: **Programs**, **Projects**, **Observations**, **Surveys**. Reuses `src/components/common/SurfaceCard.tsx`, `ResponsiveScrollTable.tsx`, and `FormConfigRenderer.tsx` (Phase 9).

**Exact Files to Modify:**
- `src-tauri/src/engines/iso21001_eoms.rs` — Add helper linking flagged observation items directly into `eoms_nonconformities_capa` records.
- `src-tauri/src/engines/rubric_engine.rs` — Reuse rubric scoring function for `has_rubric = true` classroom observations.
- `src-tauri/src/commands/sunbird_cmd.rs` — Add `upsert_ml_program`, `list_ml_programs`, `upsert_ml_project`, `list_ml_projects`, `upsert_ml_observation_survey`, `list_ml_observations_surveys`, `create_improvement_project_from_observation`, `escalate_observation_to_capa`.
- `src/modules/eoms/EomsQualityHubView.tsx` — Add **"School Programs"** tab rendering `<ManageLearnTab />`.
- `src/modules/eoms/EomsImprovementTab.tsx` — Display CAPAs originated from Manage Learn observations with a back-link pill.

---

### Phase 7 (P2): Local DPDP-Compliant Telemetry & Observability

**Goal:** Standardized local-only engagement events (`START`, `INTERACT`, `IMPRESSION`, `ASSESS`, `END`, `SHARE`, `ERROR`) stored in SQLCipher with salted `actor_hash` and configurable retention pruning — zero cloud egress.

**Exact Files to Modify:**
- `src-tauri/src/commands/sunbird_cmd.rs` — Add `log_telemetry_event`, `prune_telemetry_events`, `purge_all_telemetry`, `get_telemetry_summary` (chapter engagement, DIAL scan counts, quiz item difficulty/distractor analysis, teacher CPD hours).
- `src-tauri/src/lib.rs` — Call `prune_telemetry_events` (non-blocking) on vault unlock/startup using configured `retention_days` (default `180`, cap `200,000` rows).
- `src/modules/settings/BackupAndDpdpPanel.tsx` — Add **Local Telemetry** section: enable/disable toggle, retention days selector, and **"Purge Telemetry History"** button (with `ConfirmDeleteModal.tsx`).
- `src/modules/reports/CustomReportBuilderView.tsx` — Add **"Engagement & Item Analysis"** preset report consuming `get_telemetry_summary`.
- `src/modules/dashboard/DashboardView.tsx` — Surface 1 compact KPI strip/card (e.g., active DIAL scans, weekly reading/quiz completions, teacher CPD hours) when telemetry is enabled.

---

### Phase 8 (P2): Asset Sourcing & Two-Level Review (CoKreat Pattern)

**Goal:** Structured internal department curation workflow (`draft → submitted → dept_review → admin_review → published | changes_requested | rejected`) with RBAC enforcement.

**Exact Files to Create:**
- `src/modules/staff-collab/ReviewQueueTab.tsx` — Shows pending submitted assets, inline review comments, and Approve / Request Changes / Publish buttons.

**Exact Files to Modify:**
- `src/lib/rbac.ts` — Add permission helper `canReviewSourcedAssets(session)` (allowing `admin` / `hod` roles; blocking standard `teacher` from self-approving).
- `src-tauri/src/commands/sunbird_cmd.rs` — Add `submit_asset_for_review`, `transition_sourcing_review`, `list_sourcing_reviews` (enforce server-side role checks mirroring `onboarding_rbac_cmd.rs`).
- `src/modules/staff-collab/StaffCollabView.tsx` — Add **"Content Review"** tab rendering `<ReviewQueueTab />`.

---

### Phase 9 (P2): Declarative Form Config Engine (`SB-Forms` Pattern)

**Goal:** Avoid hardcoding repetitive React forms across Surveys, Observations, and future custom forms.

**Exact Files to Create:**
- `src/components/common/FormConfigRenderer.tsx` — Renders JSON `FormFieldConfig[]` supporting `text`, `textarea`, `number`, `select`, `multiselect`, `radio`, `checkbox`, `date`, `rating`, `rubric_scale`, conditional `visible_when`, min/max/pattern validation, and RTL layout.

**Exact Files to Modify:**
- `src-tauri/src/commands/sunbird_cmd.rs` — Add `upsert_form_config`, `get_form_config`, `list_form_configs`.
- `src-tauri/src/engines/demo_seeder.rs` — Seed default form configs: `classroom_observation_v1`, `parent_pulse_survey_v1`, `nep_cpd_reflection_v1`.
- `src/modules/eoms/ManageLearnTab.tsx` — Consume `<FormConfigRenderer />` for Observation and Survey entry modals.

---

### Phase 10 (P3): Offline Guided Chatbot / Study Flow Runner (UCI Pattern)

**Goal:** Deterministic decision-tree Q&A, quick revision drills, and parent FAQ flows running 100% offline (optionally falling back to MCraft's local **Ollama** gateway only when explicitly enabled).

**Exact Files to Create:**
- `src-tauri/src/engines/chatbot_engine.rs` — Pure-Rust state-machine executor evaluating JSON node graphs (`message`, `choice`, `quiz_question`, `dial_lookup`, `branch`, `end`).
- `src/components/common/StudyBotDrawer.tsx` — Slide-over drawer for guided study/FAQ sessions inside MCraft.

**Exact Files to Modify:**
- `src-tauri/src/engines/mod.rs` — Add `pub mod chatbot_engine;`.
- `src-tauri/src/engines/ai_gateway.rs` — Optional fallback hook when a flow hits an unmatched free-text node and local Ollama (`ollama_provider.rs`) is enabled.
- `src-tauri/src/commands/sunbird_cmd.rs` — Add `upsert_chatbot_flow`, `list_chatbot_flows`, `step_chatbot_flow`.
- `src-tauri/src/engines/school_lan_host.rs` — Add mobile-friendly `GET /bot` endpoint for Classroom LAN access.
- `src/components/layout/AppShell.tsx` — Add compact trigger button opening `<StudyBotDrawer />`.

---

## 5. Verification & Acceptance Criteria

Before marking each phase complete, Antigravity must run and pass:

1. **Database Migration Check:** Fresh DB and upgrade-from-`v20` DB both land on `PRAGMA user_version = 21` with zero dropped data.
2. **Rust Unit Tests:**
   ```bash
   cargo test --offline --manifest-path src-tauri/Cargo.toml --lib
   ```
   Add targeted tests inside `src-tauri/src/engines/dial_qr.rs`, `quml_codec.rs`, `credentials_signer.rs`, `chatbot_engine.rs`, and `src-tauri/src/storage/tests.rs` covering:
   - Dual-framework cross-board search (NCERT book tagged to CBSE + State Board).
   - DIAL code generation uniqueness & unambiguous character alphabet.
   - QuML round-trip import/export preserving KaTeX & Indic Unicode.
   - Ed25519 sign → verify → revoke → fail verification.
   - Telemetry retention pruning & salted `actor_hash` pseudonymization.
   - Deterministic chatbot branching.
3. **Frontend Typecheck, Tests & Build:**
   ```bash
   npm run typecheck
   npm run test
   npm run build
   ```
4. **Guardrail Check:**
   - All new shared React components live in `src/components/common/` (no stray `shared/` directory).
   - Existing `src/lib/localQrSvg.ts` is reused for QR rendering.
   - RBAC checks enforced in Rust commands per `docs/SETUP_WIZARD_AND_TEACHER_RBAC_SPEC.md`.
   - New modals/tabs/LAN endpoints follow `docs/MOBILE_AND_TABLET_RESPONSIVE_UI_SPEC.md`.
   - Every new Cargo/npm dependency is MIT / Apache-2.0 / BSD licensed.
