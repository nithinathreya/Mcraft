import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { mergeCrdtState, type CrdtTextState } from "@/lib/yjsEdgeProvider";
import { formatIpcError, toIpcError } from "@/lib/ipcError";

describe("Cloudflare Edge, Staff Collab & CRDT invariants", () => {
  it("merges concurrent CRDT note states deterministically (commutative & idempotent)", () => {
    const a: CrdtTextState = {
      docId: "note_1",
      content: "Unit 1: Real Numbers (updated by Teacher A)",
      clock: 3,
      clientId: "cli_alpha",
    };
    const b: CrdtTextState = {
      docId: "note_1",
      content: "Unit 1: Real Numbers (updated by Teacher B)",
      clock: 3,
      clientId: "cli_beta",
    };
    const c: CrdtTextState = {
      docId: "note_1",
      content: "Unit 1: Real Numbers (newer clock)",
      clock: 4,
      clientId: "cli_alpha",
    };

    // Commutative tie-break when clocks match
    expect(mergeCrdtState(a, b)).toEqual(mergeCrdtState(b, a));
    expect(mergeCrdtState(a, b).clientId).toBe("cli_beta");
    // Higher Lamport clock always wins
    expect(mergeCrdtState(b, c)).toEqual(c);
    expect(mergeCrdtState(c, b)).toEqual(c);
    // Idempotent
    expect(mergeCrdtState(c, c)).toEqual(c);
  });

  it("never stores Cloudflare API tokens or sync secrets in localStorage", () => {
    const files = [
      "src/modules/settings/CloudflareEdgePanel.tsx",
      "src/components/common/CloudflareSetupCard.tsx",
      "src/modules/staff-collab/StaffChatTab.tsx",
      "src/modules/staff-collab/StaffStickiesTab.tsx",
      "src/lib/yjsEdgeProvider.ts",
    ];
    for (const rel of files) {
      const content = fs.readFileSync(path.resolve(process.cwd(), rel), "utf8");
      expect(content).not.toContain("localStorage");
      expect(content).not.toContain("Sparkles");
      expect(content).not.toMatch(/indigo-|purple-/);
    }
  });

  it("formats Tauri AppError IPC payloads without ever returning [object Object]", () => {
    expect(
      formatIpcError({ code: "NETWORK_ERROR", message: "Cloudflare token verify failed: Invalid API Token (code 1000)" })
    ).toBe("Cloudflare token verify failed: Invalid API Token (code 1000)");
    expect(formatIpcError({ error: "Access denied" })).toBe("Access denied");
    expect(formatIpcError(new Error("Boom"))).toBe("Boom");
    expect(formatIpcError("Plain failure")).toBe("Plain failure");
    expect(formatIpcError({ detail: "bad input" })).toBe('{"detail":"bad input"}');
    expect(formatIpcError({})).toBe("Unexpected error");
    expect(formatIpcError(null)).toBe("Unexpected error");

    const wrapped = toIpcError({ code: "FORBIDDEN", message: "Access denied" });
    expect(wrapped).toBeInstanceOf(Error);
    expect(wrapped.message).toBe("Access denied");
    expect(wrapped.code).toBe("FORBIDDEN");

    const panel = fs.readFileSync(
      path.resolve(process.cwd(), "src/modules/settings/CloudflareEdgePanel.tsx"),
      "utf8"
    );
    expect(panel).toContain("formatIpcError(err)");
    expect(panel).not.toContain("String(err)");
    expect(panel).toContain("Sync Key (School Sync Secret)");
    expect(panel).toContain("Copy Both for Teacher");
  });

  it("embeds CloudflareSetupCard in SetupWizard with deploy and live health testing", () => {
    const setupWizard = fs.readFileSync(
      path.resolve(process.cwd(), "src/modules/onboarding/SetupWizard.tsx"),
      "utf8"
    );
    expect(setupWizard).toContain("CloudflareSetupCard");
    expect(setupWizard).toContain("defaultSchoolName={schoolName}");
    expect(setupWizard).toContain("Teacher-Only Setup");
    expect(setupWizard).toContain("School / Admin Setup");
    expect(setupWizard).toContain("defaultTab=\"join\"");

    const card = fs.readFileSync(
      path.resolve(process.cwd(), "src/components/common/CloudflareSetupCard.tsx"),
      "utf8"
    );
    expect(card).toContain("cfDeployOneClick");
    expect(card).toContain("cfConnectExistingEdge");
    expect(card).toContain("Join School Edge");
    expect(card).toContain("Deploy New Edge");
    expect(card).toContain("cfTestEdgeConnection");
    expect(card).toContain("formatIpcError(err)");
    expect(card).not.toContain("String(err)");
    expect(card).not.toContain("localStorage");
  });
});
