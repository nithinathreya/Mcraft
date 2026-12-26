import { PDFDocument, StandardFonts, degrees, rgb } from "pdf-lib";
import type { NcertAnnotation, NcertHighlight, NcertMarkup } from "@/lib/types";

export interface WatermarkOptions {
  enabled: boolean;
  text: string;
  opacity: number; // 0.05 .. 0.5
  rotationDeg: number; // e.g. -35
  fontSize: number; // e.g. 36
  tiled: boolean; // single center vs 3x3 diagonal grid
  colorHex: string;
}

export interface ExportPdfOptions {
  sourceBytes: Uint8Array;
  highlights: NcertHighlight[];
  markups: NcertMarkup[];
  annotations: NcertAnnotation[];
  watermark?: WatermarkOptions;
  onlyAnnotatedPages?: boolean;
}

function hexToRgbTuple(hex: string): [number, number, number] {
  const clean = hex.replace("#", "").trim();
  if (clean.length === 3) {
    const r = parseInt(clean[0] + clean[0], 16) / 255;
    const g = parseInt(clean[1] + clean[1], 16) / 255;
    const b = parseInt(clean[2] + clean[2], 16) / 255;
    return [r, g, b];
  }
  if (clean.length >= 6) {
    const r = parseInt(clean.slice(0, 2), 16) / 255;
    const g = parseInt(clean.slice(2, 4), 16) / 255;
    const b = parseInt(clean.slice(4, 6), 16) / 255;
    if (!Number.isNaN(r) && !Number.isNaN(g) && !Number.isNaN(b)) {
      return [r, g, b];
    }
  }
  return [0.31, 0.27, 0.9];
}

function hasNonAscii(text: string): boolean {
  return /[^\x20-\x7E\n]/.test(text);
}

function dataUrlToUint8Array(dataUrl: string): Uint8Array {
  const parts = dataUrl.split(",");
  const b64 = parts[1] ?? "";
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i += 1) {
    out[i] = bin.charCodeAt(i);
  }
  return out;
}

/**
 * Rasterizes Indic/Unicode text callouts or pinned notes into a crisp 2x transparent PNG
 * so Devanagari, Kannada, Tamil, Telugu, Urdu, etc. render in exported PDFs without missing glyphs.
 */
function rasterizeCalloutToPng(
  text: string,
  colorHex: string,
  isPinnedNote = false
): { pngBytes: Uint8Array; aspect: number } | null {
  if (typeof document === "undefined") return null;
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;

  const fontSize = 26;
  const padX = 18;
  const padY = 12;
  ctx.font = `600 ${fontSize}px "Noto Sans Devanagari", "Noto Sans Kannada", "Noto Sans Tamil", "Noto Sans Telugu", system-ui, sans-serif`;
  const lines = text.split("\n").slice(0, 6);
  const maxWidth = Math.max(80, ...lines.map((l) => ctx.measureText(l).width));
  const lineHeight = fontSize * 1.32;
  const w = Math.ceil(maxWidth + padX * 2);
  const h = Math.ceil(lines.length * lineHeight + padY * 2);

  canvas.width = w;
  canvas.height = h;
  const drawCtx = canvas.getContext("2d");
  if (!drawCtx) return null;

  drawCtx.fillStyle = isPinnedNote ? "#FEF3C7" : "rgba(255,255,255,0.95)";
  drawCtx.strokeStyle = colorHex;
  drawCtx.lineWidth = 3;
  drawCtx.beginPath();
  drawCtx.roundRect(2, 2, w - 4, h - 4, 10);
  drawCtx.fill();
  drawCtx.stroke();

  drawCtx.fillStyle = isPinnedNote ? "#78350F" : colorHex;
  drawCtx.font = `600 ${fontSize}px "Noto Sans Devanagari", "Noto Sans Kannada", "Noto Sans Tamil", "Noto Sans Telugu", system-ui, sans-serif`;
  drawCtx.textBaseline = "top";
  lines.forEach((line, idx) => {
    drawCtx.fillText(line, padX, padY + idx * lineHeight);
  });

  const pngBytes = dataUrlToUint8Array(canvas.toDataURL("image/png"));
  return { pngBytes, aspect: w / h };
}

export async function exportAnnotatedPdfBytes(options: ExportPdfOptions): Promise<Uint8Array> {
  const { sourceBytes, highlights, markups, annotations, watermark, onlyAnnotatedPages } = options;
  const pdfDoc = await PDFDocument.load(sourceBytes);
  const fontRegular = await pdfDoc.embedFont(StandardFonts.Helvetica);
  const fontBold = await pdfDoc.embedFont(StandardFonts.HelveticaBold);

  const pages = pdfDoc.getPages();
  const annotatedIndices = new Set<number>();

  for (let i = 0; i < pages.length; i += 1) {
    const pageNum = i + 1;
    const page = pages[i];
    const { width, height } = page.getSize();

    const pageHighlights = highlights.filter((h) => h.page === pageNum);
    const pageMarkups = markups.filter((m) => m.page === pageNum);
    const pageNotes = annotations.filter((a) => a.page === pageNum && a.x != null && a.y != null);

    if (pageHighlights.length > 0 || pageMarkups.length > 0 || pageNotes.length > 0) {
      annotatedIndices.add(i);
    }

    // 1. Highlights
    for (const h of pageHighlights) {
      const [r, g, b] = hexToRgbTuple(h.color || "#fde047");
      const rects = h.rects && h.rects.length > 0 ? h.rects : [{ x: h.x, y: h.y, w: h.w, h: h.h }];
      for (const rect of rects) {
        const pdfX = (rect.x / 100) * width;
        const pdfW = Math.max(2, (rect.w / 100) * width);
        const pdfH = Math.max(2, (rect.h / 100) * height);
        const pdfY = height - ((rect.y + rect.h) / 100) * height;
        page.drawRectangle({
          x: pdfX,
          y: pdfY,
          width: pdfW,
          height: pdfH,
          color: rgb(r, g, b),
          opacity: 0.35,
        });
      }
    }

    // 2. Markups (pen, shapes, text, stamps, signatures, equations)
    for (const m of pageMarkups) {
      const [r, g, b] = hexToRgbTuple(m.color || "#4f46e5");
      const c = rgb(r, g, b);
      const thickness = Math.max(1, m.stroke_width ?? 2);
      const opacity = m.opacity ?? 1;

      if ((m.kind === "pen" || m.kind === "highlighter_stroke") && m.points.length >= 2) {
        const strokeOpacity = m.kind === "highlighter_stroke" ? Math.min(opacity, 0.35) : opacity;
        const strokeThick = m.kind === "highlighter_stroke" ? Math.max(8, thickness * 3) : thickness;
        for (let p = 0; p < m.points.length - 1; p += 1) {
          const [x1, y1] = m.points[p];
          const [x2, y2] = m.points[p + 1];
          page.drawLine({
            start: { x: (x1 / 100) * width, y: height - (y1 / 100) * height },
            end: { x: (x2 / 100) * width, y: height - (y2 / 100) * height },
            thickness: strokeThick,
            color: c,
            opacity: strokeOpacity,
          });
        }
        continue;
      }

      if ((m.kind === "underline" || m.kind === "strikethrough") && m.points.length >= 2) {
        const [x1, y1] = m.points[0];
        const [x2, y2] = m.points[m.points.length - 1];
        page.drawLine({
          start: { x: (x1 / 100) * width, y: height - (y1 / 100) * height },
          end: { x: (x2 / 100) * width, y: height - (y2 / 100) * height },
          thickness: Math.max(1.5, thickness),
          color: c,
          opacity,
        });
        continue;
      }

      if (m.kind === "arrow" && m.points.length >= 2) {
        const [x1p, y1p] = m.points[0];
        const [x2p, y2p] = m.points[m.points.length - 1];
        const sx = (x1p / 100) * width;
        const sy = height - (y1p / 100) * height;
        const ex = (x2p / 100) * width;
        const ey = height - (y2p / 100) * height;
        page.drawLine({ start: { x: sx, y: sy }, end: { x: ex, y: ey }, thickness, color: c, opacity });
        const angle = Math.atan2(ey - sy, ex - sx);
        const headLen = 10 + thickness * 1.5;
        for (const offset of [2.6, -2.6]) {
          page.drawLine({
            start: { x: ex, y: ey },
            end: {
              x: ex + headLen * Math.cos(angle + offset),
              y: ey + headLen * Math.sin(angle + offset),
            },
            thickness,
            color: c,
            opacity,
          });
        }
        continue;
      }

      const bbox =
        m.bbox ??
        (m.points.length >= 2
          ? (() => {
              const xs = m.points.map((p) => p[0]);
              const ys = m.points.map((p) => p[1]);
              const minX = Math.min(...xs);
              const maxX = Math.max(...xs);
              const minY = Math.min(...ys);
              const maxY = Math.max(...ys);
              return [minX, minY, Math.max(2, maxX - minX), Math.max(2, maxY - minY)] as [
                number,
                number,
                number,
                number,
              ];
            })()
          : null);

      if (!bbox) continue;
      const [bx, by, bw, bh] = bbox;
      const pdfX = (bx / 100) * width;
      const pdfW = Math.max(8, (bw / 100) * width);
      const pdfH = Math.max(8, (bh / 100) * height);
      const pdfY = height - ((by + bh) / 100) * height;

      if (m.kind === "box") {
        page.drawRectangle({
          x: pdfX,
          y: pdfY,
          width: pdfW,
          height: pdfH,
          borderColor: c,
          borderWidth: thickness,
          opacity,
        });
      } else if (m.kind === "circle") {
        page.drawEllipse({
          x: pdfX + pdfW / 2,
          y: pdfY + pdfH / 2,
          xScale: pdfW / 2,
          yScale: pdfH / 2,
          borderColor: c,
          borderWidth: thickness,
          opacity,
        });
      } else if (
        (m.kind === "signature" || m.kind === "equation" || m.kind === "stamp") &&
        m.asset_data_url
      ) {
        try {
          const pngBytes = dataUrlToUint8Array(m.asset_data_url);
          const img = await pdfDoc.embedPng(pngBytes);
          page.drawImage(img, {
            x: pdfX,
            y: pdfY,
            width: pdfW,
            height: pdfH,
            rotate: degrees(-(m.rotation_deg ?? 0)),
            opacity,
          });
        } catch {
          // Fallback to label if asset PNG could not be embedded
          if (m.text_content && !hasNonAscii(m.text_content)) {
            page.drawText(m.text_content, {
              x: pdfX + 4,
              y: pdfY + pdfH / 2 - 5,
              size: 11,
              font: fontBold,
              color: c,
            });
          }
        }
      } else if (m.kind === "text" && m.text_content) {
        if (hasNonAscii(m.text_content)) {
          const raster = rasterizeCalloutToPng(m.text_content, m.color || "#4f46e5", false);
          if (raster) {
            const img = await pdfDoc.embedPng(raster.pngBytes);
            page.drawImage(img, {
              x: pdfX,
              y: pdfY,
              width: pdfW,
              height: pdfH,
              opacity,
            });
          }
        } else {
          page.drawRectangle({
            x: pdfX,
            y: pdfY,
            width: pdfW,
            height: pdfH,
            color: rgb(1, 1, 1),
            borderColor: c,
            borderWidth: 1.2,
            opacity: 0.94,
          });
          page.drawText(m.text_content, {
            x: pdfX + 6,
            y: pdfY + pdfH - 14,
            size: 10,
            font: fontBold,
            color: c,
            maxWidth: Math.max(20, pdfW - 12),
          });
        }
      }
    }

    // 3. Pinned Sticky Notes
    for (const note of pageNotes) {
      const nx = ((note.x ?? 5) / 100) * width;
      const ny = height - ((note.y ?? 5) / 100) * height;
      if (hasNonAscii(note.note_text)) {
        const raster = rasterizeCalloutToPng(note.note_text, "#D97706", true);
        if (raster) {
          const img = await pdfDoc.embedPng(raster.pngBytes);
          const boxW = Math.min(180, width * 0.32);
          const boxH = boxW / raster.aspect;
          page.drawImage(img, { x: nx, y: Math.max(8, ny - boxH), width: boxW, height: boxH });
        }
      } else {
        const boxW = Math.min(170, width * 0.3);
        const boxH = 34;
        page.drawRectangle({
          x: nx,
          y: Math.max(8, ny - boxH),
          width: boxW,
          height: boxH,
          color: rgb(0.996, 0.953, 0.78),
          borderColor: rgb(0.85, 0.47, 0.02),
          borderWidth: 1,
        });
        page.drawText(note.note_text.slice(0, 72), {
          x: nx + 6,
          y: Math.max(14, ny - 15),
          size: 8.5,
          font: fontRegular,
          color: rgb(0.47, 0.21, 0.06),
          maxWidth: boxW - 12,
        });
      }
    }

    // 4. Watermark (iHatePDF watermark-pdf pattern)
    if (watermark?.enabled && watermark.text.trim()) {
      const [wr, wg, wb] = hexToRgbTuple(watermark.colorHex || "#4f46e5");
      const wc = rgb(wr, wg, wb);
      const wmText = watermark.text.trim();
      const wmFontSize = Math.max(12, Math.min(72, watermark.fontSize || 36));
      const wmOpacity = Math.max(0.05, Math.min(0.6, watermark.opacity || 0.16));
      const wmRot = degrees(watermark.rotationDeg ?? -35);

      if (watermark.tiled) {
        for (const xf of [0.22, 0.52, 0.82]) {
          for (const yf of [0.22, 0.52, 0.82]) {
            page.drawText(wmText, {
              x: width * xf - wmText.length * wmFontSize * 0.18,
              y: height * yf,
              size: wmFontSize * 0.75,
              font: fontBold,
              color: wc,
              opacity: wmOpacity,
              rotate: wmRot,
            });
          }
        }
      } else {
        page.drawText(wmText, {
          x: Math.max(24, width * 0.5 - wmText.length * wmFontSize * 0.24),
          y: height * 0.5,
          size: wmFontSize,
          font: fontBold,
          color: wc,
          opacity: wmOpacity,
          rotate: wmRot,
        });
      }
    }
  }

  if (onlyAnnotatedPages && annotatedIndices.size > 0) {
    const outDoc = await PDFDocument.create();
    const sorted = Array.from(annotatedIndices).sort((a, b) => a - b);
    const copied = await outDoc.copyPages(pdfDoc, sorted);
    copied.forEach((p) => outDoc.addPage(p));
    return outDoc.save();
  }

  return pdfDoc.save();
}

export async function exportPageAsPngBytes(args: {
  sourceCanvas: HTMLCanvasElement;
  highlights: NcertHighlight[];
  markups: NcertMarkup[];
  annotations: NcertAnnotation[];
}): Promise<Uint8Array> {
  const { sourceCanvas, highlights, markups, annotations } = args;
  const out = document.createElement("canvas");
  out.width = sourceCanvas.width;
  out.height = sourceCanvas.height;
  const ctx = out.getContext("2d");
  if (!ctx) throw new Error("Canvas 2D context unavailable");

  ctx.drawImage(sourceCanvas, 0, 0);
  const w = out.width;
  const h = out.height;

  // Highlights
  for (const hl of highlights) {
    const rects = hl.rects && hl.rects.length > 0 ? hl.rects : [{ x: hl.x, y: hl.y, w: hl.w, h: hl.h }];
    ctx.save();
    ctx.globalAlpha = 0.35;
    ctx.fillStyle = hl.color || "#fde047";
    for (const r of rects) {
      ctx.fillRect((r.x / 100) * w, (r.y / 100) * h, (r.w / 100) * w, (r.h / 100) * h);
    }
    ctx.restore();
  }

  // Markups
  for (const m of markups) {
    ctx.save();
    ctx.globalAlpha = m.opacity ?? 1;
    ctx.strokeStyle = m.color || "#4f46e5";
    ctx.fillStyle = m.color || "#4f46e5";
    ctx.lineWidth = (m.stroke_width ?? 2) * (w / 700);
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    if ((m.kind === "pen" || m.kind === "highlighter_stroke") && m.points.length >= 2) {
      if (m.kind === "highlighter_stroke") {
        ctx.globalAlpha = Math.min(ctx.globalAlpha, 0.35);
        ctx.lineWidth *= 3;
      }
      ctx.beginPath();
      ctx.moveTo((m.points[0][0] / 100) * w, (m.points[0][1] / 100) * h);
      for (let i = 1; i < m.points.length; i += 1) {
        ctx.lineTo((m.points[i][0] / 100) * w, (m.points[i][1] / 100) * h);
      }
      ctx.stroke();
    } else if (m.asset_data_url && m.bbox) {
      const img = new Image();
      await new Promise<void>((resolve) => {
        img.onload = () => resolve();
        img.onerror = () => resolve();
        img.src = m.asset_data_url!;
      });
      const [bx, by, bw, bh] = m.bbox;
      ctx.drawImage(img, (bx / 100) * w, (by / 100) * h, (bw / 100) * w, (bh / 100) * h);
    } else if (m.bbox && m.kind === "box") {
      const [bx, by, bw, bh] = m.bbox;
      ctx.strokeRect((bx / 100) * w, (by / 100) * h, (bw / 100) * w, (bh / 100) * h);
    } else if (m.bbox && m.kind === "circle") {
      const [bx, by, bw, bh] = m.bbox;
      ctx.beginPath();
      ctx.ellipse(
        ((bx + bw / 2) / 100) * w,
        ((by + bh / 2) / 100) * h,
        ((bw / 2) / 100) * w,
        ((bh / 2) / 100) * h,
        0,
        0,
        Math.PI * 2
      );
      ctx.stroke();
    } else if (m.bbox && m.kind === "text" && m.text_content) {
      const [bx, by, bw, bh] = m.bbox;
      ctx.fillStyle = "rgba(255,255,255,0.94)";
      ctx.fillRect((bx / 100) * w, (by / 100) * h, (bw / 100) * w, (bh / 100) * h);
      ctx.strokeRect((bx / 100) * w, (by / 100) * h, (bw / 100) * w, (bh / 100) * h);
      ctx.fillStyle = m.color || "#4f46e5";
      ctx.font = `600 ${Math.max(14, Math.round(w / 50))}px system-ui, sans-serif`;
      ctx.fillText(m.text_content, (bx / 100) * w + 8, (by / 100) * h + 22);
    }
    ctx.restore();
  }

  for (const a of annotations) {
    if (a.x == null || a.y == null) continue;
    ctx.save();
    const px = (a.x / 100) * w;
    const py = (a.y / 100) * h;
    ctx.fillStyle = "#FEF3C7";
    ctx.strokeStyle = "#D97706";
    ctx.lineWidth = 2;
    ctx.fillRect(px, py, 200, 44);
    ctx.strokeRect(px, py, 200, 44);
    ctx.fillStyle = "#78350F";
    ctx.font = `600 ${Math.max(12, Math.round(w / 62))}px system-ui, sans-serif`;
    ctx.fillText(a.note_text.slice(0, 32), px + 8, py + 26);
    ctx.restore();
  }

  return dataUrlToUint8Array(out.toDataURL("image/png"));
}
