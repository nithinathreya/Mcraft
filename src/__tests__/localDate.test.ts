import { describe, expect, it } from "vitest";
import { getCurrentMonthRange, getLocalIsoDate } from "../utils/localDate";

describe("localDate utilities (BUG-09)", () => {
  it("formats local calendar dates without UTC off-by-one shift", () => {
    const d = new Date(2026, 11, 23, 0, 5, 0); // Dec 23, 2026 00:05 local time
    expect(getLocalIsoDate(d)).toBe("2026-12-23");
  });

  it("computes full current month range accurately including leap years", () => {
    expect(getCurrentMonthRange(new Date(2026, 1, 15))).toEqual({
      start: "2026-02-01",
      end: "2026-02-28",
    });
    expect(getCurrentMonthRange(new Date(2024, 1, 10))).toEqual({
      start: "2024-02-01",
      end: "2024-02-29",
    });
  });
});
