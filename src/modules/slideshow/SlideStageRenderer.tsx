import React, { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import katex from "katex";
import { JsxGraphBoard } from "@/components/jsxgraph/JsxGraphBoard";
import { tauriApi } from "@/lib/tauriApi";
import { SlideChartSvg } from "./SlideChartSvg";
import "./slideTransitions.css";
import {
  getSlideThemeById,
  type AutoAnimatePair,
  type ChartDataSpec,
  type SlideElement,
  type SlideNode,
} from "./slideBridge";

export type SlideRenderMode = "edit" | "present" | "kiosk" | "scroll" | "thumbnail";

interface SlideStageRendererProps {
  deckId?: string;
  slide: SlideNode | null;
  themeId?: string;
  mode: SlideRenderMode;
  activeFragment?: number;
  blackout?: "none" | "black" | "white";
  autoAnimatePairs?: AutoAnimatePair[];
  className?: string;
  children?: React.ReactNode;
}

const LOGICAL_W = 960;
const LOGICAL_H = 540;

const mediaDataUrlCache = new Map<string, string>();

export function useSlideMediaUrl(deckId?: string, relpath?: string | null): string | null {
  const key = deckId && relpath ? `${deckId}:${relpath}` : "";
  const [url, setUrl] = useState<string | null>(() =>
    key ? (mediaDataUrlCache.get(key) ?? null) : null
  );

  useEffect(() => {
    if (!deckId || !relpath) {
      setUrl(null);
      return;
    }
    const cacheKey = `${deckId}:${relpath}`;
    const cached = mediaDataUrlCache.get(cacheKey);
    if (cached) {
      setUrl(cached);
      return;
    }
    let cancelled = false;
    tauriApi
      .slideIrReadMediaDataUrl(deckId, relpath)
      .then((dataUrl) => {
        if (typeof dataUrl === "string" && dataUrl.startsWith("data:")) {
          mediaDataUrlCache.set(cacheKey, dataUrl);
          if (!cancelled) setUrl(dataUrl);
        }
      })
      .catch(() => {
        if (!cancelled) setUrl(null);
      });
    return () => {
      cancelled = true;
    };
  }, [deckId, relpath]);

  return url;
}

const SlidePictureContent: React.FC<{ deckId?: string; el: SlideElement }> = ({ deckId, el }) => {
  const url = useSlideMediaUrl(deckId, el.image_relpath);
  if (!url) {
    return (
      <div className="flex h-full w-full items-center justify-center rounded border border-dashed border-slate-300 bg-slate-100/70 px-2 text-center text-xs text-slate-500">
        {el.image_relpath ? "Loading image…" : "Picture placeholder"}
      </div>
    );
  }
  return (
    <img
      src={url}
      alt={el.text || "Slide image"}
      draggable={false}
      className="pointer-events-none h-full w-full select-none object-contain"
    />
  );
};

function parseLineRanges(spec?: string | null): Set<number> | null {
  if (!spec || !spec.trim()) return null;
  const set = new Set<number>();
  for (const part of spec.split(",")) {
    const trimmed = part.trim();
    if (trimmed.includes("-")) {
      const [a, b] = trimmed.split("-").map((n) => parseInt(n.trim(), 10));
      if (!Number.isNaN(a) && !Number.isNaN(b)) {
        for (let i = Math.min(a, b); i <= Math.max(a, b); i++) set.add(i);
      }
    } else {
      const n = parseInt(trimmed, 10);
      if (!Number.isNaN(n)) set.add(n);
    }
  }
  return set.size > 0 ? set : null;
}

function renderLatexSafe(raw: string): string {
  const cleaned = raw.trim().replace(/^\$\$|\$\$$/g, "").replace(/^\$|\$$/g, "");
  try {
    return katex.renderToString(cleaned, {
      displayMode: raw.trim().startsWith("$$"),
      throwOnError: false,
      strict: false,
    });
  } catch {
    return raw;
  }
}

function shapeBorderRadius(preset?: string | null): string {
  switch (preset) {
    case "ellipse":
      return "9999px";
    case "roundRect":
      return "14px";
    default:
      return "6px";
  }
}

const SVG_SHAPE_PATHS: Record<string, string> = {
  triangle: "M 50 4 L 96 94 L 4 94 Z",
  diamond: "M 50 4 L 96 50 L 50 96 L 4 50 Z",
  rightArrow: "M 4 30 L 62 30 L 62 12 L 96 50 L 62 88 L 62 70 L 4 70 Z",
  leftArrow: "M 96 30 L 38 30 L 38 12 L 4 50 L 38 88 L 38 70 L 96 70 Z",
  upArrow: "M 30 96 L 30 38 L 12 38 L 50 4 L 88 38 L 70 38 L 70 96 Z",
  downArrow: "M 30 4 L 30 62 L 12 62 L 50 96 L 88 62 L 70 62 L 70 4 Z",
  star5: "M 50 4 L 62 36 L 96 36 L 68 57 L 79 92 L 50 71 L 21 92 L 32 57 L 4 36 L 38 36 Z",
  hexagon: "M 24 8 L 76 8 L 96 50 L 76 92 L 24 92 L 4 50 Z",
  pentagon: "M 50 6 L 94 38 L 78 92 L 22 92 L 6 38 Z",
  parallelogram: "M 22 10 L 96 10 L 78 90 L 4 90 Z",
  callout: "M 8 8 H 92 V 72 H 44 L 24 94 L 28 72 H 8 Z",
  cloud:
    "M 26 76 C 12 76 4 66 6 54 C 8 43 18 37 26 38 C 30 22 46 14 60 22 C 66 16 78 18 82 28 C 92 30 96 42 94 54 C 92 67 82 76 70 76 Z",
};

const DEFAULT_SAMPLE_CHART: ChartDataSpec = {
  chart_type: "columnClustered",
  title: "Chart",
  categories: ["Q1", "Q2", "Q3", "Q4"],
  series: [{ name: "Series 1", values: [42, 68, 54, 86] }],
};

export const SlideStageRenderer: React.FC<SlideStageRendererProps> = ({
  deckId,
  slide,
  themeId,
  mode,
  activeFragment = 999,
  blackout = "none",
  autoAnimatePairs = [],
  className = "",
  children,
}) => {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [scale, setScale] = useState(1);
  const [zoomOrigin, setZoomOrigin] = useState<{ x: number; y: number } | null>(null);
  const [flipReady, setFlipReady] = useState(true);

  const bgImageUrl = useSlideMediaUrl(deckId, slide?.background_image_relpath);

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const update = () => {
      const r = el.getBoundingClientRect();
      if (r.width > 0 && r.height > 0) {
        setScale(Math.min(r.width / LOGICAL_W, r.height / LOGICAL_H));
      }
    };
    update();
    if (typeof ResizeObserver !== "undefined") {
      const ro = new ResizeObserver(update);
      ro.observe(el);
      return () => ro.disconnect();
    }
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);

  // 2-frame FLIP Auto-Animate: render inverse delta on frame 0, then transition to identity
  useLayoutEffect(() => {
    if (autoAnimatePairs.length === 0 || mode === "thumbnail" || mode === "edit") {
      setFlipReady(true);
      return;
    }
    setFlipReady(false);
    let raf = 0;
    raf = requestAnimationFrame(() => {
      raf = requestAnimationFrame(() => setFlipReady(true));
    });
    return () => cancelAnimationFrame(raf);
  }, [slide?.id, autoAnimatePairs, mode]);

  const theme = useMemo(() => getSlideThemeById(themeId), [themeId]);
  const elements = useMemo(() => {
    if (!slide) return [];
    return [...slide.elements].sort((a, b) => a.z_index - b.z_index);
  }, [slide]);

  const pairMap = useMemo(() => {
    const map = new Map<string, AutoAnimatePair>();
    for (const p of autoAnimatePairs) map.set(p.to_id, p);
    return map;
  }, [autoAnimatePairs]);

  const handleAltZoom = (ev: React.MouseEvent<HTMLDivElement>) => {
    if (mode !== "present" || !ev.altKey) return;
    ev.stopPropagation();
    if (zoomOrigin) {
      setZoomOrigin(null);
      return;
    }
    const r = ev.currentTarget.getBoundingClientRect();
    setZoomOrigin({
      x: ((ev.clientX - r.left) / r.width) * 100,
      y: ((ev.clientY - r.top) / r.height) * 100,
    });
  };

  if (blackout !== "none" && (mode === "present" || mode === "kiosk")) {
    return (
      <div
        className={`relative aspect-video w-full rounded-[var(--radius-md)] ${blackout === "white" ? "bg-white" : "bg-black"} ${className}`}
        aria-label={blackout === "white" ? "Whiteout screen" : "Blackout screen"}
      />
    );
  }

  const bgColor = slide?.background_color || theme.bg;
  const showAllFragments = mode === "edit" || mode === "thumbnail" || mode === "scroll";
  const transName = slide?.transition && slide.transition !== "none" ? slide.transition : "";
  const transClass =
    (mode === "present" || mode === "kiosk") && autoAnimatePairs.length === 0 && transName
      ? `mcraft-trans-${transName}`
      : "";

  return (
    <div
      ref={containerRef}
      onClick={handleAltZoom}
      className={`relative aspect-video w-full overflow-hidden rounded-[var(--radius-md)] border border-[var(--border-default)] shadow-sm ${
        zoomOrigin ? "cursor-zoom-out" : ""
      } ${className}`}
      style={{ backgroundColor: bgColor }}
    >
      <div
        key={mode === "present" || mode === "kiosk" ? slide?.id : undefined}
        className={`absolute left-1/2 top-1/2 origin-center ${transClass}`}
        style={{
          width: `${LOGICAL_W}px`,
          height: `${LOGICAL_H}px`,
          transform: zoomOrigin
            ? `translate(-50%, -50%) scale(${scale * 1.9})`
            : `translate(-50%, -50%) scale(${scale})`,
          transformOrigin: zoomOrigin ? `${zoomOrigin.x}% ${zoomOrigin.y}%` : "center center",
          transition: "transform 320ms cubic-bezier(0.26, 0.86, 0.44, 0.985)",
          backgroundColor: bgColor,
        }}
      >
        {/* Background Image Layer */}
        {bgImageUrl && (
          <img
            src={bgImageUrl}
            alt=""
            draggable={false}
            className="pointer-events-none absolute inset-0 h-full w-full select-none object-cover"
            style={{ opacity: slide?.background_opacity ?? 1 }}
          />
        )}

        {elements.map((el: SlideElement) => {
          const [x, y, w, h] = el.rect;
          const fragVisible =
            showAllFragments || !el.fragment_order || el.fragment_order <= activeFragment;
          const pair = pairMap.get(el.id);
          const isHighlight =
            el.fragment_effect === "highlight" && el.fragment_order === activeFragment;
          const isStrike =
            el.fragment_effect === "strike" &&
            el.fragment_order != null &&
            el.fragment_order <= activeFragment &&
            !showAllFragments;

          const svgShapePath =
            el.kind === "shape" && el.shape_preset ? SVG_SHAPE_PATHS[el.shape_preset] : undefined;

          const transformVal = pair
            ? flipReady
              ? "translate(0px, 0px) scale(1, 1)"
              : `translate(${pair.dx}px, ${pair.dy}px) scale(${pair.scale_x}, ${pair.scale_y})`
            : !fragVisible && el.fragment_effect === "fade-up"
              ? "translateY(14px)"
              : !fragVisible && el.fragment_effect === "grow"
                ? "scale(0.9)"
                : el.rotation_deg
                  ? `rotate(${el.rotation_deg}deg)`
                  : undefined;

          const baseStyle: React.CSSProperties = {
            left: `${x}px`,
            top: `${y}px`,
            width: `${w}px`,
            height: `${h}px`,
            zIndex: el.z_index,
            color: isHighlight ? "#B45309" : el.text_color || theme.fg,
            backgroundColor: svgShapePath ? undefined : el.fill_color || undefined,
            borderColor: svgShapePath ? undefined : el.stroke_color || undefined,
            borderWidth: !svgShapePath && el.stroke_color ? "2px" : undefined,
            borderStyle: !svgShapePath && el.stroke_color ? "solid" : undefined,
            borderRadius: el.kind === "shape" ? shapeBorderRadius(el.shape_preset) : "4px",
            fontSize: `${el.font_size ?? 22}px`,
            fontWeight: el.bold ? 700 : 400,
            fontStyle: el.italic ? "italic" : "normal",
            textDecoration: el.underline ? "underline" : isStrike ? "line-through" : "none",
            textAlign: (el.align as React.CSSProperties["textAlign"]) || "left",
            opacity: fragVisible ? (el.opacity ?? 1) : 0,
            transform: transformVal,
            transformOrigin: pair ? "top left" : "center center",
            transition:
              pair && !flipReady
                ? "none"
                : "opacity 280ms ease, transform 480ms cubic-bezier(0.22, 1, 0.36, 1), color 200ms ease",
          };

          if (el.kind === "picture") {
            return (
              <div key={el.id} style={baseStyle} className="absolute overflow-hidden">
                <SlidePictureContent deckId={deckId} el={el} />
              </div>
            );
          }

          if (el.kind === "chart") {
            return (
              <div key={el.id} style={baseStyle} className="absolute overflow-hidden p-1">
                <SlideChartSvg spec={el.chart_data ?? DEFAULT_SAMPLE_CHART} theme={theme} />
              </div>
            );
          }

          if (el.kind === "jsxgraph" && el.jsxgraph_spec) {
            const isLive = mode === "present" || mode === "kiosk";
            if (isLive) {
              return (
                <div key={el.id} style={baseStyle} className="absolute overflow-hidden rounded-md shadow-sm">
                  <JsxGraphBoard
                    spec={el.jsxgraph_spec}
                    displayMode="interactive"
                    interactive
                    showToolbar
                    stopPropagation
                    height="100%"
                    className="h-full w-full"
                  />
                </div>
              );
            }
            return (
              <div
                key={el.id}
                style={baseStyle}
                className="relative absolute flex items-center justify-center overflow-hidden rounded-md border border-slate-200 bg-white p-1"
              >
                <span className="pointer-events-none absolute right-1.5 top-1.5 rounded bg-emerald-50 px-1.5 py-0.5 text-[9px] font-semibold uppercase text-emerald-700">
                  Interactive JSXGraph
                </span>
                {el.jsxgraph_fallback_svg ? (
                  <div
                    className="flex h-full w-full items-center justify-center [&_svg]:max-h-full [&_svg]:max-w-full"
                    dangerouslySetInnerHTML={{ __html: el.jsxgraph_fallback_svg }}
                  />
                ) : (
                  <span className="text-xs font-medium text-slate-500">
                    {el.jsxgraph_spec.title}
                  </span>
                )}
              </div>
            );
          }

          if (el.kind === "math" && el.text) {
            return (
              <div
                key={el.id}
                dir="ltr"
                style={baseStyle}
                className="absolute flex items-center justify-center overflow-hidden px-3 py-2"
                dangerouslySetInnerHTML={{ __html: renderLatexSafe(el.text) }}
              />
            );
          }

          if (el.kind === "code") {
            const lines = (el.text ?? "").split("\n");
            const activeRange =
              !showAllFragments && el.code_line_steps?.length && activeFragment > 0
                ? parseLineRanges(
                    el.code_line_steps[
                      Math.min(activeFragment - 1, el.code_line_steps.length - 1)
                    ]
                  )
                : null;
            return (
              <div
                key={el.id}
                dir="ltr"
                style={baseStyle}
                className="absolute overflow-auto rounded-md bg-slate-900 px-4 py-3 font-mono text-sm leading-relaxed text-slate-100"
              >
                {el.code_lang && (
                  <div className="mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                    {el.code_lang}
                  </div>
                )}
                {lines.map((ln, idx) => {
                  const lineNo = idx + 1;
                  const dimmed = activeRange && !activeRange.has(lineNo);
                  return (
                    <div
                      key={idx}
                      className={`whitespace-pre px-1 transition-opacity ${
                        dimmed ? "opacity-35" : "opacity-100"
                      }`}
                    >
                      <span className="mr-3 inline-block w-5 select-none text-right text-slate-500">
                        {lineNo}
                      </span>
                      {ln}
                    </div>
                  );
                })}
              </div>
            );
          }

          if (el.kind === "table" && el.table_cells?.length) {
            return (
              <div key={el.id} style={baseStyle} className="absolute overflow-hidden p-1">
                <table className="h-full w-full border-collapse text-sm">
                  <tbody>
                    {el.table_cells.map((row, ri) => (
                      <tr key={ri}>
                        {row.map((cell, ci) => (
                          <td
                            key={ci}
                            dir="auto"
                            className={`border border-slate-300 px-2 py-1 ${
                              ri === 0 ? "bg-black/5 font-semibold" : ""
                            }`}
                          >
                            {cell}
                          </td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            );
          }

          if (svgShapePath) {
            return (
              <div
                key={el.id}
                dir="auto"
                style={baseStyle}
                className="absolute flex items-center justify-center overflow-hidden"
              >
                <svg
                  viewBox="0 0 100 100"
                  preserveAspectRatio="none"
                  className="pointer-events-none absolute inset-0 h-full w-full"
                >
                  <path
                    d={svgShapePath}
                    fill={el.fill_color || `${theme.accent}22`}
                    stroke={el.stroke_color || theme.accent}
                    strokeWidth="2.5"
                    vectorEffect="non-scaling-stroke"
                  />
                </svg>
                <span className="relative z-10 whitespace-pre-wrap break-words px-4 py-2 text-center leading-snug">
                  {el.text ?? ""}
                </span>
              </div>
            );
          }

          return (
            <div
              key={el.id}
              dir="auto"
              style={baseStyle}
              className={`absolute overflow-hidden whitespace-pre-wrap break-words px-3 py-2 leading-snug ${
                el.kind === "shape" ? "flex items-center justify-center" : ""
              }`}
            >
              {el.text ?? ""}
            </div>
          );
        })}

        {children}
      </div>
    </div>
  );
};
