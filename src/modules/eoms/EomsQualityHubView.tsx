import React, { useState } from "react";
import { Check, ChevronDown, Download, History, ShieldCheck } from "lucide-react";
import { useAppStore, type EomsTabId } from "@/store/appStore";
import { tauriApi } from "@/lib/tauriApi";
import { EomsReadinessTab } from "./EomsReadinessTab";
import { EomsGovernanceTab } from "./EomsGovernanceTab";
import { EomsSupportTab } from "./EomsSupportTab";
import { EomsOperationsTab } from "./EomsOperationsTab";
import { EomsAuditTab } from "./EomsAuditTab";
import { EomsImprovementTab } from "./EomsImprovementTab";
import { ManageLearnTab } from "./ManageLearnTab";
import { EomsAuditTrailDrawer } from "./EomsAuditTrailDrawer";

const TABS: { id: EomsTabId; short: string; label: string }[] = [
  { id: "readiness", short: "Readiness", label: "Readiness" },
  { id: "governance", short: "Governance", label: "Governance & Planning" },
  { id: "support", short: "CPD & Docs", label: "CPD & Docs" },
  { id: "operations", short: "IEP & Grades", label: "IEP & Assessment" },
  { id: "audit", short: "Audit", label: "Audit & Satisfaction" },
  { id: "improvement", short: "CAPA & MRM", label: "CAPA & MRM" },
  { id: "programs", short: "Programs", label: "School Programs" },
];

const ACADEMIC_YEARS = ["2025-26", "2026-27", "2027-28"];

export const EomsQualityHubView: React.FC = () => {
  const { eomsActiveTab, setEomsActiveTab } = useAppStore();
  const [academicYear, setAcademicYear] = useState("2026-27");
  const [yearMenuOpen, setYearMenuOpen] = useState(false);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [exportMsg, setExportMsg] = useState<string | null>(null);
  const [prefillCapa, setPrefillCapa] = useState<{ clauseRef: string; title: string } | null>(null);

  const handleExportBundle = async () => {
    setExportMsg(null);
    try {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const outPath = await save({
        defaultPath: `mcraft_iso21001_audit_bundle_${academicYear}.json`,
        filters: [{ name: "JSON Audit Bundle", extensions: ["json"] }],
      });
      if (!outPath) return;
      const receipt = await tauriApi.eomsExportAuditBundle(academicYear, outPath);
      setExportMsg(`Exported SHA-256: ${receipt.sha256_hex.slice(0, 12)}…`);
    } catch (e) {
      setExportMsg(e instanceof Error ? e.message : "Export failed");
    }
  };

  return (
    <div className="mx-auto max-w-7xl space-y-4">
      <div className="flex flex-col gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2.5 shadow-sm">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="min-w-0">
            <h1 className="flex items-center gap-2 truncate text-base font-semibold tracking-tight">
              <ShieldCheck className="h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
              <span className="truncate">ISO 21001:2025 Audit Hub</span>
            </h1>
            <p className="hidden truncate text-[11px] text-[var(--text-secondary)] md:block">
              NEP 2020 • CBSE SQAAF • RPwD Act 2016 • NISHTHA 50-hr CPD • DPDP Act 2023
            </p>
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            <div className="relative">
              <button
                type="button"
                aria-label="Academic Year"
                aria-haspopup="listbox"
                aria-expanded={yearMenuOpen}
                onClick={() => setYearMenuOpen((o) => !o)}
                className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
              >
                <span>AY {academicYear}</span>
                <ChevronDown
                  className={`h-3.5 w-3.5 text-[var(--text-muted)] transition-transform ${
                    yearMenuOpen ? "rotate-180" : ""
                  }`}
                />
              </button>
              {yearMenuOpen && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setYearMenuOpen(false)} />
                  <div
                    role="listbox"
                    className="absolute start-0 z-30 mt-1.5 w-36 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                  >
                    {ACADEMIC_YEARS.map((ay) => (
                      <button
                        key={ay}
                        type="button"
                        role="option"
                        aria-selected={academicYear === ay}
                        onClick={() => {
                          setAcademicYear(ay);
                          setYearMenuOpen(false);
                        }}
                        className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                          academicYear === ay
                            ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                            : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                        }`}
                      >
                        <span>AY {ay}</span>
                        {academicYear === ay && <Check className="h-3.5 w-3.5" />}
                      </button>
                    ))}
                  </div>
                </>
              )}
            </div>

            <button
              type="button"
              onClick={() => setDrawerOpen(true)}
              className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
            >
              <History className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">System Audit Trail</span>
              <span className="sm:hidden">Audit Trail</span>
            </button>

            <button
              type="button"
              onClick={handleExportBundle}
              className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-2.5 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
            >
              <Download className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">Export Audit Bundle</span>
              <span className="sm:hidden">Export</span>
            </button>
          </div>
        </div>
      </div>

      {exportMsg && (
        <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs text-[var(--text-primary)]">
          {exportMsg}
        </div>
      )}

      <div className="flex items-center gap-1 overflow-x-auto rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-1 text-xs">
        {TABS.map((t) => {
          const active = eomsActiveTab === t.id;
          return (
            <button
              key={t.id}
              type="button"
              onClick={() => setEomsActiveTab(t.id)}
              className={`shrink-0 whitespace-nowrap rounded-[var(--radius-sm)] px-3 py-1.5 font-medium transition-colors ${
                active
                  ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              <span className="hidden lg:inline">{t.label}</span>
              <span className="lg:hidden">{t.short}</span>
            </button>
          );
        })}
      </div>

      {eomsActiveTab === "readiness" && (
        <EomsReadinessTab academicYear={academicYear} onNavigateTab={setEomsActiveTab} />
      )}
      {eomsActiveTab === "governance" && <EomsGovernanceTab academicYear={academicYear} />}
      {eomsActiveTab === "support" && <EomsSupportTab academicYear={academicYear} />}
      {eomsActiveTab === "operations" && <EomsOperationsTab academicYear={academicYear} />}
      {eomsActiveTab === "audit" && (
        <EomsAuditTab
          academicYear={academicYear}
          onRaiseCapa={(clauseRef, title) => {
            setPrefillCapa({ clauseRef, title });
            setEomsActiveTab("improvement");
          }}
        />
      )}
      {eomsActiveTab === "improvement" && (
        <EomsImprovementTab
          academicYear={academicYear}
          prefillCapa={prefillCapa}
          onClearPrefill={() => setPrefillCapa(null)}
        />
      )}
      {eomsActiveTab === "programs" && <ManageLearnTab />}

      <EomsAuditTrailDrawer open={drawerOpen} onClose={() => setDrawerOpen(false)} />
    </div>
  );
};
