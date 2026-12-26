import { describe, it, expect } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { STARTUP_PHASE_META } from "@/components/layout/StartupSplash";

const PROJECT_ROOT = path.resolve(__dirname, "../..");

describe("Startup Loading Screen", () => {
  it("progresses monotonically through startup phases to 100%", () => {
    expect(STARTUP_PHASE_META.booting.progress).toBeLessThan(STARTUP_PHASE_META.vault.progress);
    expect(STARTUP_PHASE_META.vault.progress).toBeLessThan(STARTUP_PHASE_META.workspace.progress);
    expect(STARTUP_PHASE_META.workspace.progress).toBeLessThan(STARTUP_PHASE_META.ready.progress);
    expect(STARTUP_PHASE_META.ready.progress).toBe(100);
  });

  it("matches Warm Archival Paper & Deep Chalkboard Green tokens in index.html without indigo or inline scripts", () => {
    const html = fs.readFileSync(path.join(PROJECT_ROOT, "index.html"), "utf8");
    expect(html).toContain("#F7F5F0");
    expect(html).toContain("#121514");
    expect(html).toContain("#1B5E4B");
    expect(html).toContain("#2D9A78");
    expect(html).toContain("prefers-reduced-motion: reduce");
    expect(html).toContain("mcraft-boot-screen");
    expect(html).not.toContain("#4F46E5");
    // CSP script-src 'self' disallows inline scripts; only the Vite module entry script is allowed
    const scripts = html.match(/<script\b[^>]*>/gi) ?? [];
    expect(scripts).toEqual(['<script type="module" src="/src/main.tsx">']);
  });
});
