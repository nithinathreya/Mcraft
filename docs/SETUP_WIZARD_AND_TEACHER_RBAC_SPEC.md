# MCraft — First-Run Organization & Admin Setup Wizard + Role-Based Teacher View Specification

**Target Agent:** Google Antigravity (`agy`)  
**Repository Root:** `/Users/shashank/Desktop/Mcraft`  
**Stack:** Tauri v2 · Rust (2021) · SQLCipher (`rusqlite`) · React 18 · TypeScript · Zustand · Tailwind CSS  
**Design System:** Warm Archival Paper (`#F7F5F0`) & Deep Chalkboard Green (`#1B5E4B`) — strictly zero `Sparkles` icons and zero `indigo-`/`purple-` Tailwind classes (enforced by `src/__tests__/unslop_design_invariants.test.ts`).  
**Compliance:** DPDP Act 2023 (zero PII in `localStorage`, Argon2id PIN hashing, full audit logging) · MIT License Compatible.

---

## 1. Executive Summary & Architectural Goals

MCraft currently boots directly from a minimal SQLCipher passphrase prompt (`src/App.tsx`) into an unrestricted single-role workspace. While `user_profiles` (`V013`), Argon2id PIN hashing (`hash_local_pin` / `verify_local_pin`), and a basic `RbacAndRolloverPanel` exist, there is:
1. **No first-run onboarding flow** to configure the school/organization and create the primary Administrator (Principal) account.
2. **No active user session** tracked in Rust `AppState` or Zustand `useAppStore` (`audit_logs` currently hardcodes `"teacher"` and attendance hardcodes `"tch_001"`).
3. **No permission enforcement** — every user sees ISO 21001 EOMS governance, vault reset/backups, DPDP student erasure, academic year rollover, faculty management, and timetable publishing.

This specification defines two tightly integrated capabilities:
- **Part A — First-Run Setup Wizard (`SetupWizard`)**: Guides new installations through Vault Security → Organization/School Profile → Primary Admin Account (with mandatory PIN) → Optional Quick-Start Teachers/Demo Data, with safe backward-compatible migration for existing vaults.
- **Part B — Profile Sign-In, Role Switcher & Reduced-Access Teacher View**: Enforces a 3-tier role model (**Admin / Principal**, **HOD / Coordinator**, **Teacher View**) across **both** the React UI (sidebar, top bar, `⌘K` Command Palette, per-module tabs/actions, scoped Settings) **and** the Rust Tauri command layer (defense-in-depth `AppError::Forbidden`).

---

## 2. Role Hierarchy & Permission Matrix

Preserve all 5 existing `role` string values in `user_profiles` for 100% backward compatibility with `V013` and `demo_seeder.rs`:

| Role Key | Display Label | Access Tier | Intended User |
|---|---|---|---|
| `principal` | Principal / Admin | **Admin (Full)** | School Principal, Director, IT/System Admin |
| `hod` | HOD / Coordinator | **Coordinator** | Head of Department, Academic Coordinator |
| `class_teacher` | Class Teacher | **Teacher View** | Homeroom teacher assigned to specific class(es) |
| `subject_teacher` | Subject Teacher | **Teacher View** | Subject educator assigned to specific class(es) & subjects |
| `lab_assistant` | Lab Assistant | **Teacher View (Minimal)** | Lab support staff (attendance/notes/lab batches only) |

### 2.1 Module-Level Access Matrix

| Module (`ModuleId`) | `principal` (Admin) | `hod` (Coordinator) | `class_teacher` / `subject_teacher` (Teacher View) | `lab_assistant` |
|---|---|---|---|---|
| `dashboard` | Full school KPIs | Dept/assigned KPIs | **Scoped**: Assigned classes & today's teaching slots | **Scoped**: Today's lab slots |
| `courses` | Full (Classes, Teachers, Rollover, Purge) | Full except Rollover & Purge | **Scoped**: Assigned classes only; **No** New Class, **No** Teachers tab, **No** Rollover, **No** Purge Student | View Roster & Lab Batches only |
| `attendance` | Full (5 tabs + Admin KPI banner + Add Class) | Full except Policy & Delete | **Scoped**: Daily Roll Call, Summary, Student Report Card; **No** Admin KPI banner, **No** Add Class, **No** Faculty Register, **No** Policies & Roster, **No** Delete Record | Daily Roll Call (view/mark) |
| `timetable` | Full (Draft, Generate, Conflicts, Rooms, Proxy, Publish) | Draft, Proxy, Conflicts (No Delete/Rooms) | **Read-Only Published**: View own/class published schedule, Print, Export `.ics`; **No** Draft/Edit/Drag/Generate/Publish/Rooms/Proxy | **Read-Only Published** |
| `calendar` | Full (Config, Sync, Add/Delete Events) | View + Add School Events | **Read-Only**: Month/Agenda/Term view, filters, Export `.ics`; **No** Session/Region/Sat-Policy config, **No** Sync/Add/Delete | **Read-Only** |
| `study-plan` | Full | Full | **Full** (own/assigned classes) | Read-Only |
| `prepare-notes` | Full | Full | **Full** | **Full** |
| `mindmap` | Full | Full | **Full** | **Full** |
| `slideshow` | Full | Full | **Full** | **Full** |
| `ncert-hub` | Full | Full | **Full** | **Full** |
| `exam-prep` | Full | Full | **Full** | Read-Only |
| `news-feed` | Full | Full | **Full** | **Full** |
| `tests` | Full | Full | **Full** | Read-Only |
| `ocr-grading` | Full (incl. Bulk Release) | Full (incl. Bulk Release) | **Full** (`class_teacher` can release; `subject_teacher` grades & submits) | Hidden |
| `reports` | Full | Full | **Scoped** (Intervention logs for assigned students) | Hidden |
| `eoms` | **Full** (ISO 21001 Hub + Top-bar Audit button) | View Readiness & Operations | **HIDDEN** (removed from Sidebar, Top Bar, `⌘K`, and route-blocked) | **HIDDEN** |
| `settings` | **Full** (Org Profile, Vault, AI, Mirage, RBAC, Rollover, DPDP, Demo, Audit) | Preferences + Own PIN | **Scoped "My Preferences"**: Theme, Language, Change My PIN, Switch Profile, Lock Vault only | **Scoped "My Preferences"** |

---

## 3. Data Model & Database Migration (`V019`)

### 3.1 New Migration `V019_ORG_SETUP_AND_RBAC_SQL`
**File:** `src-tauri/src/storage/migrations.rs`  
Bump `LATEST_SCHEMA_VERSION` from `18` to `19` and add:

```sql
const V019_ORG_SETUP_AND_RBAC_SQL: &str = r#"
-- Generated columns/indexes on user_profiles are kept backward-compatible via JSON expressions.
CREATE INDEX IF NOT EXISTS idx_user_profiles_role_active
    ON user_profiles(role, is_active);
"#;
```

*(Note: `user_profiles` already uses the `id, schema_version, payload (JSON), role, is_active, created_at, updated_at` document model from `V013`, and `app_settings` already stores keyed JSON documents. All new fields use `#[serde(default)]` so existing rows deserialize cleanly without destructive table rewrites.)*

### 3.2 Organization Profile & Setup State (stored in `app_settings`)

Store two keys in `app_settings`:

1. **Key `"setup_state"`**:
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupState {
    pub completed: bool,
    pub schema_version: u32, // 1
    pub completed_at: Option<String>, // RFC 3339
    pub primary_admin_profile_id: Option<String>,
    /// When true, show the Profile Picker screen on every app launch after vault unlock.
    /// Defaults to true once >= 2 active profiles exist.
    #[serde(default)]
    pub require_profile_login_on_launch: bool,
}
```

2. **Key `"organization_profile"`** (and mirror core fields to existing `"school_profile"` key so legacy readers continue working):
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrganizationProfile {
    pub school_name: String,
    pub institution_type: String, // "school_k12" | "pu_junior_college" | "coaching_institute" | "college_dept"
    pub board_code: String,       // "CBSE" | "CISCE" | "KA_KSEAB" | "MH_MSBSHSE" | "TN_TNSB" | "UP_UPMSP" | "OTHER"
    pub region_code: String,      // Matches INDIAN_CALENDAR_REGIONS (e.g., "KA", "DL", "MH", "CENTRAL")
    pub academic_calendar: String,// "april_march" | "june_april"
    pub academic_year: String,    // e.g., "2026-2027"
    #[serde(default = "default_attendance_threshold")]
    pub attendance_threshold: u32, // default 75
    #[serde(default)]
    pub udise_code: Option<String>,
    #[serde(default)]
    pub affiliation_no: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub contact_email: Option<String>,
    #[serde(default)]
    pub contact_phone: Option<String>,
}
```

### 3.3 Extended `UserProfilePayload` (`user_profiles` table)
**File:** `src-tauri/src/commands/moodle_m3_cmd.rs` (or move struct to `src-tauri/src/domain/rbac.rs` and re-export)

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfilePayload {
    pub display_name: String,
    pub role: String, // "principal" | "hod" | "class_teacher" | "subject_teacher" | "lab_assistant"
    #[serde(default)]
    pub pin_hash: String, // NEVER serialize raw hash to frontend in safe DTOs (see UserProfilePublic)
    #[serde(default = "default_one")]
    pub is_active: i32,
    #[serde(default)]
    pub is_primary_admin: bool,
    #[serde(default)]
    pub designation: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub employee_code: Option<String>,
    /// Links this login profile to a row in `teachers` for timetable & attendance auto-scoping.
    #[serde(default)]
    pub linked_teacher_id: Option<String>,
    /// Empty vec = all classes (only for principal/hod); for teachers, restricts accessible classes.
    /// If empty for a teacher and `allow_all_classes_if_unassigned` is false, prompt admin to assign.
    #[serde(default)]
    pub assigned_class_ids: Vec<String>,
    #[serde(default)]
    pub assigned_subjects: Vec<String>,
    #[serde(default)]
    pub must_change_pin: bool,
    #[serde(default)]
    pub last_login_at: Option<String>,
}
```

**Security Rule:** Introduce a `UserProfilePublic` response DTO (omitting `pin_hash`, replacing it with `has_pin: bool`) for all IPC responses returning profiles to the frontend.

---

## 4. Backend Architecture (Rust)

### 4.1 New `AppError::Forbidden` Variant
**File:** `src-tauri/src/error.rs`
- Add `#[error("Access denied: {0}")] Forbidden(String),`
- Map to IPC error code `"FORBIDDEN"` in `Serialize for AppError`.

### 4.2 Active Session State in `AppState`
**File:** `src-tauri/src/state.rs`
Add to `AppState`:
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveUserSession {
    pub profile_id: String,
    pub display_name: String,
    pub role: String,
    pub is_primary_admin: bool,
    pub linked_teacher_id: Option<String>,
    pub assigned_class_ids: Vec<String>,
    pub assigned_subjects: Vec<String>,
    pub permissions: Vec<String>,
}
```
- Store `pub active_session: Arc<RwLock<Option<ActiveUserSession>>>` in `AppState`.
- Add helper methods on `AppState`:
  - `current_session(&self) -> Option<ActiveUserSession>`
  - `set_session(&self, session: Option<ActiveUserSession>)`
  - `current_actor_id(&self) -> String` (returns `format!("{}:{}", s.role, s.profile_id)` or `"system"` if pre-login)
  - Clear `active_session` automatically inside `lock_vault` and `reset_vault`.

### 4.3 Central RBAC Policy Engine
**New File:** `src-tauri/src/security/rbac.rs` (export in `src-tauri/src/security/mod.rs`)

Define:
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Permission {
    ManageOrganization,
    ManageUsers,
    ManageVault,
    DpdpManage,
    YearRollover,
    ManageClasses,
    ManageTeachers,
    PurgeStudent,
    ManageTimetable,
    ManageRooms,
    ManageAttendancePolicy,
    ManageFacultyAttendance,
    DeleteAttendanceRecord,
    ManageCalendarConfig,
    ManageCalendarEvents,
    ViewEoms,
    ManageEoms,
    ManageAiAndOcrRuntime,
    ManageDemoData,
    ViewAuditLogs,
    BulkReleaseGrades,
    ClassroomTeach,
}
```

Implement:
- `pub fn permissions_for_role(role: &str) -> Vec<Permission>`
- `pub fn permission_keys_for_role(role: &str) -> Vec<String>` (snake_case strings returned to frontend so UI and backend share a single source of truth)
- `pub fn require_permission(state: &AppState, perm: Permission) -> Result<ActiveUserSession, AppError>`:
  - Reads `state.active_session`.
  - If `None`, returns `Err(AppError::Forbidden("No active user profile. Please sign in.".into()))`.
  - If role lacks `perm`, logs an `"rbac_access_denied"` audit event and returns `Err(AppError::Forbidden(format!("Role '{}' is not permitted to perform this action.", session.role)))`.
- `pub fn require_class_access(state: &AppState, class_id: &str) -> Result<ActiveUserSession, AppError>`:
  - `principal` and `hod` always pass.
  - Teachers pass if `assigned_class_ids.is_empty()` (graceful fallback when admin hasn't scoped classes yet) OR `assigned_class_ids.contains(&class_id)`.

### 4.4 Privileged Command Guards (Wire into Existing Commands)

Add `require_permission(&state, Permission::...)` at the top of these existing commands:

| Command File | Commands to Guard | Required Permission |
|---|---|---|
| `security_cmd.rs` | `export_encrypted_backup`, `reset_vault` | `ManageVault` (allow `reset_vault` when vault is locked on lock screen) |
| `security_cmd.rs` | `get_audit_logs` | `ViewAuditLogs` |
| `crud_cmd.rs` | `seed_full_demo_dataset`, `clear_demo_dataset` | `ManageDemoData` |
| `crud_cmd.rs` | `set_app_setting` (when key is `"organization_profile"`, `"school_profile"`, `"setup_state"`, `"ai_settings"`) | `ManageOrganization` |
| `crud_cmd.rs` | `delete_record` (when table is `courses_classes`, `teachers`, `rooms`, `timetables`, `attendance_records`, `faculty_attendance`, `attendance_holidays`, `user_profiles`) | Matching domain permission (`ManageClasses`, `ManageTeachers`, `ManageRooms`, `ManageTimetable`, `DeleteAttendanceRecord`, `ManageUsers`) |
| `lms_cmd.rs` | `upsert_class` | `ManageClasses` |
| `lms_cmd.rs` | `upsert_teacher` | `ManageTeachers` |
| `lms_cmd.rs` | `upsert_room` | `ManageRooms` |
| `lms_cmd.rs` | `purge_student_data` | `PurgeStudent` |
| `lms_v2_cmd.rs` | `clone_class_template`, `update_ai_settings` | `YearRollover` / `ManageAiAndOcrRuntime` |
| `lms_v2_cmd.rs` | `bulk_release_grades` | `BulkReleaseGrades` |
| `attendance_cmd.rs` | `save_attendance_policy`, `bulk_import_class_roster_csv` | `ManageAttendancePolicy` |
| `attendance_cmd.rs` | `commit_faculty_attendance`, `get_faculty_attendance_*` | `ManageFacultyAttendance` |
| `attendance_cmd.rs` | `upsert_attendance_holiday`, `delete_attendance_holiday` | `ManageCalendarEvents` |
| `timetable_cmd.rs` & `timetable_studio_cmd.rs` | `generate_timetable`, `build_eight_period_schedule`, `swap_timetable_slots`, `save_timetable`, `generate_class_timetable_draft`, `publish_timetable`, `clone_published_to_draft`, `assign_proxy_slot`, `clear_proxy_slot`, `save_timetable_room`, `delete_timetable_room` | `ManageTimetable` / `ManageRooms` |
| `moodle_m1_cmd.rs` | `save_academic_calendar_config`, `sync_indian_holidays`, `upsert_school_calendar_event`, `delete_school_calendar_event` | `ManageCalendarConfig` / `ManageCalendarEvents` |
| `moodle_m3_cmd.rs` | `upsert_user_profile`, `run_academic_year_rollover` | `ManageUsers` / `YearRollover` |
| `moodle_m4_cmd.rs` | `create_school_backup`, `restore_school_backup`, `dpdp_export_student_data`, `dpdp_erase_student_data` | `ManageVault` / `DpdpManage` |
| `eoms_cmd.rs` | All `eoms_get_*` / `eoms_list_*` / `eoms_query_*` | `ViewEoms` |
| `eoms_cmd.rs` | All `eoms_upsert_*` / `eoms_save_*` / `eoms_export_audit_bundle` | `ManageEoms` |
| `mirage_ocr_cmd.rs` | `install_mirage_vision_model`, `clear_mirage_ocr_cache` | `ManageAiAndOcrRuntime` |

Also update `record_audit_event` calls in `security_cmd.rs`, `crud_cmd.rs`, and `moodle_m3_cmd.rs` to use `state.current_actor_id()` instead of hardcoded `"teacher"`.

### 4.5 New Setup & Session Tauri Commands
**New File:** `src-tauri/src/commands/onboarding_rbac_cmd.rs` (register in `commands/mod.rs` and `lib.rs`)

| Command | Signature & Behavior |
|---|---|
| `get_bootstrap_auth_state` | Returns `BootstrapAuthState { vault_initialized, vault_unlocked, setup_completed, needs_legacy_migration, organization_profile, active_session, available_profiles: Vec<UserProfilePublic>, require_profile_login_on_launch }`. Safe to call immediately after `auto_unlock_vault`. |
| `complete_initial_setup` | Atomically (1) validates `OrganizationProfile` + Admin Name + 4–6 digit Admin PIN, (2) saves `"organization_profile"`, `"school_profile"`, and `"academic_calendar_config"` in `app_settings`, (3) creates primary Admin `user_profiles` row (`role: "principal"`, `is_primary_admin: true`, Argon2id `pin_hash`), (4) optionally creates initial teacher profiles (+ linked `teachers` records), (5) saves `"setup_state"` (`completed: true`), (6) sets `AppState.active_session` to the new Admin, (7) records `"organization_setup_completed"` in `audit_logs`. Returns `BootstrapAuthState`. |
| `sign_in_profile` | Takes `(profile_id: String, pin: String)`. Verifies Argon2id PIN (if profile has a PIN), updates `last_login_at`, sets `AppState.active_session`, records `"profile_signed_in"` in `audit_logs`, returns `ActiveUserSession`. |
| `sign_out_profile` | Clears `AppState.active_session` (keeps SQLCipher vault unlocked so another teacher on the same computer can immediately sign in without re-entering the Master Vault Passphrase). Records `"profile_signed_out"`. |
| `get_active_session` | Returns `Option<ActiveUserSession>`. |
| `update_my_pin` | Authenticated user changes their own PIN (verifies `current_pin`, validates `new_pin` 4–6 digits, hashes via Argon2id, clears `must_change_pin`). |
| `admin_upsert_staff_profile` | Guarded by `ManageUsers`. Creates/updates a profile (`display_name`, `role`, `designation`, `email`, `employee_code`, `assigned_class_ids`, `assigned_subjects`, `is_active`, optional `raw_pin`, optional `create_linked_teacher: bool`). Prevents demoting or deactivating the last active `principal`. |
| `admin_delete_staff_profile` | Guarded by `ManageUsers`. Rejects deleting `is_primary_admin == true` or the currently signed-in admin. |
| `admin_reset_staff_pin` | Guarded by `ManageUsers`. Sets a temporary 4–6 digit PIN and sets `must_change_pin = true`. |
| `update_organization_profile` | Guarded by `ManageOrganization`. Updates `"organization_profile"` and mirrors `"school_profile"`. |

---

## 5. Frontend Architecture (React + TypeScript + Zustand)

### 5.1 Zustand Store Extensions (`src/store/appStore.ts`)
Add **in-memory only** session state (NEVER write PII, PINs, or roles to `localStorage` per DPDP Act 2023):
```ts
activeSession: ActiveUserSession | null;
setActiveSession: (session: ActiveUserSession | null) => void;
organizationProfile: OrganizationProfile | null;
setOrganizationProfile: (org: OrganizationProfile | null) => void;
setupCompleted: boolean;
setSetupCompleted: (done: boolean) => void;
```
Also create a dedicated hook/helper `src/lib/rbac.ts`:
```ts
export function hasPermission(session: ActiveUserSession | null, perm: PermissionKey): boolean;
export function isAdminRole(session: ActiveUserSession | null): boolean;      // role === "principal"
export function isCoordinatorRole(session: ActiveUserSession | null): boolean;// role === "principal" || role === "hod"
export function isTeacherView(session: ActiveUserSession | null): boolean;    // class_teacher | subject_teacher | lab_assistant
export function canAccessModule(session: ActiveUserSession | null, mod: ModuleId): boolean;
export function filterClassesForSession<T extends { id: string }>(
  classes: T[],
  session: ActiveUserSession | null
): T[];
```

### 5.2 Boot & Routing State Machine (`src/App.tsx`)

Update `App.tsx` to follow this deterministic 4-stage gate after `StartupSplash`:

```text
1. checkingVault === true
   └─► StartupSplash ("vault")

2. !vaultInitialized
   └─► <SetupWizard mode="fresh" />   (Step 1 creates Vault, Steps 2-4 configure Org & Admin)

3. vaultInitialized && !vaultUnlocked
   └─► Existing "MCraft Vault Locked" passphrase screen

4. vaultUnlocked && !setupCompleted
   └─► <SetupWizard mode="post_vault" />  (Skips Step 1; migrates existing installs cleanly)

5. vaultUnlocked && setupCompleted && !activeSession
   └─► <ProfileSignInScreen />  (Card grid of active staff profiles + PIN keypad/input + "Lock Vault")

6. vaultUnlocked && setupCompleted && activeSession
   └─► <AppShell>{renderModule()}</AppShell>
       - Route Guard: if !canAccessModule(activeSession, activeModule), redirect to "dashboard"
       - Force-PIN-Change Modal: if activeSession.must_change_pin === true, prompt user to set a new PIN
```

**Single-User Convenience Rule:** If `setupCompleted === true`, `require_profile_login_on_launch === false`, and there is only 1 active profile (the Principal), `get_bootstrap_auth_state` may auto-resume that profile if vault unlock succeeded via passphrase; if `>= 2` profiles exist (e.g., Admin + Teachers sharing a school PC), ALWAYS land on `<ProfileSignInScreen />` so a teacher cannot accidentally enter Admin mode!

### 5.3 First-Run Setup Wizard UI (`src/modules/onboarding/SetupWizard.tsx`)

Visual design rules:
- Centered two-column card (`max-w-3xl`) on `--bg-canvas` (`#F7F5F0` / `#121514` dark):
  - **Left Rail (220px, `--bg-sidebar`)**: MCraft emblem, vertical 4-step progress indicator (numbered circles in `--accent-primary`), and local-first privacy badge (`SQLCipher AES-256 • 100% Local`).
  - **Right Panel (`--bg-surface`, `rounded-[var(--radius-xl)]`)**: Active step form + Back / Continue footer.
- **Step 1 — Vault & Language** *(only shown when `!vaultInitialized`)*:
  - Language selector (`SUPPORTED_LANGUAGES`), Theme toggle (Daylight Paper / Chalkboard Slate).
  - Master Vault Passphrase (`min 8 chars`), Confirm Passphrase, live strength bar, checkbox `"Remember key in OS Keychain for 1-click unlock"`.
  - Secondary link: `"Quick Start (Auto-Setup with OS Keychain)"` — initializes vault and immediately advances to Step 2 (does NOT skip Org/Admin setup!).
- **Step 2 — Organization / School Details**:
  - School / Institution Name *(required)*
  - Institution Type (`K-12 School`, `PU / Junior College`, `Coaching Institute`, `College Department`)
  - Education Board (`CBSE`, `CISCE`, `Karnataka KSEAB`, `Maharashtra MSBSHSE`, `Tamil Nadu State Board`, `UPMSP`, `Other`)
  - State / UT Region (`INDIAN_CALENDAR_REGIONS` dropdown — pre-configures holiday sync)
  - Academic Session Cycle (`April – March` vs `June – April`) & Academic Year (`2026-2027`)
  - Collapsible `"Optional Official Details"`: UDISE+ Code, Board Affiliation No., City, Minimum Attendance % (default `75`).
- **Step 3 — Administrator (Principal) Account**:
  - Admin Full Name *(required)*, Designation (default `"Principal / Administrator"`), Email *(optional)*.
  - Admin PIN (`4–6 numeric digits`, masked input) + Confirm PIN *(required — clearly explain: "This PIN protects Admin settings, DPDP controls, and switching back from Teacher View")*.
- **Step 4 — Team & Workspace Readiness (Optional)**:
  - Inline mini-form to add 0–5 initial Teachers (`Full Name`, `Role: Class Teacher / Subject Teacher`, `Temporary PIN`) with a live list of queued teachers.
  - Toggle: `"Load sample Indian school dataset (Vidya Bharati Public School) to explore features"` (unchecked by default).
  - Toggle: `"Require profile PIN sign-in when app opens"` (auto-checked if >= 1 teacher was added).
  - Primary CTA: **"Complete Setup & Open Workspace"**.

### 5.4 Profile Sign-In Screen (`src/modules/onboarding/ProfileSignInScreen.tsx`)
- Header shows the configured **Organization Name** and Board badge (from `organizationProfile`).
- Grid of active profiles grouped/badged by tier (`Admin`, `HOD`, `Teacher`, `Lab`).
- Clicking a profile opens an inline 4–6 digit PIN entry (auto-focus, `Enter` to submit, friendly error state on wrong PIN).
- Footer button: **"Lock Encrypted Vault"** (returns to Master Passphrase screen).

### 5.5 Top Bar Profile Switcher & Sidebar Filtering (`src/components/layout/AppShell.tsx` & `CommandPalette.tsx`)
1. **Top Bar (`AppShell.tsx`)**:
   - Display Organization Name subtly beside `MCraft` (or tooltip when narrow).
   - **Hide the "Audit" button** when `!hasPermission(activeSession, "view_eoms")`.
   - Add an **Active Profile Chip** to the right controls (before Lock):
     - Shows initials circle + `display_name` + compact role pill (`Admin` in `--bg-active` / `--accent-primary`; `Teacher` in `--bg-hover` / `--text-secondary`).
     - Clicking opens a dropdown menu:
       - Signed-in user name, designation, and role
       - `"Switch Profile…"` → calls `tauriApi.signOutProfile()`, clears `activeSession`, shows `ProfileSignInScreen`
       - `"My Preferences"` → navigates to `settings`
       - `"Lock Vault"` → calls `tauriApi.lockVault()`
2. **Sidebar (`AppShell.tsx`)**:
   - Filter every `sections` item via `canAccessModule(activeSession, item.id)`.
   - For Teachers, `eoms` is completely omitted; Settings label displays `"My Preferences"`.
3. **Command Palette (`CommandPalette.tsx`)**:
   - Filter `navItems` and `quick` actions using `canAccessModule` and `hasPermission` (e.g., hide `"Generate Timetable (Rust Solver)"` for Teachers; add `"Switch User Profile"` quick action for everyone).

### 5.6 Per-Module Teacher View Adaptations

Update the following views to read `activeSession` from `useAppStore()` and apply the matrix from Section 2.1:

1. **`src/modules/dashboard/DashboardView.tsx`**:
   - Show `"Welcome, {display_name} • {orgName}"` and a subtle `"Teacher View"` pill when `isTeacherView(activeSession)`.
   - Filter the Class Picker dropdown with `filterClassesForSession(classes, activeSession)`.
   - Filter `todaySlots` to the teacher's `linked_teacher_id` / `display_name` (or assigned classes) when in Teacher View.
   - Hide `Students Enrolled` school-wide teacher/room counts if not Admin/HOD; show `"My Classes"` count instead.
   - Filter `quickLaunch` tiles via `canAccessModule`.
2. **`src/modules/courses/CoursesView.tsx`**:
   - Filter `classes` with `filterClassesForSession`.
   - Hide **"New Class"** button unless `hasPermission(session, "manage_classes")`.
   - Hide **"PII-Free Rollover"** button unless `hasPermission(session, "year_rollover")`.
   - Hide **"Teachers"** tab in the `People` menu unless `hasPermission(session, "manage_teachers")`.
   - Hide **Delete Student** (`Trash2` / `purgeStudentData`) button in Roster unless `hasPermission(session, "purge_student")`.
3. **`src/modules/attendance/AttendanceView.tsx`**:
   - Filter `classes` with `filterClassesForSession`.
   - Hide Principal/Admin KPI Banner (`overview`) unless `isCoordinatorRole(session)`.
   - Hide **"Add Class"** button unless `hasPermission(session, "manage_classes")`.
   - Hide `faculty` and `policy` tabs unless `hasPermission(session, "manage_faculty_attendance")` / `manage_attendance_policy`.
   - Pass `activeSession.linked_teacher_id ?? activeSession.profile_id` as `takenByTeacherId` (replacing hardcoded `"tch_001"`!).
   - Hide delete button on historical attendance records unless `hasPermission(session, "delete_attendance_record")`.
4. **`src/modules/timetable/TimetableView.tsx`**:
   - When `!hasPermission(session, "manage_timetable")` (Teacher View):
     - Force `scheduleStatus = "published"` and hide the Draft/Published toggle, Publish, Clone to Draft, New, Delete, and inline title editor.
     - Default `viewMode = "teacher"` pre-filtered to the teacher's own name (allow switching to `"class"` view for their assigned classes, still read-only).
     - Hide the Studio Sub-Tab Bar (`Generate`, `Conflicts`, `Rooms`, `Proxy`, `Reports`) and Bell Schedule Config card.
     - Disable pointer drag-and-drop and click-to-edit slot modal (render slots as clean read-only cards).
     - Keep **Print** and **`.ics` Export** enabled!
5. **`src/modules/calendar/AcademicCalendarView.tsx`**:
   - When `!hasPermission(session, "manage_calendar_config")`:
     - Show Session, Region, and Saturday Policy as read-only badges instead of editable dropdowns; hide **Sync Holidays**.
   - When `!hasPermission(session, "manage_calendar_events")`:
     - Hide **+ Event** buttons and delete icons on events.
   - Keep Month Grid, Agenda List, Term Overview, filter chips, search, and **`.ics` Export** enabled.
6. **`src/modules/settings/SettingsView.tsx` & `RbacAndRolloverPanel.tsx`**:
   - **Teacher View (`!isAdminRole(session)`)**: Render a clean **My Preferences & Security** layout containing ONLY:
     - Profile Summary Card (Name, Role, Designation, Assigned Classes & Subjects — read-only)
     - Appearance & Language Card (Theme toggle + 22 Indian Languages selector)
     - Change My PIN Card (Current PIN, New PIN, Confirm PIN → `update_my_pin`)
     - Session Actions (Switch Profile, Lock Vault)
   - **Admin View (`isAdminRole(session)`)**: Keep all existing Settings cards + upgrade:
     - **Organization Profile Card**: Edit all `OrganizationProfile` fields (`school_name`, `institution_type`, `board_code`, `region_code`, `academic_calendar`, `academic_year`, `udise_code`, `affiliation_no`, `city`, `attendance_threshold`) + toggle `"Require Profile Sign-In on Launch"`.
     - **Staff & Access Control (`RbacAndRolloverPanel.tsx`)**: Upgrade into full Staff Profile Manager:
       - Create/Edit staff profile with Role selector, PIN, optional `"Create linked Faculty record"`, and multi-select **Assigned Classes** & **Subjects** chips.
       - Per-profile actions: Edit Assigned Classes, Reset PIN (sets temporary PIN + `must_change_pin`), Toggle Active/Inactive, Delete (disabled on Primary Admin & self).

---

## 6. Browser Preview / Non-Tauri Fallback (`src/lib/tauriApi.ts`)

Because MCraft supports `npm run dev` in a regular browser (`!isTauriRuntime()`), add matching in-memory/mock handlers in `src/lib/tauriApi.ts` for all new IPC commands (`getBootstrapAuthState`, `completeInitialSetup`, `signInProfile`, `signOutProfile`, `getActiveSession`, `updateMyPin`, `adminUpsertStaffProfile`, `adminDeleteStaffProfile`, `adminResetStaffPin`, `updateOrganizationProfile`) so UI development and Vitest tests work cleanly without Tauri runtime errors.

---

## 7. Phased Implementation Plan for Antigravity

Execute in this exact order, running tests after each phase:

### Phase 1 — Rust Core RBAC, Migration & Session State
1. Add `AppError::Forbidden` in `src-tauri/src/error.rs`.
2. Add `ActiveUserSession` and `active_session: Arc<RwLock<Option<ActiveUserSession>>>` to `src-tauri/src/state.rs` (plus `current_session`, `set_session`, `current_actor_id`).
3. Create `src-tauri/src/security/rbac.rs` (`Permission`, `permissions_for_role`, `permission_keys_for_role`, `require_permission`, `require_class_access`) and export in `src-tauri/src/security/mod.rs`.
4. Add `V019_ORG_SETUP_AND_RBAC_SQL` in `src-tauri/src/storage/migrations.rs` and bump `LATEST_SCHEMA_VERSION` to `19`.
5. Extend `UserProfilePayload` with `#[serde(default)]` fields and add `UserProfilePublic`.

### Phase 2 — Rust Onboarding & RBAC Commands + Guard Wiring
1. Create `src-tauri/src/commands/onboarding_rbac_cmd.rs` implementing all 10 commands in Section 4.5.
2. Register module in `src-tauri/src/commands/mod.rs` and add all commands to `tauri::generate_handler![]` in `src-tauri/src/lib.rs`.
3. Wire `require_permission` guards into all privileged commands listed in Section 4.4 and clear `active_session` in `lock_vault` / `reset_vault`.
4. Update `record_audit_event` callers to use `state.current_actor_id()`.
5. Run `cargo test --offline --manifest-path src-tauri/Cargo.toml --lib`.

### Phase 3 — Frontend Types, IPC Bindings, Store & RBAC Helpers
1. Add TypeScript interfaces (`OrganizationProfile`, `SetupState`, `UserProfilePublic`, `ActiveUserSession`, `BootstrapAuthState`, `PermissionKey`) to `src/lib/types.ts`.
2. Add IPC methods + browser-preview fallbacks in `src/lib/tauriApi.ts`.
3. Extend `src/store/appStore.ts` with `activeSession`, `organizationProfile`, `setupCompleted`.
4. Create `src/lib/rbac.ts` with `hasPermission`, `isAdminRole`, `isCoordinatorRole`, `isTeacherView`, `canAccessModule`, `filterClassesForSession`.

### Phase 4 — Setup Wizard, Profile Sign-In & App Boot Integration
1. Build `src/modules/onboarding/SetupWizard.tsx` (4-step flow supporting both `fresh` and `post_vault` legacy migration modes).
2. Build `src/modules/onboarding/ProfileSignInScreen.tsx` and `src/modules/onboarding/ForcePinChangeModal.tsx`.
3. Update `src/App.tsx` with the 6-state boot machine and route guard.
4. Update `src/components/layout/AppShell.tsx` (Active Profile Chip, Switch Profile menu, hide Audit button & EOMS nav for teachers, rename Settings → My Preferences for teachers).
5. Update `src/components/layout/CommandPalette.tsx` (role-filtered items + Switch Profile action).

### Phase 5 — Per-Module Teacher View Enforcement & Admin Staff Manager
1. Apply Teacher View scoping to `DashboardView.tsx`, `CoursesView.tsx`, `AttendanceView.tsx`, `TimetableView.tsx`, `AcademicCalendarView.tsx`.
2. Split `SettingsView.tsx` into Admin full settings vs. Teacher "My Preferences & Security" view.
3. Upgrade `RbacAndRolloverPanel.tsx` with full Staff Profile CRUD, Assigned Classes/Subjects editor, and Reset PIN flow.

### Phase 6 — Automated Tests & Verification
1. **Rust Unit Tests** (`src-tauri/src/security/rbac.rs` & `onboarding_rbac_cmd.rs`):
   - `principal` has all permissions; `subject_teacher` / `class_teacher` / `lab_assistant` are denied `ManageVault`, `DpdpManage`, `YearRollover`, `ManageUsers`, `ManageEoms`, `ManageTimetable`, `ManageOrganization`, `PurgeStudent`.
   - `complete_initial_setup` creates `organization_profile`, `setup_state`, primary admin with Argon2id PIN hash, and refuses duplicate primary admin deletion.
   - `sign_in_profile` rejects invalid PIN, succeeds with valid PIN, updates `active_session`, and `sign_out_profile` clears session.
   - Guarded command returns `AppError::Forbidden` when called under a `subject_teacher` session.
2. **Frontend Vitest Tests** (`src/__tests__/rbac_and_setup.test.ts`):
   - Verify `canAccessModule`, `hasPermission`, `isTeacherView`, and `filterClassesForSession` for all 5 roles.
   - Verify `unslop_design_invariants.test.ts` still passes (0 `Sparkles`, 0 `indigo-`/`purple-`).
3. **Full Verification Suite**:
   ```bash
   npm run typecheck
   npm run test
   npm run build
   cargo test --offline --manifest-path src-tauri/Cargo.toml --lib
   ```

---

## 8. Key Edge Cases & Guardrails

- **Existing Installs (Upgrade Safety)**: If a user already has an initialized `mcraft.db` from before this feature (no `"setup_state"` row in `app_settings`), `get_bootstrap_auth_state` detects existing data (`courses_classes` or `user_profiles` non-empty) and sets `needs_legacy_migration = true`. `SetupWizard` launches in `post_vault` mode, pre-fills `"school_profile"` if present, lets them confirm their Organization + set their Primary Admin PIN, and preserves 100% of existing data.
- **Prevent Admin Lockout**: Backend MUST reject deleting, deactivating, or demoting the last active `principal` profile (`AppError::Validation`).
- **No PIN Hash Leakage**: Never return `pin_hash` to the frontend; always map `UserProfilePayload` → `UserProfilePublic { ..., has_pin: !payload.pin_hash.is_empty() }`.
- **Zero PII in `localStorage`**: `activeSession` and `organizationProfile` live only in Rust `AppState` and in-memory Zustand state — never persisted to `localStorage`.
- **Audit Trail Attribution**: Every sensitive action (vault unlock/backup, DPDP export/erasure, grade release, attendance commit, profile switch, RBAC denial) records `state.current_actor_id()` in `audit_logs`.
