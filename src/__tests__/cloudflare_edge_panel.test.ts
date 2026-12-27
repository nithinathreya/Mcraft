import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { mergeCrdtState, type CrdtTextState } from "@/lib/yjsEdgeProvider";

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
});
