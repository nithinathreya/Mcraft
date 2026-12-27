# MCraft Hybrid Edge Collaboration, Eigen-Inspired Upgrades & 1-Click Cloudflare Deploy — Implementation Specification

> **Target Executor:** Google Antigravity (`agy`)  
> **Repository:** `/Users/shashank/Desktop/Mcraft`  
> **Reference Inputs:** `school-workspace-architecture.md` (Rust/Tauri + Cloudflare Workers/DO/D1 + Local Cloud Folder Bridge) and `eigen-is/eigen` (MIT self-hosted workspace: single-codebase React/TS, per-team SQLite, Yjs CRDT co-editing, Chat, Stickies board, Vector whiteboard, open standards `.ics`/WebDAV).  
> **Compliance:** MIT License, Indian DPDP Act 2023 (Student PII stays local-only by default; Cloudflare D1 uses `apac` primary location hint), OS Keychain secret storage (`keyring`), and `src/__tests__/unslop_design_invariants.test.ts` (zero `Sparkles`, zero `indigo-*` / `purple-*`).

---

## 1. Gap Analysis: What to Adopt vs. What to Skip

MCraft already has a complete local-first Indian Teacher LMS (SQLCipher AES-256, Argon2id RBAC, Setup Wizard, School LAN Wi-Fi Multi-Teacher Host, Timetable Solver, Prepare Notes, Mind Maps, Slide Studio, NCERT Hub, Exam Prep, OCR Grading, ISO 21001 EOMS). Comparing the uploaded architecture blueprint and `eigen-is/eigen` against MCraft's codebase yields **5 high-value, MIT-compatible upgrades** and **3 deliberate non-goals**:

### Chosen Feature Upgrades (High Value for MCraft)
1. **1-Click Cloudflare Worker + Remote D1 + Durable Objects Deployment in Settings (Zero CLI / Zero Node.js):**
   - Pure-Rust deployment engine using existing `reqwest` + `keyring` crates against Cloudflare REST API v4 (`api.cloudflare.com/client/v4`).
   - Principal enters **Account ID** + scoped **Cloudflare API Token** -> clicks **"Deploy School Edge Backend"** -> MCraft automatically creates the D1 SQLite database (`primary_location_hint: "apac"`), runs schema migrations, uploads the bundled ES-Module Worker + Durable Object (WebSocket Hibernation API) with bound D1 & secrets, enables the `workers.dev` subdomain, and verifies `/api/edge/health` — all in ~10 seconds with zero terminal or Wrangler CLI.
2. **Real-Time Staff Chat & Channels (From Blueprint + Eigen Chat):**
   - Dedicated `Staff Chat` module (`#announcements`, `#staffroom`, department/class channels, and 1-to-1 DMs) backed by Cloudflare Durable Objects WebSocket Hibernation (zero idle compute cost) + local SQLCipher message cache for instant offline loading and delta-only sync (`WHERE created_at > last_synced_at`).
3. **Staff Stickies / Task Board (From Eigen Stickies):**
   - Lightweight shared Kanban/sticky-note board ("To Do / In Progress / Done" for exam invigilation, substitution coordination, event prep, circular sign-offs) synced via D1 with RBAC attribution.
4. **Live Collaborative Lesson & Study Plan Co-Editing via Yjs CRDT (From Eigen Docs/Slides):**
   - Optional real-time Yjs CRDT sync (`yjs` MIT) over the Durable Object WebSocket (and local School LAN) for `PrepareNotesView` and `StudyPlanView`, letting subject teachers co-author lesson plans and question banks without merge conflicts.
5. **Local Cloud-Folder Bridge + Live `.ics` Calendar Subscription (From Blueprint + Eigen Data Sovereignty):**
   - Rust local filesystem watcher (`notify` crate, MIT/Apache-2.0) connecting a chosen local subfolder inside **Apple iCloud Drive**, **Google Drive for Desktop**, or **Microsoft OneDrive** directly to MCraft's shared lesson assets & encrypted vault backups — bypassing Apple's lack of a web API and Google's slow OAuth app verification.
   - Token-protected read-only `.ics` calendar feed endpoint on the deployed Cloudflare Worker (`/api/edge/calendar.ics?token=...`) so teachers' iOS/Android/macOS/Google Calendar apps auto-sync Published Timetables and Academic Calendar holidays.

### Deliberately Skipped (Avoid Bloat & DPDP Risk)
- **Full Self-Hosted SMTP/IMAP Mail Server (Eigen Mail / Postfix / Dovecot):** Schools already use Gmail/Outlook/WhatsApp; running an SMTP server violates MCraft's zero-server simplicity.
- **Unencrypted Student PII in Cloudflare D1:** Under India's DPDP Act 2023, raw student personal records, Aadhaar/APAAR IDs, health/guardian records, and individual report cards stay **strictly local** in the school's SQLCipher vault (only staff collaboration, published schedules, shared lesson plans, and opt-in AES-256-GCM encrypted backup blobs touch Cloudflare/cloud folders).
- **Separate Vector Whiteboard Module:** MCraft already has `MindMapView` + `PdfAnnotationStudio` + `InteractiveSlideCanvas`; upgrading those with Yjs/touch support is far cleaner than duplicating a 4th canvas.

---

## 2. 1-Click Cloudflare Worker & Remote D1 Deployment Architecture

### 2.1 Security & Credential Handling
- **Zero Plaintext Secrets:** The Cloudflare API Token is stored strictly in the OS Keychain via MCraft's existing `keyring` crate (`service: "mcraft-cloudflare-edge"`, `user: "cf_api_token"`). Never store the API Token in `localStorage` or plaintext settings JSON.
- **Required Scoped Cloudflare API Token Permissions (Displayed inline in Settings with a step-by-step guide):**
  - `Account -> Workers Scripts -> Edit`
  - `Account -> D1 -> Edit`
  - `Account -> Account Settings -> Read` (optional, for subdomain lookup)
- **Auto-Generated School Sync Secret:** On first deploy, Rust generates a cryptographically random 32-byte hex `SCHOOL_SYNC_SECRET` (via `rand`), binds it as a Worker `secret_text` binding, and stores it in the Host SQLCipher vault so only authenticated MCraft clients from this school can talk to the Worker.

### 2.2 Pure-Rust 1-Click Deploy Pipeline (`src-tauri/src/engines/cloudflare_deploy.rs`)
No Node.js, npm, or `wrangler` binary is required on the user's computer. Every step emits live Tauri progress events (`cloudflare-deploy:progress`, identical to the Mirage OCR installer pattern in `SettingsView.tsx`):

| Step | Progress | Cloudflare REST API v4 Call (via `reqwest`) | Purpose |
| :--- | :---: | :--- | :--- |
| **1. Verify Credentials** | 10% | `GET /client/v4/user/tokens/verify` + `GET /client/v4/accounts/{account_id}/workers/subdomain` | Validates API token, fetches the account's `*.workers.dev` subdomain. |
| **2. Provision Remote D1 DB** | 30% | `GET /client/v4/accounts/{account_id}/d1/database` -> if `mcraft-<school-slug>-db` missing, `POST /client/v4/accounts/{account_id}/d1/database` with `{ "name": db_name, "primary_location_hint": "apac" }` | Idempotently finds or creates the school's Edge SQLite D1 database in APAC (lowest latency for India). |
| **3. Run Remote D1 Schema Migrations** | 50% | `POST /client/v4/accounts/{account_id}/d1/database/{db_id}/query` | Executes idempotent `CREATE TABLE IF NOT EXISTS ...` statements for `edge_channels`, `edge_messages`, `edge_stickies`, `edge_shared_docs`, `edge_published_calendar`, and `edge_sync_cursors`. |
| **4. Upload Worker + Durable Object (ES Module)** | 75% | `PUT /client/v4/accounts/{account_id}/workers/scripts/{worker_name}` (`multipart/form-data`) | Uploads `metadata` part (`main_module: "worker.mjs"`, `compatibility_date: "2026-01-01"`, `bindings`: D1 `DB`, Durable Object `CHAT_ROOM` class `SchoolRoomDO`, `secret_text` `SCHOOL_SYNC_SECRET`, `migrations`: `{ new_sqlite_classes: ["SchoolRoomDO"] }`) + `worker.mjs` (`application/javascript+module`) embedded via `include_str!("../../cloudflare-worker/worker.mjs")`. |
| **5. Enable Route & Verify Health** | 95% | `POST /client/v4/accounts/{account_id}/workers/scripts/{worker_name}/subdomain` (`{ "enabled": true }`) -> `GET <worker_url>/api/edge/health` | Activates the live Worker URL and verifies end-to-end D1 + DO readiness. |
| **6. Persist Config & Audit** | 100% | Save `CloudflareEdgeConfig` (non-secret metadata: `account_id`, `worker_name`, `worker_url`, `d1_database_id`, `d1_database_name`, `deployed_at`, `ics_feed_token`) in SQLCipher `app_settings` and write `cloudflare_edge_deployed` to `audit_logs`. | Ready for immediate use by all school devices. |

*(Note: Build the RFC 7578 `multipart/form-data` payload manually in ~25 lines of Rust with a UUID boundary so we do NOT even need to change `reqwest` features if offline builds are preferred, or enable `multipart` feature in `Cargo.toml`.)*

### 2.3 Bundled Cloudflare Worker (`src-tauri/cloudflare-worker/worker.mjs`)
A single, zero-dependency, MIT-licensed ES Module embedded into the MCraft Rust binary at compile time (`include_str!`):
- **Durable Object `SchoolRoomDO` (WebSocket Hibernation API):**
  - Uses `this.ctx.acceptWebSocket(server)` + `webSocketMessage(ws, message)` + `webSocketClose(ws)` so idle teacher apps incur **zero** Durable Object compute billing.
  - Supports two room namespaces:
    - `chat:<channel_id>` — real-time staff messages, typing indicators, online presence, persisted immediately to `env.DB` (D1).
    - `collab:<doc_id>` — binary Yjs CRDT update relay for live co-editing of shared lesson notes / study plans.
- **Worker HTTP Routes (Authenticated via `Authorization: Bearer <SCHOOL_SYNC_SECRET>` + per-teacher signed header):**
  - `GET /api/edge/health` — Returns `{ ok: true, d1_ok: true, version: "1.0.0", region }`.
  - `GET /api/edge/channels` & `POST /api/edge/channels` — List/create staff channels.
  - `GET /api/edge/messages?channel_id=...&since=...` — Delta fetch since local SQLCipher cache timestamp (keeps D1 reads minimal).
  - `GET /api/edge/ws?room=...` — Upgrades to WebSocket routed to `env.CHAT_ROOM.idFromName(room)`.
  - `GET /api/edge/stickies` & `POST /api/edge/stickies` — Sync Staff Stickies board tasks.
  - `POST /api/edge/calendar/publish` — Admin publishes non-PII Academic Calendar / Timetable `.ics` payload to D1.
  - `GET /api/edge/calendar.ics?token=<ics_feed_token>` — Publicly subscribable read-only iCalendar feed for Apple Calendar / Google Calendar / Outlook.

### 2.4 Remote D1 Schema (`edge_schema.sql`)
```sql
CREATE TABLE IF NOT EXISTS edge_channels (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT 'public', -- 'announcement' | 'department' | 'class' | 'dm'
  created_by TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS edge_messages (
  id TEXT PRIMARY KEY,
  channel_id TEXT NOT NULL,
  sender_id TEXT NOT NULL,
  sender_name TEXT NOT NULL,
  sender_role TEXT NOT NULL,
  body TEXT NOT NULL,
  attachment_ref TEXT, -- optional cloud-folder relative path or Drive link
  created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_edge_messages_channel_time ON edge_messages(channel_id, created_at);

CREATE TABLE IF NOT EXISTS edge_stickies (
  id TEXT PRIMARY KEY,
  column_id TEXT NOT NULL, -- 'todo' | 'doing' | 'done'
  title TEXT NOT NULL,
  notes TEXT NOT NULL DEFAULT '',
  assignee_name TEXT,
  color TEXT NOT NULL DEFAULT 'paper',
  updated_by TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  deleted INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS edge_published_calendar (
  id TEXT PRIMARY KEY,
  ics_content TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
```

---

## 3. Local Cloud-Folder Bridge (iCloud Drive / Google Drive Desktop / OneDrive)

**New File:** `src-tauri/src/engines/cloud_folder_bridge.rs`  
**Crate Addition (`src-tauri/Cargo.toml`):** `notify = "7"` (MIT/Apache-2.0).

- **Auto-Detect Installed Sync Roots on macOS/Windows:**
  - **Apple iCloud Drive (macOS):** `~/Library/Mobile Documents/com~apple~CloudDocs`
  - **Google Drive for Desktop:** `~/Library/CloudStorage/GoogleDrive-*` (macOS) / `G:\My Drive` (Windows)
  - **Microsoft OneDrive:** `~/Library/CloudStorage/OneDrive-*` or `~/OneDrive`
- **How It Works:**
  - Principal or Teacher picks a folder inside their existing cloud drive (e.g., `iCloud Drive/MCraft-School-Shared/`).
  - MCraft creates structured subfolders: `lesson-notes/`, `ncert-packs/`, `encrypted-backups/`.
  - `notify` watches the folder in the background and emits `cloud-bridge:file-changed` events to refresh shared lesson assets automatically.
  - **DPDP Safety:** Encrypted backups written to the cloud folder are always AES-256-GCM encrypted (using MCraft's existing `aes-gcm` crate) before touching the sync directory.

---

## 4. Settings UI: 1-Click Cloudflare Deploy & Cloud Bridge Panel

**New File:** `src/modules/settings/CloudflareEdgePanel.tsx` (mounted inside `SettingsView.tsx` alongside `SchoolLanHostPanel.tsx`, visible to `principal` / `hod` on Host PC).

### UI Sections (Warm Archival Paper & Chalkboard Green Tokens — Zero `Sparkles`, Zero `indigo-*`/`purple-*`)
1. **Header & Status Badge:**
   - Title: **Cloudflare Edge & Remote Database (Optional Hybrid Sync)**
   - Status pill: `Not Configured` | `Connected · APAC D1` | `Error`
   - Privacy callout: *"Student PII stays 100% local in SQLCipher. Only Staff Chat, Stickies, Shared Lesson Plans, and Published Calendars sync to your school's own Cloudflare account ($0–$5/mo)."*
2. **1-Click Deploy Form:**
   - **Cloudflare Account ID** input (`32-char hex`)
   - **Cloudflare API Token** masked input (stored in OS Keychain; never echoed back after save) + collapsible **"How to create a scoped token (30 sec)"** checklist (`Workers Scripts: Edit`, `D1: Edit`).
   - **Worker & Database Prefix** (auto-filled from school name, e.g., `mcraft-vidya-bharati`, editable).
   - **Primary Region Hint** selector (`APAC — India / Asia-Pacific` default, `WEUR`, `ENAM`, `WNAM`).
   - **Primary CTA Button:** `Deploy Cloudflare Worker & D1 Database` (single click runs all 6 steps with live progress bar + step-by-step checkmarks, identical UX to the Mirage OCR installer in `SettingsView.tsx`).
3. **Post-Deploy Management Controls:**
   - Displays live **Worker Endpoint**, **D1 Database ID**, **Last Deployed** timestamp, and 1-click **Test Connection**, **Re-Deploy / Update Schema**, **Publish Live `.ics` Calendar Feed** (with copyable subscription link), and **Disconnect / Wipe Keychain Token**.
   - **Export Staff Edge Join Bundle:** Generates a 1-tap encrypted QR/code so teachers on phones/tablets outside school Wi-Fi can connect to the school's Cloudflare Worker.
4. **Local Cloud-Folder Bridge Card (Bottom of Panel):**
   - Auto-detected chips for **Apple iCloud Drive**, **Google Drive**, **OneDrive**, or **Custom Folder**.
   - Toggle **"Auto-sync Encrypted Vault Backups & Shared Lesson Assets"** + live sync status.

---

## 5. New Frontend Modules & Upgrades

1. **Staff Chat & Stickies Module (`src/modules/staff-collab/`):**
   - `StaffCollabView.tsx`: Two tabs — **Staff Chat** (channels list + real-time WebSocket chat + offline SQLCipher cache + unread badges) and **Stickies Board** (3-column Kanban board `To Do | In Progress | Done` inspired by Eigen Stickies, mobile-responsive single-column stack on phones).
   - Add `staff-collab` to `ModuleId` in `src/store/appStore.ts`, `AppShell.tsx` (under Workspace section), and `src/lib/rbac.ts` (accessible to all authenticated staff roles when Cloudflare Edge is configured or via School LAN).
2. **Yjs Collaborative Editing in `PrepareNotesView.tsx`:**
   - Add `yjs` (MIT) to `package.json`.
   - When a note is marked **"Shared with Staff"** and Cloudflare Edge is connected, attach a lightweight `Y.Doc` WebSocket provider targeting `collab:<note_id>` on the school's Worker DO, showing active co-editor initials in the `PrepareNotesView` header.

---

## 6. Rust Tauri Commands (`src-tauri/src/commands/cloudflare_cmd.rs`)

Register in `src-tauri/src/lib.rs`:
1. `cf_get_edge_status() -> CloudflareEdgeStatus` (returns config + whether Keychain token is present; never returns raw token)
2. `cf_deploy_one_click(req: CfDeployRequest) -> CloudflareEdgeStatus` (stores token in `keyring`, runs 6-step API v4 pipeline, emits `cloudflare-deploy:progress`)
3. `cf_test_edge_connection() -> CfHealthReport` (pings `/api/edge/health` and returns latency + D1 status)
4. `cf_disconnect_edge(delete_remote_worker: bool) -> ()` (clears Keychain token & local config; optionally deletes Worker via `DELETE /accounts/{id}/workers/scripts/{name}`)
5. `cf_publish_calendar_ics(timetable_id: Option<String>) -> String` (pushes non-PII `.ics` to Worker D1 and returns subscription URL)
6. `cf_sync_messages(channel_id: String) -> Vec<EdgeMessage>` (delta-syncs from D1 into local SQLCipher `edge_messages_cache`)
7. `cf_sync_stickies() -> Vec<EdgeSticky>` & `cf_upsert_sticky(sticky: EdgeSticky) -> EdgeSticky`
8. `cloud_bridge_detect_folders() -> Vec<DetectedCloudFolder>`
9. `cloud_bridge_set_folder(path: String, auto_backup: bool) -> CloudBridgeStatus`

---

## 7. Phased Implementation Plan for Antigravity

### Phase 1: Bundled Cloudflare Worker & Pure-Rust 1-Click Deploy Engine
- **Files:** `src-tauri/cloudflare-worker/worker.mjs` (new), `src-tauri/src/engines/cloudflare_deploy.rs` (new), `src-tauri/src/commands/cloudflare_cmd.rs` (new), `src-tauri/src/storage/migrations.rs` (add local `edge_messages_cache` & `edge_stickies_cache` tables), `src-tauri/src/lib.rs`.
- **Gate:** `cargo test --manifest-path src-tauri/Cargo.toml` passes (including mock HTTP tests for the 6-step deploy pipeline & Keychain storage).

### Phase 2: 1-Click Cloudflare Deploy & Cloud-Folder Bridge UI in Settings
- **Files:** `src/modules/settings/CloudflareEdgePanel.tsx` (new), `src/modules/settings/SettingsView.tsx`, `src/lib/tauriApi.ts`, `src/lib/types.ts`, `src-tauri/src/engines/cloud_folder_bridge.rs` (new), `src-tauri/Cargo.toml` (add `notify = "7"`).
- **Gate:** `npx tsc --noEmit` + `npx vitest run src/__tests__/unslop_design_invariants.test.ts` pass.

### Phase 3: Staff Chat & Eigen-Inspired Stickies Board Module
- **Files:** `src/modules/staff-collab/StaffCollabView.tsx` (new), `src/modules/staff-collab/StaffChatTab.tsx` (new), `src/modules/staff-collab/StaffStickiesTab.tsx` (new), `src/store/appStore.ts`, `src/components/layout/AppShell.tsx`, `src/lib/rbac.ts`, `src/App.tsx`.
- **Gate:** `npm run build` passes; offline cache works with zero network; mobile/tablet layout compliant with `MOBILE_AND_TABLET_RESPONSIVE_UI_SPEC.md`.

### Phase 4: Yjs CRDT Live Co-Editing & `.ics` Calendar Feed
- **Files:** `package.json` (add `yjs`), `src/lib/yjsEdgeProvider.ts` (new), `src/modules/prepare-notes/PrepareNotesView.tsx`.
- **Gate:** Two connected clients co-editing a shared lesson note converge identically; `.ics` subscription feed validates against RFC 5545.

---

## 8. Verification & Test Matrix

1. **Rust Unit Tests (`cargo test`):**
   - `test_cf_multipart_worker_payload`: Verifies valid RFC 7578 multipart body with `metadata` JSON (`main_module`, D1 binding `DB`, Durable Object `SchoolRoomDO`, `new_sqlite_classes` migration) and `worker.mjs` module part.
   - `test_cf_deploy_idempotent_d1_reuse`: Verifies existing `mcraft-*-db` database is reused rather than duplicated on re-deploy.
   - `test_dpdp_no_student_pii_in_edge_payload`: Verifies `cf_publish_calendar_ics` and edge sync payloads never serialize student names, roll numbers, or guardian data.
2. **Frontend Tests (`npx vitest run`):**
   - `src/__tests__/cloudflare_edge_panel.test.ts`: Verifies 1-click deploy progress states, masked token handling, and zero `localStorage` secret persistence.
   - `src/__tests__/unslop_design_invariants.test.ts`: Zero `Sparkles`, zero `indigo-*`, zero `purple-*`.
3. **Live End-to-End Smoke Test (Free Cloudflare Account):**
   - Open Settings -> **Cloudflare Edge & Remote Database** -> Paste Account ID + Scoped API Token -> Click **Deploy Cloudflare Worker & D1 Database** -> Confirm D1 DB created in APAC, schema applied, Worker live, health check green, Staff Chat real-time WebSocket message delivered across two devices, and Stickies board synced.
