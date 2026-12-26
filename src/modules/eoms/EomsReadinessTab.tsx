import React, { useEffect, useState } from "react";
import { AlertCircle, CheckCircle2, ArrowRight } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type { EomsTabId } from "@/store/appStore";

interface ClauseItem {
  id: string;
  label: string;
  satisfied: boolean;
  count: number;
  target_tab: string;
}

interface ClauseMetric {
  clause: string;
  title: string;
  score_pct: number;
  items: ClauseItem[];
}

interface ReadinessData {
  overall_score_pct?: number;
  clauses?: ClauseMetric[];
  top_blockers?: string[];
  open_capa_count?: number;
  open_major_nc_count?: number;
}

export const EomsReadinessTab: React.FC<{
  academicYear: string;
  onNavigateTab: (tab: EomsTabId) => void;
}> = ({ academicYear, onNavigateTab }) => {
  const [data, setData] = useState<ReadinessData>({});

  useEffect(() => {
    tauriApi
      .eomsGetReadinessReport(academicYear)
      .then((res) => setData(res as ReadinessData))
      .catch(() => {});
  }, [academicYear]);

  const score = data.overall_score_pct ?? 0;
  const clauses = data.clauses ?? [];
  const blockers = data.top_blockers ?? [];

  return (
    <div className="space-y-4">
      <div className="grid gap-3 sm:grid-cols-3">
        <SurfaceCard className="p-4">
          <div className="text-xs font-medium text-[var(--text-secondary)]">
            Overall Readiness
          </div>
          <div className="mt-1 text-3xl font-semibold tabular-nums text-[var(--accent-primary)]">
            {score}%
          </div>
          <div className="mt-2 h-2 w-full rounded bg-[var(--bg-hover)]">
            <div
              className="h-2 rounded bg-[var(--accent-primary)] transition-all"
              style={{ width: `${Math.min(100, Math.max(0, score))}%` }}
            />
          </div>
        </SurfaceCard>

        <SurfaceCard className="p-4">
          <div className="text-xs font-medium text-[var(--text-secondary)]">Open CAPAs</div>
          <div className="mt-1 text-3xl font-semibold tabular-nums">{data.open_capa_count ?? 0}</div>
          <button
            type="button"
            onClick={() => onNavigateTab("improvement")}
            className="mt-2 inline-flex items-center gap-1 whitespace-nowrap text-xs font-medium text-[var(--accent-primary)] hover:underline"
          >
            CAPA Board <ArrowRight className="h-3 w-3" />
          </button>
        </SurfaceCard>

        <SurfaceCard className="p-4">
          <div className="text-xs font-medium text-[var(--text-secondary)]">Open Major NCs</div>
          <div className="mt-1 text-3xl font-semibold tabular-nums">{data.open_major_nc_count ?? 0}</div>
          <button
            type="button"
            onClick={() => onNavigateTab("audit")}
            className="mt-2 inline-flex items-center gap-1 whitespace-nowrap text-xs font-medium text-[var(--accent-primary)] hover:underline"
          >
            Internal Audit <ArrowRight className="h-3 w-3" />
          </button>
        </SurfaceCard>
      </div>

      {blockers.length > 0 && (
        <SurfaceCard className="p-4">
          <h3 className="text-sm font-semibold">Priority Audit Blockers</h3>
          <ul className="mt-2 space-y-1 text-xs text-[var(--text-secondary)]">
            {blockers.map((b) => (
              <li key={b} className="flex items-center gap-2">
                <AlertCircle className="h-3.5 w-3.5 shrink-0 text-amber-600" />
                <span>{b}</span>
              </li>
            ))}
          </ul>
        </SurfaceCard>
      )}

      <div className="grid gap-4 md:grid-cols-2">
        {clauses.map((c) => (
          <SurfaceCard key={c.clause} className="p-4">
            <div className="flex items-center justify-between">
              <div>
                <div className="text-xs font-semibold text-[var(--accent-primary)]">{c.clause}</div>
                <div className="text-sm font-medium">{c.title}</div>
              </div>
              <span className="text-sm font-semibold">{c.score_pct}%</span>
            </div>
            <div className="mt-2 h-1.5 w-full rounded bg-[var(--bg-hover)]">
              <div
                className="h-1.5 rounded bg-[var(--accent-primary)]"
                style={{ width: `${c.score_pct}%` }}
              />
            </div>
            <ul className="mt-3 space-y-1.5">
              {c.items.map((item) => (
                <li key={item.id}>
                  <button
                    type="button"
                    onClick={() => onNavigateTab(item.target_tab as EomsTabId)}
                    className="flex w-full items-center justify-between rounded px-2 py-1 text-left text-xs hover:bg-[var(--bg-hover)]"
                  >
                    <span className="flex items-center gap-2">
                      {item.satisfied ? (
                        <CheckCircle2 className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                      ) : (
                        <AlertCircle className="h-3.5 w-3.5 text-amber-600" />
                      )}
                      {item.label}
                    </span>
                    <span className="text-[var(--text-muted)]">{item.count}</span>
                  </button>
                </li>
              ))}
            </ul>
          </SurfaceCard>
        ))}
      </div>
    </div>
  );
};
