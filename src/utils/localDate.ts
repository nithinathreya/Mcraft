/**
 * Returns the local calendar date formatted as YYYY-MM-DD without UTC-shift bugs
 * (e.g., for IST +05:30 around midnight).
 */
export function getLocalIsoDate(date = new Date()): string {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, "0");
  const d = String(date.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

/**
 * Returns the first and last local calendar date (YYYY-MM-DD) for the given date's month.
 */
export function getCurrentMonthRange(date = new Date()): { start: string; end: string } {
  const y = date.getFullYear();
  const m = date.getMonth();
  return {
    start: getLocalIsoDate(new Date(y, m, 1)),
    end: getLocalIsoDate(new Date(y, m + 1, 0)),
  };
}
