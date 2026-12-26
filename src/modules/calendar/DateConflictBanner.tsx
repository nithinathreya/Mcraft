import React, { useEffect, useState } from "react";
import { AlertTriangle } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";

interface DateConflictBannerProps {
  date?: string | null;
  classId?: string;
}

/**
 * Non-blocking amber conflict warning banner usable inside Exam/Test and
 * Assignment creation forms whenever a chosen date falls on a Sunday,
 * off-Saturday, or Indian Gazetted Holiday / Vacation.
 */
export const DateConflictBanner: React.FC<DateConflictBannerProps> = ({ date, classId }) => {
  const [warning, setWarning] = useState<string | null>(null);

  useEffect(() => {
    const clean = (date ?? "").trim().slice(0, 10);
    if (clean.length !== 10) {
      setWarning(null);
      return;
    }
    let cancelled = false;
    tauriApi
      .checkAcademicDateConflict(clean, classId)
      .then((res) => {
        if (!cancelled) setWarning(res?.warning_message ?? null);
      })
      .catch(() => {
        if (!cancelled) setWarning(null);
      });
    return () => {
      cancelled = true;
    };
  }, [date, classId]);

  if (!warning) return null;
  return (
    <div className="flex items-start gap-2 rounded-[var(--radius-sm)] border border-amber-300 bg-amber-50 px-3 py-2 text-xs text-amber-900 dark:border-amber-800 dark:bg-amber-950/40 dark:text-amber-200">
      <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
      <span>{warning}</span>
    </div>
  );
};
