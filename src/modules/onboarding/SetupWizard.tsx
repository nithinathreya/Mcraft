import React, { useMemo, useState } from "react";
import {
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Lock,
  Moon,
  Plus,
  ShieldCheck,
  Sun,
  Trash2,
  UserPlus,
  Building2,
  Users,
  Wifi,
  GraduationCap,
} from "lucide-react";
import { useAppStore } from "@/store/appStore";
import { SUPPORTED_LANGUAGES } from "@/i18n/languages";
import { CompanionEnginesCard } from "@/components/common/CompanionEnginesCard";
import { CloudflareSetupCard } from "@/components/common/CloudflareSetupCard";
import { INDIAN_CALENDAR_REGIONS } from "@/modules/calendar/indianRegions";
import { formatIpcError, tauriApi } from "@/lib/tauriApi";
import type {
  BootstrapAuthState,
  InitialTeacherInput,
  OrganizationProfile,
  RoleKey,
} from "@/lib/types";

const INSTITUTION_TYPES = [
  { value: "school_k12", label: "K-12 School" },
  { value: "pu_junior_college", label: "PU / Junior College" },
  { value: "coaching_institute", label: "Coaching Institute" },
  { value: "college_dept", label: "College Department" },
];

const BOARDS = [
  { value: "CBSE", label: "CBSE" },
  { value: "CISCE", label: "CISCE (ICSE / ISC)" },
  { value: "KA_KSEAB", label: "Karnataka KSEAB" },
  { value: "MH_MSBSHSE", label: "Maharashtra MSBSHSE" },
  { value: "TN_TNSB", label: "Tamil Nadu State Board" },
  { value: "UP_UPMSP", label: "UP Board (UPMSP)" },
  { value: "OTHER", label: "Other / Autonomous" },
];

const CALENDAR_CYCLES = [
  { value: "april_march", label: "April – March (CBSE / North India)" },
  { value: "june_april", label: "June – April (South / West India)" },
];

const TEACHER_ROLES: { value: RoleKey; label: string }[] = [
  { value: "class_teacher", label: "Class Teacher" },
  { value: "subject_teacher", label: "Subject Teacher" },
  { value: "hod", label: "HOD / Coordinator" },
  { value: "lab_assistant", label: "Lab Assistant" },
];

interface CustomDropdownProps {
  label: string;
  value: string;
  options: { value: string; label: string }[];
  onChange: (value: string) => void;
}

const CustomDropdown: React.FC<CustomDropdownProps> = ({ label, value, options, onChange }) => {
  const [open, setOpen] = useState(false);
  const current = options.find((o) => o.value === value)?.label ?? value;
  return (
    <div className="relative">
      <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">{label}</label>
      <button
        type="button"
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        className="flex h-9 w-full items-center justify-between gap-2 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 text-xs font-medium text-[var(--text-primary)] hover:border-[var(--border-strong)] focus:border-[var(--border-focus)] focus:outline-none"
      >
        <span className="truncate">{current}</span>
        <ChevronDown
          className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
            open ? "rotate-180" : ""
          }`}
        />
      </button>
      {open && (
        <>
          <div className="fixed inset-0 z-30" onClick={() => setOpen(false)} />
          <div
            role="listbox"
            className="absolute z-40 mt-1 max-h-56 w-full overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-[var(--shadow-md)]"
          >
            {options.map((opt) => {
              const selected = opt.value === value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  role="option"
                  aria-selected={selected}
                  onClick={() => {
                    onChange(opt.value);
                    setOpen(false);
                  }}
                  className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-left text-xs ${
                    selected
                      ? "bg-[var(--bg-active)] font-semibold text-[var(--accent-primary)]"
                      : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                  }`}
                >
                  <span className="truncate">{opt.label}</span>
                  {selected && <Check className="h-3.5 w-3.5 shrink-0" />}
                </button>
              );
            })}
          </div>
        </>
      )}
    </div>
  );
};

function computePassStrength(pass: string): { score: number; label: string; color: string } {
  if (!pass) return { score: 0, label: "", color: "transparent" };
  let score = 0;
  if (pass.length >= 8) score += 1;
  if (pass.length >= 12) score += 1;
  if (/[A-Z]/.test(pass) && /[a-z]/.test(pass)) score += 1;
  if (/[0-9]/.test(pass) || /[^A-Za-z0-9]/.test(pass)) score += 1;
  if (score <= 1) return { score: 25, label: "Weak", color: "var(--status-danger)" };
  if (score === 2) return { score: 55, label: "Fair", color: "var(--status-warning)" };
  if (score === 3) return { score: 80, label: "Strong", color: "var(--accent-primary)" };
  return { score: 100, label: "Excellent", color: "var(--status-success)" };
}

interface SetupWizardProps {
  mode: "fresh" | "post_vault";
  initialOrg?: OrganizationProfile | null;
  needsLegacyMigration?: boolean;
  onVaultInitialized?: () => void;
  onOpenLanConnect?: () => void;
  onCompleted: (auth: BootstrapAuthState) => void;
}

export const SetupWizard: React.FC<SetupWizardProps> = ({
  mode,
  initialOrg,
  needsLegacyMigration,
  onVaultInitialized,
  onOpenLanConnect,
  onCompleted,
}) => {
  const { theme, toggleTheme, language, setLanguage } = useAppStore();
  const isFresh = mode === "fresh";
  const [setupRole, setSetupRole] = useState<"school" | "teacher">("school");
  const isTeacherOnly = setupRole === "teacher";
  const [step, setStep] = useState<number>(isFresh ? 1 : 2);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Step 1: Vault
  const [passphrase, setPassphrase] = useState("");
  const [confirmPassphrase, setConfirmPassphrase] = useState("");
  const [useKeychain, setUseKeychain] = useState(true);

  // Step 2: Organization
  const [schoolName, setSchoolName] = useState(initialOrg?.school_name ?? "");
  const [institutionType, setInstitutionType] = useState(
    initialOrg?.institution_type ?? "school_k12"
  );
  const [boardCode, setBoardCode] = useState(initialOrg?.board_code ?? "CBSE");
  const [regionCode, setRegionCode] = useState(initialOrg?.region_code ?? "CENTRAL");
  const [academicCalendar, setAcademicCalendar] = useState(
    initialOrg?.academic_calendar ?? "april_march"
  );
  const [academicYear, setAcademicYear] = useState(initialOrg?.academic_year ?? "2026-2027");
  const [showOptional, setShowOptional] = useState(false);
  const [udiseCode, setUdiseCode] = useState(initialOrg?.udise_code ?? "");
  const [affiliationNo, setAffiliationNo] = useState(initialOrg?.affiliation_no ?? "");
  const [city, setCity] = useState(initialOrg?.city ?? "");
  const [attendanceThreshold, setAttendanceThreshold] = useState<number>(
    initialOrg?.attendance_threshold ?? 75
  );

  // Step 3: Admin account
  const [adminName, setAdminName] = useState("");
  const [adminDesignation, setAdminDesignation] = useState("Principal / Administrator");
  const [adminEmail, setAdminEmail] = useState("");
  const [adminPin, setAdminPin] = useState("");
  const [confirmAdminPin, setConfirmAdminPin] = useState("");

  // Step 4: Optional teachers & launch prefs
  const [teachers, setTeachers] = useState<InitialTeacherInput[]>([]);
  const [newTeacherName, setNewTeacherName] = useState("");
  const [newTeacherRole, setNewTeacherRole] = useState<RoleKey>("subject_teacher");
  const [newTeacherPin, setNewTeacherPin] = useState("");
  const [newTeacherSubjects, setNewTeacherSubjects] = useState("");
  const [loadDemo, setLoadDemo] = useState(false);
  const [requireLoginOnLaunch, setRequireLoginOnLaunch] = useState(false);

  const stepsMeta = useMemo(
    () =>
      isTeacherOnly
        ? [
            { id: 1, title: "Vault & Language", subtitle: "Encryption & locale", icon: Lock },
            { id: 2, title: "Teacher & Connect", subtitle: "Profile & sync", icon: GraduationCap },
          ]
        : [
            { id: 1, title: "Vault & Language", subtitle: "Encryption & locale", icon: Lock },
            { id: 2, title: "Organization", subtitle: "School & board", icon: Building2 },
            { id: 3, title: "Admin Account", subtitle: "Principal PIN", icon: ShieldCheck },
            { id: 4, title: "Team & Finish", subtitle: "Optional staff", icon: Users },
          ],
    [isTeacherOnly]
  );
  const totalSteps = stepsMeta.length;

  const strength = computePassStrength(passphrase);

  const handleStep1Next = async () => {
    setError(null);
    if (passphrase.length < 8) {
      setError("Master passphrase must be at least 8 characters.");
      return;
    }
    if (passphrase !== confirmPassphrase) {
      setError("Master passphrases do not match.");
      return;
    }
    setBusy(true);
    try {
      const res = await tauriApi.initVault(passphrase, useKeychain);
      if (res.unlocked) {
        onVaultInitialized?.();
        setStep(2);
      }
    } catch (err) {
      setError(formatIpcError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleQuickStartVault = async () => {
    setError(null);
    setBusy(true);
    try {
      const res = await tauriApi.initVault("mcraft-local-vault", true);
      if (res.unlocked) {
        onVaultInitialized?.();
        setStep(2);
      }
    } catch (err) {
      setError(formatIpcError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleStep2Next = () => {
    setError(null);
    if (!schoolName.trim()) {
      setError("Please enter your School or Institution Name.");
      return;
    }
    setStep(3);
  };

  const handleStep3Next = () => {
    setError(null);
    if (!adminName.trim()) {
      setError("Please enter the Administrator's full name.");
      return;
    }
    if (!/^\d{4,6}$/.test(adminPin)) {
      setError("Admin PIN must be 4 to 6 numeric digits.");
      return;
    }
    if (adminPin !== confirmAdminPin) {
      setError("Admin PIN confirmation does not match.");
      return;
    }
    setStep(4);
  };

  const handleAddTeacher = () => {
    setError(null);
    if (!newTeacherName.trim()) {
      setError("Enter a teacher name before adding.");
      return;
    }
    if (!/^\d{4,6}$/.test(newTeacherPin)) {
      setError("Teacher temporary PIN must be 4 to 6 numeric digits.");
      return;
    }
    const subjects = newTeacherSubjects
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    setTeachers((prev) => [
      ...prev,
      {
        display_name: newTeacherName.trim(),
        role: newTeacherRole,
        raw_pin: newTeacherPin,
        subjects,
      },
    ]);
    setNewTeacherName("");
    setNewTeacherPin("");
    setNewTeacherSubjects("");
    setRequireLoginOnLaunch(true);
  };

  const handleFinish = async () => {
    setError(null);
    if (isTeacherOnly) {
      if (!adminName.trim()) {
        setError("Please enter your name.");
        return;
      }
      if (!/^\d{4,6}$/.test(adminPin)) {
        setError("Quick unlock PIN must be 4 to 6 numeric digits.");
        return;
      }
      if (adminPin !== confirmAdminPin) {
        setError("PIN confirmation does not match.");
        return;
      }
    }
    setBusy(true);
    try {
      const org: OrganizationProfile = {
        school_name: schoolName.trim() || (isTeacherOnly ? "My Classroom" : "My School"),
        institution_type: institutionType,
        board_code: boardCode,
        region_code: regionCode,
        academic_calendar: academicCalendar,
        academic_year: academicYear.trim() || "2026-2027",
        attendance_threshold: Math.min(100, Math.max(50, Number(attendanceThreshold) || 75)),
        udise_code: udiseCode.trim() || null,
        affiliation_no: affiliationNo.trim() || null,
        city: city.trim() || null,
      };
      const auth = await tauriApi.completeInitialSetup({
        organization: org,
        admin_name: adminName.trim(),
        admin_designation: isTeacherOnly
          ? "Teacher"
          : adminDesignation.trim() || "Principal / Administrator",
        admin_email: adminEmail.trim() || null,
        admin_pin: adminPin,
        initial_teachers: isTeacherOnly ? [] : teachers,
        load_demo_dataset: isTeacherOnly ? false : loadDemo,
        require_profile_login_on_launch: isTeacherOnly
          ? false
          : requireLoginOnLaunch || teachers.length > 0 || loadDemo,
      });
      onCompleted(auth);
    } catch (err) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: unknown }).message)
          : String(err);
      setError(msg || "Setup could not be completed.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      data-tauri-drag-region
      className="flex min-h-[100dvh] w-full items-center justify-center bg-[var(--bg-canvas)] p-3 text-[var(--text-primary)] sm:p-6"
    >
      <div className="flex w-full max-w-3xl flex-col overflow-hidden rounded-[var(--radius-xl)] border border-[var(--border-default)] bg-[var(--bg-surface)] shadow-[var(--shadow-float)] md:flex-row">
        {/* Compact Horizontal Stepper Header on phones/small tablets */}
        <div className="border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] px-4 py-3 md:hidden">
          <div className="flex items-center justify-between gap-2">
            <div className="text-xs font-semibold text-[var(--text-primary)]">
              Step {step} of {totalSteps} · {stepsMeta.find((s) => s.id === step)?.title}
            </div>
            <span className="inline-flex items-center gap-1 rounded-full bg-[var(--bg-active)] px-2 py-0.5 text-[10px] font-semibold text-[var(--accent-primary)]">
              <ShieldCheck className="h-3 w-3" /> DPDP Local
            </span>
          </div>
          <div
            className={`mt-2 grid gap-1.5 ${isTeacherOnly ? "grid-cols-2" : "grid-cols-4"}`}
            aria-hidden="true"
          >
            {stepsMeta.map((s) => (
              <div
                key={s.id}
                className={`h-1.5 rounded-full ${
                  step >= s.id || (!isFresh && s.id === 1)
                    ? "bg-[var(--accent-primary)]"
                    : "bg-[var(--border-default)]"
                }`}
              />
            ))}
          </div>
        </div>
        {/* Left Progress Rail (Desktop/Tablet >= md) */}
        <aside className="hidden w-[220px] shrink-0 flex-col justify-between border-r border-[var(--border-subtle)] bg-[var(--bg-sidebar)] p-5 md:flex">
          <div>
            <div className="flex items-center gap-2.5">
              <svg
                className="h-8 w-8 shrink-0"
                xmlns="http://www.w3.org/2000/svg"
                viewBox="0 0 1024 1024"
                aria-hidden="true"
              >
                <path
                  d="M128 242 C128 214 150 194 178 202 L512 316 L512 802 L182 692 C148 680 128 652 128 618 Z"
                  fill="#164E3E"
                />
                <path
                  d="M896 242 C896 214 874 194 846 202 L512 316 L512 802 L842 692 C876 680 896 652 896 618 Z"
                  fill="#1B5E4A"
                />
                <path d="M188 266 L486 368 L486 734 L188 634 Z" fill="#F4EFE4" />
                <path d="M836 266 L538 368 L538 734 L836 634 Z" fill="#ECE5D6" />
                <path
                  d="M196 240 L292 240 L512 496 L732 240 L828 240 L828 730 C828 758 806 780 778 780 L726 780 C708 780 694 766 694 748 L694 454 L538 636 C524 652 500 652 486 636 L330 454 L330 748 C330 766 316 780 298 780 L246 780 C218 780 196 758 196 730 Z"
                  fill="#1B5E4A"
                />
                <polygon points="512,676 558,766 512,842 466,766" fill="#C8A24A" />
              </svg>
              <div>
                <div className="text-sm font-bold tracking-tight">MCraft</div>
                <div className="text-[10px] text-[var(--text-muted)]">First-Run Setup</div>
              </div>
            </div>

            <div className="mt-7 space-y-3">
              {stepsMeta.map((s) => {
                const disabled = !isFresh && s.id === 1;
                const active = step === s.id;
                const done = step > s.id || disabled;
                return (
                  <div
                    key={s.id}
                    className={`flex items-start gap-2.5 ${
                      disabled ? "opacity-55" : ""
                    }`}
                  >
                    <div
                      className={`mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-[11px] font-semibold ${
                        done
                          ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                          : active
                          ? "border-2 border-[var(--accent-primary)] bg-[var(--bg-active)] text-[var(--accent-primary)]"
                          : "border border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-muted)]"
                      }`}
                    >
                      {done && !active ? <Check className="h-3.5 w-3.5" /> : s.id}
                    </div>
                    <div className="min-w-0">
                      <div
                        className={`text-xs font-semibold ${
                          active ? "text-[var(--text-primary)]" : "text-[var(--text-secondary)]"
                        }`}
                      >
                        {s.title}
                      </div>
                      <div className="text-[10px] text-[var(--text-muted)]">{s.subtitle}</div>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2.5 text-[10px] text-[var(--text-secondary)]">
            <div className="flex items-center gap-1.5 font-semibold text-[var(--accent-primary)]">
              <ShieldCheck className="h-3.5 w-3.5" />
              DPDP Act 2023 Ready
            </div>
            <p className="mt-1 text-[var(--text-muted)]">
              SQLCipher AES-256 • Argon2id PINs • 100% Local
            </p>
          </div>
        </aside>

        {/* Right Form Panel */}
        <section className="flex min-w-0 flex-1 flex-col justify-between p-6">
          <div>
            {needsLegacyMigration && step === 2 && (
              <div className="mb-4 rounded-[var(--radius-md)] border border-[var(--accent-primary)]/30 bg-[var(--bg-active)] px-3 py-2 text-xs text-[var(--text-primary)]">
                Existing school data detected. Confirm your organization details and create a Primary Admin PIN to enable role-based access without losing any records.
              </div>
            )}

            {error && (
              <div className="mb-4 rounded-[var(--radius-md)] bg-[var(--status-danger-bg)] px-3 py-2 text-xs text-[var(--status-danger)]">
                {error}
              </div>
            )}

            {((isFresh && step === 1) || (!isFresh && step === 2)) && (
              <div className="mb-4 grid grid-cols-1 gap-2 sm:grid-cols-2">
                <button
                  type="button"
                  onClick={() => {
                    setSetupRole("school");
                    setError(null);
                  }}
                  className={`flex items-start gap-2.5 rounded-[var(--radius-md)] border p-2.5 text-left transition-colors ${
                    !isTeacherOnly
                      ? "border-[var(--accent-primary)] bg-[var(--bg-active)]"
                      : "border-[var(--border-default)] bg-[var(--bg-canvas)] hover:bg-[var(--bg-hover)]"
                  }`}
                >
                  <Building2 className="mt-0.5 h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
                  <div className="min-w-0">
                    <div className="text-xs font-semibold text-[var(--text-primary)]">
                      School / Admin Setup
                    </div>
                    <div className="text-[10px] text-[var(--text-secondary)]">
                      Full school profile, multi-staff roles &amp; deploy Edge
                    </div>
                  </div>
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setSetupRole("teacher");
                    setError(null);
                  }}
                  className={`flex items-start gap-2.5 rounded-[var(--radius-md)] border p-2.5 text-left transition-colors ${
                    isTeacherOnly
                      ? "border-[var(--accent-primary)] bg-[var(--bg-active)]"
                      : "border-[var(--border-default)] bg-[var(--bg-canvas)] hover:bg-[var(--bg-hover)]"
                  }`}
                >
                  <GraduationCap className="mt-0.5 h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
                  <div className="min-w-0">
                    <div className="text-xs font-semibold text-[var(--text-primary)]">
                      Teacher-Only Setup
                    </div>
                    <div className="text-[10px] text-[var(--text-secondary)]">
                      Quick solo workspace · join school Cloudflare or Wi-Fi
                    </div>
                  </div>
                </button>
              </div>
            )}

            {step === 1 && (
              <div className="space-y-4">
                <div>
                  <h2 className="text-lg font-semibold tracking-tight">
                    Secure Your Encrypted Vault
                  </h2>
                  <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
                    Choose your language, theme, and master passphrase to protect local school records.
                  </p>
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <CustomDropdown
                    label="Interface Language"
                    value={language}
                    options={SUPPORTED_LANGUAGES.map((l) => ({
                      value: l.code,
                      label: `${l.nativeName} (${l.code.toUpperCase()})`,
                    }))}
                    onChange={setLanguage}
                  />
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      Theme
                    </label>
                    <button
                      type="button"
                      onClick={toggleTheme}
                      className="flex h-9 w-full items-center justify-center gap-2 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)]"
                    >
                      {theme === "light" ? (
                        <>
                          <Sun className="h-3.5 w-3.5 text-[var(--accent-warm)]" /> Daylight Paper
                        </>
                      ) : (
                        <>
                          <Moon className="h-3.5 w-3.5 text-[var(--accent-primary)]" /> Chalkboard Slate
                        </>
                      )}
                    </button>
                  </div>
                </div>

                <div className="space-y-2.5">
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      Master Vault Passphrase (min 8 chars)
                    </label>
                    <input
                      type="password"
                      value={passphrase}
                      onChange={(e) => setPassphrase(e.target.value)}
                      placeholder="Create a strong master passphrase"
                      className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs focus:border-[var(--border-focus)] focus:outline-none"
                    />
                    {strength.score > 0 && (
                      <div className="mt-1.5 flex items-center gap-2">
                        <div className="h-1 flex-1 overflow-hidden rounded-full bg-[var(--border-subtle)]">
                          <div
                            className="h-full transition-all"
                            style={{ width: `${strength.score}%`, backgroundColor: strength.color }}
                          />
                        </div>
                        <span className="text-[10px] font-medium" style={{ color: strength.color }}>
                          {strength.label}
                        </span>
                      </div>
                    )}
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      Confirm Passphrase
                    </label>
                    <input
                      type="password"
                      value={confirmPassphrase}
                      onChange={(e) => setConfirmPassphrase(e.target.value)}
                      placeholder="Re-enter passphrase"
                      className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs focus:border-[var(--border-focus)] focus:outline-none"
                    />
                  </div>
                  <label className="flex items-center gap-2 pt-1 text-xs text-[var(--text-secondary)]">
                    <input
                      type="checkbox"
                      checked={useKeychain}
                      onChange={(e) => setUseKeychain(e.target.checked)}
                    />
                    Remember key in OS Keychain for 1-click unlock
                  </label>
                </div>

                <div className="border-t border-[var(--border-subtle)] pt-3">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={handleQuickStartVault}
                    className="text-xs font-medium text-[var(--accent-primary)] hover:underline disabled:opacity-50"
                  >
                    Quick Start (Auto-Setup Vault with OS Keychain) →
                  </button>
                </div>
              </div>
            )}

            {step === 2 && isTeacherOnly && (
              <div className="space-y-3.5">
                <div>
                  <h2 className="text-lg font-semibold tracking-tight">
                    Teacher-Only Setup
                  </h2>
                  <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
                    Set up your personal offline teaching workspace and optionally connect to your school&apos;s Cloudflare Edge or Wi-Fi host.
                  </p>
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      Your Name *
                    </label>
                    <input
                      autoFocus
                      value={adminName}
                      onChange={(e) => setAdminName(e.target.value)}
                      placeholder="e.g., Anita Sharma"
                      className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs focus:border-[var(--border-focus)] focus:outline-none"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      School / Classroom (Optional)
                    </label>
                    <input
                      value={schoolName}
                      onChange={(e) => setSchoolName(e.target.value)}
                      placeholder="e.g., Class 10 Science"
                      className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs focus:border-[var(--border-focus)] focus:outline-none"
                    />
                  </div>
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <CustomDropdown
                    label="Education Board"
                    value={boardCode}
                    options={BOARDS}
                    onChange={setBoardCode}
                  />
                  <CustomDropdown
                    label="State / UT Region"
                    value={regionCode}
                    options={INDIAN_CALENDAR_REGIONS.map((r) => ({
                      value: r.code,
                      label: r.label,
                    }))}
                    onChange={setRegionCode}
                  />
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      Quick PIN (4–6 digits) *
                    </label>
                    <input
                      type="password"
                      inputMode="numeric"
                      maxLength={6}
                      value={adminPin}
                      onChange={(e) => setAdminPin(e.target.value.replace(/\D/g, "").slice(0, 6))}
                      placeholder="••••"
                      className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 font-mono text-sm tracking-[0.25em] focus:border-[var(--border-focus)] focus:outline-none"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      Confirm PIN *
                    </label>
                    <input
                      type="password"
                      inputMode="numeric"
                      maxLength={6}
                      value={confirmAdminPin}
                      onChange={(e) =>
                        setConfirmAdminPin(e.target.value.replace(/\D/g, "").slice(0, 6))
                      }
                      placeholder="••••"
                      className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 font-mono text-sm tracking-[0.25em] focus:border-[var(--border-focus)] focus:outline-none"
                    />
                  </div>
                </div>

                <CloudflareSetupCard
                  defaultSchoolName={schoolName}
                  defaultTab="join"
                  defaultExpanded
                />

                {onOpenLanConnect && (
                  <button
                    type="button"
                    onClick={onOpenLanConnect}
                    className="inline-flex h-9 w-full items-center justify-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 text-xs font-medium text-[var(--accent-primary)] hover:bg-[var(--bg-hover)]"
                  >
                    <Wifi className="h-3.5 w-3.5" />
                    Or join an existing School Wi-Fi Host instead
                  </button>
                )}
              </div>
            )}

            {step === 2 && !isTeacherOnly && (
              <div className="space-y-4">
                <div>
                  <h2 className="text-lg font-semibold tracking-tight">
                    Organization &amp; School Profile
                  </h2>
                  <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
                    Configure your institution details to pre-set board standards and holiday sync.
                  </p>
                </div>

                <div>
                  <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                    School / Institution Name *
                  </label>
                  <input
                    autoFocus
                    value={schoolName}
                    onChange={(e) => setSchoolName(e.target.value)}
                    placeholder="e.g., Vidya Bharati Public School"
                    className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs focus:border-[var(--border-focus)] focus:outline-none"
                  />
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <CustomDropdown
                    label="Institution Type"
                    value={institutionType}
                    options={INSTITUTION_TYPES}
                    onChange={setInstitutionType}
                  />
                  <CustomDropdown
                    label="Education Board"
                    value={boardCode}
                    options={BOARDS}
                    onChange={setBoardCode}
                  />
                  <CustomDropdown
                    label="State / UT Region (Holiday Sync)"
                    value={regionCode}
                    options={INDIAN_CALENDAR_REGIONS.map((r) => ({
                      value: r.code,
                      label: r.label,
                    }))}
                    onChange={setRegionCode}
                  />
                  <CustomDropdown
                    label="Academic Session Cycle"
                    value={academicCalendar}
                    options={CALENDAR_CYCLES}
                    onChange={setAcademicCalendar}
                  />
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      Academic Year
                    </label>
                    <input
                      value={academicYear}
                      onChange={(e) => setAcademicYear(e.target.value)}
                      placeholder="2026-2027"
                      className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs focus:border-[var(--border-focus)] focus:outline-none"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      Min Attendance Threshold (%)
                    </label>
                    <input
                      type="number"
                      min={50}
                      max={100}
                      value={attendanceThreshold}
                      onChange={(e) => setAttendanceThreshold(Number(e.target.value))}
                      className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs focus:border-[var(--border-focus)] focus:outline-none"
                    />
                  </div>
                </div>

                <button
                  type="button"
                  onClick={() => setShowOptional((v) => !v)}
                  className="inline-flex items-center gap-1 text-xs font-medium text-[var(--accent-primary)] hover:underline"
                >
                  <ChevronDown
                    className={`h-3.5 w-3.5 transition-transform ${showOptional ? "rotate-180" : ""}`}
                  />
                  Optional Official Details (UDISE+, Affiliation, City)
                </button>
                {showOptional && (
                  <div className="grid grid-cols-1 gap-2.5 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 sm:grid-cols-3">
                    <div>
                      <label className="mb-1 block text-[10px] font-medium text-[var(--text-muted)]">
                        UDISE+ Code
                      </label>
                      <input
                        value={udiseCode}
                        onChange={(e) => setUdiseCode(e.target.value)}
                        className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs"
                      />
                    </div>
                    <div>
                      <label className="mb-1 block text-[10px] font-medium text-[var(--text-muted)]">
                        Affiliation No.
                      </label>
                      <input
                        value={affiliationNo}
                        onChange={(e) => setAffiliationNo(e.target.value)}
                        className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs"
                      />
                    </div>
                    <div>
                      <label className="mb-1 block text-[10px] font-medium text-[var(--text-muted)]">
                        City
                      </label>
                      <input
                        value={city}
                        onChange={(e) => setCity(e.target.value)}
                        className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs"
                      />
                    </div>
                  </div>
                )}
              </div>
            )}

            {step === 3 && (
              <div className="space-y-4">
                <div>
                  <h2 className="text-lg font-semibold tracking-tight">
                    Primary Administrator Account
                  </h2>
                  <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
                    This PIN protects Admin settings, DPDP controls, ISO 21001 audit, and switching back from Teacher View.
                  </p>
                </div>

                <div>
                  <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                    Admin Full Name *
                  </label>
                  <input
                    autoFocus
                    value={adminName}
                    onChange={(e) => setAdminName(e.target.value)}
                    placeholder="e.g., Dr. Kavitha Rao"
                    className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs focus:border-[var(--border-focus)] focus:outline-none"
                  />
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      Designation
                    </label>
                    <input
                      value={adminDesignation}
                      onChange={(e) => setAdminDesignation(e.target.value)}
                      className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs focus:border-[var(--border-focus)] focus:outline-none"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      Email (optional)
                    </label>
                    <input
                      type="email"
                      value={adminEmail}
                      onChange={(e) => setAdminEmail(e.target.value)}
                      placeholder="principal@school.edu.in"
                      className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs focus:border-[var(--border-focus)] focus:outline-none"
                    />
                  </div>
                </div>

                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      Admin PIN (4–6 digits) *
                    </label>
                    <input
                      type="password"
                      inputMode="numeric"
                      maxLength={6}
                      value={adminPin}
                      onChange={(e) => setAdminPin(e.target.value.replace(/\D/g, "").slice(0, 6))}
                      placeholder="••••"
                      className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 font-mono text-sm tracking-[0.25em] focus:border-[var(--border-focus)] focus:outline-none"
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
                      Confirm Admin PIN *
                    </label>
                    <input
                      type="password"
                      inputMode="numeric"
                      maxLength={6}
                      value={confirmAdminPin}
                      onChange={(e) =>
                        setConfirmAdminPin(e.target.value.replace(/\D/g, "").slice(0, 6))
                      }
                      placeholder="••••"
                      className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 font-mono text-sm tracking-[0.25em] focus:border-[var(--border-focus)] focus:outline-none"
                    />
                  </div>
                </div>
              </div>
            )}

            {step === 4 && (
              <div className="space-y-4">
                <div>
                  <h2 className="text-lg font-semibold tracking-tight">
                    Team &amp; Workspace Readiness
                  </h2>
                  <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
                    Optionally add teachers now — they will sign in to the reduced-access Teacher View.
                  </p>
                </div>

                <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 space-y-2.5">
                  <div className="flex items-center gap-1.5 text-xs font-semibold text-[var(--text-primary)]">
                    <UserPlus className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                    Add Staff Profile (Optional)
                  </div>
                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-12">
                    <input
                      value={newTeacherName}
                      onChange={(e) => setNewTeacherName(e.target.value)}
                      placeholder="Teacher name"
                      className="h-9 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs sm:col-span-4 sm:h-8"
                    />
                    <div className="sm:col-span-4">
                      <CustomDropdown
                        label=""
                        value={newTeacherRole}
                        options={TEACHER_ROLES}
                        onChange={(v) => setNewTeacherRole(v as RoleKey)}
                      />
                    </div>
                    <input
                      type="password"
                      inputMode="numeric"
                      maxLength={6}
                      value={newTeacherPin}
                      onChange={(e) =>
                        setNewTeacherPin(e.target.value.replace(/\D/g, "").slice(0, 6))
                      }
                      placeholder="PIN (4-6)"
                      className="h-9 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 font-mono text-xs sm:col-span-2 sm:h-8"
                    />
                    <button
                      type="button"
                      onClick={handleAddTeacher}
                      className="inline-flex h-10 items-center justify-center gap-1 rounded bg-[var(--accent-primary)] px-2 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] sm:col-span-2 sm:h-8"
                    >
                      <Plus className="h-3.5 w-3.5" /> Add
                    </button>
                  </div>
                  <input
                    value={newTeacherSubjects}
                    onChange={(e) => setNewTeacherSubjects(e.target.value)}
                    placeholder="Subjects (comma separated, optional — e.g., Physics, Mathematics)"
                    className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs"
                  />

                  {teachers.length > 0 && (
                    <div className="space-y-1 pt-1">
                      {teachers.map((t, i) => (
                        <div
                          key={`${t.display_name}_${i}`}
                          className="flex items-center justify-between rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs"
                        >
                          <div className="min-w-0 truncate">
                            <span className="font-semibold">{t.display_name}</span>
                            <span className="ml-2 text-[10px] text-[var(--text-muted)]">
                              {TEACHER_ROLES.find((r) => r.value === t.role)?.label ?? t.role}
                            </span>
                          </div>
                          <button
                            type="button"
                            onClick={() =>
                              setTeachers((prev) => prev.filter((_, idx) => idx !== i))
                            }
                            className="text-[var(--text-muted)] hover:text-[var(--status-danger)]"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                <div className="space-y-2 text-xs text-[var(--text-secondary)]">
                  <label className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={loadDemo}
                      onChange={(e) => {
                        setLoadDemo(e.target.checked);
                        if (e.target.checked) setRequireLoginOnLaunch(true);
                      }}
                    />
                    Load sample Indian school dataset (Vidya Bharati Public School) to explore features
                  </label>
                  <label className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={requireLoginOnLaunch || teachers.length > 0 || loadDemo}
                      disabled={teachers.length > 0 || loadDemo}
                      onChange={(e) => setRequireLoginOnLaunch(e.target.checked)}
                    />
                    Require profile PIN sign-in when app opens
                  </label>
                </div>

                <CloudflareSetupCard defaultSchoolName={schoolName} />

                <CompanionEnginesCard compact />
              </div>
            )}
          </div>

          {/* Navigation Footer */}
          <div className="mt-6 flex items-center justify-between border-t border-[var(--border-subtle)] pt-4">
            <button
              type="button"
              disabled={busy || (isFresh ? step === 1 : step === 2)}
              onClick={() => {
                setError(null);
                setStep((s) => Math.max(isFresh ? 1 : 2, s - 1));
              }}
              className="inline-flex h-9 items-center gap-1 rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] disabled:opacity-40"
            >
              <ChevronLeft className="h-3.5 w-3.5" /> Back
            </button>

            {step < totalSteps ? (
              <button
                type="button"
                disabled={busy}
                onClick={() => {
                  if (step === 1) handleStep1Next();
                  else if (step === 2) handleStep2Next();
                  else if (step === 3) handleStep3Next();
                }}
                className="inline-flex h-9 items-center gap-1 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 text-xs font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
              >
                {busy ? "Please wait…" : "Continue"} <ChevronRight className="h-3.5 w-3.5" />
              </button>
            ) : (
              <button
                type="button"
                disabled={busy}
                onClick={handleFinish}
                className="inline-flex h-9 items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 text-xs font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
              >
                <Check className="h-3.5 w-3.5" />
                {busy
                  ? "Setting up…"
                  : isTeacherOnly
                  ? "Complete Setup & Start Teaching"
                  : "Complete Setup & Open Workspace"}
              </button>
            )}
          </div>
        </section>
      </div>
    </div>
  );
};
