import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import * as pdfjsLib from "pdfjs-dist";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import { ChevronLeft, ChevronRight, ZoomIn, ZoomOut } from "lucide-react";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type { NcertAnnotation, NcertHighlight, NcertMarkup, RawPdfTextItem } from "@/lib/types";
import { AnnotationToolbar } from "./AnnotationToolbar";
import { EquationStampModal } from "./EquationStampModal";
import { InteractiveOverlay, PdfToolId } from "./InteractiveOverlay";
import {
  extractRawPdfTextItems,
  isIndicOrRtlScript,
  sampleDocumentWatermarks,
  scriptToFontFamily,
  useProofreadPdfPage,
} from "./indicLayoutProofreader";
import { WatermarkCleanerModal } from "./WatermarkCleanerModal";
import {
  exportAnnotatedPdfBytes,
  exportPageAsPngBytes,
  WatermarkOptions,
} from "./pdfLibExporter";
import {
  decodeLegacyIndicText,
  detectLegacyIndicEncoding,
  repairDisjointedIndicAndLatinText,
} from "./indicLegacyDecoder";
import { SignaturePadModal, StampPreset } from "./SignaturePadModal";
import { WatermarkModal } from "./WatermarkModal";
import { renderPdfMathHtml } from "./pdfMathFormat";
import { MiragePageRenderer } from "./MiragePageRenderer";
import { resolveProofreadLayoutRows } from "./layoutGeometry";
import type { MiragePageDocument } from "./mirageTypes";

// Ensure pdfjs worker is configured cleanly
if (!pdfjsLib.GlobalWorkerOptions.workerSrc) {
  pdfjsLib.GlobalWorkerOptions.workerSrc = new URL(
    "pdfjs-dist/build/pdf.worker.min.mjs",
    import.meta.url
  ).toString();
}

interface TextSpanBox {
  text: string;
  leftPct: number;
  rightPct: number;
  topPct: number;
  heightPct: number;
  fontSizePx: number;
  scaleX: number;
  bold: boolean;
  italic: boolean;
  isIndicOrRtl: boolean;
}

const INDIC_OR_RTL_RE = /[\u0600-\u06FF\u0900-\u0DFF\uABC0-\uABFF\u1C50-\u1C7F]/;
const INDIC_VIRAMA_END_RE = /[\u094D\u09CD\u0A4D\u0ACD\u0B4D\u0BCD\u0C4D\u0CCD\u0D4D]$/;
const INDIC_COMBINING_START_RE = /^[\u0900-\u0903\u093A-\u094F\u0951-\u0957\u0962-\u0963\u0981-\u0983\u09BC\u09BE-\u09CD\u0A01-\u0A03\u0A3C\u0A3E-\u0A4D\u0A81-\u0A83\u0ABC\u0ABE-\u0ACD\u0B01-\u0B03\u0B3C\u0B3E-\u0B4D\u0B82\u0BBE-\u0BCD\u0C00-\u0C04\u0C3E-\u0C4D\u0C81-\u0C83\u0CBC\u0CBE-\u0CCD\u0D00-\u0D03\u0D3E-\u0D4D]/;
const BROKEN_ENCODING_RE = /[\uFFFD\uE000-\uF8FF]/g;

interface HistorySnapshot {
  highlights: NcertHighlight[];
  markups: NcertMarkup[];
}

interface PdfAnnotationStudioProps {
  pdfBytes: Uint8Array;
  chapterId: string;
  pageNumber: number;
  onPageChange: (page: number) => void;
  highlights: NcertHighlight[];
  markups: NcertMarkup[];
  annotations: NcertAnnotation[];
  onAddHighlight: (h: NcertHighlight) => Promise<void> | void;
  onDeleteHighlight: (id: string) => Promise<void> | void;
  onSaveMarkup: (m: NcertMarkup) => Promise<void> | void;
  onUpsertMarkup: (m: NcertMarkup) => Promise<void> | void;
  onDeleteMarkup: (id: string) => Promise<void> | void;
  onReplaceChapterState: (highlights: NcertHighlight[], markups: NcertMarkup[]) => Promise<void> | void;
  onAddPinnedNote?: (page: number, xPct: number, yPct: number, text: string) => Promise<void> | void;
  onClickPinnedNote?: (note: NcertAnnotation) => void;
  focusedItemId?: string | null;
  mode?: "study" | "grading";
  viewMode?: "visual" | "flow" | "layout";
  bookLanguageCode?: string;
  defaultExportName?: string;
  mirageDoc?: MiragePageDocument | null;
}

export const PdfAnnotationStudio: React.FC<PdfAnnotationStudioProps> = ({
  pdfBytes,
  chapterId,
  pageNumber,
  onPageChange,
  highlights,
  markups,
  annotations,
  onAddHighlight,
  onDeleteHighlight,
  onSaveMarkup,
  onUpsertMarkup,
  onDeleteMarkup,
  onReplaceChapterState,
  onAddPinnedNote,
  onClickPinnedNote,
  focusedItemId,
  mode = "study",
  viewMode = "visual",
  bookLanguageCode,
  defaultExportName = "mcraft_annotated.pdf",
  mirageDoc = null,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const surfaceRef = useRef<HTMLDivElement | null>(null);
  const scrollContainerRef = useRef<HTMLDivElement | null>(null);
  const autoFittedDocRef = useRef<pdfjsLib.PDFDocumentProxy | null>(null);

  const [pdfDoc, setPdfDoc] = useState<pdfjsLib.PDFDocumentProxy | null>(null);
  const [totalPages, setTotalPages] = useState(1);
  const [basePageWidth, setBasePageWidth] = useState(595);
  const [zoom, setZoom] = useState(() => {
    if (typeof window === "undefined") return 1.15;
    if (window.innerWidth < 640) {
      return Math.max(0.45, Math.min(1.0, (window.innerWidth - 20) / 595));
    }
    if (window.innerWidth < 1024) {
      return Math.max(0.7, Math.min(1.1, (window.innerWidth - 80) / 595));
    }
    return 1.15;
  });

  const fitToContainerWidth = useCallback(async () => {
    const container = scrollContainerRef.current;
    if (!container) return;
    const availW = Math.max(240, container.clientWidth - (window.innerWidth < 640 ? 12 : 32));
    let naturalW = basePageWidth;
    if (pdfDoc) {
      try {
        const clampedPage = Math.max(1, Math.min(pdfDoc.numPages, pageNumber));
        const page = await pdfDoc.getPage(clampedPage);
        naturalW = page.getViewport({ scale: 1 }).width;
        setBasePageWidth(naturalW);
      } catch {
        // fall back to cached basePageWidth
      }
    }
    const nextZoom = Math.max(0.35, Math.min(2.4, Number((availW / naturalW).toFixed(2))));
    setZoom(nextZoom);
  }, [basePageWidth, pageNumber, pdfDoc]);
  const [pageSize, setPageSize] = useState<{ width: number; height: number }>({
    width: 760,
    height: 1020,
  });
  const [textSpans, setTextSpans] = useState<TextSpanBox[]>([]);
  const [rawPdfItems, setRawPdfItems] = useState<RawPdfTextItem[]>([]);
  const [indicProofreadEnabled, setIndicProofreadEnabled] = useState(true);
  const [stripWatermarks, setStripWatermarks] = useState(true);
  const [katexEnabled, setKatexEnabled] = useState(true);
  const [repeatedWatermarks, setRepeatedWatermarks] = useState<string[]>([]);
  const [showWmCleaner, setShowWmCleaner] = useState(false);

  useEffect(() => {
    if (!pdfDoc || viewMode === "visual") {
      if (!pdfDoc) setRepeatedWatermarks([]);
      return;
    }
    let cancelled = false;
    sampleDocumentWatermarks(pdfDoc, defaultExportName)
      .then((res) => {
        if (!cancelled) setRepeatedWatermarks(res);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [pdfDoc, defaultExportName, viewMode]);

  const { result: proofreadResult } = useProofreadPdfPage({
    docKey: defaultExportName,
    pageNumber,
    zoom,
    langHint: bookLanguageCode,
    enableViterbi: indicProofreadEnabled,
    stripWatermarks,
    repeatedWatermarks,
    items: rawPdfItems,
    viewportWidth: pageSize.width,
    viewportHeight: pageSize.height,
    active: viewMode !== "visual",
  });

  const [tool, setTool] = useState<PdfToolId>(mode === "grading" ? "pen" : "highlight");
  const [color, setColor] = useState(mode === "grading" ? "#E11D48" : "#4F46E5");
  const [strokeWidth, setStrokeWidth] = useState(2);
  const [selectedId, setSelectedId] = useState<string | null>(null);

  const [draftMarkup, setDraftMarkup] = useState<NcertMarkup | null>(null);
  const [draftAreaRect, setDraftAreaRect] = useState<{
    x: number;
    y: number;
    w: number;
    h: number;
    color: string;
  } | null>(null);
  const areaStartRef = useRef<[number, number] | null>(null);
  const savingHighlightRef = useRef(false);

  const [localMarkupsOverride, setLocalMarkupsOverride] = useState<NcertMarkup[] | null>(null);
  const [past, setPast] = useState<HistorySnapshot[]>([]);
  const [future, setFuture] = useState<HistorySnapshot[]>([]);

  const [signModalOpen, setSignModalOpen] = useState(false);
  const [eqModalOpen, setEqModalOpen] = useState(false);
  const [watermarkModalOpen, setWatermarkModalOpen] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const [inlinePrompt, setInlinePrompt] = useState<{
    kind: "text" | "note";
    xPct: number;
    yPct: number;
    value: string;
  } | null>(null);

  const [watermarkOpts, setWatermarkOpts] = useState<WatermarkOptions>({
    enabled: false,
    text: "MCRAFT CLASSROOM",
    opacity: 0.16,
    rotationDeg: -35,
    fontSize: 36,
    tiled: false,
    colorHex: "#4F46E5",
  });

  const activeMarkups = localMarkupsOverride ?? markups;
  const pageHighlights = highlights.filter((h) => h.page === pageNumber);
  const pageMarkups = activeMarkups.filter((m) => m.page === pageNumber);
  const pageNotes = annotations.filter((a) => a.page === pageNumber);

  const hasBrokenTextEncoding = useMemo(() => {
    if (textSpans.length === 0) return false;
    const sample = textSpans.slice(0, 60).map((s) => s.text).join("");
    if (sample.length === 0) return false;
    const badMatches = sample.match(BROKEN_ENCODING_RE)?.length ?? 0;
    return badMatches / sample.length > 0.12;
  }, [textSpans]);

  const flowParagraphs = useMemo(() => {
    if (viewMode !== "flow" || textSpans.length === 0) return [];
    const byTop = [...textSpans]
      .filter((it) => it.text.trim().length > 0)
      .sort((a, b) => a.topPct - b.topPct || a.leftPct - b.leftPct);

    const lineBuckets: {
      anchorTopPct: number;
      avgHeightPct: number;
      items: TextSpanBox[];
    }[] = [];
    for (const it of byTop) {
      const lastLine = lineBuckets[lineBuckets.length - 1];
      if (
        lastLine &&
        Math.abs(it.topPct - lastLine.anchorTopPct) <= Math.max(0.95, lastLine.avgHeightPct * 0.78)
      ) {
        lastLine.items.push(it);
      } else {
        lineBuckets.push({
          anchorTopPct: it.topPct,
          avgHeightPct: it.heightPct,
          items: [it],
        });
      }
    }

    const lines: {
      text: string;
      topPct: number;
      fontSize: number;
      bold: boolean;
      italic: boolean;
      isIndicOrRtl: boolean;
    }[] = [];
    for (const bucket of lineBuckets) {
      bucket.items.sort((a, b) => a.leftPct - b.leftPct);
      let lineText = "";
      let prevRight = -100;
      let maxFont = 11;
      let allBold = true;
      let anyItalic = false;
      let anyIndic = false;
      for (const it of bucket.items) {
        const chunk = it.text.trim();
        if (!chunk) continue;
        if (!lineText) {
          lineText = chunk;
        } else {
          const gap = it.leftPct - prevRight;
          const joinDirectly =
            gap <= 0.42 ||
            INDIC_VIRAMA_END_RE.test(lineText) ||
            INDIC_COMBINING_START_RE.test(chunk);
          lineText = joinDirectly ? `${lineText}${chunk}` : `${lineText} ${chunk}`;
        }
        prevRight = Math.max(prevRight, it.rightPct);
        maxFont = Math.max(maxFont, it.fontSizePx / zoom);
        allBold = allBold && it.bold;
        anyItalic = anyItalic || it.italic;
        anyIndic = anyIndic || it.isIndicOrRtl;
      }
      if (lineText) {
        lines.push({
          text: repairDisjointedIndicAndLatinText(lineText),
          topPct: bucket.anchorTopPct,
          fontSize: maxFont,
          bold: allBold,
          italic: anyItalic,
          isIndicOrRtl: anyIndic,
        });
      }
    }

    const paras: {
      text: string;
      isHeading: boolean;
      fontSize: number;
      bold: boolean;
      italic: boolean;
      isIndicOrRtl: boolean;
    }[] = [];
    for (const ln of lines) {
      const isHeading = ln.fontSize >= 15 || (ln.bold && ln.text.length < 90);
      const prev = paras[paras.length - 1];
      if (
        prev &&
        !prev.isHeading &&
        !isHeading &&
        prev.text.length < 480 &&
        !/[.!?:।]$/.test(prev.text)
      ) {
        if (prev.text.endsWith("-")) {
          prev.text = `${prev.text.slice(0, -1)}${ln.text}`;
        } else {
          prev.text = `${prev.text} ${ln.text}`;
        }
        prev.isIndicOrRtl = prev.isIndicOrRtl || ln.isIndicOrRtl;
      } else {
        paras.push({
          text: ln.text,
          isHeading,
          fontSize: ln.fontSize,
          bold: ln.bold,
          italic: ln.italic,
          isIndicOrRtl: ln.isIndicOrRtl,
        });
      }
    }
    return paras.map((p) => ({
      ...p,
      text: repairDisjointedIndicAndLatinText(p.text),
    }));
  }, [viewMode, textSpans, zoom]);

  // Load PDFDocumentProxy when bytes change (with CMaps & standard fonts for Indic/Urdu PDFs)
  // Also pre-compute initial mobile/tablet auto-fit zoom BEFORE first paint to prevent double-render jitter
  useEffect(() => {
    let cancelled = false;
    let loadedDoc: pdfjsLib.PDFDocumentProxy | null = null;
    const copy = new Uint8Array(pdfBytes);
    const task = pdfjsLib.getDocument({
      data: copy,
      cMapUrl: "/pdfjs/cmaps/",
      cMapPacked: true,
      standardFontDataUrl: "/pdfjs/standard_fonts/",
      useSystemFonts: true,
    });
    task.promise
      .then(async (doc) => {
        if (cancelled) {
          doc.destroy().catch(() => {});
          return;
        }
        loadedDoc = doc;
        try {
          const p1 = await doc.getPage(1);
          if (cancelled) {
            doc.destroy().catch(() => {});
            return;
          }
          const naturalW = p1.getViewport({ scale: 1 }).width;
          setBasePageWidth(naturalW);
          if (
            typeof window !== "undefined" &&
            window.innerWidth < 1024 &&
            scrollContainerRef.current
          ) {
            const availW = Math.max(
              240,
              scrollContainerRef.current.clientWidth - (window.innerWidth < 640 ? 12 : 32)
            );
            const fit = Math.max(0.35, Math.min(1.4, Number((availW / naturalW).toFixed(2))));
            autoFittedDocRef.current = doc;
            setZoom(fit);
          }
        } catch {
          // keep default zoom/width if page 1 preview fails
        }
        if (cancelled) {
          doc.destroy().catch(() => {});
          return;
        }
        setTotalPages(doc.numPages);
        setPdfDoc(doc);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      if (loadedDoc) {
        loadedDoc.destroy().catch(() => {});
      }
    };
  }, [pdfBytes]);

  // Render HiDPI page offscreen then blit atomically (eliminates white flash & progressive jitter)
  useEffect(() => {
    if (!pdfDoc || !canvasRef.current) return;
    let cancelled = false;
    let renderTask: pdfjsLib.RenderTask | null = null;

    (async () => {
      const clampedPage = Math.max(1, Math.min(totalPages, pageNumber));
      const page = await pdfDoc.getPage(clampedPage);
      if (cancelled || !canvasRef.current) return;

      const baseVp = page.getViewport({ scale: 1 });
      if (
        autoFittedDocRef.current !== pdfDoc &&
        typeof window !== "undefined" &&
        window.innerWidth < 1024 &&
        scrollContainerRef.current
      ) {
        autoFittedDocRef.current = pdfDoc;
        const availW = Math.max(
          240,
          scrollContainerRef.current.clientWidth - (window.innerWidth < 640 ? 12 : 32)
        );
        const fit = Math.max(0.35, Math.min(1.4, Number((availW / baseVp.width).toFixed(2))));
        setBasePageWidth(baseVp.width);
        if (Math.abs(fit - zoom) > 0.04) {
          setZoom(fit);
          return;
        }
      }

      const viewport = page.getViewport({ scale: zoom });
      const cssW = Math.floor(viewport.width);
      const cssH = Math.floor(viewport.height);
      const dpr = Math.min(2, window.devicePixelRatio || 1);

      const offscreen = document.createElement("canvas");
      offscreen.width = Math.floor(viewport.width * dpr);
      offscreen.height = Math.floor(viewport.height * dpr);
      const offCtx = offscreen.getContext("2d");
      if (!offCtx) return;
      offCtx.setTransform(dpr, 0, 0, dpr, 0, 0);

      renderTask = page.render({ canvasContext: offCtx, viewport });
      await renderTask.promise;
      if (cancelled || !canvasRef.current) return;

      // Atomic swap to visible canvas once full page has finished rendering
      const canvas = canvasRef.current;
      canvas.width = offscreen.width;
      canvas.height = offscreen.height;
      canvas.style.width = `${cssW}px`;
      canvas.style.height = `${cssH}px`;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.drawImage(offscreen, 0, 0);
      setBasePageWidth(baseVp.width);
      setPageSize({ width: cssW, height: cssH });

      // Extract exact viewport-aligned text spans for native drag-to-highlight & layout/flow modes
      const tc = await page.getTextContent();
      if (cancelled) return;
      const styles = tc.styles as Record<string, { fontFamily?: string }> | undefined;
      setRawPdfItems(extractRawPdfTextItems(tc, viewport));
      const pageSample = tc.items
        .slice(0, 80)
        .map((it) => ("str" in it ? it.str : ""))
        .join(" ");
      const fontHints = Object.values(styles ?? {})
        .map((s) => s.fontFamily ?? "")
        .join(" ");
      const pageLegacyEncoding = detectLegacyIndicEncoding(
        fontHints,
        pageSample,
        bookLanguageCode
      );

      // Group adjacent kerning-split PDF items on the same line into whole words BEFORE legacy decoding
      const rawItems: {
        rawText: string;
        fontName: string;
        styleInfo: string;
        leftPct: number;
        rightPct: number;
        topPct: number;
        heightPct: number;
        fontSizePx: number;
        itemWidth: number;
      }[] = [];

      for (const item of tc.items) {
        if (!("str" in item) || !item.str) continue;
        const tx = pdfjsLib.Util.transform(viewport.transform, item.transform);
        const fontHeight = Math.hypot(tx[2], tx[3]) || 12;
        const itemWidth = Math.max(1, item.width * viewport.scale);
        const leftPct = Math.max(0, Math.min(100, (tx[4] / viewport.width) * 100));
        const widthPct = Math.max(0.1, Math.min(100, (itemWidth / viewport.width) * 100));
        const topPct = Math.max(0, Math.min(100, ((tx[5] - fontHeight * 0.85) / viewport.height) * 100));
        const heightPct = Math.max(0.8, Math.min(100, ((fontHeight * 1.1) / viewport.height) * 100));
        const fontName = "fontName" in item ? String(item.fontName) : "";
        const styleInfo = styles?.[fontName]?.fontFamily ?? "";
        rawItems.push({
          rawText: item.str,
          fontName,
          styleInfo,
          leftPct,
          rightPct: Math.min(100, leftPct + widthPct),
          topPct,
          heightPct,
          fontSizePx: fontHeight,
          itemWidth,
        });
      }

      // Sort strictly by Y first (transitive), then cluster into visual lines
      rawItems.sort((a, b) => a.topPct - b.topPct || a.leftPct - b.leftPct);

      const lineBuckets: {
        anchorTopPct: number;
        avgHeightPct: number;
        minLeftPct: number;
        maxRightPct: number;
        items: typeof rawItems;
      }[] = [];

      for (const cur of rawItems) {
        if (!cur.rawText.trim()) continue;
        const isIndicGlyph =
          INDIC_COMBINING_START_RE.test(cur.rawText) || /^[À-ÿïüðsÌ-íøù]/.test(cur.rawText);
        // Find matching line bucket (prefer nearest topPct within tolerance; allow wider vertical tolerance for subscript ottaksharas / superscript matras overlapping horizontally)
        let targetBucket: (typeof lineBuckets)[number] | null = null;
        for (let bi = lineBuckets.length - 1; bi >= Math.max(0, lineBuckets.length - 4); bi--) {
          const b = lineBuckets[bi];
          const dy = Math.abs(cur.topPct - b.anchorTopPct);
          const normalTol = Math.max(0.95, b.avgHeightPct * 0.78);
          const horizOverlap = cur.leftPct <= b.maxRightPct + 1.2 && cur.rightPct >= b.minLeftPct - 1.2;
          if (dy <= normalTol || (isIndicGlyph && horizOverlap && dy <= b.avgHeightPct * 1.55)) {
            targetBucket = b;
            break;
          }
        }
        if (targetBucket) {
          targetBucket.items.push(cur);
          targetBucket.minLeftPct = Math.min(targetBucket.minLeftPct, cur.leftPct);
          targetBucket.maxRightPct = Math.max(targetBucket.maxRightPct, cur.rightPct);
        } else {
          lineBuckets.push({
            anchorTopPct: cur.topPct,
            avgHeightPct: cur.heightPct,
            minLeftPct: cur.leftPct,
            maxRightPct: cur.rightPct,
            items: [cur],
          });
        }
      }

      const mergedRawWords: typeof rawItems = [];
      for (const bucket of lineBuckets) {
        bucket.items.sort((a, b) => a.leftPct - b.leftPct);
        let isFirstInLine = true;
        for (const cur of bucket.items) {
          const prev = isFirstInLine ? undefined : mergedRawWords[mergedRawWords.length - 1];
          isFirstInLine = false;
          const gap = prev ? cur.leftPct - prev.rightPct : 999;
          const spaceThresholdPct = prev
            ? Math.max(0.42, ((Math.max(prev.fontSizePx, cur.fontSizePx) * 0.24) / viewport.width) * 100)
            : 0;
          const startsWithIndicModifier =
            INDIC_COMBINING_START_RE.test(cur.rawText) || /^[À-ÿïüðsÌ-íøù]/.test(cur.rawText);
          const prevEndsWithJoiner =
            INDIC_VIRAMA_END_RE.test(prev?.rawText ?? "") || /[ï~Z]$/.test(prev?.rawText ?? "");
          const hasExplicitSpaceBoundary =
            prev && (/\s$/.test(prev.rawText) || /^\s/.test(cur.rawText)) && !startsWithIndicModifier;

          if (
            prev &&
            !hasExplicitSpaceBoundary &&
            (gap <= spaceThresholdPct ||
              ((startsWithIndicModifier || prevEndsWithJoiner) && gap <= spaceThresholdPct * 2.6))
          ) {
            prev.rawText += cur.rawText;
            prev.rightPct = Math.max(prev.rightPct, cur.rightPct);
            prev.itemWidth = ((prev.rightPct - prev.leftPct) / 100) * viewport.width;
            prev.fontSizePx = Math.max(prev.fontSizePx, cur.fontSizePx);
          } else {
            mergedRawWords.push({
              ...cur,
              rawText: cur.rawText.trim(),
            });
          }
        }
      }

      const spans: TextSpanBox[] = [];
      for (const wItem of mergedRawWords) {
        const itemEncoding =
          detectLegacyIndicEncoding(
            `${wItem.fontName} ${wItem.styleInfo}`,
            wItem.rawText,
            bookLanguageCode
          ) ?? pageLegacyEncoding;
        const textNorm = decodeLegacyIndicText(wItem.rawText, itemEncoding).normalize("NFC");
        const bold = /bold|black|heavy/i.test(wItem.fontName) || /bold/i.test(wItem.styleInfo);
        const italic = /italic|oblique/i.test(wItem.fontName) || /italic/i.test(wItem.styleInfo);
        const isIndicOrRtl = INDIC_OR_RTL_RE.test(textNorm);
        let scaleX = 1;
        if (!isIndicOrRtl) {
          ctx.font = `${bold ? "700 " : ""}${wItem.fontSizePx}px sans-serif`;
          const measured = Math.max(1, ctx.measureText(textNorm).width);
          scaleX = Math.max(0.5, Math.min(2.0, wItem.itemWidth / measured));
        }
        spans.push({
          text: textNorm,
          leftPct: wItem.leftPct,
          rightPct: wItem.rightPct,
          topPct: wItem.topPct,
          heightPct: wItem.heightPct,
          fontSizePx: wItem.fontSizePx,
          scaleX,
          bold,
          italic,
          isIndicOrRtl,
        });
      }
      setTextSpans(spans);
    })().catch(() => {});

    return () => {
      cancelled = true;
      renderTask?.cancel();
    };
  }, [pdfDoc, pageNumber, totalPages, zoom, bookLanguageCode]);

  const pushHistory = useCallback(() => {
    setPast((prev) => [...prev.slice(-49), { highlights: [...highlights], markups: [...activeMarkups] }]);
    setFuture([]);
  }, [highlights, activeMarkups]);

  const handleUndo = useCallback(async () => {
    if (past.length === 0) return;
    const previous = past[past.length - 1];
    setFuture((f) => [...f, { highlights: [...highlights], markups: [...activeMarkups] }]);
    setPast((p) => p.slice(0, -1));
    setSelectedId(null);
    await onReplaceChapterState(previous.highlights, previous.markups);
  }, [past, highlights, activeMarkups, onReplaceChapterState]);

  const handleRedo = useCallback(async () => {
    if (future.length === 0) return;
    const next = future[future.length - 1];
    setPast((p) => [...p.slice(-49), { highlights: [...highlights], markups: [...activeMarkups] }]);
    setFuture((f) => f.slice(0, -1));
    setSelectedId(null);
    await onReplaceChapterState(next.highlights, next.markups);
  }, [future, highlights, activeMarkups, onReplaceChapterState]);

  // Keyboard shortcuts: Cmd+Z / Cmd+Shift+Z / Delete
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        if (e.shiftKey) {
          handleRedo();
        } else {
          handleUndo();
        }
      } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "y") {
        e.preventDefault();
        handleRedo();
      } else if (e.key === "Backspace" || e.key === "Delete") {
        if (selectedId && document.activeElement?.tagName !== "INPUT" && document.activeElement?.tagName !== "TEXTAREA") {
          e.preventDefault();
          pushHistory();
          onDeleteMarkup(selectedId);
          setSelectedId(null);
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleUndo, handleRedo, selectedId, onDeleteMarkup, pushHistory]);

  const toPct = (clientX: number, clientY: number): [number, number] => {
    const rect = surfaceRef.current?.getBoundingClientRect();
    if (!rect || rect.width === 0 || rect.height === 0) return [0, 0];
    return [
      Math.max(0, Math.min(100, ((clientX - rect.left) / rect.width) * 100)),
      Math.max(0, Math.min(100, ((clientY - rect.top) / rect.height) * 100)),
    ];
  };

  // Native TextLayer drag-selection -> single highlight record with tight per-line word rects
  const handleTextLayerMouseUp = async () => {
    if (tool !== "highlight" || !surfaceRef.current || savingHighlightRef.current) return;
    const sel = window.getSelection();
    if (!sel || sel.isCollapsed || sel.rangeCount === 0) return;
    const selectedText = sel.toString().trim();
    if (!selectedText) return;

    const range = sel.getRangeAt(0);
    const hostRect = surfaceRef.current.getBoundingClientRect();
    if (hostRect.width === 0 || hostRect.height === 0) return;

    const rawRects = Array.from(range.getClientRects()).filter(
      (r) =>
        r.width >= 2 &&
        r.height >= 2 &&
        r.height <= hostRect.height * 0.12 &&
        r.right > hostRect.left &&
        r.left < hostRect.right &&
        r.bottom > hostRect.top &&
        r.top < hostRect.bottom
    );
    sel.removeAllRanges();
    if (rawRects.length === 0) return;

    // Group selection rects per line so multi-line selections highlight ONLY selected words
    const lineBoxes: { left: number; top: number; right: number; bottom: number; height: number }[] = [];
    for (const r of rawRects) {
      const clampedLeft = Math.max(hostRect.left, r.left);
      const clampedRight = Math.min(hostRect.right, r.right);
      const clampedTop = Math.max(hostRect.top, r.top);
      const clampedBottom = Math.min(hostRect.bottom, r.bottom);
      const existing = lineBoxes.find(
        (b) => Math.abs(clampedTop - b.top) <= Math.max(r.height, b.height) * 0.45
      );
      if (existing) {
        existing.left = Math.min(existing.left, clampedLeft);
        existing.right = Math.max(existing.right, clampedRight);
        existing.top = Math.min(existing.top, clampedTop);
        existing.bottom = Math.max(existing.bottom, clampedBottom);
        existing.height = existing.bottom - existing.top;
      } else {
        lineBoxes.push({
          left: clampedLeft,
          top: clampedTop,
          right: clampedRight,
          bottom: clampedBottom,
          height: clampedBottom - clampedTop,
        });
      }
    }

    const rects = lineBoxes
      .map((b) => {
        const x = Math.max(0, ((b.left - hostRect.left) / hostRect.width) * 100);
        const y = Math.max(0, ((b.top - hostRect.top) / hostRect.height) * 100);
        const w = Math.min(100 - x, ((b.right - b.left) / hostRect.width) * 100);
        const h = Math.min(100 - y, ((b.bottom - b.top) / hostRect.height) * 100);
        return { x, y, w, h };
      })
      .filter((r) => r.w >= 0.3 && r.h >= 0.3);

    if (rects.length === 0) return;

    savingHighlightRef.current = true;
    try {
      pushHistory();
      await onAddHighlight({
        id: crypto.randomUUID(),
        chapter_id: chapterId,
        page: pageNumber,
        color: color === "#0F172A" ? "#FDE047" : color,
        text: selectedText,
        x: rects[0].x,
        y: rects[0].y,
        w: rects[0].w,
        h: rects[0].h,
        rects,
        created_at: new Date().toISOString(),
      });
    } finally {
      savingHighlightRef.current = false;
    }
  };

  const handleSurfacePointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (tool === "select") {
      setSelectedId(null);
      return;
    }
    if (tool === "highlight" || tool === "eraser") return;

    const [x, y] = toPct(e.clientX, e.clientY);

    if (tool === "text" || tool === "note") {
      setInlinePrompt({ kind: tool, xPct: x, yPct: y, value: "" });
      return;
    }

    if (tool === "area_highlight") {
      e.currentTarget.setPointerCapture(e.pointerId);
      areaStartRef.current = [x, y];
      setDraftAreaRect({
        x,
        y,
        w: 0.5,
        h: 0.5,
        color: color === "#0F172A" ? "#FDE047" : color,
      });
      return;
    }

    e.currentTarget.setPointerCapture(e.pointerId);
    setDraftMarkup({
      id: crypto.randomUUID(),
      chapter_id: chapterId,
      page: pageNumber,
      kind: tool,
      color,
      points: [[x, y]],
      stroke_width: strokeWidth,
      opacity: 1,
      rotation_deg: 0,
      created_at: new Date().toISOString(),
    });
  };

  const handleSurfacePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const [x, y] = toPct(e.clientX, e.clientY);
    if (tool === "area_highlight" && areaStartRef.current) {
      const [sx, sy] = areaStartRef.current;
      setDraftAreaRect({
        x: Math.min(sx, x),
        y: Math.min(sy, y),
        w: Math.max(0.5, Math.abs(x - sx)),
        h: Math.max(0.5, Math.abs(y - sy)),
        color: color === "#0F172A" ? "#FDE047" : color,
      });
      return;
    }

    if (!draftMarkup) return;
    if (draftMarkup.kind === "pen" || draftMarkup.kind === "highlighter_stroke") {
      const last = draftMarkup.points[draftMarkup.points.length - 1];
      if (last && Math.hypot(x - last[0], y - last[1]) < 0.4) return;
      setDraftMarkup({ ...draftMarkup, points: [...draftMarkup.points, [x, y]] });
    } else {
      const start = draftMarkup.points[0];
      const nextBbox: [number, number, number, number] =
        draftMarkup.kind === "box" || draftMarkup.kind === "circle"
          ? [
              Math.min(start[0], x),
              Math.min(start[1], y),
              Math.max(1, Math.abs(x - start[0])),
              Math.max(1, Math.abs(y - start[1])),
            ]
          : undefined!;
      setDraftMarkup({
        ...draftMarkup,
        points: [start, [x, y]],
        bbox: nextBbox,
      });
    }
  };

  const handleSurfacePointerUp = async () => {
    if (tool === "area_highlight" && draftAreaRect) {
      const rect = draftAreaRect;
      areaStartRef.current = null;
      setDraftAreaRect(null);
      if (rect.w > 1 && rect.h > 1) {
        pushHistory();
        await onAddHighlight({
          id: crypto.randomUUID(),
          chapter_id: chapterId,
          page: pageNumber,
          color: rect.color,
          text: `Area highlight (Page ${pageNumber})`,
          x: rect.x,
          y: rect.y,
          w: rect.w,
          h: rect.h,
          created_at: new Date().toISOString(),
        });
      }
      return;
    }

    if (!draftMarkup) return;
    const finished = draftMarkup;
    setDraftMarkup(null);
    if (finished.points.length < 2) return;
    pushHistory();
    await onSaveMarkup(finished);
  };

  const placeAssetMarkup = async (args: {
    kind: "signature" | "stamp" | "equation";
    dataUrl: string;
    color: string;
    textContent?: string;
    stampKind?: string;
    wPct?: number;
    hPct?: number;
  }) => {
    pushHistory();
    const w = args.wPct ?? 22;
    const h = args.hPct ?? 8;
    const newMarkup: NcertMarkup = {
      id: crypto.randomUUID(),
      chapter_id: chapterId,
      page: pageNumber,
      kind: args.kind,
      color: args.color,
      points: [],
      bbox: [38, 42, w, h],
      stroke_width: 2,
      opacity: 1,
      rotation_deg: 0,
      text_content: args.textContent ?? null,
      asset_data_url: args.dataUrl,
      stamp_kind: args.stampKind ?? null,
      created_at: new Date().toISOString(),
    };
    await onSaveMarkup(newMarkup);
    setTool("select");
    setSelectedId(newMarkup.id);
  };

  const runPdfExport = async (opts: { onlyAnnotatedPages?: boolean; watermark?: WatermarkOptions }) => {
    setExporting(true);
    setStatusMsg(null);
    try {
      const outBytes = await exportAnnotatedPdfBytes({
        sourceBytes: pdfBytes,
        highlights,
        markups: activeMarkups,
        annotations,
        watermark: opts.watermark,
        onlyAnnotatedPages: opts.onlyAnnotatedPages,
      });

      if (isTauriRuntime()) {
        const dest = await saveDialog({
          defaultPath: defaultExportName,
          filters: [{ name: "PDF Document", extensions: ["pdf"] }],
        });
        if (!dest) return;
        await tauriApi.saveExportedPdfBytes(dest, Array.from(outBytes));
        setStatusMsg(`Saved PDF to ${dest}`);
      } else {
        const blob = new Blob([new Uint8Array(outBytes)], { type: "application/pdf" });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = defaultExportName;
        a.click();
        URL.revokeObjectURL(url);
        setStatusMsg("Downloaded annotated PDF.");
      }
    } catch (err) {
      setStatusMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setExporting(false);
    }
  };

  const runPngExport = async () => {
    if (!canvasRef.current) return;
    setExporting(true);
    setStatusMsg(null);
    try {
      const pngBytes = await exportPageAsPngBytes({
        sourceCanvas: canvasRef.current,
        highlights: pageHighlights,
        markups: pageMarkups,
        annotations: pageNotes,
      });
      if (isTauriRuntime()) {
        const dest = await saveDialog({
          defaultPath: defaultExportName.replace(/\.pdf$/i, `_page${pageNumber}.png`),
          filters: [{ name: "PNG Image", extensions: ["png"] }],
        });
        if (!dest) return;
        // Write PNG using Blob download or fs plugin; fallback to download link in webview
        const blob = new Blob([new Uint8Array(pngBytes)], { type: "image/png" });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = dest.split("/").pop() || `page_${pageNumber}.png`;
        a.click();
        URL.revokeObjectURL(url);
        setStatusMsg(`Exported Page ${pageNumber} as PNG.`);
      } else {
        const blob = new Blob([new Uint8Array(pngBytes)], { type: "image/png" });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = `page_${pageNumber}.png`;
        a.click();
        URL.revokeObjectURL(url);
      }
    } finally {
      setExporting(false);
    }
  };

  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-canvas)]">
      <AnnotationToolbar
        tool={tool}
        onSelectTool={setTool}
        color={color}
        onChangeColor={setColor}
        strokeWidth={strokeWidth}
        onChangeStrokeWidth={setStrokeWidth}
        canUndo={past.length > 0}
        canRedo={future.length > 0}
        onUndo={handleUndo}
        onRedo={handleRedo}
        onOpenSignPad={() => setSignModalOpen(true)}
        onOpenEquationModal={() => setEqModalOpen(true)}
        onExportFullPdf={() => runPdfExport({})}
        onExportAnnotatedPagesPdf={() => runPdfExport({ onlyAnnotatedPages: true })}
        onExportPagePng={runPngExport}
        onOpenWatermarkModal={() => setWatermarkModalOpen(true)}
        exporting={exporting}
        compactGrading={mode === "grading"}
      />

      {/* Page & Zoom Bar (single-row scrollable on phone) */}
      <div className="flex flex-nowrap items-center justify-between gap-2 overflow-x-auto no-scrollbar border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] px-2.5 py-1.5 text-xs md:flex-wrap md:px-3">
        <div className="flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            disabled={pageNumber <= 1}
            onClick={() => onPageChange(Math.max(1, pageNumber - 1))}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 disabled:opacity-40"
          >
            <ChevronLeft className="h-3.5 w-3.5" />
          </button>
          <span className="px-1.5 font-medium tabular-nums">
            Page {pageNumber} / {totalPages}
          </span>
          <button
            type="button"
            disabled={pageNumber >= totalPages}
            onClick={() => onPageChange(Math.min(totalPages, pageNumber + 1))}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 disabled:opacity-40"
          >
            <ChevronRight className="h-3.5 w-3.5" />
          </button>
        </div>

        {statusMsg && (
          <span className="truncate text-[11px] font-medium text-[var(--status-success)]">
            {statusMsg}
          </span>
        )}

        {viewMode !== "visual" && (
          <div className="inline-flex shrink-0 items-center gap-1.5">
            <button
              type="button"
              onClick={() => setKatexEnabled((v) => !v)}
              title="Render math equations, chemistry formulas, and Greek symbols with KaTeX in Clean Reading & Text Layout"
              className={`inline-flex items-center gap-1 rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition ${
                katexEnabled
                  ? "border-[var(--accent-primary)] bg-[var(--bg-active)] text-[var(--accent-primary)]"
                  : "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
              }`}
            >
              <span>∑ KaTeX: {katexEnabled ? "ON" : "OFF"}</span>
            </button>
            <button
              type="button"
              onClick={() => setStripWatermarks((v) => !v)}
              title="Automatically strip diagonal, translucent, oversized-overlapping & repeated watermarks before Clean Reading & Text Layout"
              className={`inline-flex items-center gap-1 rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition ${
                stripWatermarks
                  ? "border-sky-500/35 bg-sky-500/10 text-sky-700 dark:text-sky-300"
                  : "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
              }`}
            >
              <span>Watermark Clean: {stripWatermarks ? "ON" : "OFF"}</span>
              {stripWatermarks &&
                proofreadResult &&
                (proofreadResult.telemetry.watermarks_removed ?? 0) > 0 && (
                  <span className="rounded bg-sky-500/20 px-1.5 text-[10px] font-semibold tabular-nums">
                    {proofreadResult.telemetry.watermarks_removed} stripped
                  </span>
                )}
            </button>
            <button
              type="button"
              onClick={() => setShowWmCleaner(true)}
              className="rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-0.5 text-[10px] font-medium hover:bg-[var(--bg-hover)]"
              title="Open Fast / Deep / Batch Watermark Cleaner"
            >
              Clean PDF
            </button>
            <button
              type="button"
              onClick={() => setIndicProofreadEnabled((v) => !v)}
              title={
                proofreadResult
                  ? `MIPA Indic Proofread • Script: ${proofreadResult.telemetry.detected_script} • Quality: ${Math.round(proofreadResult.telemetry.quality_score * 100)}% • Glyph heals: ${proofreadResult.telemetry.glyph_repairs_applied ?? 0} • τ: ${proofreadResult.telemetry.adaptive_tau_pct.toFixed(2)}% • ${proofreadResult.telemetry.elapsed_ms.toFixed(1)}ms`
                  : "Toggle MIPA Viterbi Indic Proofreading"
              }
              className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition ${
                indicProofreadEnabled
                  ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
                  : "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
              }`}
            >
              <span>Indic Proofread: {indicProofreadEnabled ? "ON" : "RAW"}</span>
              {indicProofreadEnabled &&
                proofreadResult &&
                (proofreadResult.telemetry.viterbi_joins_applied > 0 ||
                  (proofreadResult.telemetry.glyph_repairs_applied ?? 0) > 0) && (
                  <span className="rounded bg-emerald-500/20 px-1.5 text-[10px] font-semibold tabular-nums">
                    {proofreadResult.telemetry.viterbi_joins_applied +
                      (proofreadResult.telemetry.glyph_repairs_applied ?? 0)}{" "}
                    fixed
                  </span>
                )}
            </button>
          </div>
        )}

        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            onClick={() => setZoom((z) => Math.max(0.35, Number((z - 0.15).toFixed(2))))}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 sm:p-1"
            title="Zoom Out"
          >
            <ZoomOut className="h-3.5 w-3.5" />
          </button>
          <span className="w-10 text-center font-medium tabular-nums sm:w-11">
            {Math.round(zoom * 100)}%
          </span>
          <button
            type="button"
            onClick={() => setZoom((z) => Math.min(2.8, Number((z + 0.15).toFixed(2))))}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 sm:p-1"
            title="Zoom In"
          >
            <ZoomIn className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => {
              fitToContainerWidth();
            }}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
            title="Fit PDF page to screen width"
          >
            Fit
          </button>
        </div>
      </div>

      {/* Scrollable Page Canvas + Native TextLayer + Interactive Overlay */}
      <div
        ref={scrollContainerRef}
        className="flex-1 overflow-auto overscroll-contain p-1.5 sm:p-4"
        style={{ WebkitOverflowScrolling: "touch" }}
      >
        <div
          className={
            viewMode === "flow"
              ? "mx-auto w-full max-w-[760px]"
              : "mx-auto w-fit max-w-none"
          }
        >
          <div
            ref={surfaceRef}
            onPointerDown={handleSurfacePointerDown}
            onPointerMove={handleSurfacePointerMove}
            onPointerUp={handleSurfacePointerUp}
            style={
              viewMode === "flow"
                ? { width: "100%", maxWidth: `${Math.max(760, Math.round(760 * zoom))}px`, minHeight: "65vh" }
                : viewMode === "layout"
                ? { width: `${pageSize.width}px`, height: `${pageSize.height}px` }
                : undefined
            }
            className={`relative bg-white shadow-[var(--shadow-md)] ${
              viewMode === "flow"
                ? "block w-full px-3.5 py-4 sm:px-10 sm:py-8"
                : "inline-block overflow-hidden"
            } ${
              tool === "highlight"
                ? "cursor-text touch-pan-x touch-pan-y"
                : tool === "select"
                ? "cursor-default touch-pan-x touch-pan-y"
                : "cursor-crosshair touch-none"
            }`}
          >
            <canvas ref={canvasRef} className={viewMode === "visual" ? "block" : "hidden"} />

            {viewMode === "flow" ? (
              /* Clean Reading Typography Layer (supports all iHatePDF tools + Indic/Urdu Unicode) */
              <div
                onMouseUp={handleTextLayerMouseUp}
                onPointerUp={handleTextLayerMouseUp}
                onTouchEnd={handleTextLayerMouseUp}
                style={{ fontFamily: "var(--font-sans)" }}
                className={`relative z-10 space-y-3 ${
                  tool === "highlight" ? "select-text" : "select-none"
                }`}
              >
                {hasBrokenTextEncoding && (
                  <div className="rounded-md border border-amber-300 bg-amber-50 px-3 py-2 text-xs text-amber-900">
                    This PDF uses custom non-Unicode font glyphs (legacy encoding). Switch to{" "}
                    <strong>Visual PDF</strong> mode for pixel-perfect rendering and area highlights.
                  </div>
                )}
                {mirageDoc && mirageDoc.blocks.length > 0 ? (
                  <MiragePageRenderer doc={mirageDoc} mode="flow" zoom={zoom} />
                ) : (proofreadResult?.flow_paragraphs ?? []).length === 0 && flowParagraphs.length === 0 ? (
                  <p className="text-sm text-slate-500">
                    No selectable text detected on this page (it may be a scanned image). Switch to Visual PDF to use Area Highlight or Pen.
                  </p>
                ) : proofreadResult && proofreadResult.flow_paragraphs.length > 0 ? (
                  proofreadResult.flow_paragraphs.map((para, idx) => {
                    const mathHtml = katexEnabled ? renderPdfMathHtml(para.text) : null;
                    const pStyle = {
                      fontFamily: scriptToFontFamily(para.script),
                      fontFeatureSettings: '"kern" 1, "liga" 1, "clig" 1',
                      fontSize: `${Math.max(
                        13,
                        Math.round((para.is_heading ? Math.min(22, para.font_size_px * 1.05) : 15) * zoom)
                      )}px`,
                      fontWeight: para.bold || para.is_heading ? 700 : 400,
                      fontStyle: para.italic ? "italic" : "normal",
                      unicodeBidi: "plaintext" as const,
                    };
                    const pClass = `leading-[1.85] ${
                      para.is_heading ? "mt-4 font-bold text-slate-950" : "text-slate-800"
                    }`;
                    return mathHtml ? (
                      <p
                        key={idx}
                        dir={para.rtl ? "rtl" : "auto"}
                        className={pClass}
                        style={pStyle}
                        dangerouslySetInnerHTML={{ __html: mathHtml }}
                      />
                    ) : (
                      <p key={idx} dir={para.rtl ? "rtl" : "auto"} className={pClass} style={pStyle}>
                        {para.text}
                      </p>
                    );
                  })
                ) : (
                  flowParagraphs.map((para, idx) => {
                    const mathHtml = katexEnabled ? renderPdfMathHtml(para.text) : null;
                    const pStyle = {
                      fontFamily: /[\u0600-\u06FF]/.test(para.text)
                        ? "var(--font-urdu)"
                        : "var(--font-sans)",
                      fontFeatureSettings: '"kern" 1, "liga" 1, "clig" 1',
                      fontSize: `${Math.max(
                        13,
                        Math.round((para.isHeading ? Math.min(22, para.fontSize * 1.05) : 15) * zoom)
                      )}px`,
                      fontWeight: para.bold || para.isHeading ? 700 : 400,
                      fontStyle: para.italic ? "italic" : "normal",
                      unicodeBidi: "plaintext" as const,
                    };
                    const pClass = `leading-[1.85] ${
                      para.isHeading ? "mt-4 font-bold text-slate-950" : "text-slate-800"
                    }`;
                    return mathHtml ? (
                      <p
                        key={idx}
                        dir="auto"
                        className={pClass}
                        style={pStyle}
                        dangerouslySetInnerHTML={{ __html: mathHtml }}
                      />
                    ) : (
                      <p key={idx} dir="auto" className={pClass} style={pStyle}>
                        {para.text}
                      </p>
                    );
                  })
                )}
              </div>
            ) : (
              /* Viewport-Aligned Selectable TextLayer (transparent in visual, crisp ink in layout) */
              <div
                onMouseUp={handleTextLayerMouseUp}
                className={`absolute inset-0 z-10 overflow-hidden ${
                  tool === "highlight" ? "pointer-events-auto select-text" : "pointer-events-none select-none"
                }`}
              >
                {viewMode === "layout" && hasBrokenTextEncoding && (
                  <div className="pointer-events-none absolute left-3 right-3 top-2 z-20 rounded border border-amber-300 bg-amber-50/95 px-2.5 py-1 text-[11px] text-amber-900">
                    Legacy non-Unicode glyph encoding detected in this PDF — use Visual PDF for exact glyphs.
                  </div>
                )}
                {viewMode === "layout" ? (
                  <div
                    style={{
                      width: `${pageSize.width / zoom}px`,
                      height: `${pageSize.height / zoom}px`,
                      transform: `scale(${zoom})`,
                      transformOrigin: "top left",
                    }}
                    className="relative overflow-hidden"
                  >
                    {mirageDoc && mirageDoc.blocks.length > 0 ? (
                      <MiragePageRenderer
                        doc={mirageDoc}
                        mode="layout"
                        zoom={1}
                        cssPageHeightPx={pageSize.height / zoom}
                      />
                    ) : proofreadResult && proofreadResult.layout_spans.length > 0
                      ? resolveProofreadLayoutRows(proofreadResult.layout_spans).map((sp, idx) => {
                          const indic = isIndicOrRtlScript(sp.script);
                          const mathHtml = katexEnabled ? renderPdfMathHtml(sp.text) : null;
                          const baseFontPx = sp.font_size_px / Math.max(0.25, zoom);
                          const spanStyle = {
                            left: `${sp.left_pct}%`,
                            top: `${sp.top_pct}%`,
                            maxWidth: `${sp.maxWidthPct}%`,
                            minHeight: `${sp.height_pct}%`,
                            fontSize: `${Math.max(6, indic ? baseFontPx * 0.92 : baseFontPx * 0.96)}px`,
                            fontFamily: scriptToFontFamily(sp.script),
                            fontFeatureSettings: '"kern" 1, "liga" 1, "clig" 1',
                            fontWeight: sp.bold ? 700 : 400,
                            fontStyle: sp.italic ? "italic" : "normal",
                            lineHeight: 1.24,
                            transformOrigin: "left top",
                          };
                          return mathHtml ? (
                            <span
                              key={idx}
                              dir={sp.rtl ? "rtl" : "ltr"}
                              title={sp.was_repaired ? "Repaired by MIPA Indic Proofreader" : undefined}
                              style={spanStyle}
                              className="absolute overflow-hidden whitespace-normal break-words text-slate-900 selection:bg-yellow-300/45"
                              dangerouslySetInnerHTML={{ __html: mathHtml }}
                            />
                          ) : (
                            <span
                              key={idx}
                              dir={sp.rtl ? "rtl" : "ltr"}
                              title={sp.was_repaired ? "Repaired by MIPA Indic Proofreader" : undefined}
                              style={spanStyle}
                              className="absolute overflow-hidden whitespace-normal break-words text-slate-900 selection:bg-yellow-300/45"
                            >
                              {sp.text}
                            </span>
                          );
                        })
                      : textSpans.map((sp, idx) => {
                          const mathHtml = katexEnabled ? renderPdfMathHtml(sp.text) : null;
                          const baseFontPx = sp.fontSizePx / Math.max(0.25, zoom);
                          const safeLeft = Math.max(0, Math.min(98.5, sp.leftPct));
                          const safeTop = Math.max(0, Math.min(98.5, sp.topPct));
                          const spanStyle = {
                            left: `${safeLeft}%`,
                            top: `${safeTop}%`,
                            maxWidth: `${Math.max(1, 100 - safeLeft)}%`,
                            height: `${sp.heightPct}%`,
                            fontSize: `${Math.max(6, sp.isIndicOrRtl ? baseFontPx * 0.92 : baseFontPx)}px`,
                            fontFamily: /[\u0600-\u06FF]/.test(sp.text)
                              ? "var(--font-urdu)"
                              : "var(--font-sans)",
                            fontFeatureSettings: '"kern" 1, "liga" 1, "clig" 1',
                            fontWeight: sp.bold ? 700 : 400,
                            fontStyle: sp.italic ? "italic" : "normal",
                            lineHeight: 1.15,
                            transform:
                              sp.isIndicOrRtl || mathHtml
                                ? undefined
                                : `scaleX(${sp.scaleX.toFixed(4)})`,
                            transformOrigin: "left top",
                          };
                          return mathHtml ? (
                            <span
                              key={idx}
                              dir="auto"
                              style={spanStyle}
                              className="absolute overflow-hidden whitespace-normal break-words text-slate-900 selection:bg-yellow-300/45"
                              dangerouslySetInnerHTML={{ __html: mathHtml }}
                            />
                          ) : (
                            <span
                              key={idx}
                              dir="auto"
                              style={spanStyle}
                              className="absolute overflow-hidden whitespace-normal break-words text-slate-900 selection:bg-yellow-300/45"
                            >
                              {sp.text}
                            </span>
                          );
                        })}
                  </div>
                ) : (
                  textSpans.map((sp, idx) => {
                    const spanStyle = {
                      left: `${Math.max(0, Math.min(98.5, sp.leftPct))}%`,
                      top: `${Math.max(0, Math.min(98.5, sp.topPct))}%`,
                      maxWidth: `${Math.max(1, 100 - Math.max(0, Math.min(98.5, sp.leftPct)))}%`,
                      height: `${sp.heightPct}%`,
                      fontSize: `${Math.max(8, sp.isIndicOrRtl ? sp.fontSizePx * 0.92 : sp.fontSizePx)}px`,
                      fontFamily: /[\u0600-\u06FF]/.test(sp.text)
                        ? "var(--font-urdu)"
                        : "var(--font-sans)",
                      fontFeatureSettings: '"kern" 1, "liga" 1, "clig" 1',
                      fontWeight: sp.bold ? 700 : 400,
                      fontStyle: sp.italic ? "italic" : "normal",
                      lineHeight: 1.15,
                      transform: sp.isIndicOrRtl ? undefined : `scaleX(${sp.scaleX.toFixed(4)})`,
                      transformOrigin: "left top",
                    };
                    return (
                      <span
                        key={idx}
                        dir="auto"
                        style={spanStyle}
                        className="absolute overflow-hidden whitespace-pre text-transparent selection:bg-yellow-300/45"
                      >
                        {sp.text}
                      </span>
                    );
                  })
                )}
              </div>
            )}

            <InteractiveOverlay
              surfaceRef={surfaceRef}
              tool={tool}
              highlights={pageHighlights}
              markups={pageMarkups}
              annotations={pageNotes}
              draftMarkup={draftMarkup}
              draftAreaRect={draftAreaRect}
              selectedId={selectedId}
              focusedItemId={focusedItemId}
              onSelect={setSelectedId}
              onPreviewMarkupChange={(updated) => {
                setLocalMarkupsOverride(
                  activeMarkups.map((m) => (m.id === updated.id ? updated : m))
                );
              }}
              onCommitMarkupChange={async (updated) => {
                setLocalMarkupsOverride(null);
                pushHistory();
                await onUpsertMarkup(updated);
              }}
              onDeleteMarkup={async (id) => {
                pushHistory();
                await onDeleteMarkup(id);
              }}
              onDeleteHighlight={async (id) => {
                pushHistory();
                await onDeleteHighlight(id);
              }}
              onDuplicateMarkup={async (m) => {
                pushHistory();
                const bbox: [number, number, number, number] | undefined = m.bbox
                  ? [
                      Math.min(85, m.bbox[0] + 3),
                      Math.min(85, m.bbox[1] + 3),
                      m.bbox[2],
                      m.bbox[3],
                    ]
                  : undefined;
                await onSaveMarkup({
                  ...m,
                  id: crypto.randomUUID(),
                  bbox,
                  created_at: new Date().toISOString(),
                });
              }}
              onClickPinnedNote={onClickPinnedNote}
            />

            {/* Inline Prompt for Text Callout or Pinned Note */}
            {inlinePrompt && (
              <div
                onPointerDown={(e) => e.stopPropagation()}
                style={{
                  left: `${Math.min(72, inlinePrompt.xPct)}%`,
                  top: `${Math.min(82, inlinePrompt.yPct)}%`,
                }}
                className="absolute z-30 w-56 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-2 shadow-[var(--shadow-float)]"
              >
                <input
                  autoFocus
                  type="text"
                  value={inlinePrompt.value}
                  onChange={(e) => setInlinePrompt({ ...inlinePrompt, value: e.target.value })}
                  placeholder={
                    inlinePrompt.kind === "note" ? "Pinned sticky note…" : "Text callout…"
                  }
                  onKeyDown={async (e) => {
                    if (e.key === "Escape") {
                      setInlinePrompt(null);
                    } else if (e.key === "Enter" && inlinePrompt.value.trim()) {
                      const txt = inlinePrompt.value.trim();
                      setInlinePrompt(null);
                      if (inlinePrompt.kind === "note" && onAddPinnedNote) {
                        await onAddPinnedNote(pageNumber, inlinePrompt.xPct, inlinePrompt.yPct, txt);
                      } else {
                        pushHistory();
                        await onSaveMarkup({
                          id: crypto.randomUUID(),
                          chapter_id: chapterId,
                          page: pageNumber,
                          kind: "text",
                          color,
                          points: [],
                          bbox: [inlinePrompt.xPct, inlinePrompt.yPct, 24, 6],
                          stroke_width: 2,
                          opacity: 1,
                          rotation_deg: 0,
                          text_content: txt,
                          created_at: new Date().toISOString(),
                        });
                      }
                    }
                  }}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
                />
                <div className="mt-1.5 flex justify-end gap-1">
                  <button
                    type="button"
                    onClick={() => setInlinePrompt(null)}
                    className="rounded px-2 py-0.5 text-[10px] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                  >
                    Cancel
                  </button>
                  <button
                    type="button"
                    onClick={async () => {
                      if (!inlinePrompt.value.trim()) return;
                      const txt = inlinePrompt.value.trim();
                      setInlinePrompt(null);
                      if (inlinePrompt.kind === "note" && onAddPinnedNote) {
                        await onAddPinnedNote(pageNumber, inlinePrompt.xPct, inlinePrompt.yPct, txt);
                      } else {
                        pushHistory();
                        await onSaveMarkup({
                          id: crypto.randomUUID(),
                          chapter_id: chapterId,
                          page: pageNumber,
                          kind: "text",
                          color,
                          points: [],
                          bbox: [inlinePrompt.xPct, inlinePrompt.yPct, 24, 6],
                          stroke_width: 2,
                          opacity: 1,
                          rotation_deg: 0,
                          text_content: txt,
                          created_at: new Date().toISOString(),
                        });
                      }
                    }}
                    className="rounded bg-[var(--accent-primary)] px-2 py-0.5 text-[10px] font-medium text-white"
                  >
                    Place
                  </button>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>

      <SignaturePadModal
        open={signModalOpen}
        onClose={() => setSignModalOpen(false)}
        onPlaceSignature={(dataUrl, inkColor) =>
          placeAssetMarkup({
            kind: "signature",
            dataUrl,
            color: inkColor,
            wPct: 24,
            hPct: 9,
          })
        }
        onPlaceStamp={(preset: StampPreset, dataUrl: string) =>
          placeAssetMarkup({
            kind: "stamp",
            dataUrl,
            color: preset.color,
            textContent: preset.badgeText,
            stampKind: preset.id,
            wPct: preset.id === "tick" || preset.id === "cross" ? 8 : 22,
            hPct: preset.id === "tick" || preset.id === "cross" ? 6 : 6,
          })
        }
      />

      <EquationStampModal
        open={eqModalOpen}
        defaultColor={color}
        onClose={() => setEqModalOpen(false)}
        onPlaceEquation={(dataUrl, formula, eqColor) =>
          placeAssetMarkup({
            kind: "equation",
            dataUrl,
            color: eqColor,
            textContent: formula,
            wPct: 28,
            hPct: 7,
          })
        }
      />

      <WatermarkModal
        open={watermarkModalOpen}
        initial={watermarkOpts}
        onClose={() => setWatermarkModalOpen(false)}
        onExportWithWatermark={(opts) => {
          setWatermarkOpts(opts);
          runPdfExport({ watermark: opts });
        }}
      />
      {showWmCleaner && (
        <WatermarkCleanerModal onClose={() => setShowWmCleaner(false)} />
      )}
    </div>
  );
};
