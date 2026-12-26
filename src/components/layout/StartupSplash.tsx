import React, { useEffect, useState } from "react";
import { ShieldCheck } from "lucide-react";

export type StartupPhase = "booting" | "vault" | "workspace" | "ready";

export const STARTUP_PHASE_META: Record<StartupPhase, { label: string; progress: number }> = {
  booting: { label: "Starting workspace…", progress: 24 },
  vault: { label: "Unlocking encrypted vault…", progress: 52 },
  workspace: { label: "Preparing your dashboard…", progress: 82 },
  ready: { label: "Ready", progress: 100 },
};

interface StartupSplashProps {
  visible: boolean;
  phase: StartupPhase;
  onExited?: () => void;
}

export const StartupSplash: React.FC<StartupSplashProps> = ({ visible, phase, onExited }) => {
  const [mounted, setMounted] = useState(visible);

  useEffect(() => {
    if (visible) {
      setMounted(true);
      return;
    }
    const timer = window.setTimeout(() => {
      setMounted(false);
      onExited?.();
    }, 460);
    return () => window.clearTimeout(timer);
  }, [visible, onExited]);

  if (!mounted) return null;

  const { label, progress } = STARTUP_PHASE_META[phase];

  return (
    <div
      data-tauri-drag-region
      role="status"
      aria-live="polite"
      aria-busy={phase !== "ready"}
      aria-label={label}
      className={`fixed inset-0 z-50 flex select-none flex-col items-center justify-center overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)] transition-[opacity,transform] duration-[420ms] ease-[cubic-bezier(0.22,1,0.36,1)] ${
        visible ? "scale-100 opacity-100" : "pointer-events-none scale-[1.018] opacity-0"
      }`}
      style={{
        backgroundImage:
          "radial-gradient(640px 420px at 50% 42%, var(--accent-subtle), transparent 72%)",
      }}
    >
      <div
        data-tauri-drag-region
        className="flex flex-col items-center text-center"
      >
        <svg
          className="mcraft-splash-emblem h-[76px] w-[76px]"
          xmlns="http://www.w3.org/2000/svg"
          viewBox="0 0 1024 1024"
          aria-hidden="true"
        >
          <path d="M512 430 L512 802 L476 802 L476 410 Z" fill="#0F3A2E" opacity="0.28" />
          <path
            d="M128 242 C128 214 150 194 178 202 L512 316 L512 802 L182 692 C148 680 128 652 128 618 Z"
            fill="#164E3E"
          />
          <path
            d="M896 242 C896 214 874 194 846 202 L512 316 L512 802 L842 692 C876 680 896 652 896 618 Z"
            fill="#1B5E4A"
          />
          <path d="M188 266 L486 368 L486 734 L188 634 Z" fill="#F4EFE4" />
          <path d="M836 266 L538 368 L538 734 L836 634 Z" fill="#ECE5D6" />
          <path
            d="M196 240 L292 240 L512 496 L732 240 L828 240 L828 730 C828 758 806 780 778 780 L726 780 C708 780 694 766 694 748 L694 454 L538 636 C524 652 500 652 486 636 L330 454 L330 748 C330 766 316 780 298 780 L246 780 C218 780 196 758 196 730 Z"
            fill="#1B5E4A"
          />
          <path
            d="M512 496 L732 240 L828 240 L828 730 C828 758 806 780 778 780 L726 780 C708 780 694 766 694 748 L694 454 L538 636 C528 648 518 649 512 649 Z"
            fill="#23715A"
          />
          <polygon points="512,676 558,766 512,842 466,766" fill="#C8A24A" />
          <polygon points="512,676 558,766 512,842" fill="#D6B25E" />
        </svg>

        <h1 className="mt-[18px] text-[22px] font-bold leading-tight tracking-[-0.025em] text-[var(--text-primary)]">
          MCraft
        </h1>
        <p className="mt-1 text-[12.5px] tracking-[0.01em] text-[var(--text-secondary)]">
          Local-First Teacher Workspace
        </p>

        <div
          className="relative mt-[26px] h-[3px] w-[196px] overflow-hidden rounded-full bg-[var(--border-subtle)]"
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={progress}
        >
          <div
            className={`relative h-full overflow-hidden rounded-full bg-[var(--accent-primary)] transition-[width] duration-300 ease-out ${
              phase !== "ready" ? "mcraft-splash-shimmer" : ""
            }`}
            style={{ width: `${progress}%` }}
          />
        </div>

        <p className="mt-3 text-[11.5px] text-[var(--text-muted)] transition-opacity duration-200">
          {label}
        </p>
      </div>

      <div className="absolute bottom-6 inline-flex items-center gap-1.5 text-[11px] tracking-[0.03em] text-[var(--text-muted)] opacity-80">
        <ShieldCheck className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
        <span>SQLCipher AES-256 • 100% Local</span>
      </div>
    </div>
  );
};
