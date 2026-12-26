import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const SRC_ROOT = resolve(process.cwd(), "src");

describe("ISO 21001:2025 (EOMS) Hub & Audit UI invariants", () => {
  it("exposes dedicated ISO 21001 Audit option in sidebar and titlebar", () => {
    const shell = readFileSync(resolve(SRC_ROOT, "components/layout/AppShell.tsx"), "utf8");
    const store = readFileSync(resolve(SRC_ROOT, "store/appStore.ts"), "utf8");
    const app = readFileSync(resolve(SRC_ROOT, "App.tsx"), "utf8");

    expect(store).toContain('"eoms"');
    expect(store).toContain("eomsActiveTab");
    expect(shell).toContain("ISO 21001 Audit");
    expect(shell).toContain('setEomsActiveTab("audit")');
    expect(shell).toContain("EomsQualityHubView");
    expect(app).toContain('case "eoms":');
  });

  it("wires all 6 EOMS tabs, audit trail drawer, and Raise CAPA flow", () => {
    const hub = readFileSync(resolve(SRC_ROOT, "modules/eoms/EomsQualityHubView.tsx"), "utf8");
    const audit = readFileSync(resolve(SRC_ROOT, "modules/eoms/EomsAuditTab.tsx"), "utf8");
    const drawer = readFileSync(resolve(SRC_ROOT, "modules/eoms/EomsAuditTrailDrawer.tsx"), "utf8");

    expect(hub).toContain("EomsReadinessTab");
    expect(hub).toContain("EomsGovernanceTab");
    expect(hub).toContain("EomsSupportTab");
    expect(hub).toContain("EomsOperationsTab");
    expect(hub).toContain("EomsAuditTab");
    expect(hub).toContain("EomsImprovementTab");
    expect(hub).toContain("EomsAuditTrailDrawer");
    expect(hub).toContain("eomsExportAuditBundle");

    expect(audit).toContain("Raise CAPA");
    expect(audit).toContain("eomsValidateAuditorIndependence");
    expect(audit).toContain("Missing groups:");
    expect(drawer).toContain("eomsQueryAuditTrail");
  });

  it("registers all core ISO 21001 IPC wrappers in tauriApi.ts", () => {
    const api = readFileSync(resolve(SRC_ROOT, "lib/tauriApi.ts"), "utf8");
    const required = [
      "eomsGetReadinessReport",
      "eomsUpsertGovernanceRecord",
      "eomsUpsertPlanningItem",
      "eomsGetEducatorCpdSummary",
      "eomsUpsertDocumentedInfo",
      "eomsUpsertStudentIep",
      "eomsResolveExamAccommodations",
      "eomsCheckGraderCoi",
      "eomsSubmitSatisfactionSurvey",
      "eomsGetSatisfactionSummary",
      "eomsValidateAuditorIndependence",
      "eomsUpsertInternalAudit",
      "eomsUpsertCapa",
      "eomsGenerateManagementReviewPacket",
      "eomsQueryAuditTrail",
      "eomsExportAuditBundle",
    ];
    for (const fn of required) {
      expect(api).toContain(fn);
    }
  });
});
