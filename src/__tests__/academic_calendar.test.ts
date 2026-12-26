import { describe, it, expect } from "vitest";
import fs from "node:fs";
import path from "node:path";
import {
  eventCoversDate,
  INDIAN_CALENDAR_REGIONS,
  isOffSaturdayLocal,
} from "../modules/calendar/indianRegions";

describe("Unified Academic Calendar — Indian Holiday & Working-Day Suite", () => {
  it("covers all 37 Indian jurisdictions (Central + 28 States + 8 UTs)", () => {
    expect(INDIAN_CALENDAR_REGIONS.length).toBe(37);
    expect(INDIAN_CALENDAR_REGIONS.filter((r) => r.category === "central").length).toBe(1);
    expect(INDIAN_CALENDAR_REGIONS.filter((r) => r.category === "state").length).toBe(28);
    expect(INDIAN_CALENDAR_REGIONS.filter((r) => r.category === "ut").length).toBe(8);
  });

  it("computes the 2nd & 4th Saturday rule accurately", () => {
    // August 2026 Saturdays: 1, 8, 15, 22, 29
    expect(isOffSaturdayLocal(2026, 7, 1, "second_fourth_off")).toBe(false);
    expect(isOffSaturdayLocal(2026, 7, 8, "second_fourth_off")).toBe(true);
    expect(isOffSaturdayLocal(2026, 7, 15, "second_fourth_off")).toBe(false);
    expect(isOffSaturdayLocal(2026, 7, 22, "second_fourth_off")).toBe(true);
    expect(isOffSaturdayLocal(2026, 7, 29, "second_fourth_off")).toBe(false);
    expect(isOffSaturdayLocal(2026, 7, 1, "all_off")).toBe(true);
    expect(isOffSaturdayLocal(2026, 7, 8, "working")).toBe(false);
  });

  it("expands multi-day vacation spans inclusively", () => {
    const vac = { date: "2026-05-01", end_date: "2026-05-15" };
    expect(eventCoversDate(vac, "2026-05-01")).toBe(true);
    expect(eventCoversDate(vac, "2026-05-10")).toBe(true);
    expect(eventCoversDate(vac, "2026-05-15")).toBe(true);
    expect(eventCoversDate(vac, "2026-05-16")).toBe(false);
  });

  it("implements Month Grid, Agenda List, Term Overview, and obeys Unslop tokens", () => {
    const src = fs.readFileSync(
      path.resolve("src/modules/calendar/AcademicCalendarView.tsx"),
      "utf8"
    );
    expect(src).toContain("CalendarMonthGrid");
    expect(src).toContain("Agenda List");
    expect(src).toContain("Term Overview");
    expect(src).toContain("Sync Holidays");
    expect(src).toContain("Restricted (RH)");
    expect(src).not.toContain("purple-");
    expect(src).not.toContain("indigo-");
    expect(src).not.toContain("Sparkles");
  });
});
