import React, { useCallback, useEffect, useRef, useState } from "react";
import { emit, listen } from "@tauri-apps/api/event";
import {
  ChevronLeft,
  ChevronRight,
  Clock,
  Grid,
  Minus,
  MousePointer2,
  PenTool,
  Plus,
  RotateCcw,
  Square,
} from "lucide-react";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import { SlideStageRenderer } from "./SlideStageRenderer";
import {
  flattenIrSlides,
  getMaxFragmentStep,
  type SlideDeckIr,
  type SlideIrEnvelope,
  type SlideSyncEvent,
} from "./slideBridge";

interface PresenterViewWindowProps {
  deckId: string;
  initialSlide?: number;
}

export const PresenterViewWindow: React.FC<PresenterViewWindowProps> = ({
  deckId,
  initialSlide = 0,
}) => {
  const [ir, setIr] = useState<SlideDeckIr | null>(null);
  const [slideIdx, setSlideIdx] = useState(initialSlide);
  const [fragmentStep, setFragmentStep] = useState(0);
  const [elapsedSec, setElapsedSec] = useState(0);
  const [tool, setTool] = useState<"none" | "pen" | "laser">("none");
  const [blackout, setBlackout] = useState<"none" | "black" | "white">("none");
  const [showGrid, setShowGrid] = useState(false);
  const [notesFontSize, setNotesFontSize] = useState(14);
  const [laserPos, setLaserPos] = useState<{ x: number; y: number } | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const drawingRef = useRef(false);

  const flatSlides = flattenIrSlides(ir);
  const curEntry = flatSlides[slideIdx];
  const nextEntry = flatSlides[slideIdx + 1];

  const clearInk = useCallback(() => {
    const c = canvasRef.current;
    if (!c) return;
    const ctx = c.getContext("2d");
    ctx?.clearRect(0, 0, c.width, c.height);
  }, []);

  useEffect(() => {
    const t = setInterval(() => setElapsedSec((s) => s + 1), 1000);
    return () => clearInterval(t);
  }, []);

  useEffect(() => {
    if (!deckId) return;
    tauriApi
      .slideIrLoad(deckId)
      .then((res) => setIr((res as unknown as SlideIrEnvelope).ir))
      .catch(() => {});
  }, [deckId]);

  useEffect(() => {
    clearInk();
  }, [slideIdx, clearInk]);

  const navigate = useCallback(
    (nextIdx: number, nextBlackout: "none" | "black" | "white" = blackout, nextFrag = 0) => {
      const total = Math.max(1, flatSlides.length);
      const clamped = Math.max(0, Math.min(total - 1, nextIdx));
      setSlideIdx(clamped);
      setFragmentStep(nextFrag);
      if (isTauriRuntime()) {
        const entry = flatSlides[clamped];
        emit("slideshow:navigate", {
          deckId,
          slideIndex: clamped,
          h: entry?.h ?? 0,
          v: entry?.v ?? 0,
          fragment: nextFrag,
          blackout: nextBlackout,
        }).catch(() => {});
      }
    },
    [blackout, deckId, flatSlides]
  );

  const toggleBlackout = useCallback(
    (target: "black" | "white") => {
      const next = blackout === target ? "none" : target;
      setBlackout(next);
      if (isTauriRuntime()) {
        emit("slideshow:navigate", {
          deckId,
          slideIndex: slideIdx,
          fragment: fragmentStep,
          blackout: next,
        }).catch(() => {});
      }
    },
    [blackout, deckId, slideIdx, fragmentStep]
  );

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlistenSync: (() => void) | undefined;
    let unlistenUpdated: (() => void) | undefined;
    listen<SlideSyncEvent>("slideshow:sync-state", (ev) => {
      if (ev.payload.deckId === deckId) {
        setSlideIdx(ev.payload.slideIndex);
        if (typeof ev.payload.fragment === "number") setFragmentStep(ev.payload.fragment);
        if (ev.payload.blackout) setBlackout(ev.payload.blackout);
      }
    }).then((fn) => {
      unlistenSync = fn;
    });
    listen<{ deckId: string }>("slideshow:ir-updated", (ev) => {
      if (ev.payload.deckId === deckId) {
        tauriApi
          .slideIrLoad(deckId)
          .then((res) => setIr((res as unknown as SlideIrEnvelope).ir))
          .catch(() => {});
      }
    }).then((fn) => {
      unlistenUpdated = fn;
    });
    return () => {
      unlistenSync?.();
      unlistenUpdated?.();
    };
  }, [deckId]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "ArrowRight" || e.key === " ") {
        const maxF = getMaxFragmentStep(curEntry?.slide);
        if (fragmentStep < maxF) {
          navigate(slideIdx, blackout, fragmentStep + 1);
        } else {
          navigate(slideIdx + 1, blackout, 0);
        }
      } else if (e.key === "ArrowLeft") {
        if (fragmentStep > 0) {
          navigate(slideIdx, blackout, fragmentStep - 1);
        } else {
          navigate(slideIdx - 1, blackout, 0);
        }
      } else if (e.key.toLowerCase() === "b") {
        toggleBlackout("black");
      } else if (e.key.toLowerCase() === "w") {
        toggleBlackout("white");
      } else if (e.key.toLowerCase() === "g" || e.key.toLowerCase() === "o") {
        setShowGrid((g) => !g);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [slideIdx, fragmentStep, blackout, curEntry?.slide, navigate, toggleBlackout]);

  const formatTime = (s: number) => {
    const m = Math.floor(s / 60);
    const sec = s % 60;
    return `${String(m).padStart(2, "0")}:${String(sec).padStart(2, "0")}`;
  };

  return (
    <div className="flex h-screen flex-col bg-slate-950 text-slate-100">
      <header className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 px-5 py-2.5 text-xs">
        <div className="flex items-center gap-3">
          <span className="font-semibold text-sky-400">MCraft Presenter View</span>
          <span className="inline-flex items-center gap-1 rounded bg-slate-800 px-2 py-0.5 font-mono">
            <Clock className="h-3.5 w-3.5" /> {formatTime(elapsedSec)}
          </span>
          <button
            type="button"
            onClick={() => setElapsedSec(0)}
            className="rounded p-1 hover:bg-slate-800"
            title="Reset Timer"
          >
            <RotateCcw className="h-3.5 w-3.5" />
          </button>
        </div>
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => setTool((t) => (t === "pen" ? "none" : "pen"))}
            className={`inline-flex items-center gap-1 rounded px-2.5 py-1 ${
              tool === "pen" ? "bg-sky-600 text-white" : "bg-slate-800 hover:bg-slate-700"
            }`}
          >
            <PenTool className="h-3.5 w-3.5" /> Pen
          </button>
          <button
            type="button"
            onClick={() => setTool((t) => (t === "laser" ? "none" : "laser"))}
            className={`inline-flex items-center gap-1 rounded px-2.5 py-1 ${
              tool === "laser" ? "bg-rose-600 text-white" : "bg-slate-800 hover:bg-slate-700"
            }`}
          >
            <MousePointer2 className="h-3.5 w-3.5" /> Laser
          </button>
          <button
            type="button"
            onClick={() => toggleBlackout("black")}
            className={`inline-flex items-center gap-1 rounded px-2.5 py-1 ${
              blackout === "black" ? "bg-amber-600 text-white" : "bg-slate-800 hover:bg-slate-700"
            }`}
            title="Black Screen (B)"
          >
            <Square className="h-3 w-3 fill-current" /> B
          </button>
          <button
            type="button"
            onClick={() => toggleBlackout("white")}
            className={`inline-flex items-center gap-1 rounded px-2.5 py-1 ${
              blackout === "white" ? "bg-slate-200 text-slate-900" : "bg-slate-800 hover:bg-slate-700"
            }`}
            title="White Screen (W)"
          >
            W
          </button>
          <button
            type="button"
            onClick={() => setShowGrid((g) => !g)}
            className={`inline-flex items-center gap-1 rounded px-2.5 py-1 ${
              showGrid ? "bg-sky-600 text-white" : "bg-slate-800 hover:bg-slate-700"
            }`}
            title="Overview Grid (O/G)"
          >
            <Grid className="h-3.5 w-3.5" /> Grid
          </button>
          <button
            type="button"
            onClick={clearInk}
            className="rounded bg-slate-800 px-2 py-1 hover:bg-slate-700"
          >
            Clear Ink
          </button>
        </div>
      </header>

      {showGrid ? (
        <div className="grid flex-1 grid-cols-2 gap-4 overflow-y-auto p-6 md:grid-cols-4">
          {flatSlides.map((entry, idx) => (
            <button
              key={entry.slide.id}
              type="button"
              onClick={() => {
                navigate(idx);
                setShowGrid(false);
              }}
              className={`rounded-lg border p-2 text-left transition ${
                idx === slideIdx
                  ? "border-sky-400 bg-slate-800"
                  : "border-slate-800 bg-slate-900 hover:border-slate-600"
              }`}
            >
              <SlideStageRenderer
                deckId={deckId}
                slide={entry.slide}
                themeId={ir?.theme_id}
                mode="thumbnail"
              />
              <p className="mt-1 truncate text-[11px] text-slate-300">
                {entry.h + 1}.{entry.v + 1} {entry.slide.title || "Untitled"}
              </p>
            </button>
          ))}
        </div>
      ) : (
        <div className="grid min-h-0 flex-1 grid-cols-1 gap-4 p-5 lg:grid-cols-12">
          <div className="flex min-h-0 flex-col lg:col-span-8">
            <div
              className="relative flex-1 overflow-hidden rounded-lg border border-slate-700 bg-black p-2"
              onMouseMove={(e) => {
                if (tool === "laser") {
                  const r = e.currentTarget.getBoundingClientRect();
                  setLaserPos({
                    x: ((e.clientX - r.left) / r.width) * 100,
                    y: ((e.clientY - r.top) / r.height) * 100,
                  });
                }
              }}
              onMouseLeave={() => setLaserPos(null)}
            >
              <SlideStageRenderer
                deckId={deckId}
                slide={curEntry?.slide ?? null}
                themeId={ir?.theme_id}
                mode="present"
                activeFragment={fragmentStep}
                blackout={blackout}
              />
              <canvas
                ref={canvasRef}
                width={1280}
                height={720}
                className={`absolute inset-0 h-full w-full ${
                  tool === "pen" ? "pointer-events-auto cursor-crosshair" : "pointer-events-none"
                }`}
                onMouseDown={(e) => {
                  if (tool !== "pen") return;
                  drawingRef.current = true;
                  const c = canvasRef.current;
                  if (!c) return;
                  const r = c.getBoundingClientRect();
                  const ctx = c.getContext("2d");
                  if (!ctx) return;
                  ctx.strokeStyle = "#EF4444";
                  ctx.lineWidth = 4;
                  ctx.lineCap = "round";
                  ctx.beginPath();
                  ctx.moveTo(((e.clientX - r.left) / r.width) * c.width, ((e.clientY - r.top) / r.height) * c.height);
                }}
                onMouseMove={(e) => {
                  if (!drawingRef.current || tool !== "pen") return;
                  const c = canvasRef.current;
                  if (!c) return;
                  const r = c.getBoundingClientRect();
                  const ctx = c.getContext("2d");
                  if (!ctx) return;
                  ctx.lineTo(((e.clientX - r.left) / r.width) * c.width, ((e.clientY - r.top) / r.height) * c.height);
                  ctx.stroke();
                }}
                onMouseUp={() => {
                  drawingRef.current = false;
                }}
                onMouseLeave={() => {
                  drawingRef.current = false;
                }}
              />
              {laserPos && tool === "laser" && (
                <div
                  className="pointer-events-none absolute h-4 w-4 -translate-x-1/2 -translate-y-1/2 rounded-full bg-rose-500 shadow-[0_0_16px_6px_rgba(244,63,94,0.8)]"
                  style={{ left: `${laserPos.x}%`, top: `${laserPos.y}%` }}
                />
              )}
            </div>
            <div className="mt-3 flex items-center justify-between text-xs">
              <button
                type="button"
                disabled={slideIdx <= 0 && fragmentStep <= 0}
                onClick={() => {
                  if (fragmentStep > 0) {
                    navigate(slideIdx, blackout, fragmentStep - 1);
                  } else {
                    const prevIdx = Math.max(0, slideIdx - 1);
                    navigate(prevIdx, blackout, getMaxFragmentStep(flatSlides[prevIdx]?.slide));
                  }
                }}
                className="inline-flex items-center gap-1 rounded bg-slate-800 px-3 py-1.5 hover:bg-slate-700 disabled:opacity-40"
              >
                <ChevronLeft className="h-4 w-4" /> Prev
              </button>
              <span className="font-mono text-slate-300">
                Slide {slideIdx + 1} / {Math.max(1, flatSlides.length)}
                {getMaxFragmentStep(curEntry?.slide) > 0
                  ? ` • Step ${fragmentStep}/${getMaxFragmentStep(curEntry?.slide)}`
                  : ""}
              </span>
              <button
                type="button"
                disabled={slideIdx >= flatSlides.length - 1 && fragmentStep >= getMaxFragmentStep(curEntry?.slide)}
                onClick={() => {
                  const maxF = getMaxFragmentStep(curEntry?.slide);
                  if (fragmentStep < maxF) {
                    navigate(slideIdx, blackout, fragmentStep + 1);
                  } else {
                    navigate(Math.min(flatSlides.length - 1, slideIdx + 1), blackout, 0);
                  }
                }}
                className="inline-flex items-center gap-1 rounded bg-sky-600 px-3 py-1.5 text-white hover:bg-sky-500 disabled:opacity-40"
              >
                Next <ChevronRight className="h-4 w-4" />
              </button>
            </div>
          </div>

          <div className="flex min-h-0 flex-col gap-3 lg:col-span-4">
            <div className="rounded-lg border border-slate-800 bg-slate-900 p-3">
              <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-wide text-slate-400">
                Next Slide
              </div>
              {nextEntry ? (
                <SlideStageRenderer
                  deckId={deckId}
                  slide={nextEntry.slide}
                  themeId={ir?.theme_id}
                  mode="thumbnail"
                />
              ) : (
                <div className="flex aspect-video items-center justify-center rounded border border-dashed border-slate-700 text-xs text-slate-500">
                  End of presentation
                </div>
              )}
            </div>
            <div className="flex min-h-0 flex-1 flex-col rounded-lg border border-slate-800 bg-slate-900 p-3">
              <div className="mb-2 flex items-center justify-between text-[11px] font-semibold uppercase tracking-wide text-slate-400">
                <span>Speaker Notes</span>
                <div className="flex items-center gap-1">
                  <button
                    type="button"
                    onClick={() => setNotesFontSize((s) => Math.max(11, s - 2))}
                    className="rounded bg-slate-800 p-1 hover:bg-slate-700"
                    title="Decrease notes font size"
                  >
                    <Minus className="h-3 w-3" />
                  </button>
                  <button
                    type="button"
                    onClick={() => setNotesFontSize((s) => Math.min(28, s + 2))}
                    className="rounded bg-slate-800 p-1 hover:bg-slate-700"
                    title="Increase notes font size"
                  >
                    <Plus className="h-3 w-3" />
                  </button>
                </div>
              </div>
              <div
                dir="auto"
                className="flex-1 overflow-y-auto whitespace-pre-wrap leading-relaxed text-slate-200"
                style={{ fontSize: `${notesFontSize}px` }}
              >
                {curEntry?.slide.notes || "No speaker notes for this slide."}
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
