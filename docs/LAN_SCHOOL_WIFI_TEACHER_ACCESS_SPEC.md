# MCraft School LAN Wi-Fi Multi-Teacher Access — Implementation Specification

> **Target Executor:** Google Antigravity (`agy`)  
> **Repository:** `/Users/shashank/Desktop/Mcraft`  
> **Prerequisites:** First-Run Setup Wizard & Teacher RBAC (`docs/SETUP_WIZARD_AND_TEACHER_RBAC_SPEC.md`) already implemented in `src/lib/tauriApi.ts` and `src-tauri/src/`.  
> **Compliance:** 100% Local-First (Zero Cloud), Indian DPDP Act 2023, MIT License (zero new paid/copyleft crates), `src/__tests__/unslop_design_invariants.test.ts`.

---

## 1. Objective & Dual-Mode Architecture

Enable multiple teachers connected to the same local school Wi-Fi (LAN) to log in with their own staff profile and Argon2id PIN and use **all MCraft features permitted by their Teacher View RBAC role** against the school's central Host PC SQLCipher vault — using the **exact same MCraft application**, with zero internet or cloud servers.

### Three Operating Modes (Same Codebase, Single Binary)

| Mode | Who Uses It | How It Runs | Transport Path |
| :--- | :--- | :--- | :--- |
| **1. Local Standalone / School LAN Host** | Principal / School Admin on the main office or staffroom PC | Standard MCraft desktop app. Admin toggles **School LAN Server** ON (default port `8421`, isolated from Student Classroom LAN port `8420`). | Local Tauri `invoke()` directly to local SQLCipher `DbPool`. Serves built `dist/` SPA + `/api/lan/*` to LAN clients. |
| **2. Teacher LAN Desktop Client** | Teachers with MCraft installed on their own Mac/Windows/Linux laptop | Opens MCraft -> clicks **"Connect to School LAN"** -> selects auto-discovered School Host (UDP beacon) or enters `IP:Port` + 6-digit School Join Code -> signs in with Teacher Profile + PIN. | `callIpc()` routes through local Rust `lan_client_invoke` (`reqwest`) to Host `/api/lan/rpc`. Preserves strict `connect-src 'self'` CSP in `tauri.conf.json`. |
| **3. Teacher LAN Browser Client (Zero-Install)** | Teachers on Chromebooks, tablets, or laptops without MCraft installed | Opens the Host's local LAN address (`<host-ip>:8421`) in any modern browser on school Wi-Fi -> enters 6-digit School Join Code -> signs in with Teacher Profile + PIN. | Host serves the exact same built `dist/` React SPA. `callIpc()` auto-detects browser LAN mode and calls same-origin `fetch("/api/lan/rpc", { credentials: "include" })`. |

### Why This Architecture Works Seamlessly
- Every frontend API call in MCraft already funnels through `callIpc<T>(cmd, args)` in `src/lib/tauriApi.ts`.
- By making `callIpc` transport-aware and exposing a hardened, RBAC-enforced JSON-RPC bridge (`/api/lan/rpc`) on the Host PC, **every permitted module** (Dashboard, Classes, Attendance, Timetable, Calendar, Study Plans, Prepare Notes, Mind Maps, Slide Studio, NCERT Hub, Exam Prep, News Feed, Tests, OCR Grading, Reports, My Preferences) works identically for LAN teachers without duplicating UI screens.
- Keeping **School Staff LAN Host** on port `8421` (separate from the existing **Student Classroom LAN** on port `8420` in `src-tauri/src/engines/classroom_lan_server.rs`) prevents student browsers from ever reaching staff RPC endpoints and preserves full backwards compatibility with student quizzes/uploads.

---

## 2. Hard Invariants & Security / DPDP Act 2023 Rules

1. **Zero Cloud / Private LAN Only:**
   - The Host TCP listener binds `0.0.0.0:<port>` (default `8421`), and immediately rejects any peer IP outside RFC1918 / loopback ranges (`127.0.0.0/8`, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`, `::1`, `fe80::/10`, `fc00::/7`) with `403 Forbidden`.
2. **Strict Session Isolation (Critical Concurrency Rule):**
   - `AppState.active_session` is exclusively for the local desktop user on the Host PC.
   - **NEVER** read or mutate `AppState.active_session` while handling a LAN request.
   - Every LAN request authenticates via an opaque 32-byte hex session token (`HttpOnly; SameSite=Strict; Path=/` cookie `mcraft_lan_token` for browser clients, or `X-MCraft-Lan-Token` header for desktop LAN clients) mapped in a thread-safe `LanSessionRegistry` to a per-client `LanTeacherSession { session: ActiveUserSession, peer_ip, device_label, created_at, last_seen_at }`.
3. **Argon2id PIN + Join Code + Brute-Force Lockout:**
   - Initial device pairing requires the Admin's rotatable 6-digit **School Join Code** (constant-time comparison via `ct_eq`).
   - Teacher sign-in verifies the staff profile's Argon2id PIN hash using existing `verify_local_pin`.
   - Rate limiter: max **5 failed attempts per `(peer_ip, profile_id)` within 5 minutes** -> returns `429 Too Many Requests` with `retry_after_secs`.
   - Idle timeout: LAN sessions expire after **30 minutes** of inactivity (configurable by Admin: 15 / 30 / 60 min) or immediately when the Admin clicks **Revoke** or stops the LAN server.
4. **Zero PII Leakage on Client Devices (DPDP Act 2023):**
   - Every Host HTTP response MUST set:
     - `Cache-Control: no-store, no-cache, must-revalidate`
     - `Pragma: no-cache`
     - `X-Content-Type-Options: nosniff`
     - `X-Frame-Options: DENY`
     - `Referrer-Policy: no-referrer`
   - Frontend LAN clients MUST **never** persist student PII, grades, or session tokens in `localStorage`. Only non-sensitive host connection metadata (`lastHostIp`, `lastHostPort`, `deviceLabel`) may be stored locally.
5. **Strict CSP Preservation:**
   - Do **NOT** relax `connect-src 'self'` in `src-tauri/tauri.conf.json`. Desktop LAN Client mode calls local Rust `invoke("lan_client_invoke", ...)`, which performs HTTP over LAN via `reqwest` (already in `src-tauri/Cargo.toml`).
6. **Per-Teacher Audit Attribution:**
   - Every mutating LAN RPC call logs to `audit_logs` with actor format `lan:<role>:<profile_id>@<peer_ip>` (e.g., `lan:subject_teacher:prof_123@192.168.1.42`).
7. **Design Invariants (`src/__tests__/unslop_design_invariants.test.ts`):**
   - **Zero** `Sparkles` icon imports or usages anywhere in `src/`.
   - **Zero** hardcoded `indigo-*` or `purple-*` Tailwind utility classes anywhere in `src/`.
   - Use existing Warm Archival Paper (`#F7F5F0`) and Deep Chalkboard Green (`#1B5E4B`) CSS variables from `src/styles/tokens.css`.

---

## 3. Existing Dependencies & Codebase Grounding

No new external crates are required. Reuse crates already present in `src-tauri/Cargo.toml`:
- `tokio` (`net::TcpListener`, `net::UdpSocket`, `sync::RwLock`, `sync::broadcast`, `time`)
- `reqwest` (`v0.12`, `json`, `rustls-tls`, `gzip`) — for Desktop LAN Client -> Host HTTP calls
- `rusqlite` (`bundled-sqlcipher`) + `r2d2` — for Host vault access with WAL concurrency
- `argon2`, `rand`, `hex`, `sha2`, `uuid`, `chrono`, `serde`, `serde_json`
- Reuse `detect_local_ipv4()`, `ct_eq()`, and `verify_local_pin()` from `src-tauri/src/engines/classroom_lan_server.rs` and `src-tauri/src/security/crypto.rs`.

---

## 4. Backend Architecture (`src-tauri/src/`)

### 4.1 SQLCipher Multi-Teacher Concurrency Hardening
**Files:** `src-tauri/src/storage/repo.rs` (or DB pool initializer), `src-tauri/src/state.rs`
- On every SQLCipher connection checkout/init, enforce:
  ```sql
  PRAGMA journal_mode = WAL;
  PRAGMA busy_timeout = 5000;
  PRAGMA synchronous = NORMAL;
  PRAGMA foreign_keys = ON;
  ```
- Increase `r2d2::Pool` `max_size` to `16` so simultaneous teacher attendance, gradebook, and note saves do not starve the pool.

### 4.2 Per-Request Session Context & RBAC Refactor
**Files:** `src-tauri/src/state.rs`, `src-tauri/src/commands/security_cmd.rs`
- Introduce a helper used by both local Tauri commands and the LAN RPC dispatcher:
  ```rust
  pub fn require_permission_for_session(
      session: Option<&ActiveUserSession>,
      required: &str,
  ) -> Result<ActiveUserSession, AppError>
  ```
  - Local Tauri commands pass `state.active_session.lock().unwrap().as_ref()`.
  - LAN RPC calls pass `Some(&lan_session.session)`.
- Add `LanSessionRegistry` and `SchoolLanHostState` to `AppState`:
  ```rust
  #[derive(Debug, Clone, Serialize, Deserialize)]
  pub struct LanTeacherSession {
      pub token: String, // never serialized to UI listings; use session_id instead
      pub session_id: String,
      pub user: ActiveUserSession,
      pub peer_ip: String,
      pub device_label: String,
      pub client_kind: String, // "desktop_app" | "web_browser"
      pub connected_at: String,
      pub last_seen_at: String,
  }

  #[derive(Debug, Clone, Serialize, Deserialize)]
  pub struct SchoolLanHostStatus {
      pub running: bool,
      pub host_ip: String,
      pub port: u16,
      pub join_code: String,
      pub school_name: String,
      pub url: String,
      pub idle_timeout_mins: u64,
      pub active_sessions: Vec<LanConnectedDeviceView>,
  }
  ```
- Add `LanClientConnection` to `AppState` for Desktop LAN Client mode:
  ```rust
  #[derive(Debug, Clone, Serialize, Deserialize)]
  pub struct LanClientStatus {
      pub connected: bool,
      pub host_url: String,
      pub school_name: String,
      pub host_ip: String,
      pub port: u16,
      pub signed_in_user: Option<ActiveUserSession>,
  }
  ```

### 4.3 School LAN Host HTTP Server & UDP Discovery Beacon
**New File:** `src-tauri/src/engines/school_lan_host.rs`
- **TCP Server:** Pure-Rust async HTTP/1.1 server using `tokio::net::TcpListener` on `0.0.0.0:<port>` (default `8421`), following the same clean pattern as `classroom_lan_server.rs` (zero extra web-framework dependencies required).
- **Static SPA Serving (for Zero-Install Browser Clients):**
  - Resolves the built frontend directory:
    - Production bundle: Tauri resource dir / bundled `dist/` (or configurable `frontend_dist_path` resolved at startup via `app_handle.path().resource_dir()` with fallback to `../dist` in dev).
    - Serves `GET /` and unknown non-`/api/*` GET routes with `index.html` (SPA history fallback).
    - Serves `/assets/*`, `.js`, `.css`, `.svg`, `.png`, `.woff2` with proper `Content-Type` headers and strict `X-Content-Type-Options: nosniff`.
    - Serves `GET /api/lan/mode` returning `{ "mode": "lan_browser", "school_name": "...", "host_ip": "...", "port": 8421 }` so the SPA immediately knows it is running as a LAN Browser Client.
- **UDP Discovery Beacon (`UDP 8425`):**
  - While the School LAN Host is running, spawn a lightweight `tokio::net::UdpSocket` listener on `0.0.0.0:8425` (with `SO_REUSEADDR`).
  - When any desktop MCraft app on the same Wi-Fi broadcasts `MCRAFT_LAN_DISCOVER_V1` to `255.255.255.255:8425`, the Host replies directly to the sender with JSON:
    ```json
    {
      "protocol": "mcraft-lan-v1",
      "school_name": "Kaveri Public School",
      "host_ip": "192.168.1.10",
      "port": 8421,
      "app_version": "0.1.0",
      "requires_join_code": true
    }
    ```
  - Note: **Zero PII** is broadcast on UDP — only school display name, IP, port, and version.

### 4.4 School LAN Host HTTP API Endpoints

All `/api/lan/*` endpoints enforce the RFC1918 private-IP peer check and DPDP no-cache headers.

| Method & Path | Auth Required | Purpose |
| :--- | :--- | :--- |
| `GET /api/lan/health` | None (LAN IP only) | Returns `{ status: "ok", school_name, version, requires_join_code, server_time }`. |
| `POST /api/lan/verify-code` | Join Code | Verifies 6-digit `join_code` via `ct_eq`. Returns `{ valid: true, profiles: StaffProfilePublic[] }` (id, name, role, avatar/initials, assigned subjects — **never** PIN hashes or sensitive HR data). |
| `POST /api/lan/login` | Join Code + Profile PIN | Body: `{ join_code, profile_id, pin, device_label, client_kind }`. Checks rate limit, verifies Join Code + Argon2id PIN, creates `LanTeacherSession`, sets `HttpOnly; SameSite=Strict` cookie `mcraft_lan_token`, and also returns `{ token, user: ActiveUserSession }` for desktop clients. Logs `lan_login` to `audit_logs`. |
| `POST /api/lan/logout` | LAN Token | Removes session from `LanSessionRegistry`, clears cookie, logs `lan_logout`. |
| `GET /api/lan/session` | LAN Token | Validates token, refreshes `last_seen_at`, returns `{ user: ActiveUserSession, school_name }`. |
| `POST /api/lan/rpc` | LAN Token | Body: `{ cmd: string, args: object }`. Dispatches through the **Explicit LAN RPC Allowlist** with per-request RBAC verification. Returns `{ ok: true, data }` or `{ ok: false, error, code }`. |
| `GET /api/lan/events` | LAN Token | Server-Sent Events (`text/event-stream`) subscribed to `tokio::sync::broadcast::Sender<LanSyncEvent>`. Sends heartbeat comments every 20s and pushes `{ type: "invalidate", scope: "attendance" \| "classes" \| "timetable" \| "notices" \| "tests" \| "notes" \| "all", actor_id }` or `{ type: "session_revoked" }`. |
| `POST /api/lan/upload` | LAN Token | Multipart or JSON-base64 upload (capped at 25 MB) for remote teacher files (OCR answer sheet PDFs, NCERT PDFs, slide images). Saves into a sandboxed Host temp/uploads directory under the vault data dir and returns `{ file_ref: "lan-upload:<uuid>.<ext>", filename, size_bytes }`. |
| `GET /api/lan/download/:ticket` | LAN Token | Streams an exported file (`.pdf`, `.csv`, `.ics`, `.md`, `.json`) generated by a LAN RPC export command using a single-use, session-bound 5-minute download ticket. |

### 4.5 Explicit LAN RPC Allowlist & RBAC Policy (`src-tauri/src/engines/school_lan_rpc.rs`)

**Security Principle: Default-Deny.** Any command not explicitly listed in `dispatch_lan_rpc(cmd, args, &lan_session, &state)` returns `403 Forbidden (Command not permitted over LAN)`.

#### Allowed for All Authenticated LAN Teachers (Scoped by Role & Assignment)
- **Bootstrap & Profile:** `get_active_session` (returns `lan_session.user`), `update_my_pin` (scoped strictly to `lan_session.user.profile_id`), `get_organization_profile` (read-only).
- **Dashboard & Notices:** `get_dashboard_summary`, `list_notices`, `create_notice` (teacher-scoped), `list_calendar_events`, `upsert_calendar_event`, `delete_calendar_event`.
- **Classes, Students & Attendance:** `list_classes`, `get_class_detail`, `list_students_by_class`, `get_attendance_for_date`, `save_attendance_batch`, `get_attendance_summary`.
- **Timetable & Study Plans:** `list_timetable_slots`, `upsert_timetable_slot` (if permitted by role), `list_study_plans`, `upsert_study_plan`, `delete_study_plan`.
- **Teaching Studio (Notes, Mind Maps, Slides, NCERT, Exam Prep, News):**
  - All read/write commands for `prepare_notes`, `mind_maps`, `slide_studio`, `ncert_hub`, `exam_prep`, `pyq_bank`, `news_feed`.
- **Tests, Assignments, Gradebook & OCR Grading:**
  - All teacher quiz/test builder, rubric, gradebook, assignment, and OCR grading commands.
  - File-based commands (e.g., `upload_submission_pdf`) accept `lan-upload:<uuid>` tokens produced by `/api/lan/upload` and resolve them safely inside the Host vault upload dir (rejecting arbitrary filesystem paths like `/etc/passwd` or `../`).
- **Reports & Exports:**
  - Report/export commands that normally take a local `destPath` accept `lan_export: true`, write to a Host temp export file, and return `{ download_ticket: "<uuid>", filename: "..." }` so the client downloads via `/api/lan/download/:ticket`.
- **Student Classroom LAN (Optional Delegation):**
  - Teachers can start/stop a Classroom Student Quiz session on port `8420` only if Admin enables `allow_teachers_start_student_lan` in School LAN settings (default: `false`).

#### Strictly Blocked Over LAN (Always `403 Forbidden`, Even for Principal Over LAN Unless Local)
- Vault lifecycle & destructive operations: `unlock_vault`, `lock_vault`, `reset_vault`, `change_master_passphrase`, `seed_full_demo_dataset`.
- DPDP & Backup administration: `export_encrypted_backup`, `restore_encrypted_backup`, `dpdp_export_student_data`, `dpdp_erase_student_data`, `run_academic_year_rollover`.
- System & Admin Staff Management: `admin_upsert_staff_profile`, `admin_delete_staff_profile`, `admin_reset_staff_pin`, `update_organization_profile`, `set_app_setting` (for org/vault/LAN keys), `install_mirage_vision_model`, `school_lan_start`, `school_lan_stop`, `school_lan_revoke_session`.
- *(Rationale: High-privilege school administration and vault cryptographic operations stay physically anchored to the Host PC to eliminate remote privilege-escalation blast radius on shared school Wi-Fi.)*

### 4.6 New Tauri Commands (`src-tauri/src/commands/school_lan_cmd.rs`)
Register all of these in `src-tauri/src/lib.rs` `tauri::generate_handler![...]`:

**Host Commands (Admin-only on Host PC, gated by `principal` / `hod` permission):**
1. `school_lan_start(port: Option<u16>, idle_timeout_mins: Option<u64>) -> SchoolLanHostStatus`
2. `school_lan_stop() -> SchoolLanHostStatus`
3. `school_lan_get_status() -> SchoolLanHostStatus`
4. `school_lan_regenerate_join_code() -> SchoolLanHostStatus`
5. `school_lan_revoke_session(session_id: String) -> SchoolLanHostStatus`

**Desktop Client Commands (Used by installed MCraft app connecting to a Host PC):**
6. `lan_discover_hosts(timeout_ms: Option<u64>) -> Vec<DiscoveredLanHost>` — Sends UDP broadcast `MCRAFT_LAN_DISCOVER_V1` on `255.255.255.255:8425`, collects unique responses within `1500ms`.
7. `lan_client_probe_host(host_ip: String, port: u16) -> LanHostHealth` — Validates RFC1918 IP, calls `GET /api/lan/health` on the target `host_ip:port` via `reqwest`.
8. `lan_client_verify_join_code(host_ip: String, port: u16, join_code: String) -> Vec<StaffProfilePublic>` — Calls `POST /api/lan/verify-code`.
9. `lan_client_login(host_ip: String, port: u16, join_code: String, profile_id: String, pin: String, device_label: String) -> LanClientStatus` — Calls `POST /api/lan/login`, stores `token` + `host_url` in memory (`AppState.lan_client`).
10. `lan_client_logout() -> ()` — Calls `POST /api/lan/logout` and clears `AppState.lan_client`.
11. `lan_client_get_status() -> LanClientStatus`
12. `lan_client_invoke(cmd: String, args: serde_json::Value) -> serde_json::Value` — Forwards RPC to Host `POST /api/lan/rpc` with `X-MCraft-Lan-Token` header.
13. `lan_client_upload_file(local_path: String) -> LanUploadResult` — Reads local file on Teacher's laptop and POSTs to Host `/api/lan/upload`.
14. `lan_client_download_file(ticket: String, save_path: String) -> String` — Streams Host `/api/lan/download/:ticket` to Teacher's chosen save path.

---

## 5. Frontend Architecture (`src/`)

### 5.1 Transport-Aware IPC Layer (`src/lib/tauriApi.ts`)
Refactor `callIpc<T>(cmd, args)` so all existing API functions work transparently across all 3 modes:

```ts
export type AppTransportMode = 'local_tauri' | 'lan_desktop_client' | 'lan_browser_client';
```

- **Detection:**
  - If `isTauriRuntime()` is `false` -> automatically `lan_browser_client`.
  - If `isTauriRuntime()` is `true` and `useAppStore.getState().lanClient?.connected === true` -> `lan_desktop_client`.
  - Otherwise -> `local_tauri`.
- **Routing inside `callIpc<T>(cmd, args)`:**
  - Commands prefixed with `lan_client_` or `lan_discover_` ALWAYS execute locally via `invoke(cmd, args)`.
  - In `local_tauri` mode: `return invoke<T>(cmd, args)`.
  - In `lan_desktop_client` mode: `return invoke<T>('lan_client_invoke', { cmd, args: args ?? {} })`.
  - In `lan_browser_client` mode:
    ```ts
    const res = await fetch('/api/lan/rpc', {
      method: 'POST',
      credentials: 'include',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ cmd, args: args ?? {} }),
    });
    ```
    - If HTTP `401` (session expired or revoked by Admin): dispatch a clean `handleLanSessionExpired()` store action that returns the teacher to the LAN Sign-In screen with a clear notice (`"Your School LAN session ended. Please sign in again."`).
    - If HTTP `403`: surface the RBAC/permission error cleanly without crashing.

### 5.2 LAN-Aware File Upload & Export Helpers
**File:** `src/lib/lanFileTransfer.ts` (new) + wire into export/upload call sites
- **Uploads (OCR PDFs, NCERT PDFs, Slide Media):**
  - `local_tauri`: existing native file picker returning local path.
  - `lan_desktop_client`: native file picker -> `invoke('lan_client_upload_file', { localPath })` -> pass returned `lan-upload:<uuid>` into the RPC command.
  - `lan_browser_client`: HTML `<input type="file">` -> `POST /api/lan/upload` -> pass returned `lan-upload:<uuid>` into the RPC command.
- **Exports (Reports PDF, Attendance CSV, Timetable `.ics`):**
  - `local_tauri`: existing native save dialog.
  - `lan_desktop_client`: RPC returns `{ download_ticket, filename }` -> native save dialog -> `invoke('lan_client_download_file', { ticket, savePath })`.
  - `lan_browser_client`: RPC returns `{ download_ticket, filename }` -> trigger browser download via `<a href="/api/lan/download/${ticket}" download="${filename}">`.

### 5.3 Real-Time Sync Listener (`src/lib/lanSyncEvents.ts`)
- When connected in `lan_browser_client` (via native `EventSource('/api/lan/events')`) or `lan_desktop_client` (via a background Tokio SSE task emitting Tauri events `lan-sync-event` to the frontend):
  - On `invalidate` event: bump a lightweight `syncRevision` counter in `useAppStore` (per scope: `attendance`, `classes`, `timetable`, `notices`, `tests`, `notes`, `all`) so active views silently refresh fresh data from the Host PC.
  - On `session_revoked` event: immediately clear in-memory UI state and redirect to the LAN Sign-In screen with a clear toast.

### 5.4 Store Additions (`src/store/appStore.ts`)
Add a `lan` slice (kept strictly in-memory — never persisted to `localStorage` with PII):
- `transportMode: AppTransportMode`
- `lanHost: SchoolLanHostStatus | null`
- `lanClient: LanClientStatus | null`
- `lanSyncRevisions: Record<string, number>`
- Actions: `setLanHostStatus`, `setLanClientStatus`, `bumpLanSyncRevision`, `disconnectLanClient`.

### 5.5 UI / UX Components (Archival Paper & Chalkboard Green Design System)

All new UI components MUST use `tokens.css` variables (`#F7F5F0` paper surface, `#1B5E4B` chalkboard green primary, warm slate/amber accents), Lucide icons (NEVER `Sparkles`), and ZERO `indigo-*` or `purple-*` classes.

1. **Host Admin Control Panel — `src/modules/settings/SchoolLanHostPanel.tsx`**
   - Mounted inside `SettingsView.tsx` (visible only to `principal` / `hod` on local Host PC) and quick-accessible via a **School Wi-Fi** status pill in `AppShell.tsx`.
   - **Controls:**
     - Primary Toggle: **Start / Stop School LAN Wi-Fi Server** (shows warning badge: *"Ensure your PC is connected to your trusted school Wi-Fi, not public Wi-Fi."*).
     - **Connection Card** (when running):
       - School Wi-Fi address (`<host-ip>:8421`) with 1-click Copy button.
       - Large, high-contrast **6-Digit School Join Code** (`482-915`) with **Regenerate Code** button.
       - Built-in SVG **QR Code** (generated locally in pure JS/SVG — zero external API calls) encoding the Host LAN URL so teachers can scan on tablets/laptops.
       - Idle timeout selector (`15 min`, `30 min`, `60 min`).
     - **Live Connected Teachers Table:**
       - Columns: Teacher Name & Role badge, Device (`MacBook Air · MCraft App` or `Chrome · Web`), Local IP, Last Active, Action (**Revoke** button).
       - Empty state: *"No teachers connected yet. Share the Wi-Fi address and Join Code above."*

2. **Teacher LAN Connect & Sign-In Flow — `src/modules/auth/LanConnectView.tsx`**
   - Accessible from:
     - `StartupSplash.tsx` / Vault Unlock screen via a clean secondary button: **"Connect to School Wi-Fi (Teacher)"** (teachers on their own laptops do NOT need to create a local vault or run the Admin Setup Wizard!).
     - Automatically shown as the landing screen when opened in `lan_browser_client` mode on `<host-ip>:8421`.
   - **Step 1 (Desktop Client only — skipped in Browser Client since Host is already known):**
     - Auto-runs `lan_discover_hosts()` and displays discovered School Host cards (`Kaveri Public School · 192.168.1.10:8421`) with a **"Refresh"** button.
     - Collapsible **"Enter IP Manually"** form (`Host IP`, `Port` default `8421`) in case school Wi-Fi blocks UDP broadcast (AP client isolation).
   - **Step 2 (Join Code Verification):**
     - 6-digit Join Code input -> calls `verify-code` -> loads the school's staff roster (public profile cards).
   - **Step 3 (Teacher Profile & PIN Sign-In):**
     - Teacher selects their name/role card and enters their 4–6 digit PIN.
     - On success, loads straight into the full MCraft `AppShell` with their exact **Teacher View** RBAC permissions (`principal` / `hod` / `class_teacher` / `subject_teacher` / `lab_assistant`).

3. **Persistent LAN Status Pill in `src/components/layout/AppShell.tsx`**
   - **On Host PC (when server is ON):** Subtle green dot pill `School Wi-Fi · 3 online` -> opens `SchoolLanHostPanel`.
   - **On Teacher LAN Client:** Subtle pill `Connected to <School Name> (192.168.1.10)` with a **Disconnect** button and live connection state (`Live` / `Reconnecting...`).
   - Hide Admin-only Settings tabs (`School LAN Host`, `Vault & Backup`, `DPDP`, `Staff & Rollover`) automatically when in LAN Client mode, while keeping `My Preferences` (including `Change My PIN`) available.

---

## 6. Phased Implementation Plan for Antigravity

Execute phases strictly in order, verifying compilation and tests at the end of each phase.

### Phase 1: SQLCipher Concurrency & Per-Request RBAC Refactor
- **Files:** `src-tauri/src/storage/repo.rs`, `src-tauri/src/state.rs`, `src-tauri/src/commands/security_cmd.rs`
- **Tasks:**
  1. Enable `PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000;` and set `r2d2` pool `max_size(16)`.
  2. Refactor RBAC permission checks to accept `Option<&ActiveUserSession>` via `require_permission_for_session` so LAN requests never touch `AppState.active_session`.
  3. Add `LanSessionRegistry`, `SchoolLanHostHandle`, and `LanClientConnection` structs to `AppState`.
- **Gate:** `cargo check --manifest-path src-tauri/Cargo.toml` passes with zero warnings.

### Phase 2: School LAN Host Engine, UDP Beacon & RPC Dispatcher
- **Files:**
  - `src-tauri/src/engines/school_lan_host.rs` (new)
  - `src-tauri/src/engines/school_lan_rpc.rs` (new)
  - `src-tauri/src/engines/mod.rs` (export new modules)
  - `src-tauri/src/commands/school_lan_cmd.rs` (new)
  - `src-tauri/src/lib.rs` (register commands & shutdown hook to stop LAN server cleanly on app exit)
- **Tasks:**
  1. Implement pure-Rust async HTTP/1.1 server on `0.0.0.0:8421` with RFC1918 peer-IP guard and DPDP security headers.
  2. Implement `/api/lan/health`, `/api/lan/verify-code`, `/api/lan/login` (with Argon2id + 5-attempt/5-min lockout), `/api/lan/logout`, `/api/lan/session`, `/api/lan/rpc`, `/api/lan/events` (SSE), `/api/lan/upload`, `/api/lan/download/:ticket`, and static SPA serving from `dist/`.
  3. Implement UDP `8425` discovery responder (`MCRAFT_LAN_DISCOVER_V1`).
  4. Implement `dispatch_lan_rpc` with explicit allowlist, RBAC enforcement, `audit_logs` actor tagging (`lan:<role>:<id>@<ip>`), and SSE broadcast on write mutations.
  5. Implement Desktop Client Tauri commands (`lan_discover_hosts`, `lan_client_probe_host`, `lan_client_verify_join_code`, `lan_client_login`, `lan_client_logout`, `lan_client_get_status`, `lan_client_invoke`, `lan_client_upload_file`, `lan_client_download_file`) using `reqwest`.
- **Gate:** `cargo test --manifest-path src-tauri/Cargo.toml` passes (including new unit/integration tests in Section 7).

### Phase 3: Frontend Transport Layer & File Transfer Bridge
- **Files:** `src/lib/tauriApi.ts`, `src/lib/lanFileTransfer.ts` (new), `src/lib/lanSyncEvents.ts` (new), `src/store/appStore.ts`
- **Tasks:**
  1. Add TypeScript types and IPC wrappers for all `school_lan_*` and `lan_client_*` commands.
  2. Upgrade `callIpc<T>` to route seamlessly across `local_tauri`, `lan_desktop_client`, and `lan_browser_client`.
  3. Add 401 session-expiry handling and SSE `invalidate` / `session_revoked` listener.
  4. Wire `lanFileTransfer.ts` for LAN-safe uploads and downloads (OCR, NCERT, Reports, `.ics`/`.csv`/`.pdf` exports).
- **Gate:** `npx tsc --noEmit` passes with zero errors.

### Phase 4: Host Control Panel & Teacher LAN Connect UI
- **Files:**
  - `src/modules/settings/SchoolLanHostPanel.tsx` (new)
  - `src/modules/auth/LanConnectView.tsx` (new)
  - `src/modules/settings/SettingsView.tsx` (mount `SchoolLanHostPanel` for Admin on local Host)
  - `src/components/layout/StartupSplash.tsx` / `src/App.tsx` (add "Connect to School Wi-Fi" entry point + auto-route `lan_browser_client` to `LanConnectView`)
  - `src/components/layout/AppShell.tsx` (add Host/Client School Wi-Fi status pill + hide Host-only settings tabs for LAN clients)
- **Tasks:**
  1. Build `SchoolLanHostPanel.tsx` with Start/Stop toggle, Host URL copy, 6-digit Join Code + Regenerate, local SVG QR code, idle timeout selector, and live Connected Teachers table with 1-click Revoke.
  2. Build `LanConnectView.tsx` with UDP auto-discovery cards, manual IP:Port fallback, Join Code entry, and Teacher Profile + PIN login.
  3. Verify `App.tsx` boots cleanly in browser mode (`!isTauriRuntime()`) without calling local-only Tauri APIs before LAN login.
- **Gate:** `npm run build` succeeds and `npx vitest run src/__tests__/unslop_design_invariants.test.ts` passes.

### Phase 5: Automated Tests & End-to-End Verification
- **Files:**
  - `src-tauri/src/engines/school_lan_host.rs` (`#[cfg(test)] mod tests`)
  - `src/__tests__/lan_transport.test.ts` (new)
- **Tasks:** Implement and run all automated tests listed in Section 7.

---

## 7. Verification & Test Matrix

### A. Rust Automated Tests (`cargo test --manifest-path src-tauri/Cargo.toml`)
1. `test_rfc1918_peer_ip_guard`: Accepts `192.168.1.50`, `10.0.0.5`, `172.16.0.9`, `127.0.0.1`; rejects `8.8.8.8`, `172.32.0.1`, `198.51.100.1`.
2. `test_lan_login_join_code_and_argon2_pin`: Succeeds with valid Join Code + PIN; rejects wrong Join Code; rejects wrong PIN; triggers `429` lockout after 5 consecutive failures.
3. `test_lan_session_isolation_from_local_host`: Concurrent LAN logins for Teacher A (`class_teacher`) and Teacher B (`subject_teacher`) do NOT mutate `AppState.active_session` on Host PC; each receives their own scoped session.
4. `test_lan_rpc_denylist_blocks_admin_commands`: Calling `reset_vault`, `lock_vault`, `dpdp_erase_student_data`, `admin_delete_staff_profile`, or `run_academic_year_rollover` over `/api/lan/rpc` returns `403 Forbidden`.
5. `test_lan_rpc_concurrent_attendance_writes`: 5 parallel teacher tasks saving attendance batches simultaneously succeed under SQLCipher WAL + `busy_timeout = 5000` with zero `SQLITE_BUSY` errors and accurate `audit_logs` actor attribution (`lan:<role>:<id>@<ip>`).
6. `test_lan_session_revocation`: Admin revoking a teacher's `session_id` immediately causes the next `/api/lan/rpc` call with that token to return `401 Unauthorized`.
7. `test_lan_upload_path_traversal_blocked`: Passing `../../etc/passwd` or arbitrary disk paths to file RPCs over LAN is rejected; only valid `lan-upload:<uuid>` handles are accepted.

### B. Frontend Automated Tests (`npx vitest run`)
1. `src/__tests__/lan_transport.test.ts`:
   - `callIpc` routes to Tauri `invoke` in `local_tauri`, to `invoke('lan_client_invoke', ...)` in `lan_desktop_client`, and to `fetch('/api/lan/rpc')` in `lan_browser_client`.
   - HTTP `401` triggers `disconnectLanClient` and clears in-memory session state.
   - `localStorage` contains zero student PII or session tokens after LAN login/usage.
2. `src/__tests__/unslop_design_invariants.test.ts`:
   - Zero `Sparkles` imports/usages and zero `indigo-*` / `purple-*` classes across all new and modified files.

### C. Manual Two-Device School Wi-Fi QA Checklist
1. **Host PC (Admin):** Launch MCraft -> Sign in as Principal -> Open Settings -> **School LAN Wi-Fi** -> Click **Start School LAN Server** -> Verify IP, Port `8421`, 6-digit Join Code, and QR code appear.
2. **Teacher Laptop A (Installed MCraft App):** Launch MCraft -> Click **Connect to School Wi-Fi** -> Confirm Host auto-appears via UDP discovery -> Enter Join Code -> Sign in as Subject Teacher -> Mark attendance & create a lesson note -> Verify changes appear immediately on Host PC.
3. **Teacher Tablet/Laptop B (Browser Only):** Open `<host-ip>:8421` in a browser -> Enter Join Code -> Sign in as Class Teacher -> Confirm zero-install full MCraft app loads, Teacher View restrictions are enforced (Admin settings hidden), and PDF/CSV report downloads work.
4. **Live Revocation:** On Host PC, verify both Teacher A and Teacher B appear in **Connected Teachers** -> Click **Revoke** on Teacher B -> Confirm Teacher B is immediately signed out within 2 seconds.
5. **Clean Shutdown:** Stop School LAN Server on Host PC -> Verify port `8421` closes and UDP `8425` stops responding.
