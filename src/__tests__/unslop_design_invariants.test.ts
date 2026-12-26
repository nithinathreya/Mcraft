import { describe, it, expect } from "vitest";
import fs from "node:fs";
import path from "node:path";

const SRC_ROOT = path.resolve(__dirname, "..");

function walkFiles(dir: string): string[] {
  const out: string[] = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name === "__tests__" || entry.name === "node_modules") continue;
      out.push(...walkFiles(full));
    } else if (/\.(ts|tsx|css)$/.test(entry.name)) {
      out.push(full);
    }
  }
  return out;
}

describe("MCraft Unslop Design System Invariants", () => {
  const files = walkFiles(SRC_ROOT);

  it("contains zero Sparkles icon imports or usages in src/", () => {
    const hits = files.filter((f) => fs.readFileSync(f, "utf8").includes("Sparkles"));
    expect(hits).toEqual([]);
  });

  it("contains zero hardcoded indigo-/purple- Tailwind utility classes in src/", () => {
    const hits = files.filter((f) => {
      const content = fs.readFileSync(f, "utf8");
      return /\bindigo-/.test(content) || /\bpurple-/.test(content);
    });
    expect(hits).toEqual([]);
  });

  it("defines Warm Archival Paper & Deep Chalkboard Green tokens", () => {
    const tokens = fs.readFileSync(path.join(SRC_ROOT, "styles/tokens.css"), "utf8");
    expect(tokens).toContain("#F7F5F0");
    expect(tokens).toContain("#1B5E4B");
    expect(tokens).toContain("#C25E28");
    expect(tokens).toContain("#121514");
    expect(tokens).toContain("prefers-reduced-motion: reduce");
  });
});
