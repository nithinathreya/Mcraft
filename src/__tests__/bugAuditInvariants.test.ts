import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const SRC_ROOT = resolve(process.cwd(), "src");

describe("Attendance date & dynamic class ID invariants (BUG-09, BUG-10)", () => {
  it("contains zero hardcoded frozen 2026 dates in Attendance views", () => {
    const view = readFileSync(resolve(SRC_ROOT, "modules/attendance/AttendanceView.tsx"), "utf8");
    const summary = readFileSync(resolve(SRC_ROOT, "modules/attendance/AttendanceSummaryTab.tsx"), "utf8");
    const policy = readFileSync(resolve(SRC_ROOT, "modules/attendance/AttendancePolicyRosterTab.tsx"), "utf8");

    expect(view).not.toContain('"2026-12-22"');
    expect(summary).not.toContain('"2026-12-01"');
    expect(summary).not.toContain('"2026-12-31"');
    expect(policy).not.toContain('"2026-01-26"');
    expect(view).toContain("getLocalIsoDate");
    expect(summary).toContain("getCurrentMonthRange");
    expect(policy).toContain("getLocalIsoDate");
  });

  it("wraps both dangerouslySetInnerHTML sinks with sanitizeHtmlForRender", () => {
    const preview = readFileSync(resolve(SRC_ROOT, "modules/prepare-notes/NoteRichPreview.tsx"), "utf8");
    const dict = readFileSync(resolve(SRC_ROOT, "modules/prepare-notes/NoteDictPanel.tsx"), "utf8");

    expect(preview).toContain("sanitizeHtmlForRender(html)");
    expect(dict).toContain("sanitizeHtmlForRender(entry.safe_html)");
  });
});
