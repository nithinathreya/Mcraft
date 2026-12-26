import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";

const ROOT = path.resolve(__dirname, "../..");

describe("All-India Exam Prep Studio", () => {
  it("obeys Unslop design tokens (zero Sparkles, indigo, purple)", () => {
    const files = [
      "src/modules/exam-prep/ExamPrepStudioView.tsx",
      "src/modules/exam-prep/PyqVaultTab.tsx",
      "src/modules/exam-prep/SyllabusMatrixTab.tsx",
    ];
    for (const rel of files) {
      const content = fs.readFileSync(path.join(ROOT, rel), "utf8");
      expect(content).not.toContain("Sparkles");
      expect(content).not.toContain("indigo-");
      expect(content).not.toContain("purple-");
    }
  });

  it("exposes One-Click Generator, PYQ Vault, Syllabus Matrix, and NTA CBT wiring", () => {
    const studio = fs.readFileSync(
      path.join(ROOT, "src/modules/exam-prep/ExamPrepStudioView.tsx"),
      "utf8"
    );
    expect(studio).toContain("Generate New Exam Paper");
    expect(studio).toContain("Answer Key & Marking Scheme");
    expect(studio).toContain("Start Timed CBT Test");
    expect(studio).toContain("Export Paper + Key + OMR");
    expect(studio).toContain('cbtMode={examMode === "JEE_MAIN"');

    const runner = fs.readFileSync(
      path.join(ROOT, "src/modules/tests/InteractiveQuizRunner.tsx"),
      "utf8"
    );
    expect(runner).toContain("cbtMode?: \"standard\" | \"nta\"");
    expect(runner).toContain("Mark for Review");
  });

  it("registers exam-prep route in navigation and App.tsx", () => {
    const shell = fs.readFileSync(
      path.join(ROOT, "src/components/layout/AppShell.tsx"),
      "utf8"
    );
    const app = fs.readFileSync(path.join(ROOT, "src/App.tsx"), "utf8");
    expect(shell).toContain('"exam-prep"');
    expect(app).toContain('case "exam-prep":');
  });
});
