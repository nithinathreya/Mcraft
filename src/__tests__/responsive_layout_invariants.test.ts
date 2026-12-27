import { describe, it, expect } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { computeViewportState } from "@/hooks/useViewport";

const SRC_ROOT = path.resolve(__dirname, "..");
const REPO_ROOT = path.resolve(SRC_ROOT, "..");

describe("MCraft Phone & Tablet Responsive UI/UX Invariants", () => {
  it("uses dynamic 100dvh / w-full instead of raw h-screen or w-screen in core shell & auth files", () => {
    const filesToCheck = [
      "App.tsx",
      "components/layout/AppShell.tsx",
      "modules/auth/LanConnectView.tsx",
      "modules/onboarding/SetupWizard.tsx",
      "modules/onboarding/ProfileSignInScreen.tsx",
      "modules/prepare-notes/PrepareNotesView.tsx",
      "modules/slideshow/PresenterViewWindow.tsx",
    ];
    const violations: string[] = [];
    for (const rel of filesToCheck) {
      const content = fs.readFileSync(path.join(SRC_ROOT, rel), "utf8");
      if (/\bh-screen\b/.test(content) || /\bw-screen\b/.test(content) || /\bmin-h-screen\b/.test(content)) {
        violations.push(rel);
      }
    }
    expect(violations).toEqual([]);
  });

  it("configures viewport-fit=cover and offline PWA manifest in index.html", () => {
    const html = fs.readFileSync(path.join(REPO_ROOT, "index.html"), "utf8");
    expect(html).toContain("viewport-fit=cover");
    expect(html).toContain('rel="manifest"');
    expect(html).toContain("/manifest.json");
    expect(fs.existsSync(path.join(REPO_ROOT, "public/manifest.json"))).toBe(true);
  });

  it("replaces mouse-only onMouseDown handlers with onPointerDown in Slide canvas and Presenter", () => {
    for (const rel of [
      "modules/slideshow/InteractiveSlideCanvas.tsx",
      "modules/slideshow/PresenterViewWindow.tsx",
    ]) {
      const content = fs.readFileSync(path.join(SRC_ROOT, rel), "utf8");
      expect(content).not.toContain("onMouseDown");
      expect(content).toContain("onPointerDown");
    }
  });

  it("computes accurate viewport breakpoints across phone, tablet, and desktop widths", () => {
    expect(computeViewportState(360, true)).toEqual({
      isPhone: true,
      isMobile: true,
      isTablet: false,
      isDesktop: false,
      isCoarsePointer: true,
    });
    expect(computeViewportState(768, true)).toEqual({
      isPhone: false,
      isMobile: false,
      isTablet: true,
      isDesktop: false,
      isCoarsePointer: true,
    });
    expect(computeViewportState(1280, false)).toEqual({
      isPhone: false,
      isMobile: false,
      isTablet: false,
      isDesktop: true,
      isCoarsePointer: false,
    });
  });

  it("defines safe-area CSS vars and coarse-pointer 44px touch targets in tokens.css", () => {
    const tokens = fs.readFileSync(path.join(SRC_ROOT, "styles/tokens.css"), "utf8");
    expect(tokens).toContain("safe-area-inset-bottom");
    expect(tokens).toContain("@media (pointer: coarse)");
    expect(tokens).toContain("min-height: 44px");
    expect(tokens).toContain("font-size: max(16px, 1em)");
  });

  it("keeps NCERT Hub PDF reader mobile-friendly with slide-over notes drawer and auto-fit zoom", () => {
    const hub = fs.readFileSync(path.join(SRC_ROOT, "modules/ncert-hub/NcertHubView.tsx"), "utf8");
    const studio = fs.readFileSync(path.join(SRC_ROOT, "components/pdf/PdfAnnotationStudio.tsx"), "utf8");
    const toolbar = fs.readFileSync(path.join(SRC_ROOT, "components/pdf/AnnotationToolbar.tsx"), "utf8");

    expect(hub).toContain("showSidebar");
    expect(hub).toContain("pl-3 pr-3 pt-[max(0.5rem,var(--safe-top))] sm:pl-20");
    expect(hub).toContain("lg:static lg:z-auto lg:w-80");
    expect(studio).toContain("fitToContainerWidth");
    expect(studio).toContain("Math.max(0.35");
    expect(studio).toContain("scrollContainerRef");
    expect(toolbar).toContain("overflow-x-auto no-scrollbar");
  });
});
