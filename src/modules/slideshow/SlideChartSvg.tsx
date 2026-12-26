import React from "react";
import type { ChartDataSpec, SlideThemeOption } from "./slideBridge";

const PALETTE = ["#2563EB", "#0EA5E9", "#10B981", "#F59E0B", "#EF4444", "#0D9488"];

interface SlideChartSvgProps {
  spec: ChartDataSpec;
  theme: SlideThemeOption;
}

export const SlideChartSvg: React.FC<SlideChartSvgProps> = ({ spec, theme }) => {
  const w = 520;
  const h = 300;
  const padL = 48;
  const padR = 20;
  const padT = 40;
  const padB = 46;
  const plotW = w - padL - padR;
  const plotH = h - padT - padB;

  const categories = spec.categories.length > 0 ? spec.categories : ["A", "B", "C", "D"];
  const series =
    spec.series.length > 0
      ? spec.series
      : [{ name: "Series 1", values: [40, 65, 52, 80] }];
  const allVals = series.flatMap((s) => s.values);
  const maxVal = Math.max(1, ...allVals, 0);
  const colorFor = (i: number, override?: string | null) =>
    override || (i === 0 ? theme.accent : PALETTE[i % PALETTE.length]);

  const ct = spec.chart_type.toLowerCase();

  const renderLegend = () => (
    <g transform={`translate(${padL}, ${h - 14})`}>
      {series.slice(0, 4).map((s, i) => (
        <g key={i} transform={`translate(${i * 110}, 0)`}>
          <rect width="10" height="10" rx="2" y="-8" fill={colorFor(i, s.color)} />
          <text x="14" y="0" fontSize="11" fill={theme.fg} opacity="0.8">
            {s.name.slice(0, 14)}
          </text>
        </g>
      ))}
    </g>
  );

  const renderPie = (isDoughnut: boolean) => {
    const vals = series[0]?.values ?? [];
    const total = Math.max(1, vals.reduce((a, b) => a + Math.max(0, b), 0));
    const cx = w / 2 - 40;
    const cy = padT + plotH / 2;
    const r = Math.min(plotW, plotH) * 0.42;
    let angle = -Math.PI / 2;

    return (
      <g>
        {vals.map((v, i) => {
          const frac = Math.max(0, v) / total;
          const next = angle + frac * Math.PI * 2;
          const x1 = cx + r * Math.cos(angle);
          const y1 = cy + r * Math.sin(angle);
          const x2 = cx + r * Math.cos(next);
          const y2 = cy + r * Math.sin(next);
          const large = frac > 0.5 ? 1 : 0;
          const d = `M ${cx} ${cy} L ${x1} ${y1} A ${r} ${r} 0 ${large} 1 ${x2} ${y2} Z`;
          angle = next;
          return <path key={i} d={d} fill={PALETTE[i % PALETTE.length]} stroke="#fff" strokeWidth="2" />;
        })}
        {isDoughnut && <circle cx={cx} cy={cy} r={r * 0.52} fill={theme.bg} />}
        {categories.slice(0, 6).map((cat, i) => (
          <g key={i} transform={`translate(${cx + r + 28}, ${padT + 20 + i * 22})`}>
            <rect width="10" height="10" rx="2" y="-8" fill={PALETTE[i % PALETTE.length]} />
            <text x="16" y="0" fontSize="11" fill={theme.fg}>
              {cat.slice(0, 12)} ({Math.round(((vals[i] ?? 0) / total) * 100)}%)
            </text>
          </g>
        ))}
      </g>
    );
  };

  const renderGrid = () => (
    <g>
      {[0, 0.25, 0.5, 0.75, 1].map((t) => {
        const y = padT + plotH * (1 - t);
        return (
          <g key={t}>
            <line x1={padL} y1={y} x2={w - padR} y2={y} stroke={theme.fg} strokeOpacity="0.12" />
            <text x={padL - 6} y={y + 4} textAnchor="end" fontSize="10" fill={theme.fg} opacity="0.6">
              {Math.round(maxVal * t)}
            </text>
          </g>
        );
      })}
    </g>
  );

  const renderBody = () => {
    if (ct === "pie") return renderPie(false);
    if (ct === "doughnut") return renderPie(true);

    if (ct.includes("bar")) {
      const rowH = plotH / categories.length;
      const barH = Math.max(6, (rowH * 0.7) / series.length);
      return (
        <g>
          {categories.map((cat, ci) => (
            <g key={ci}>
              <text
                x={padL - 8}
                y={padT + ci * rowH + rowH / 2 + 4}
                textAnchor="end"
                fontSize="11"
                fill={theme.fg}
              >
                {cat.slice(0, 8)}
              </text>
              {series.map((s, si) => {
                const v = Math.max(0, s.values[ci] ?? 0);
                const bw = (v / maxVal) * plotW;
                return (
                  <rect
                    key={si}
                    x={padL}
                    y={padT + ci * rowH + rowH * 0.15 + si * barH}
                    width={bw}
                    height={barH - 2}
                    rx="2"
                    fill={colorFor(si, s.color)}
                  />
                );
              })}
            </g>
          ))}
          {renderLegend()}
        </g>
      );
    }

    if (ct === "line" || ct === "area") {
      const stepX = categories.length > 1 ? plotW / (categories.length - 1) : plotW;
      return (
        <g>
          {renderGrid()}
          {series.map((s, si) => {
            const pts = categories.map((_, ci) => {
              const x = padL + ci * stepX;
              const y = padT + plotH * (1 - Math.max(0, s.values[ci] ?? 0) / maxVal);
              return `${x},${y}`;
            });
            const fillD = `M ${padL},${padT + plotH} L ${pts.join(" L ")} L ${padL + (categories.length - 1) * stepX},${padT + plotH} Z`;
            return (
              <g key={si}>
                {ct === "area" && (
                  <path d={fillD} fill={colorFor(si, s.color)} fillOpacity="0.2" />
                )}
                <polyline
                  points={pts.join(" ")}
                  fill="none"
                  stroke={colorFor(si, s.color)}
                  strokeWidth="3"
                  strokeLinejoin="round"
                />
                {categories.map((_, ci) => {
                  const x = padL + ci * stepX;
                  const y = padT + plotH * (1 - Math.max(0, s.values[ci] ?? 0) / maxVal);
                  return <circle key={ci} cx={x} cy={y} r="4" fill={colorFor(si, s.color)} />;
                })}
              </g>
            );
          })}
          {categories.map((cat, ci) => (
            <text
              key={ci}
              x={padL + ci * stepX}
              y={padT + plotH + 16}
              textAnchor="middle"
              fontSize="11"
              fill={theme.fg}
            >
              {cat.slice(0, 8)}
            </text>
          ))}
          {renderLegend()}
        </g>
      );
    }

    if (ct === "scatter") {
      return (
        <g>
          {renderGrid()}
          {series.map((s, si) =>
            s.values.map((v, ci) => {
              const x = padL + ((ci + 0.5) / Math.max(1, s.values.length)) * plotW;
              const y = padT + plotH * (1 - Math.max(0, v) / maxVal);
              return <circle key={`${si}-${ci}`} cx={x} cy={y} r="6" fill={colorFor(si, s.color)} opacity="0.85" />;
            })
          )}
          {renderLegend()}
        </g>
      );
    }

    if (ct === "radar") {
      const cx = w / 2;
      const cy = padT + plotH / 2;
      const r = Math.min(plotW, plotH) * 0.44;
      const n = Math.max(3, categories.length);
      const pt = (idx: number, frac: number) => {
        const a = -Math.PI / 2 + (idx * 2 * Math.PI) / n;
        return `${cx + r * frac * Math.cos(a)},${cy + r * frac * Math.sin(a)}`;
      };
      return (
        <g>
          {[0.25, 0.5, 0.75, 1].map((f) => (
            <polygon
              key={f}
              points={Array.from({ length: n }, (_, i) => pt(i, f)).join(" ")}
              fill="none"
              stroke={theme.fg}
              strokeOpacity="0.16"
            />
          ))}
          {series.map((s, si) => (
            <polygon
              key={si}
              points={Array.from({ length: n }, (_, i) => pt(i, Math.max(0, s.values[i] ?? 0) / maxVal)).join(" ")}
              fill={colorFor(si, s.color)}
              fillOpacity="0.22"
              stroke={colorFor(si, s.color)}
              strokeWidth="2.5"
            />
          ))}
          {categories.slice(0, n).map((cat, i) => {
            const [x, y] = pt(i, 1.15).split(",");
            return (
              <text key={i} x={x} y={y} textAnchor="middle" fontSize="10" fill={theme.fg}>
                {cat.slice(0, 8)}
              </text>
            );
          })}
        </g>
      );
    }

    if (ct === "funnel") {
      const vals = series[0]?.values ?? [];
      const rowH = plotH / Math.max(1, vals.length);
      return (
        <g>
          {vals.map((v, i) => {
            const fw = Math.max(40, (Math.max(0, v) / maxVal) * plotW * 0.9);
            const x = padL + (plotW - fw) / 2;
            const y = padT + i * rowH + 3;
            return (
              <g key={i}>
                <rect x={x} y={y} width={fw} height={rowH - 6} rx="4" fill={PALETTE[i % PALETTE.length]} />
                <text x={padL + plotW / 2} y={y + (rowH - 6) / 2 + 4} textAnchor="middle" fontSize="11" fill="#fff" fontWeight="600">
                  {categories[i] ?? `Stage ${i + 1}`}: {v}
                </text>
              </g>
            );
          })}
        </g>
      );
    }

    if (ct === "treemap") {
      const vals = series[0]?.values ?? [];
      const total = Math.max(1, vals.reduce((a, b) => a + Math.max(0, b), 0));
      let curX = padL;
      return (
        <g>
          {vals.map((v, i) => {
            const tw = (Math.max(0, v) / total) * plotW;
            const x = curX;
            curX += tw;
            return (
              <g key={i}>
                <rect x={x + 1} y={padT + 2} width={Math.max(2, tw - 2)} height={plotH - 4} rx="4" fill={PALETTE[i % PALETTE.length]} />
                {tw > 46 && (
                  <text x={x + tw / 2} y={padT + plotH / 2 + 4} textAnchor="middle" fontSize="11" fill="#fff" fontWeight="600">
                    {categories[i] ?? ""}
                  </text>
                )}
              </g>
            );
          })}
        </g>
      );
    }

    // Default: columnClustered / histogram / waterfall
    const colW = plotW / categories.length;
    const barW = Math.max(8, (colW * 0.68) / series.length);
    return (
      <g>
        {renderGrid()}
        {categories.map((cat, ci) => (
          <g key={ci}>
            {series.map((s, si) => {
              const v = Math.max(0, s.values[ci] ?? 0);
              const bh = (v / maxVal) * plotH;
              const bx = padL + ci * colW + colW * 0.16 + si * barW;
              const by = padT + plotH - bh;
              return (
                <g key={si}>
                  <rect x={bx} y={by} width={barW - 2} height={bh} rx="2" fill={colorFor(si, s.color)} />
                  <text x={bx + (barW - 2) / 2} y={by - 4} textAnchor="middle" fontSize="9" fill={theme.fg} opacity="0.7">
                    {v}
                  </text>
                </g>
              );
            })}
            <text
              x={padL + ci * colW + colW / 2}
              y={padT + plotH + 16}
              textAnchor="middle"
              fontSize="11"
              fill={theme.fg}
            >
              {cat.slice(0, 10)}
            </text>
          </g>
        ))}
        {renderLegend()}
      </g>
    );
  };

  return (
    <svg
      viewBox={`0 0 ${w} ${h}`}
      preserveAspectRatio="xMidYMid meet"
      className="h-full w-full select-none rounded-md border border-slate-200/70 bg-white/90"
      aria-label={spec.title || "Slide chart"}
    >
      <text x={w / 2} y={24} textAnchor="middle" fontSize="14" fontWeight="700" fill={theme.fg}>
        {spec.title || "Chart"}
      </text>
      {renderBody()}
    </svg>
  );
};
