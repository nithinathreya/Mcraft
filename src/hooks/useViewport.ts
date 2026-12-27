import { useEffect, useState } from "react";

export interface ViewportState {
  isPhone: boolean;         // < 640px
  isMobile: boolean;        // < 768px (phone + small tablet)
  isTablet: boolean;        // 768px .. 1023px
  isDesktop: boolean;       // >= 1024px
  isCoarsePointer: boolean; // (pointer: coarse)
}

export function computeViewportState(width: number, coarsePointer: boolean): ViewportState {
  return {
    isPhone: width < 640,
    isMobile: width < 768,
    isTablet: width >= 768 && width < 1024,
    isDesktop: width >= 1024,
    isCoarsePointer: coarsePointer,
  };
}

function readCurrentViewport(): ViewportState {
  if (typeof window === "undefined") {
    return computeViewportState(1280, false);
  }
  const coarse =
    typeof window.matchMedia === "function"
      ? window.matchMedia("(pointer: coarse)").matches
      : false;
  return computeViewportState(window.innerWidth, coarse);
}

export function useViewport(): ViewportState {
  const [state, setState] = useState<ViewportState>(readCurrentViewport);

  useEffect(() => {
    if (typeof window === "undefined") return;
    const onUpdate = () => setState(readCurrentViewport());

    window.addEventListener("resize", onUpdate, { passive: true });
    const mqPhone = window.matchMedia?.("(max-width: 639px)");
    const mqMobile = window.matchMedia?.("(max-width: 767px)");
    const mqTablet = window.matchMedia?.("(max-width: 1023px)");
    const mqCoarse = window.matchMedia?.("(pointer: coarse)");
    const mqs = [mqPhone, mqMobile, mqTablet, mqCoarse].filter(Boolean) as MediaQueryList[];

    for (const mq of mqs) {
      if (typeof mq.addEventListener === "function") {
        mq.addEventListener("change", onUpdate);
      }
    }
    return () => {
      window.removeEventListener("resize", onUpdate);
      for (const mq of mqs) {
        if (typeof mq.removeEventListener === "function") {
          mq.removeEventListener("change", onUpdate);
        }
      }
    };
  }, []);

  return state;
}
