import { describe, expect, it } from "vitest";
import { sanitizeHtmlForRender } from "../utils/sanitizeHtml";

describe("sanitizeHtmlForRender XSS defense (BUG-12)", () => {
  it("strips script, iframe, and inline event handlers", () => {
    const dirty = `<p>Hello</p><script>alert(1)</script><iframe src="https://evil.example"></iframe><img src="x" onerror="alert(2)">`;
    const clean = sanitizeHtmlForRender(dirty);
    expect(clean).toContain("<p>Hello</p>");
    expect(clean.toLowerCase()).not.toContain("<script");
    expect(clean.toLowerCase()).not.toContain("<iframe");
    expect(clean.toLowerCase()).not.toContain("onerror");
  });

  it("neutralizes javascript: and data:text/html links", () => {
    const dirty = `<a href="javascript:alert(1)">Click</a><a href="data:text/html,<script>alert(2)</script>">Bad</a>`;
    const clean = sanitizeHtmlForRender(dirty);
    expect(clean.toLowerCase()).not.toContain("javascript:");
    expect(clean.toLowerCase()).not.toContain("data:text/html");
  });
});
