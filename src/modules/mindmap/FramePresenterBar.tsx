import React from "react";
import { ChevronLeft, ChevronRight, Pointer, X } from "lucide-react";

interface FramePresenterBarProps {
  frameCount: number;
  frameIndex: number;
  onPrev: () => void;
  onNext: () => void;
  onLaser?: () => void;
  onExit: () => void;
}

export const FramePresenterBar: React.FC<FramePresenterBarProps> = ({
  frameCount,
  frameIndex,
  onPrev,
  onNext,
  onLaser,
  onExit,
}) => (
  <div className="absolute bottom-4 left-1/2 -translate-x-1/2 z-40 flex items-center gap-2 px-4 py-2 rounded-full bg-slate-900/90 text-white shadow-xl border border-slate-700 text-xs backdrop-blur-md">
    <span className="font-semibold text-[var(--accent-primary)]">
      {frameCount > 0 ? `Frame ${frameIndex + 1} / ${frameCount}` : "Classroom View Mode"}
    </span>
    {frameCount > 0 && (
      <>
        <button onClick={onPrev} className="p-1 rounded-full hover:bg-slate-700" title="Previous Frame (←)">
          <ChevronLeft className="w-4 h-4" />
        </button>
        <button onClick={onNext} className="p-1 rounded-full hover:bg-slate-700" title="Next Frame (→)">
          <ChevronRight className="w-4 h-4" />
        </button>
      </>
    )}
    {onLaser && (
      <button
        onClick={onLaser}
        className="inline-flex items-center gap-1 px-2 py-1 rounded-full bg-rose-600/80 hover:bg-rose-600"
        title="Laser Pointer (K)"
      >
        <Pointer className="w-3 h-3" />
        Laser
      </button>
    )}
    <button
      onClick={onExit}
      className="inline-flex items-center gap-1 px-2 py-1 rounded-full bg-slate-700 hover:bg-slate-600"
      title="Exit Presentation (Esc)"
    >
      <X className="w-3 h-3" />
      Exit
    </button>
  </div>
);
