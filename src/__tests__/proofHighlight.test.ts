import { describe, it, expect } from "vitest";
import { buildLineHighlightSegments } from "../modules/prepare-notes/proofHighlight";
import type { ProofingIssue } from "../lib/types";

describe("Grammarly-style red & blue proof underline highlighter", () => {
  it("highlights spelling errors in red and grammar/style errors in blue", () => {
    const line = "This is a speling error and it was written by Bob.";
    const issues: ProofingIssue[] = [
      {
        id: "1",
        kind: "spelling",
        message: "Unknown word",
        line: 1,
        original: "speling",
        suggestion: "spelling",
        engine: "harper-core",
      },
      {
        id: "2",
        kind: "passive",
        message: "Passive voice",
        line: 1,
        original: "was written",
        suggestion: null,
        engine: "Rust_Grammar",
      },
    ];
    const segs = buildLineHighlightSegments(line, issues);
    expect(segs.find((s) => s.text === "speling")?.tone).toBe("spelling");
    expect(segs.find((s) => s.text === "was written")?.tone).toBe("grammar");
  });

  it("prefers red spelling underline over overlapping blue grammar underline", () => {
    const line = "teh cat ran.";
    const issues: ProofingIssue[] = [
      {
        id: "g",
        kind: "grammar",
        message: "Capitalize",
        line: 1,
        original: "teh",
        suggestion: "The",
        engine: "harper-core",
      },
      {
        id: "s",
        kind: "spelling",
        message: "Typo",
        line: 1,
        original: "teh",
        suggestion: "the",
        engine: "harper-core",
      },
    ];
    const segs = buildLineHighlightSegments(line, issues);
    expect(segs[0].text).toBe("teh");
    expect(segs[0].tone).toBe("spelling");
  });
});
