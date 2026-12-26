import type { ProofingIssue } from "@/lib/types";

export interface HighlightSegment {
  text: string;
  issue?: ProofingIssue;
  tone?: "spelling" | "grammar";
}

/**
 * Splits a single line of text into plain and Grammarly-style underlined segments
 * (red for spelling, blue for grammar/style/passive). Safe against overlaps:
 * spelling (red) takes precedence over grammar (blue).
 */
export function buildLineHighlightSegments(
  lineText: string,
  lineIssues: ProofingIssue[]
): HighlightSegment[] {
  if (!lineText || lineIssues.length === 0) {
    return [{ text: lineText }];
  }

  interface Span {
    start: number;
    end: number;
    issue: ProofingIssue;
    tone: "spelling" | "grammar";
  }

  const spans: Span[] = [];
  for (const iss of lineIssues) {
    const needle = (iss.original ?? "").trim();
    if (!needle) continue;
    let idx = lineText.indexOf(needle);
    if (idx === -1) {
      idx = lineText.toLowerCase().indexOf(needle.toLowerCase());
    }
    if (idx === -1) continue;
    spans.push({
      start: idx,
      end: idx + needle.length,
      issue: iss,
      tone: iss.kind === "spelling" ? "spelling" : "grammar",
    });
  }

  if (spans.length === 0) {
    return [{ text: lineText }];
  }

  // Sort by start offset; spelling (red) wins ties over grammar (blue)
  spans.sort((a, b) => {
    if (a.start !== b.start) return a.start - b.start;
    if (a.tone === b.tone) return b.end - a.end;
    return a.tone === "spelling" ? -1 : 1;
  });

  // Remove overlapping spans while preferring earlier / spelling spans
  const nonOverlapping: Span[] = [];
  let cursor = 0;
  for (const sp of spans) {
    if (sp.start < cursor) continue;
    nonOverlapping.push(sp);
    cursor = sp.end;
  }

  const segments: HighlightSegment[] = [];
  let pos = 0;
  for (const sp of nonOverlapping) {
    if (sp.start > pos) {
      segments.push({ text: lineText.slice(pos, sp.start) });
    }
    segments.push({
      text: lineText.slice(sp.start, sp.end),
      issue: sp.issue,
      tone: sp.tone,
    });
    pos = sp.end;
  }
  if (pos < lineText.length) {
    segments.push({ text: lineText.slice(pos) });
  }
  return segments;
}

export function groupIssuesByLine(issues: ProofingIssue[]): Map<number, ProofingIssue[]> {
  const map = new Map<number, ProofingIssue[]>();
  for (const iss of issues) {
    const arr = map.get(iss.line);
    if (arr) arr.push(iss);
    else map.set(iss.line, [iss]);
  }
  return map;
}
