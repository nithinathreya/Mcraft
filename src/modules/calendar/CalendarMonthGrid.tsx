import React from "react";
import { AlertTriangle, ChevronLeft, ChevronRight } from "lucide-react";
import type { AcademicCalendarEvent } from "@/lib/types";
import { eventCoversDate, isOffSaturdayLocal } from "./indianRegions";

interface CalendarMonthGridProps {
  year: number;
  month: number; // 0-indexed
  selectedDate: string | null;
  saturdayPolicy: string;
  events: AcademicCalendarEvent[];
  onPrevMonth: () => void;
  onNextMonth: () => void;
  onSelectDate: (isoDate: string) => void;
}

const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTH_NAMES = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];

function toIso(y: number, m: number, d: number): string {
  return `${y}-${String(m + 1).padStart(2, "0")}-${String(d).padStart(2, "0")}`;
}

export const CalendarMonthGrid: React.FC<CalendarMonthGridProps> = ({
  year,
  month,
  selectedDate,
  saturdayPolicy,
  events,
  onPrevMonth,
  onNextMonth,
  onSelectDate,
}) => {
  const firstDow = new Date(year, month, 1).getDay();
  const daysInMonth = new Date(year, month + 1, 0).getDate();
  const todayIso = toIso(
    new Date().getFullYear(),
    new Date().getMonth(),
    new Date().getDate()
  );

  const cells: Array<{ day: number | null; iso: string }> = [];
  for (let i = 0; i < firstDow; i++) cells.push({ day: null, iso: `pad-${i}` });
  for (let d = 1; d <= daysInMonth; d++) cells.push({ day: d, iso: toIso(year, month, d) });

  return (
    <div className="overflow-hidden rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)]">
      <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-2.5">
        <button
          type="button"
          onClick={onPrevMonth}
          className="rounded-[var(--radius-sm)] border border-[var(--border-default)] p-1 hover:bg-[var(--bg-hover)]"
          aria-label="Previous month"
        >
          <ChevronLeft className="h-4 w-4" />
        </button>
        <h3 className="text-sm font-semibold tracking-tight">
          {MONTH_NAMES[month]} {year}
        </h3>
        <button
          type="button"
          onClick={onNextMonth}
          className="rounded-[var(--radius-sm)] border border-[var(--border-default)] p-1 hover:bg-[var(--bg-hover)]"
          aria-label="Next month"
        >
          <ChevronRight className="h-4 w-4" />
        </button>
      </div>

      <div className="grid grid-cols-7 border-b border-[var(--border-subtle)] bg-[var(--bg-canvas)] text-center text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
        {WEEKDAYS.map((w) => (
          <div key={w} className="py-1.5">
            {w}
          </div>
        ))}
      </div>

      <div className="grid grid-cols-7 divide-x divide-y divide-[var(--border-subtle)]">
        {cells.map((cell) => {
          if (cell.day === null) {
            return <div key={cell.iso} className="min-h-[48px] bg-[var(--bg-canvas)]/40 sm:min-h-[82px]" />;
          }
          const dow = new Date(year, month, cell.day).getDay();
          const isSun = dow === 0;
          const isOffSat = isOffSaturdayLocal(year, month, cell.day, saturdayPolicy);
          const isWeekend = isSun || isOffSat;
          const dayEvents = events.filter((ev) => eventCoversDate(ev, cell.iso));
          const hasGazetted = dayEvents.some(
            (ev) =>
              ev.event_type === "holiday" &&
              ev.holiday_kind !== "restricted_holiday" &&
              ev.holiday_kind !== "school_event" &&
              ev.holiday_kind !== "exam_prep" &&
              !ev.is_optional
          );
          const hasExamConflict =
            (isWeekend || hasGazetted) &&
            dayEvents.some((ev) => ev.event_type === "exam" || ev.event_type === "assignment");
          const isSelected = selectedDate === cell.iso;
          const isToday = todayIso === cell.iso;

          return (
            <button
              key={cell.iso}
              type="button"
              onClick={() => onSelectDate(cell.iso)}
              className={`flex min-h-[48px] flex-col items-center p-1 text-left transition sm:min-h-[82px] sm:items-stretch sm:p-1.5 ${
                isSelected
                  ? "bg-[var(--accent-subtle)] ring-2 ring-inset ring-[var(--accent-primary)]"
                  : isWeekend
                    ? "bg-[var(--bg-canvas)]/80 hover:bg-[var(--bg-hover)]"
                    : "hover:bg-[var(--bg-hover)]"
              }`}
            >
              <div className="mb-1 flex items-center justify-between">
                <span
                  className={`inline-flex h-5 w-5 items-center justify-center rounded-full font-mono text-[11px] font-semibold ${
                    isToday
                      ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                      : isSun
                        ? "text-rose-600 dark:text-rose-400"
                        : "text-[var(--text-secondary)]"
                  }`}
                >
                  {cell.day}
                </span>
                {hasExamConflict && (
                  <AlertTriangle
                    className="h-3.5 w-3.5 text-amber-600"
                    aria-label="Schedule conflict with holiday or off-day"
                  />
                )}
              </div>

              {/* Compact dots on phone (< sm) */}
              {dayEvents.length > 0 && (
                <div className="mt-0.5 flex items-center justify-center gap-1 sm:hidden">
                  {dayEvents.slice(0, 3).map((ev) => {
                    const isGH =
                      ev.event_type === "holiday" &&
                      !ev.is_optional &&
                      ev.holiday_kind !== "restricted_holiday" &&
                      ev.holiday_kind !== "school_event" &&
                      ev.holiday_kind !== "exam_prep";
                    const dotCls = isGH
                      ? "bg-rose-500"
                      : ev.event_type === "exam"
                        ? "bg-sky-500"
                        : ev.is_optional || ev.holiday_kind === "restricted_holiday"
                          ? "bg-amber-500"
                          : "bg-emerald-500";
                    return <span key={ev.id} className={`h-1.5 w-1.5 rounded-full ${dotCls}`} />;
                  })}
                </div>
              )}

              {/* Full event chips on tablet & desktop (>= sm) */}
              <div className="hidden space-y-0.5 overflow-hidden sm:block">
                {dayEvents.slice(0, 3).map((ev) => {
                  const isGH =
                    ev.event_type === "holiday" &&
                    !ev.is_optional &&
                    ev.holiday_kind !== "restricted_holiday" &&
                    ev.holiday_kind !== "school_event" &&
                    ev.holiday_kind !== "exam_prep";
                  const isRH =
                    ev.event_type === "holiday" &&
                    (ev.is_optional || ev.holiday_kind === "restricted_holiday");
                  const isSchool =
                    ev.event_type === "holiday" &&
                    (ev.holiday_kind === "school_event" ||
                      ev.holiday_kind === "exam_prep" ||
                      ev.holiday_kind === "vacation");

                  const cls = isGH
                    ? "bg-rose-100 text-rose-800 dark:bg-rose-950/60 dark:text-rose-200"
                    : isRH
                      ? "border border-dashed border-amber-400 bg-amber-50 text-amber-800 dark:bg-amber-950/40 dark:text-amber-200"
                      : isSchool
                        ? "bg-emerald-100 text-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-200"
                        : ev.event_type === "exam"
                          ? "bg-sky-100 text-sky-800 dark:bg-sky-950/60 dark:text-sky-200"
                          : "bg-teal-100 text-teal-800 dark:bg-teal-950/60 dark:text-teal-200";

                  return (
                    <div
                      key={ev.id}
                      className={`truncate rounded px-1 py-0.5 text-[10px] font-medium leading-tight ${cls}`}
                      title={`${ev.title} (${ev.meta})`}
                    >
                      {ev.title}
                    </div>
                  );
                })}
                {dayEvents.length > 3 && (
                  <div className="px-1 text-[9px] font-medium text-[var(--text-muted)]">
                    +{dayEvents.length - 3} more
                  </div>
                )}
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
};
