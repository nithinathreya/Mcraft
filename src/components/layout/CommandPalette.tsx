import React, { useEffect, useMemo, useState } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { Search, Zap, Globe, Compass, Lock } from "lucide-react";
import { useAppStore, ModuleId } from "@/store/appStore";
import { SUPPORTED_LANGUAGES } from "@/i18n/languages";
import { MOTION_SPRING } from "@/lib/motion";
import { canAccessModule, hasPermission, isTeacherView } from "@/lib/rbac";
import { tauriApi } from "@/lib/tauriApi";

interface PaletteItem {
  id: string;
  group: "Quick Actions" | "Navigate" | "Languages";
  label: string;
  hint?: string;
  onSelect: () => void;
}

export const CommandPalette: React.FC = () => {
  const {
    commandPaletteOpen,
    setCommandPaletteOpen,
    setActiveModule,
    setLanguage,
    setVaultUnlocked,
    activeSession,
    setActiveSession,
  } = useAppStore();
  const [query, setQuery] = useState("");
  const [activeIdx, setActiveIdx] = useState(0);

  const items: PaletteItem[] = useMemo(() => {
    const navItems: [ModuleId, string, string][] = [
      ["dashboard", "Dashboard", "G then D"],
      ["courses", "Classes & LMS", ""],
      ["attendance", "Attendance Engine", "G then A"],
      ["timetable", "Timetable Studio", "G then T"],
      ["calendar", "Academic Calendar", ""],
      ["study-plan", "Study Plan Editor", "G then S"],
      ["prepare-notes", "Prepare Notes Studio", "G then W"],
      ["mindmap", "Mind Map Studio", "G then M"],
      ["stem-lab", "STEM Lab (2D/3D JSXGraph)", ""],
      ["slideshow", "MCraft Slide Studio", "G then P"],
      ["ncert-hub", "NCERT Books Hub (1–12)", "G then N"],
      ["exam-prep", "All-India Exam Prep Studio (10/11/12 & JEE/NEET)", "G then E"],
      ["news-feed", "Indian Board News Feed", "G then B"],
      ["tests", "Test & Question Maker", ""],
      ["ocr-grading", "OCR Test Grading", "G then O"],
      ["reports", "Reports & Logs", ""],
      ["eoms", "ISO 21001 Audit & EOMS", ""],
      ["settings", isTeacherView(activeSession) ? "My Preferences" : "Settings & Security", ""],
    ].filter(([mod]) => !activeSession || canAccessModule(activeSession, mod as ModuleId)) as [
      ModuleId,
      string,
      string,
    ][];

    const quick: PaletteItem[] = [
      {
        id: "qa-att",
        group: "Quick Actions",
        label: "Take Attendance Photo",
        hint: "Photo OCR",
        onSelect: () => setActiveModule("attendance"),
      },
      {
        id: "qa-sp",
        group: "Quick Actions",
        label: "Create New Study Plan",
        hint: "TipTap + Harper",
        onSelect: () => setActiveModule("study-plan"),
      },
      ...(hasPermission(activeSession, "manage_timetable")
        ? [
            {
              id: "qa-tt",
              group: "Quick Actions" as const,
              label: "Generate Timetable (Rust Solver)",
              hint: "0 Clashes",
              onSelect: () => setActiveModule("timetable"),
            },
          ]
        : []),
      {
        id: "qa-switch",
        group: "Quick Actions",
        label: "Switch User Profile",
        hint: "Sign Out",
        onSelect: async () => {
          await tauriApi.signOutProfile().catch(() => {});
          setActiveSession(null);
        },
      },
      {
        id: "qa-lock",
        group: "Quick Actions",
        label: "Lock Encrypted Vault",
        hint: "⌘⇧L",
        onSelect: async () => {
          await tauriApi.lockVault().catch(() => {});
          setActiveSession(null);
          setVaultUnlocked(false);
        },
      },
    ];

    const nav: PaletteItem[] = navItems.map(([mod, label, hint]) => ({
      id: `nav-${mod}`,
      group: "Navigate",
      label,
      hint,
      onSelect: () => setActiveModule(mod),
    }));

    const langs: PaletteItem[] = SUPPORTED_LANGUAGES.map((l) => ({
      id: `lang-${l.code}`,
      group: "Languages",
      label: `Switch Language: ${l.name} (${l.nativeName})`,
      hint: l.rtl ? "RTL" : l.script,
      onSelect: () => setLanguage(l.code),
    }));

    return [...quick, ...nav, ...langs];
  }, [activeSession, setActiveModule, setActiveSession, setLanguage, setVaultUnlocked]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const dialMatch = query.trim().toUpperCase().match(/^MC-[A-Z0-9]{4}-[A-Z]{3}-[2-9A-HJ-NP-Z]{4,8}$/);
    const dialItem: PaletteItem[] = dialMatch
      ? [
          {
            id: `dial-${dialMatch[0]}`,
            group: "Quick Actions",
            label: `Open DIAL Code ${dialMatch[0]}`,
            hint: "Phygital QR Lookup",
            onSelect: async () => {
              const res = await tauriApi.resolveDialCode(dialMatch[0]).catch(() => null);
              const t = res?.payload.target_entity_type ?? "";
              if (t.includes("ncert")) setActiveModule("ncert-hub");
              else if (t === "test_exam") setActiveModule("tests");
              else if (t === "exam_paper") setActiveModule("exam-prep");
              else if (t === "note") setActiveModule("prepare-notes");
              else if (t === "slide_deck") setActiveModule("slideshow");
              else if (t === "collection") setActiveModule("courses");
            },
          },
        ]
      : [];
    if (!q) return items.slice(0, 12);
    return [
      ...dialItem,
      ...items.filter(
        (i) =>
          i.label.toLowerCase().includes(q) ||
          i.group.toLowerCase().includes(q) ||
          (i.hint ?? "").toLowerCase().includes(q)
      ),
    ].slice(0, 16);
  }, [items, query, setActiveModule]);

  useEffect(() => {
    setActiveIdx(0);
  }, [query, commandPaletteOpen]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCommandPaletteOpen(!commandPaletteOpen);
        return;
      }
      if (!commandPaletteOpen) return;
      if (e.key === "Escape") {
        setCommandPaletteOpen(false);
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setActiveIdx((prev) => (prev + 1) % Math.max(1, filtered.length));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setActiveIdx((prev) => (prev - 1 + filtered.length) % Math.max(1, filtered.length));
      } else if (e.key === "Enter" && filtered[activeIdx]) {
        e.preventDefault();
        filtered[activeIdx].onSelect();
        setCommandPaletteOpen(false);
        setQuery("");
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [commandPaletteOpen, filtered, activeIdx, setCommandPaletteOpen]);

  return (
    <AnimatePresence>
      {commandPaletteOpen && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          className="fixed inset-0 z-50 flex items-start justify-center bg-black/40 px-3 pt-4 backdrop-blur-sm sm:pt-[12vh]"
          onClick={() => setCommandPaletteOpen(false)}
        >
          <motion.div
            initial={{ opacity: 0, scale: 0.96, y: -8 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.96, y: -8 }}
            transition={MOTION_SPRING}
            onClick={(e) => e.stopPropagation()}
            className="glass-panel w-full max-w-xl overflow-hidden rounded-[var(--radius-xl)] shadow-[var(--shadow-float)]"
          >
            <div className="flex items-center gap-3 border-b border-[var(--border-subtle)] px-4 py-3">
              <Search className="h-4 w-4 text-[var(--text-muted)]" />
              <input
                autoFocus
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Search modules, NCERT chapters, students, or switch 22 Indian languages…"
                className="w-full bg-transparent text-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
              />
              <kbd className="rounded border border-[var(--border-default)] px-1.5 py-0.5 text-[10px] text-[var(--text-muted)]">
                ESC
              </kbd>
            </div>
            <div className="max-h-[60dvh] overflow-y-auto p-2 sm:max-h-80">
              {filtered.length === 0 ? (
                <div className="py-8 text-center text-sm text-[var(--text-muted)]">
                  No matching commands or items.
                </div>
              ) : (
                filtered.map((item, idx) => (
                  <button
                    key={item.id}
                    onClick={() => {
                      item.onSelect();
                      setCommandPaletteOpen(false);
                      setQuery("");
                    }}
                    className={`flex min-h-[44px] w-full items-center justify-between rounded-[var(--radius-md)] px-3 py-2.5 text-start text-sm transition-colors sm:min-h-0 sm:py-2 ${
                      idx === activeIdx
                        ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                        : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <div className="flex items-center gap-2.5">
                      {item.group === "Quick Actions" && <Zap className="h-4 w-4" />}
                      {item.group === "Navigate" && <Compass className="h-4 w-4" />}
                      {item.group === "Languages" && <Globe className="h-4 w-4" />}
                      <span className="font-medium">{item.label}</span>
                    </div>
                    {item.hint && (
                      <span className="text-xs text-[var(--text-muted)]">{item.hint}</span>
                    )}
                  </button>
                ))
              )}
            </div>
            <div className="flex items-center justify-between border-t border-[var(--border-subtle)] px-4 py-2 text-[11px] text-[var(--text-muted)]">
              <span className="flex items-center gap-1">
                <Lock className="h-3 w-3" /> Offline FTS5 + SQLCipher Encrypted
              </span>
              <span className="hidden sm:inline">↑↓ Navigate • ↵ Select</span>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};
