import React, { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import {
  ExternalLink,
  BookOpen,
  FileCheck,
  X,
  Plus,
  Search,
  Download,
  Upload,
  Highlighter,
  PenTool,
  Square,
  Underline,
  Eraser,
  ChevronLeft,
  ChevronRight,
  ChevronDown,
  ChevronUp,
  Trash2,
  Loader2,
  StickyNote,
  QrCode,
  Tag,
} from "lucide-react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import * as pdfjsLib from "pdfjs-dist";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { QrStickerSheetModal } from "@/components/common/QrStickerSheetModal";
import { TaxonomyTagModal } from "@/components/common/TaxonomyTagModal";
import { TaxonomyChipBar } from "@/components/common/TaxonomyChipBar";
import { DialCodeBadge } from "@/components/common/DialCodeBadge";
import { useAppStore } from "@/store/appStore";
import { PdfAnnotationStudio } from "@/components/pdf/PdfAnnotationStudio";
import { resolveProofreadLayoutRows } from "@/components/pdf/layoutGeometry";
import { renderPdfMathHtml } from "@/components/pdf/pdfMathFormat";
import {
  decodeLegacyIndicText,
  detectLegacyIndicEncoding,
  repairDisjointedIndicAndLatinText,
} from "@/components/pdf/indicLegacyDecoder";
import {
  extractRawPdfTextItems,
  isIndicOrRtlScript,
  sampleDocumentWatermarks,
  scriptToFontFamily,
  useProofreadPdfPage,
} from "@/components/pdf/indicLayoutProofreader";
import type { RawPdfTextItem } from "@/lib/types";

pdfjsLib.GlobalWorkerOptions.workerSrc = new URL(
  "pdfjs-dist/build/pdf.worker.min.mjs",
  import.meta.url
).toString();
import { openExternalUrl, isTauriRuntime, shouldUseRemoteOrTauri, tauriApi } from "@/lib/tauriApi";
import type {
  JsonDocument,
  NcertBookPayload,
  NcertHighlight,
  PdfReadResult,
} from "@/lib/types";

type ReaderTool = "select" | "highlight" | "pen" | "box" | "underline" | "erase";

const HIGHLIGHT_COLORS = [
  { id: "yellow", label: "Yellow", hex: "#fef08a", stroke: "#ca8a04" },
  { id: "green", label: "Green", hex: "#bbf7d0", stroke: "#16a34a" },
  { id: "blue", label: "Blue", hex: "#bfdbfe", stroke: "#2563eb" },
  { id: "pink", label: "Pink", hex: "#fbcfe8", stroke: "#db2777" },
] as const;

const CATALOG_BATCH_SIZE = 48;

interface NcertBookCardProps {
  book: JsonDocument<NcertBookPayload>;
  taxonomy?: import("@/lib/types").TaxonomyMappingPayload;
  dial?: import("@/lib/types").DialCodePayload;
  lanBaseUrl?: string;
  onOpen: (book: JsonDocument<NcertBookPayload>) => void;
  onTag: (book: JsonDocument<NcertBookPayload>) => void;
  onDialQr: (book: JsonDocument<NcertBookPayload>) => void;
  onRemoveDial: (bookId: string) => void;
}

const NcertBookCard: React.FC<NcertBookCardProps> = React.memo(({ book, taxonomy, dial, lanBaseUrl, onOpen, onTag, onDialQr, onRemoveDial }) => {
  const setActiveModule = useAppStore((s) => s.setActiveModule);
  const hlCount = book.payload.highlights?.length ?? 0;
  const mkCount = book.payload.markups?.length ?? 0;
  const noteCount = book.payload.annotations.length;
  const isNcf = book.payload.edition === "ncf_2023";
  const replaced = book.payload.replaced_titles ?? [];
  return (
    <div style={{ contentVisibility: "auto", containIntrinsicSize: "0 156px" }}>
      <SurfaceCard interactive className="flex h-full flex-col justify-between p-4">
        <div>
          <div className="flex flex-wrap items-center justify-between gap-1 text-xs">
            <span className="rounded bg-[var(--bg-active)] px-2 py-0.5 font-semibold text-[var(--accent-primary)]">
              Class {book.payload.grade_level} • {book.payload.subject_category}
            </span>
            <div className="flex items-center gap-1">
              {isNcf ? (
                <span
                  title={replaced.length ? `Replaced: ${replaced.join(", ")}` : "NCF 2026-27 edition"}
                  className="rounded bg-emerald-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-emerald-800 dark:text-emerald-300"
                >
                  NCF 2026–27
                </span>
              ) : book.payload.edition === "legacy" ? (
                <span className="rounded bg-amber-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-amber-800 dark:text-amber-300">
                  Legacy
                </span>
              ) : null}
              <span className="uppercase text-[var(--text-muted)]">
                {book.payload.language_code}
              </span>
            </div>
          </div>
          <h2 className="mt-2.5 text-base font-semibold">{book.payload.book_title}</h2>
          <p className="mt-1 flex items-center gap-1.5 text-xs text-[var(--text-secondary)]">
            <BookOpen className="h-3.5 w-3.5 text-[var(--text-muted)]" />
            {book.payload.chapters.length} chapters
            {book.payload.local_pdf_relpath && (
              <span className="ml-2 rounded bg-[var(--status-success-bg)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--status-success)]">
                PDF Cached
              </span>
            )}
          </p>
          {(taxonomy || dial) && (
            <div className="mt-2 flex flex-wrap items-center gap-1.5">
              {taxonomy && <TaxonomyChipBar mapping={taxonomy} compact />}
              {dial && (
                <DialCodeBadge
                  code={dial.code}
                  label={book.payload.book_title}
                  lanBaseUrl={lanBaseUrl}
                  scanCount={dial.scan_count}
                  onRemove={() => onRemoveDial(book.id)}
                />
              )}
            </div>
          )}
        </div>

        <div className="mt-4 flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-3">
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => openExternalUrl(book.payload.ncert_portal_url)}
              className="inline-flex items-center gap-1 text-xs font-medium text-[var(--accent-primary)] hover:underline"
            >
              Portal <ExternalLink className="h-3 w-3" />
            </button>
            <button
              type="button"
              onClick={() => onTag(book)}
              className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
              title="Map NCERT book to CBSE / State Boards"
            >
              <Tag className="h-2.5 w-2.5" /> Boards
            </button>
            <button
              type="button"
              onClick={() => onDialQr(book)}
              className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
              title="Generate offline DIAL QR code"
            >
              <QrCode className="h-2.5 w-2.5" /> DIAL
            </button>
            <button
              type="button"
              onClick={() => setActiveModule("tests")}
              className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] px-1.5 py-0.5 text-[10px] font-medium text-[var(--accent-primary)] hover:border-[var(--accent-primary)]"
              title="Practice chapter Q&A bank in Test Maker & QuML Player"
            >
              Chapter Q&amp;A
            </button>
          </div>
          <button
            type="button"
            onClick={() => onOpen(book)}
            className="inline-flex items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
          >
            <FileCheck className="h-3.5 w-3.5" />
            Read &amp; Markup ({hlCount + mkCount + noteCount})
          </button>
        </div>
      </SurfaceCard>
    </div>
  );
});
NcertBookCard.displayName = "NcertBookCard";

interface NcertCatalogGridProps {
  books: JsonDocument<NcertBookPayload>[];
  taxMap: Record<string, import("@/lib/types").TaxonomyMappingPayload>;
  dialMap: Record<string, import("@/lib/types").DialCodePayload>;
  lanBaseUrl?: string;
  visibleCount: number;
  onLoadMore: () => void;
  onOpenBook: (book: JsonDocument<NcertBookPayload>) => void;
  onTagBook: (book: JsonDocument<NcertBookPayload>) => void;
  onDialBook: (book: JsonDocument<NcertBookPayload>) => void;
  onRemoveDial: (bookId: string) => void;
}

const NcertCatalogGrid: React.FC<NcertCatalogGridProps> = React.memo(
  ({ books, taxMap, dialMap, lanBaseUrl, visibleCount, onLoadMore, onOpenBook, onTagBook, onDialBook, onRemoveDial }) => {
    const sentinelRef = useRef<HTMLDivElement | null>(null);
    const hasMore = visibleCount < books.length;
    const shown = useMemo(() => books.slice(0, visibleCount), [books, visibleCount]);

    useEffect(() => {
      if (!hasMore || typeof IntersectionObserver === "undefined") return;
      const el = sentinelRef.current;
      if (!el) return;
      const observer = new IntersectionObserver(
        (entries) => {
          if (entries.some((e) => e.isIntersecting)) {
            onLoadMore();
          }
        },
        { rootMargin: "480px 0px" }
      );
      observer.observe(el);
      return () => observer.disconnect();
    }, [hasMore, onLoadMore]);

    return (
      <>
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
          {shown.map((book) => (
            <NcertBookCard
              key={book.id}
              book={book}
              taxonomy={taxMap[book.id]}
              dial={dialMap[book.id]}
              lanBaseUrl={lanBaseUrl}
              onOpen={onOpenBook}
              onTag={onTagBook}
              onDialQr={onDialBook}
              onRemoveDial={onRemoveDial}
            />
          ))}
        </div>
        {hasMore && (
          <div ref={sentinelRef} className="flex flex-col items-center gap-2 py-4">
            <span className="text-[11px] text-[var(--text-muted)]">
              Showing {shown.length} of {books.length} books
            </span>
            <button
              type="button"
              onClick={onLoadMore}
              className="inline-flex h-8 items-center rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-4 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
            >
              Show {Math.min(CATALOG_BATCH_SIZE, books.length - shown.length)} more
            </button>
          </div>
        )}
      </>
    );
  }
);
NcertCatalogGrid.displayName = "NcertCatalogGrid";

export const NcertHubView: React.FC = () => {
  const [books, setBooks] = useState<JsonDocument<NcertBookPayload>[]>([]);
  const [loadingBooks, setLoadingBooks] = useState(true);
  const [selectedGrade, setSelectedGrade] = useState<number | "all">("all");
  const [classMenuOpen, setClassMenuOpen] = useState(false);
  const [subjectMenuOpen, setSubjectMenuOpen] = useState(false);
  const [selectedSubject, setSelectedSubject] = useState<string>("All");
  const [selectedBoard, setSelectedBoard] = useState<string>("All");
  const [taxMap, setTaxMap] = useState<Record<string, import("@/lib/types").TaxonomyMappingPayload>>({});
  const [dialMap, setDialMap] = useState<Record<string, import("@/lib/types").DialCodePayload>>({});
  const [searchQuery, setSearchQuery] = useState("");
  const deferredSearchQuery = useDeferredValue(searchQuery);
  const [visibleCount, setVisibleCount] = useState(CATALOG_BATCH_SIZE);
  const [activeBookId, setActiveBookId] = useState<string | null>(null);

  // Reader state
  const [selectedChapter, setSelectedChapter] = useState<number>(1);
  const [pdfData, setPdfData] = useState<PdfReadResult | null>(null);
  const [currentPage, setCurrentPage] = useState<number>(1);
  const [loadingPdf, setLoadingPdf] = useState(false);
  const [pdfError, setPdfError] = useState<string | null>(null);
  const zoom = 1;
  const [viewMode, setViewMode] = useState<"visual" | "flow" | "layout">("visual");
  const [pdfDoc, setPdfDoc] = useState<pdfjsLib.PDFDocumentProxy | null>(null);
  const [rawPdfBytes, setRawPdfBytes] = useState<Uint8Array | null>(null);
  const [focusedItemId, setFocusedItemId] = useState<string | null>(null);
  const [forceEncoding, setForceEncoding] = useState<string>("auto");
  const [visualPageCount, setVisualPageCount] = useState<number>(0);
  const [layoutPageSize, setLayoutPageSize] = useState<{ width: number; height: number }>({
    width: 595,
    height: 842,
  });
  const [layoutTextItems, setLayoutTextItems] = useState<
    {
      text: string;
      leftPct: number;
      topPct: number;
      heightPct: number;
      fontSizePx: number;
      scaleX: number;
      bold: boolean;
      italic: boolean;
    }[]
  >([]);
  const [rawFallbackPdfItems, setRawFallbackPdfItems] = useState<RawPdfTextItem[]>([]);

  // Markup & highlight tool state
  const [tool, setTool] = useState<ReaderTool>("highlight");
  const [color, setColor] = useState<string>("yellow");
  const pageSurfaceRef = useRef<HTMLDivElement | null>(null);
  const pdfDocRef = useRef<pdfjsLib.PDFDocumentProxy | null>(null);
  const loadSeqRef = useRef(0);
  const focusTimerRef = useRef<number | null>(null);

  const replacePdfDoc = useCallback((next: pdfjsLib.PDFDocumentProxy | null) => {
    const prev = pdfDocRef.current;
    pdfDocRef.current = next;
    setPdfDoc(next);
    if (prev && prev !== next) {
      prev.destroy().catch(() => {});
    }
  }, []);

  useEffect(() => {
    return () => {
      if (focusTimerRef.current !== null) window.clearTimeout(focusTimerRef.current);
      if (pdfDocRef.current) {
        pdfDocRef.current.destroy().catch(() => {});
        pdfDocRef.current = null;
      }
    };
  }, []);

  // Margin notes state
  const [newNote, setNewNote] = useState("");
  const [newNotePage, setNewNotePage] = useState(1);
  const [expandedHighlightIds, setExpandedHighlightIds] = useState<Set<string>>(() => new Set());
  const [showSidebar, setShowSidebar] = useState(() =>
    typeof window !== "undefined" ? window.innerWidth >= 1024 : true
  );
  const [readerActionsOpen, setReaderActionsOpen] = useState(false);

  const toggleHighlightExpanded = useCallback((id: string) => {
    setExpandedHighlightIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }, []);

  useEffect(() => {
    setExpandedHighlightIds(new Set());
  }, [activeBookId]);

  useEffect(() => {
    let cancelled = false;
    setLoadingBooks(true);
    tauriApi
      .listNcertBooks()
      .then((list) => {
        if (cancelled) return;
        const sorted = [...list].sort(
          (a, b) =>
            a.payload.grade_level - b.payload.grade_level ||
            a.payload.subject_category.localeCompare(b.payload.subject_category) ||
            a.payload.book_title.localeCompare(b.payload.book_title)
        );
        setBooks(sorted);
      })
      .catch(() => {})
      .finally(() => {
        if (!cancelled) setLoadingBooks(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!activeBookId) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setActiveBookId(null);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeBookId]);

  const subjects = useMemo(() => {
    const set = new Set<string>();
    for (const b of books) {
      if (selectedGrade === "all" || b.payload.grade_level === selectedGrade) {
        set.add(b.payload.subject_category);
      }
    }
    return ["All", ...Array.from(set).sort()];
  }, [books, selectedGrade]);

  useEffect(() => {
    if (!subjects.includes(selectedSubject)) {
      setSelectedSubject("All");
    }
  }, [subjects, selectedSubject]);

  const searchIndex = useMemo(() => {
    const map = new Map<string, string>();
    for (const b of books) {
      map.set(
        b.id,
        `${b.payload.book_title} ${b.payload.subject_category}`.toLowerCase()
      );
    }
    return map;
  }, [books]);

  const filtered = useMemo(() => {
    const q = deferredSearchQuery.trim().toLowerCase();
    return books.filter((b) => {
      if (selectedGrade !== "all" && b.payload.grade_level !== selectedGrade) return false;
      if (selectedSubject !== "All" && b.payload.subject_category !== selectedSubject) return false;
      if (selectedBoard !== "All") {
        const tm = taxMap[b.id];
        const hit =
          tm?.organisational_framework.board === selectedBoard ||
          tm?.target_frameworks.some((tf) => tf.board === selectedBoard);
        if (!hit) return false;
      }
      if (q && !(searchIndex.get(b.id) ?? "").includes(q)) return false;
      return true;
    });
  }, [books, selectedGrade, selectedSubject, selectedBoard, taxMap, deferredSearchQuery, searchIndex]);

  useEffect(() => {
    setVisibleCount(CATALOG_BATCH_SIZE);
  }, [selectedGrade, selectedSubject, deferredSearchQuery]);

  const handleLoadMoreBooks = useCallback(() => {
    setVisibleCount((c) => c + CATALOG_BATCH_SIZE);
  }, []);

  const activeBook = useMemo(
    () => books.find((b) => b.id === activeBookId) ?? null,
    [books, activeBookId]
  );

  const updateBookInList = (updated: JsonDocument<NcertBookPayload>) => {
    setBooks((prev) => prev.map((b) => (b.id === updated.id ? updated : b)));
  };

  const loadPdfForBook = useCallback(
    async (bookId: string, chapterNum: number, encOverride?: string) => {
      const seq = ++loadSeqRef.current;
      if (!shouldUseRemoteOrTauri()) {
        setPdfData(null);
        setPdfError("In-app PDF viewing requires the MCraft desktop app or a connected School LAN session.");
        return;
      }
      setLoadingPdf(true);
      setPdfError(null);
      try {
        const bytesBuf = await tauriApi.readNcertPdfBytes(bookId, chapterNum);
        if (seq !== loadSeqRef.current) return;
        const bytesArr = new Uint8Array(bytesBuf);
        const doc = await pdfjsLib.getDocument({
          data: new Uint8Array(bytesArr),
          cMapUrl: "/pdfjs/cmaps/",
          cMapPacked: true,
          standardFontDataUrl: "/pdfjs/standard_fonts/",
          useSystemFonts: true,
        }).promise;
        if (seq !== loadSeqRef.current) {
          doc.destroy().catch(() => {});
          return;
        }
        setRawPdfBytes(bytesArr);
        replacePdfDoc(doc);
        setVisualPageCount(doc.numPages);
        setCurrentPage(1);
        setNewNotePage(1);
        setLoadingPdf(false);

        const enc = encOverride ?? forceEncoding;
        tauriApi
          .readNcertPdfPages(bookId, chapterNum, {
            forceEncoding: enc,
            forceOcr: enc === "ocr",
          })
          .then((textRes) => {
            if (seq === loadSeqRef.current) setPdfData(textRes);
          })
          .catch(() => {
            if (seq === loadSeqRef.current) setPdfData(null);
          });
      } catch (err) {
        if (seq !== loadSeqRef.current) return;
        setRawPdfBytes(null);
        replacePdfDoc(null);
        setVisualPageCount(0);
        setPdfData(null);
        setPdfError(
          typeof err === "object" && err !== null && "message" in err
            ? String((err as { message: string }).message)
            : String(err)
        );
        setLoadingPdf(false);
      }
    },
    [forceEncoding, replacePdfDoc]
  );

  const openBookReader = useCallback(
    (book: JsonDocument<NcertBookPayload>) => {
      const firstCh = book.payload.chapters[0]?.number ?? 1;
      setActiveBookId(book.id);
      setSelectedChapter(firstCh);
      setCurrentPage(1);
      setNewNotePage(1);
      setRawPdfBytes(null);
      replacePdfDoc(null);
      setVisualPageCount(0);
      setPdfData(null);
      setPdfError(null);
      setLoadingPdf(true);
      loadPdfForBook(book.id, firstCh);
    },
    [loadPdfForBook, replacePdfDoc]
  );

  const handleDownloadChapter = async () => {
    if (!activeBook) return;
    setLoadingPdf(true);
    setPdfError(null);
    try {
      const updated = await tauriApi.downloadNcertChapterPdf(activeBook.id, selectedChapter);
      updateBookInList(updated);
      await loadPdfForBook(activeBook.id, selectedChapter);
    } catch (err) {
      setPdfError(
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: string }).message)
          : String(err)
      );
      setLoadingPdf(false);
    }
  };

  const handleAttachLocalPdf = async () => {
    if (!activeBook) return;
    if (!isTauriRuntime()) {
      setPdfError("Attaching a local PDF file path requires the MCraft desktop app. Use 'Fetch Ch. PDF' to download from NCERT directly.");
      return;
    }
    const picked = await openDialog({
      multiple: false,
      filters: [{ name: "PDF Textbook", extensions: ["pdf"] }],
    });
    if (!picked || typeof picked !== "string") return;
    setLoadingPdf(true);
    setPdfError(null);
    try {
      const updated = await tauriApi.attachLocalNcertPdf(activeBook.id, picked);
      updateBookInList(updated);
      await loadPdfForBook(activeBook.id, selectedChapter);
    } catch (err) {
      setPdfError(
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: string }).message)
          : String(err)
      );
      setLoadingPdf(false);
    }
  };

  const activeChapterObj = useMemo(() => {
    if (!activeBook) return null;
    return (
      activeBook.payload.chapters.find((c) => c.number === selectedChapter) ??
      activeBook.payload.chapters[0] ??
      null
    );
  }, [activeBook, selectedChapter]);

  const totalPages = visualPageCount || pdfData?.pages.length || 0;

  // Extract exact pdfjs-dist text & viewport geometry for Clean Reading ("flow") and Text Layout ("layout")
  useEffect(() => {
    if (viewMode === "visual" || !pdfDoc) return;
    let cancelled = false;
    (async () => {
      const pageNum = Math.max(1, Math.min(pdfDoc.numPages, currentPage));
      const page = await pdfDoc.getPage(pageNum);
      if (cancelled) return;

      const baseVp = page.getViewport({ scale: 1 });
      const targetWidth = 760 * zoom;
      const scale = targetWidth / baseVp.width;
      const viewport = page.getViewport({ scale });
      setLayoutPageSize({ width: viewport.width, height: viewport.height });

      const tc = await page.getTextContent();
      if (cancelled) return;
      setRawFallbackPdfItems(extractRawPdfTextItems(tc, viewport));

      const measureCanvas = document.createElement("canvas");
      const mCtx = measureCanvas.getContext("2d");
      const styles = tc.styles as Record<string, { fontFamily?: string }> | undefined;
      const pageSample = tc.items
        .slice(0, 80)
        .map((it) => ("str" in it ? it.str : ""))
        .join(" ");
      const fontHints = Object.values(styles ?? {})
        .map((s) => s.fontFamily ?? "")
        .join(" ");
      const pageEnc = detectLegacyIndicEncoding(
        fontHints,
        pageSample,
        activeBook?.payload.language_code
      );

      const items: typeof layoutTextItems = [];
      for (const item of tc.items) {
        if (!("str" in item) || !item.str) continue;
        const tx = pdfjsLib.Util.transform(viewport.transform, item.transform);
        const fontHeight = Math.hypot(tx[2], tx[3]) || 12;
        const itemWidth = Math.max(2, item.width * viewport.scale);
        const leftPct = (tx[4] / viewport.width) * 100;
        const topPct = ((tx[5] - fontHeight * 0.85) / viewport.height) * 100;
        const heightPct = ((fontHeight * 1.1) / viewport.height) * 100;
        const fontName = "fontName" in item ? String(item.fontName) : "";
        const styleInfo = styles?.[fontName]?.fontFamily ?? "";
        const bold = /bold|black|heavy/i.test(fontName) || /bold/i.test(styleInfo);
        const italic = /italic|oblique/i.test(fontName) || /italic/i.test(styleInfo);
        const enc =
          detectLegacyIndicEncoding(`${fontName} ${styleInfo}`, item.str, activeBook?.payload.language_code) ??
          pageEnc;
        const decodedText = repairDisjointedIndicAndLatinText(decodeLegacyIndicText(item.str, enc));

        let scaleX = 1;
        if (mCtx && decodedText.trim() && !/[\u0600-\u06FF\u0900-\u0DFF]/.test(decodedText)) {
          mCtx.font = `${bold ? "700 " : ""}${fontHeight}px sans-serif`;
          const measured = Math.max(1, mCtx.measureText(decodedText).width);
          scaleX = Math.max(0.5, Math.min(2.0, itemWidth / measured));
        }

        items.push({
          text: decodedText,
          leftPct: Math.max(0, Math.min(100, leftPct)),
          topPct: Math.max(0, Math.min(100, topPct)),
          heightPct: Math.max(0.8, Math.min(100, heightPct)),
          fontSizePx: fontHeight,
          scaleX,
          bold,
          italic,
        });
      }
      setLayoutTextItems(items);
    })().catch(() => {});

    return () => {
      cancelled = true;
    };
  }, [pdfDoc, currentPage, zoom, viewMode]);

  const currentPageObj = useMemo(() => {
    if (!pdfData || pdfData.pages.length === 0) return null;
    return pdfData.pages.find((p) => p.page === currentPage) ?? pdfData.pages[0];
  }, [pdfData, currentPage]);

  const [fallbackRepeatedWatermarks, setFallbackRepeatedWatermarks] = useState<string[]>([]);

  useEffect(() => {
    if (!pdfDoc || viewMode === "visual") {
      if (!pdfDoc) setFallbackRepeatedWatermarks([]);
      return;
    }
    let cancelled = false;
    sampleDocumentWatermarks(pdfDoc, activeBook?.id ?? "ncert-fallback")
      .then((res) => {
        if (!cancelled) setFallbackRepeatedWatermarks(res);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [pdfDoc, activeBook?.id, viewMode]);

  const { result: fallbackProofread } = useProofreadPdfPage({
    docKey: activeBook?.id ?? "ncert-fallback",
    pageNumber: currentPage,
    zoom,
    langHint: activeBook?.payload.language_code,
    enableViterbi: true,
    stripWatermarks: true,
    repeatedWatermarks: fallbackRepeatedWatermarks,
    items: rawFallbackPdfItems,
    viewportWidth: layoutPageSize.width,
    viewportHeight: layoutPageSize.height,
    active: viewMode !== "visual" && !!pdfDoc,
  });

  const flowParagraphs = useMemo(() => {
    if (fallbackProofread && fallbackProofread.flow_paragraphs.length > 0) {
      return fallbackProofread.flow_paragraphs.map((p) => ({
        text: p.text,
        isHeading: p.is_heading,
        fontSize: p.font_size_px,
        bold: p.bold,
        italic: p.italic,
      }));
    }
    if (layoutTextItems.length > 0) {
      const byTop = [...layoutTextItems]
        .filter((it) => it.text.trim().length > 0)
        .sort((a, b) => a.topPct - b.topPct || a.leftPct - b.leftPct);

      const lineBuckets: { anchorTopPct: number; items: typeof layoutTextItems }[] = [];
      for (const it of byTop) {
        const last = lineBuckets[lineBuckets.length - 1];
        if (last && Math.abs(last.anchorTopPct - it.topPct) < 0.95) {
          last.items.push(it);
        } else {
          lineBuckets.push({ anchorTopPct: it.topPct, items: [it] });
        }
      }

      const lines: { text: string; topPct: number; fontSize: number; bold: boolean; italic: boolean }[] = [];
      for (const b of lineBuckets) {
        b.items.sort((a, c) => a.leftPct - c.leftPct);
        const rawJoined = b.items.map((it) => it.text.trim()).join(" ");
        lines.push({
          text: repairDisjointedIndicAndLatinText(rawJoined),
          topPct: b.anchorTopPct,
          fontSize: Math.max(...b.items.map((it) => it.fontSizePx / zoom)),
          bold: b.items.every((it) => it.bold),
          italic: b.items.some((it) => it.italic),
        });
      }

      // Group adjacent body lines into clean paragraphs
      const paras: { text: string; isHeading: boolean; fontSize: number; bold: boolean; italic: boolean }[] = [];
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
          prev.text = prev.text.endsWith("-")
            ? `${prev.text.slice(0, -1)}${ln.text}`
            : `${prev.text} ${ln.text}`;
        } else {
          paras.push({
            text: ln.text,
            isHeading,
            fontSize: ln.fontSize,
            bold: ln.bold,
            italic: ln.italic,
          });
        }
      }
      return paras.map((p) => ({
        ...p,
        text: repairDisjointedIndicAndLatinText(p.text),
      }));
    }

    if (currentPageObj?.lines && currentPageObj.lines.length > 0) {
      return currentPageObj.lines.map((l) => ({
        text: repairDisjointedIndicAndLatinText(l.text),
        isHeading: (l.font_size || 11) >= 15 || l.bold,
        fontSize: l.font_size || 12,
        bold: l.bold,
        italic: l.italic,
      }));
    }
    return [];
  }, [fallbackProofread, layoutTextItems, currentPageObj, zoom]);

  const chapterHighlights = useMemo(
    () =>
      (activeBook?.payload.highlights ?? []).filter(
        (h) => !activeChapterObj || h.chapter_id === activeChapterObj.chapter_id
      ),
    [activeBook, activeChapterObj]
  );

  const chapterMarkups = useMemo(
    () =>
      (activeBook?.payload.markups ?? []).filter(
        (m) => !activeChapterObj || m.chapter_id === activeChapterObj.chapter_id
      ),
    [activeBook, activeChapterObj]
  );

  const chapterAnnotations = useMemo(
    () =>
      (activeBook?.payload.annotations ?? []).filter(
        (a) => !activeChapterObj || a.chapter_id === activeChapterObj.chapter_id
      ),
    [activeBook, activeChapterObj]
  );

  const pageHighlights = useMemo(
    () => chapterHighlights.filter((h) => h.page === currentPage),
    [chapterHighlights, currentPage]
  );

  const pageMarkups = useMemo(
    () => chapterMarkups.filter((m) => m.page === currentPage),
    [chapterMarkups, currentPage]
  );

  const addNote = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeBook || !newNote.trim()) return;
    const chId = activeChapterObj?.chapter_id ?? activeBook.payload.chapters[0]?.chapter_id ?? "ch_1";
    if (shouldUseRemoteOrTauri()) {
      const updated = await tauriApi.saveNcertAnnotation(
        activeBook.id,
        chId,
        newNotePage,
        newNote.trim()
      );
      updateBookInList(updated);
    }
    setNewNote("");
  };

  const colorObj = (id: string) =>
    HIGHLIGHT_COLORS.find((c) => c.id === id) ?? HIGHLIGHT_COLORS[0];

  const [taxBook, setTaxBook] = useState<JsonDocument<NcertBookPayload> | null>(null);
  const [qrSheetOpen, setQrSheetOpen] = useState(false);
  const [dialCodes, setDialCodes] = useState<import("@/lib/types").DialCodePayload[]>([]);
  const [dialDocs, setDialDocs] = useState<JsonDocument<import("@/lib/types").DialCodePayload>[]>([]);
  const [dialDocIdByBook, setDialDocIdByBook] = useState<Record<string, string>>({});
  const [dialError, setDialError] = useState<string | null>(null);
  const lanHostUrl = useAppStore((s) => s.lanHost?.url ?? undefined);

  const refreshSunbirdMeta = useCallback(async () => {
    const [taxDocs, bookDialDocs] = await Promise.all([
      tauriApi.searchByTaxonomy({ entity_type: "ncert_book" }).catch(() => []),
      tauriApi.listDialCodes("ncert_book").catch(() => []),
    ]);
    const tMap: Record<string, import("@/lib/types").TaxonomyMappingPayload> = {};
    for (const d of taxDocs) tMap[d.payload.entity_id] = d.payload;
    setTaxMap(tMap);
    const dMap: Record<string, import("@/lib/types").DialCodePayload> = {};
    const idMap: Record<string, string> = {};
    for (const d of bookDialDocs) {
      if (d.payload.status === "active") {
        dMap[d.payload.target_entity_id] = d.payload;
        idMap[d.payload.target_entity_id] = d.id;
      }
    }
    setDialMap(dMap);
    setDialDocIdByBook(idMap);
  }, []);

  useEffect(() => {
    void refreshSunbirdMeta();
  }, [refreshSunbirdMeta]);

  const openQrSheet = useCallback(async () => {
    try {
      setDialError(null);
      const list = await tauriApi.listDialCodes();
      const active = list.filter((d) => d.payload.status === "active");
      setDialDocs(active);
      setDialCodes(active.map((d) => d.payload));
      setQrSheetOpen(true);
    } catch (e) {
      setDialError(e instanceof Error ? e.message : String(e));
    }
  }, []);

  const handleMintBookDial = useCallback(async (book: JsonDocument<NcertBookPayload>) => {
    try {
      setDialError(null);
      await tauriApi.generateDialCode({
        target_entity_type: "ncert_book",
        target_entity_id: book.id,
        label: book.payload.book_title,
        board_code: "NCERT",
        grade: String(book.payload.grade_level),
        subject_code: book.payload.subject_category,
      });
      await refreshSunbirdMeta();
      const list = await tauriApi.listDialCodes().catch(() => []);
      const active = list.filter((d) => d.payload.status === "active");
      setDialDocs(active);
      setDialCodes(active.map((d) => d.payload));
      setQrSheetOpen(true);
    } catch (e) {
      setDialError(e instanceof Error ? e.message : String(e));
    }
  }, [refreshSunbirdMeta]);

  const handleRemoveBookDial = useCallback(async (bookId: string) => {
    const id = dialDocIdByBook[bookId];
    if (!id) return;
    try {
      setDialError(null);
      await tauriApi.revokeDialCode(id);
      await refreshSunbirdMeta();
      setDialDocs((prev) => prev.filter((d) => d.id !== id));
      setDialCodes((prev) => prev.filter((p) => p.code !== dialMap[bookId]?.code));
    } catch (e) {
      setDialError(e instanceof Error ? e.message : String(e));
    }
  }, [dialDocIdByBook, dialMap, refreshSunbirdMeta]);

  const handleRemoveQrSheetItem = useCallback(async (item: import("@/lib/types").DialCodePayload) => {
    const doc = dialDocs.find((d) => d.payload.code === item.code);
    if (!doc) return;
    try {
      setDialError(null);
      await tauriApi.revokeDialCode(doc.id);
      await refreshSunbirdMeta();
      setDialDocs((prev) => prev.filter((d) => d.id !== doc.id));
      setDialCodes((prev) => prev.filter((p) => p.code !== item.code));
    } catch (e) {
      setDialError(e instanceof Error ? e.message : String(e));
    }
  }, [dialDocs, refreshSunbirdMeta]);

  return (
    <div className="space-y-5">
      <div className="flex flex-col gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2.5 shadow-sm sm:flex-row sm:items-center sm:justify-between">
        <div className="min-w-0">
          <div className="flex items-center gap-2">
            <h1 className="truncate text-base font-semibold tracking-tight">NCERT Books Hub</h1>
            <span className="shrink-0 rounded-full bg-[var(--bg-active)] px-2 py-0.5 text-[10px] font-medium text-[var(--accent-primary)]">
              Classes 1–12
            </span>
          </div>
          <p className="mt-0.5 truncate text-xs text-[var(--text-secondary)]">
            {loadingBooks ? "Loading NCERT catalog…" : `${books.length} books`} • In-app reader with highlights &amp; markup
          </p>
        </div>
        <div className="flex w-full shrink-0 items-center gap-2 sm:w-auto">
          <button
            type="button"
            onClick={() => void openQrSheet()}
            className="inline-flex h-8 shrink-0 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            <QrCode className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
            <span className="hidden sm:inline">Print QR Sheet</span>
          </button>
          <div className="relative flex-1 sm:w-64">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
            <input
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Search book title or subject…"
              className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] pl-8 pr-3 text-xs text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:border-[var(--border-focus)] focus:outline-none"
            />
          </div>
        </div>
      </div>

      {/* Class Filter — Compact Single-Row Dropdown with 3x4 Grid Popover */}
      <div className="flex flex-wrap items-center gap-2">
        <select
          aria-label="Filter by Target Board"
          value={selectedBoard}
          onChange={(e) => setSelectedBoard(e.target.value)}
          className="h-8 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-0 text-xs font-medium leading-8 text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
        >
          <option value="All">All Boards (Cross-Board)</option>
          <option value="NCERT">NCERT</option>
          <option value="CBSE">CBSE</option>
          <option value="ICSE">ICSE</option>
          <option value="KA_KSEAB">Karnataka KSEAB</option>
          <option value="TN_SCERT">Tamil Nadu SCERT</option>
          <option value="MH_MSBSHSE">Maharashtra MSBSHSE</option>
          <option value="KL_SCERT">Kerala SCERT</option>
          <option value="UP_MSP">UP MSP</option>
          <option value="NIOS">NIOS</option>
        </select>
        <div className="relative">
          <button
            type="button"
            aria-label="Filter by Class"
            aria-haspopup="menu"
            aria-expanded={classMenuOpen}
            onClick={() => setClassMenuOpen((o) => !o)}
            className={`inline-flex h-8 items-center gap-2 rounded-[var(--radius-sm)] border px-3 text-xs font-medium transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)] ${
              selectedGrade === "all"
                ? "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                : "border-[var(--accent-primary)]/40 bg-[var(--bg-active)] text-[var(--accent-primary)]"
            }`}
          >
            <span>
              {selectedGrade === "all" ? `All Classes (${books.length})` : `Class ${selectedGrade}`}
            </span>
            <ChevronDown
              className={`h-3.5 w-3.5 text-[var(--text-muted)] transition-transform ${
                classMenuOpen ? "rotate-180" : ""
              }`}
            />
          </button>

          {classMenuOpen && (
            <>
              <div className="fixed inset-0 z-20" onClick={() => setClassMenuOpen(false)} />
              <div
                role="menu"
                className="absolute start-0 z-30 mt-1.5 w-64 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-2 shadow-lg"
              >
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setSelectedGrade("all");
                    setClassMenuOpen(false);
                  }}
                  className={`mb-2 flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-xs font-medium transition ${
                    selectedGrade === "all"
                      ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                      : "bg-[var(--bg-canvas)] text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                  }`}
                >
                  <span>All Classes</span>
                  <span className="opacity-80">{books.length}</span>
                </button>
                <div className="grid grid-cols-3 gap-1.5">
                  {Array.from({ length: 12 }, (_, i) => i + 1).map((g) => (
                    <button
                      key={g}
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        setSelectedGrade(g);
                        setClassMenuOpen(false);
                      }}
                      className={`rounded-[var(--radius-sm)] border px-2 py-1.5 text-xs font-medium transition ${
                        selectedGrade === g
                          ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                          : "border-[var(--border-subtle)] bg-[var(--bg-canvas)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                      }`}
                    >
                      Class {g}
                    </button>
                  ))}
                </div>
              </div>
            </>
          )}
        </div>

        {/* Subject Filter Dropdown (inline beside Class filter) */}
        <div className="relative">
          <button
            type="button"
            aria-label="Filter by Subject"
            aria-haspopup="listbox"
            aria-expanded={subjectMenuOpen}
            onClick={() => setSubjectMenuOpen((o) => !o)}
            className={`inline-flex h-8 items-center gap-2 rounded-[var(--radius-sm)] border px-3 text-xs font-medium transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)] ${
              selectedSubject === "All"
                ? "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                : "border-[var(--accent-primary)]/40 bg-[var(--bg-active)] text-[var(--accent-primary)]"
            }`}
          >
            <span>Subject: {selectedSubject}</span>
            <ChevronDown
              className={`h-3.5 w-3.5 text-[var(--text-muted)] transition-transform ${
                subjectMenuOpen ? "rotate-180" : ""
              }`}
            />
          </button>

          {subjectMenuOpen && (
            <>
              <div className="fixed inset-0 z-20" onClick={() => setSubjectMenuOpen(false)} />
              <div
                role="listbox"
                className="absolute start-0 z-30 mt-1.5 max-h-64 w-52 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
              >
                {subjects.map((subj) => {
                  const isSelected = selectedSubject === subj;
                  return (
                    <button
                      key={subj}
                      type="button"
                      role="option"
                      aria-selected={isSelected}
                      onClick={() => {
                        setSelectedSubject(subj);
                        setSubjectMenuOpen(false);
                      }}
                      className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                        isSelected
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span className="truncate">{subj}</span>
                    </button>
                  );
                })}
              </div>
            </>
          )}
        </div>

        {(selectedGrade !== "all" || selectedSubject !== "All") && (
          <button
            type="button"
            onClick={() => {
              setSelectedGrade("all");
              setSelectedSubject("All");
            }}
            className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] px-2 text-xs text-[var(--text-muted)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
          >
            <X className="h-3 w-3" /> Clear
          </button>
        )}
      </div>

      {dialError && (
        <div className="flex items-center justify-between gap-2 rounded-[var(--radius-md)] border border-[var(--status-danger)]/30 bg-[var(--status-danger-bg)] px-3.5 py-2 text-xs text-[var(--status-danger)]">
          <span>DIAL QR error: {dialError}</span>
          <button
            type="button"
            onClick={() => setDialError(null)}
            className="rounded px-2 py-0.5 font-medium hover:underline"
          >
            Dismiss
          </button>
        </div>
      )}

      {loadingBooks ? (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3" aria-busy="true">
          {Array.from({ length: 6 }, (_, i) => (
            <div
              key={i}
              className="h-[146px] rounded-[var(--radius-lg)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-4"
            >
              <div className="flex items-center justify-between">
                <div className="h-4 w-28 rounded bg-[var(--bg-hover)]" />
                <div className="h-3.5 w-8 rounded bg-[var(--bg-hover)]" />
              </div>
              <div className="mt-3 h-5 w-3/4 rounded bg-[var(--bg-hover)]" />
              <div className="mt-2 h-3.5 w-1/2 rounded bg-[var(--bg-hover)]" />
              <div className="mt-5 flex items-center justify-between border-t border-[var(--border-subtle)] pt-3">
                <div className="h-3.5 w-20 rounded bg-[var(--bg-hover)]" />
                <div className="h-7 w-28 rounded bg-[var(--bg-hover)]" />
              </div>
            </div>
          ))}
        </div>
      ) : filtered.length === 0 ? (
        <SurfaceCard className="p-8 text-center text-sm text-[var(--text-muted)]">
          No NCERT books match this filter.
        </SurfaceCard>
      ) : (
        <NcertCatalogGrid
          books={filtered}
          taxMap={taxMap}
          dialMap={dialMap}
          lanBaseUrl={lanHostUrl}
          visibleCount={visibleCount}
          onLoadMore={handleLoadMoreBooks}
          onOpenBook={openBookReader}
          onTagBook={setTaxBook}
          onDialBook={(b) => void handleMintBookDial(b)}
          onRemoveDial={(bookId) => void handleRemoveBookDial(bookId)}
        />
      )}

      {taxBook && (
        <TaxonomyTagModal
          open={true}
          onClose={() => setTaxBook(null)}
          entityType="ncert_book"
          entityId={taxBook.id}
          entityLabel={taxBook.payload.book_title}
          defaultOrg={{
            board: "NCERT",
            grade: String(taxBook.payload.grade_level),
            subject: taxBook.payload.subject_category,
          }}
          onSaved={() => void refreshSunbirdMeta()}
        />
      )}

      <QrStickerSheetModal
        open={qrSheetOpen}
        onClose={() => setQrSheetOpen(false)}
        items={dialCodes}
        lanBaseUrl={lanHostUrl}
        onRemoveItem={(item) => void handleRemoveQrSheetItem(item)}
      />

      {/* Full-Screen In-App NCERT Reader with Markup & Highlight */}
      {activeBook && (
        <div className="fixed inset-0 z-50 flex flex-col bg-[var(--bg-canvas)]">
          {/* Reader Top Bar (clears macOS traffic lights on >=sm, compact single-row on phones) */}
          <div className="flex items-center justify-between gap-2 border-b border-[var(--border-default)] bg-[var(--bg-sidebar)] pb-2 pl-3 pr-3 pt-[max(0.5rem,var(--safe-top))] sm:pl-20 sm:pr-4 sm:py-2.5">
            <div className="flex min-w-0 flex-1 items-center gap-2 sm:flex-wrap sm:gap-3">
              <div className="min-w-0 flex-1 sm:flex-initial">
                <h3 className="truncate text-xs font-semibold sm:text-sm">
                  {activeBook.payload.book_title}{" "}
                  <span className="hidden sm:inline">(Class {activeBook.payload.grade_level})</span>
                </h3>
                <p className="hidden truncate text-[11px] text-[var(--text-secondary)] sm:block">
                  {activeBook.payload.subject_category} • Parser:{" "}
                  {pdfData?.parser ?? "rust (lopdf)"}
                </p>
              </div>
              <select
                value={selectedChapter}
                onChange={async (e) => {
                  const ch = Number(e.target.value);
                  const seq = ++loadSeqRef.current;
                  setSelectedChapter(ch);
                  replacePdfDoc(null);
                  setRawPdfBytes(null);
                  setVisualPageCount(0);
                  setPdfData(null);
                  setPdfError(null);
                  setLoadingPdf(true);
                  try {
                    const bytesBuf = await tauriApi.readNcertPdfBytes(activeBook.id, ch);
                    if (seq !== loadSeqRef.current) return;
                    const bytesArr = new Uint8Array(bytesBuf);
                    const doc = await pdfjsLib.getDocument({
                      data: new Uint8Array(bytesArr),
                      cMapUrl: "/pdfjs/cmaps/",
                      cMapPacked: true,
                      standardFontDataUrl: "/pdfjs/standard_fonts/",
                      useSystemFonts: true,
                    }).promise;
                    if (seq !== loadSeqRef.current) {
                      doc.destroy().catch(() => {});
                      return;
                    }
                    setRawPdfBytes(bytesArr);
                    replacePdfDoc(doc);
                    setVisualPageCount(doc.numPages);
                    setCurrentPage(1);
                    setNewNotePage(1);
                    setLoadingPdf(false);

                    tauriApi
                      .readNcertPdfPages(activeBook.id, ch, {
                        forceEncoding,
                        forceOcr: forceEncoding === "ocr",
                      })
                      .then((textRes) => {
                        if (seq === loadSeqRef.current) setPdfData(textRes);
                      })
                      .catch(() => {
                        if (seq === loadSeqRef.current) setPdfData(null);
                      });
                  } catch {
                    if (seq !== loadSeqRef.current) return;
                    if (!(/\?[a-z0-9]+=0-/i.test(activeBook.payload.ncert_portal_url) || /\.pdf(\?|$)/i.test(activeBook.payload.ncert_portal_url))) {
                      setPdfError(
                        "State / First Language Kannada PDFs are hosted on the external portal. Click 'Open Textbook Portal' to download, then 'Attach Local PDF' to read & markup offline."
                      );
                      setLoadingPdf(false);
                      return;
                    }
                    try {
                      const updated = await tauriApi.downloadNcertChapterPdf(activeBook.id, ch);
                      if (seq !== loadSeqRef.current) return;
                      updateBookInList(updated);
                      await loadPdfForBook(activeBook.id, ch);
                    } catch (err) {
                      if (seq !== loadSeqRef.current) return;
                      setPdfError(
                        typeof err === "object" && err !== null && "message" in err
                          ? String((err as { message: string }).message)
                          : String(err)
                      );
                      setLoadingPdf(false);
                    }
                  }
                }}
                className="shrink-0 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1 text-xs sm:px-2.5"
              >
                {activeBook.payload.chapters.map((ch) => (
                  <option key={ch.chapter_id} value={ch.number}>
                    Ch. {ch.number}
                  </option>
                ))}
              </select>

              {/* Legacy Fallback Highlight Tools (hidden when PdfAnnotationStudio is active so phones don't show duplicate bars) */}
              {!rawPdfBytes && (
                <div className="hidden flex-wrap items-center gap-1.5 sm:flex">
                  {(
                    [
                      { id: "highlight", label: "Highlight", icon: Highlighter },
                      { id: "pen", label: "Pen", icon: PenTool },
                      { id: "box", label: "Box", icon: Square },
                      { id: "underline", label: "Underline", icon: Underline },
                      { id: "erase", label: "Erase", icon: Eraser },
                    ] as const
                  ).map((t) => {
                    const Icon = t.icon;
                    return (
                      <button
                        key={t.id}
                        onClick={() => setTool(t.id)}
                        className={`inline-flex items-center gap-1 rounded px-2.5 py-1 text-xs font-medium ${
                          tool === t.id
                            ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                            : "border border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
                        }`}
                      >
                        <Icon className="h-3.5 w-3.5" /> {t.label}
                      </button>
                    );
                  })}

                  <div className="mx-1 flex items-center gap-1">
                    {HIGHLIGHT_COLORS.map((c) => (
                      <button
                        key={c.id}
                        title={c.label}
                        onClick={() => setColor(c.id)}
                        className={`h-5 w-5 rounded-full border-2 ${
                          color === c.id ? "border-[var(--text-primary)] scale-110" : "border-transparent"
                        }`}
                        style={{ backgroundColor: c.hex }}
                      />
                    ))}
                  </div>
                </div>
              )}

              {/* Desktop inline Fetch / Attach buttons */}
              <div className="hidden shrink-0 items-center gap-2 lg:flex">
                {(/\?[a-z0-9]+=0-/i.test(activeBook.payload.ncert_portal_url) || /\.pdf(\?|$)/i.test(activeBook.payload.ncert_portal_url)) ? (
                  <button
                    onClick={handleDownloadChapter}
                    disabled={loadingPdf}
                    className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs font-medium hover:bg-[var(--bg-hover)] disabled:opacity-50"
                  >
                    <Download className="h-3.5 w-3.5" /> Fetch Ch.{selectedChapter} PDF
                  </button>
                ) : (
                  <button
                    type="button"
                    onClick={() => openExternalUrl(activeBook.payload.ncert_portal_url)}
                    className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs font-medium hover:bg-[var(--bg-hover)]"
                  >
                    <ExternalLink className="h-3.5 w-3.5" /> Open Portal
                  </button>
                )}
                <button
                  onClick={handleAttachLocalPdf}
                  disabled={loadingPdf}
                  className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs font-medium hover:bg-[var(--bg-hover)] disabled:opacity-50"
                >
                  <Upload className="h-3.5 w-3.5" /> Attach Local PDF
                </button>
              </div>
            </div>

            <div className="flex shrink-0 items-center gap-1.5">
              {/* Compact More menu for Fetch / Portal / Attach on phone/tablet */}
              <div className="relative lg:hidden">
                <button
                  type="button"
                  onClick={() => setReaderActionsOpen((o) => !o)}
                  aria-label="More PDF actions"
                  className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  <ChevronDown className="h-3.5 w-3.5" />
                </button>
                {readerActionsOpen && (
                  <>
                    <div className="fixed inset-0 z-40" onClick={() => setReaderActionsOpen(false)} />
                    <div className="absolute right-0 top-full z-50 mt-1 w-48 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-xl text-xs">
                      {(/\?[a-z0-9]+=0-/i.test(activeBook.payload.ncert_portal_url) || /\.pdf(\?|$)/i.test(activeBook.payload.ncert_portal_url)) ? (
                        <button
                          type="button"
                          onClick={() => {
                            setReaderActionsOpen(false);
                            handleDownloadChapter();
                          }}
                          disabled={loadingPdf}
                          className="flex w-full items-center gap-2 rounded px-2.5 py-2 text-left hover:bg-[var(--bg-hover)]"
                        >
                          <Download className="h-3.5 w-3.5" /> Fetch Ch.{selectedChapter} PDF
                        </button>
                      ) : (
                        <button
                          type="button"
                          onClick={() => {
                            setReaderActionsOpen(false);
                            openExternalUrl(activeBook.payload.ncert_portal_url);
                          }}
                          className="flex w-full items-center gap-2 rounded px-2.5 py-2 text-left hover:bg-[var(--bg-hover)]"
                        >
                          <ExternalLink className="h-3.5 w-3.5" /> Open Portal
                        </button>
                      )}
                      {isTauriRuntime() && (
                        <button
                          type="button"
                          onClick={() => {
                            setReaderActionsOpen(false);
                            handleAttachLocalPdf();
                          }}
                          disabled={loadingPdf}
                          className="flex w-full items-center gap-2 rounded px-2.5 py-2 text-left hover:bg-[var(--bg-hover)]"
                        >
                          <Upload className="h-3.5 w-3.5" /> Attach Local PDF
                        </button>
                      )}
                    </div>
                  </>
                )}
              </div>

              <button
                type="button"
                onClick={() => setShowSidebar((s) => !s)}
                title={showSidebar ? "Hide Notes & Highlights" : "Show Notes & Highlights"}
                className={`inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border px-2 text-xs font-medium transition ${
                  showSidebar
                    ? "border-[var(--accent-primary)] bg-[var(--bg-active)] text-[var(--accent-primary)]"
                    : "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                }`}
              >
                <StickyNote className="h-3.5 w-3.5" />
                <span className="hidden sm:inline">Notes</span>
                <span className="rounded bg-[var(--bg-canvas)] px-1 text-[10px] font-semibold tabular-nums">
                  {(activeBook.payload.highlights?.length ?? 0) +
                    activeBook.payload.annotations.length}
                </span>
              </button>

              <button
                type="button"
                onClick={() => setActiveBookId(null)}
                title="Close PDF Reader (Esc)"
                className="inline-flex h-8 shrink-0 items-center gap-1 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-semibold text-[var(--text-primary)] hover:bg-[var(--status-danger-bg)] hover:text-[var(--status-danger)]"
              >
                <X className="h-4 w-4" /> <span className="hidden sm:inline">Close</span>
              </button>
            </div>
          </div>

          {/* Reader Body */}
          <div className="relative flex flex-1 overflow-hidden bg-[var(--bg-canvas)]">
            {/* Main Page Viewport */}
            <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
              {(pdfDoc || (pdfData && pdfData.pages.length > 0)) && (
                <div className="flex flex-nowrap items-center justify-between gap-2 overflow-x-auto no-scrollbar border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs md:flex-wrap md:px-4">
                  <div className={`${rawPdfBytes ? "hidden md:flex" : "flex"} shrink-0 items-center gap-2`}>
                    <button
                      onClick={() => {
                        const p = Math.max(1, currentPage - 1);
                        setCurrentPage(p);
                        setNewNotePage(p);
                      }}
                      disabled={currentPage <= 1}
                      className="rounded border border-[var(--border-default)] p-1 disabled:opacity-40"
                    >
                      <ChevronLeft className="h-3.5 w-3.5" />
                    </button>
                    <span>
                      Page{" "}
                      <input
                        type="number"
                        min={1}
                        max={totalPages || 1}
                        value={currentPage}
                        onChange={(e) => {
                          const p = Math.max(1, Math.min(totalPages || 1, Number(e.target.value) || 1));
                          setCurrentPage(p);
                          setNewNotePage(p);
                        }}
                        className="w-12 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 py-0.5 text-center"
                      />{" "}
                      of {totalPages}
                    </span>
                    <button
                      onClick={() => {
                        const p = Math.min(totalPages, currentPage + 1);
                        setCurrentPage(p);
                        setNewNotePage(p);
                      }}
                      disabled={currentPage >= totalPages}
                      className="rounded border border-[var(--border-default)] p-1 disabled:opacity-40"
                    >
                      <ChevronRight className="h-3.5 w-3.5" />
                    </button>
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    {pdfData?.detected_encoding && (
                      <span className="hidden rounded-full border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-0.5 text-[10px] font-medium text-[var(--text-secondary)] sm:inline-flex">
                        {pdfData.detected_encoding}
                        {pdfData.quality_score != null
                          ? ` • ${Math.round(pdfData.quality_score * 100)}%`
                          : ""}
                      </span>
                    )}
                    <select
                      aria-label="Indic Encoding Override"
                      value={forceEncoding}
                      onChange={(e) => {
                        const next = e.target.value;
                        setForceEncoding(next);
                        if (activeBook) {
                          loadPdfForBook(activeBook.id, selectedChapter, next);
                        }
                      }}
                      className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-0.5 text-[11px]"
                    >
                      <option value="auto">Auto-Decode</option>
                      <option value="unicode">Unicode</option>
                      <option value="nudi_kannada">Nudi / Baraha (Kannada)</option>
                      <option value="kruti_dev">Kruti Dev (Hindi/Marathi)</option>
                      <option value="bamini_tamil">Bamini (Tamil)</option>
                      <option value="ocr">Force Indic OCR</option>
                    </select>
                    <div className="flex rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] p-0.5">
                      <button
                        onClick={() => setViewMode("visual")}
                        className={`rounded px-2 py-0.5 text-[11px] font-medium ${
                          viewMode === "visual"
                            ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                            : "text-[var(--text-secondary)]"
                        }`}
                      >
                        Visual PDF
                      </button>
                      <button
                        onClick={() => setViewMode("flow")}
                        className={`rounded px-2 py-0.5 text-[11px] font-medium ${
                          viewMode === "flow"
                            ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                            : "text-[var(--text-secondary)]"
                        }`}
                      >
                        Clean Reading
                      </button>
                      <button
                        onClick={() => setViewMode("layout")}
                        className={`rounded px-2 py-0.5 text-[11px] font-medium ${
                          viewMode === "layout"
                            ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                            : "text-[var(--text-secondary)]"
                        }`}
                      >
                        Text Layout
                      </button>
                    </div>
                  </div>
                </div>
              )}

              <div className={rawPdfBytes ? "flex-1 min-h-0 p-1 sm:p-3" : "flex-1 overflow-auto p-2 sm:p-6"}>
                {loadingPdf ? (
                  <div className="flex h-full items-center justify-center text-sm text-[var(--text-secondary)]">
                    <Loader2 className="mr-2 h-4 w-4 animate-spin text-[var(--accent-primary)]" />
                    Reading PDF…
                  </div>
                ) : rawPdfBytes ? (
                  <PdfAnnotationStudio
                    viewMode={viewMode}
                    bookLanguageCode={activeBook.payload.language_code}
                    pdfBytes={rawPdfBytes}
                    chapterId={activeChapterObj?.chapter_id ?? `ch_${selectedChapter}`}
                    pageNumber={currentPage}
                    onPageChange={(p) => {
                      setCurrentPage(p);
                      setNewNotePage(p);
                    }}
                    highlights={chapterHighlights}
                    markups={chapterMarkups}
                    annotations={chapterAnnotations}
                    onAddHighlight={async (hl) => {
                      const updated = await tauriApi.saveNcertHighlight(activeBook.id, hl);
                      updateBookInList(updated);
                    }}
                    onDeleteHighlight={async (id) => {
                      const updated = await tauriApi.deleteNcertHighlight(activeBook.id, id);
                      updateBookInList(updated);
                    }}
                    onSaveMarkup={async (mk) => {
                      const updated = await tauriApi.saveNcertMarkup(activeBook.id, mk);
                      updateBookInList(updated);
                    }}
                    onUpsertMarkup={async (mk) => {
                      const updated = await tauriApi.upsertNcertMarkup(activeBook.id, mk);
                      updateBookInList(updated);
                    }}
                    onDeleteMarkup={async (id) => {
                      const updated = await tauriApi.deleteNcertMarkup(activeBook.id, id);
                      updateBookInList(updated);
                    }}
                    onReplaceChapterState={async (nextHl, nextMk) => {
                      const chId = activeChapterObj?.chapter_id ?? `ch_${selectedChapter}`;
                      const updated = await tauriApi.replaceChapterMarkups(
                        activeBook.id,
                        chId,
                        nextHl,
                        nextMk
                      );
                      updateBookInList(updated);
                    }}
                    onAddPinnedNote={async (page, xPct, yPct, text) => {
                      const chId = activeChapterObj?.chapter_id ?? `ch_${selectedChapter}`;
                      const updated = await tauriApi.saveNcertAnnotation(
                        activeBook.id,
                        chId,
                        page,
                        text,
                        xPct,
                        yPct,
                        "#D97706"
                      );
                      updateBookInList(updated);
                    }}
                    onClickPinnedNote={(note) => {
                      setFocusedItemId(note.id);
                      if (focusTimerRef.current !== null) window.clearTimeout(focusTimerRef.current);
                      focusTimerRef.current = window.setTimeout(() => setFocusedItemId(null), 2000);
                    }}
                    focusedItemId={focusedItemId}
                    defaultExportName={`${activeBook.id}_ch${selectedChapter}_annotated.pdf`}
                  />
                ) : pdfDoc || currentPageObj ? (
                  <div
                    ref={pageSurfaceRef}
                    onMouseUp={async () => {
                      if (tool !== "highlight" || !activeBook || !activeChapterObj) return;
                      const sel = window.getSelection();
                      if (!sel || sel.isCollapsed || sel.rangeCount === 0) return;
                      const selectedText = sel.toString().trim();
                      if (!selectedText) return;

                      const hostRect = pageSurfaceRef.current?.getBoundingClientRect();
                      const range = sel.getRangeAt(0);
                      const rawRects = hostRect
                        ? Array.from(range.getClientRects()).filter(
                            (r) =>
                              r.width >= 2 &&
                              r.height >= 2 &&
                              r.height <= hostRect.height * 0.12 &&
                              r.right > hostRect.left &&
                              r.left < hostRect.right
                          )
                        : [];
                      sel.removeAllRanges();

                      const lineBoxes: { left: number; top: number; right: number; bottom: number; height: number }[] = [];
                      if (hostRect) {
                        for (const r of rawRects) {
                          const existing = lineBoxes.find(
                            (b) => Math.abs(r.top - b.top) <= Math.max(r.height, b.height) * 0.45
                          );
                          if (existing) {
                            existing.left = Math.min(existing.left, r.left);
                            existing.right = Math.max(existing.right, r.right);
                            existing.top = Math.min(existing.top, r.top);
                            existing.bottom = Math.max(existing.bottom, r.bottom);
                            existing.height = existing.bottom - existing.top;
                          } else {
                            lineBoxes.push({
                              left: r.left,
                              top: r.top,
                              right: r.right,
                              bottom: r.bottom,
                              height: r.height,
                            });
                          }
                        }
                      }

                      const rects =
                        hostRect && lineBoxes.length > 0
                          ? lineBoxes.map((b) => ({
                              x: Math.max(0, ((b.left - hostRect.left) / hostRect.width) * 100),
                              y: Math.max(0, ((b.top - hostRect.top) / hostRect.height) * 100),
                              w: Math.min(100, ((b.right - b.left) / hostRect.width) * 100),
                              h: Math.min(100, ((b.bottom - b.top) / hostRect.height) * 100),
                            }))
                          : [{ x: 5, y: 5, w: 40, h: 3 }];

                      const hl: NcertHighlight = {
                        id: crypto.randomUUID(),
                        chapter_id: activeChapterObj.chapter_id,
                        page: currentPage,
                        color: colorObj(color).hex,
                        text: selectedText,
                        x: rects[0].x,
                        y: rects[0].y,
                        w: rects[0].w,
                        h: rects[0].h,
                        rects,
                        created_at: new Date().toISOString(),
                      };
                      const updated = await tauriApi.saveNcertHighlight(activeBook.id, hl);
                      updateBookInList(updated);
                    }}
                    className={`relative mx-auto select-text rounded-[var(--radius-md)] border border-[var(--border-default)] bg-white text-slate-900 shadow-lg ${
                      viewMode === "flow" ? "px-10 py-8" : ""
                    }`}
                    style={
                      viewMode === "flow"
                        ? {
                            width: `${Math.round(760 * zoom)}px`,
                            minHeight: `${Math.round(980 * zoom)}px`,
                          }
                        : {
                            width: `${Math.round(layoutPageSize.width)}px`,
                            height: `${Math.round(layoutPageSize.height)}px`,
                          }
                    }
                  >
                    {viewMode === "flow" ? (
                      <div className="space-y-3 select-text">
                        {flowParagraphs.length === 0 ? (
                          <p className="text-sm text-slate-500">
                            No selectable text detected on this page (it may be a scanned image). Switch to Visual PDF to use Area Highlight or Pen.
                          </p>
                        ) : (
                          flowParagraphs.map((para, idx) => {
                            const matchedHl = pageHighlights.find(
                              (h) => h.text && para.text.includes(h.text)
                            );
                            const renderTextWithHighlights = () => {
                              if (!matchedHl || !matchedHl.text) return para.text;
                              const pos = para.text.indexOf(matchedHl.text);
                              if (pos === -1) return para.text;
                              return (
                                <>
                                  {para.text.slice(0, pos)}
                                  <mark
                                    onClick={async (e) => {
                                      if (tool === "erase") {
                                        e.stopPropagation();
                                        const updated = await tauriApi.deleteNcertHighlight(
                                          activeBook.id,
                                          matchedHl.id
                                        );
                                        updateBookInList(updated);
                                      }
                                    }}
                                    style={{ backgroundColor: colorObj(matchedHl.color).hex }}
                                    className={`rounded px-0.5 text-slate-900 ${
                                      tool === "erase" ? "cursor-pointer hover:opacity-75" : ""
                                    }`}
                                  >
                                    {matchedHl.text}
                                  </mark>
                                  {para.text.slice(pos + matchedHl.text.length)}
                                </>
                              );
                            };

                            return (
                              <p
                                key={idx}
                                className={`leading-relaxed ${
                                  para.isHeading ? "mt-4 font-bold text-slate-950" : "text-slate-800"
                                }`}
                                style={{
                                  fontSize: `${Math.max(
                                    13,
                                    Math.round((para.isHeading ? Math.min(22, para.fontSize * 1.05) : 15) * zoom)
                                  )}px`,
                                  fontWeight: para.bold || para.isHeading ? 700 : 400,
                                  fontStyle: para.italic ? "italic" : "normal",
                                }}
                              >
                                {renderTextWithHighlights()}
                              </p>
                            );
                          })
                        )}
                      </div>
                    ) : (
                      <>
                        {/* Saved Highlights Layer */}
                        {pageHighlights.flatMap((hl) => {
                          const rects =
                            hl.rects && hl.rects.length > 0
                              ? hl.rects
                              : [{ x: hl.x, y: hl.y, w: hl.w, h: hl.h }];
                          return rects.map((r, rIdx) => (
                            <div
                              key={`${hl.id}_${rIdx}`}
                              onClick={async (e) => {
                                if (tool === "erase") {
                                  e.stopPropagation();
                                  const updated = await tauriApi.deleteNcertHighlight(
                                    activeBook.id,
                                    hl.id
                                  );
                                  updateBookInList(updated);
                                }
                              }}
                              title={tool === "erase" ? "Click to remove highlight" : hl.text}
                              className="absolute rounded-sm opacity-35 mix-blend-multiply transition hover:opacity-60"
                              style={{
                                left: `${r.x}%`,
                                top: `${r.y}%`,
                                width: `${r.w}%`,
                                height: `${r.h}%`,
                                backgroundColor: colorObj(hl.color).hex,
                                cursor: tool === "erase" ? "pointer" : "default",
                              }}
                            />
                          ));
                        })}

                        {/* Unified MIPA Proofread Text Layout Layer (row-merged, clamped, KaTeX-enabled) */}
                        {fallbackProofread && fallbackProofread.layout_spans.length > 0
                          ? resolveProofreadLayoutRows(fallbackProofread.layout_spans).map((sp, idx) => {
                              const indic = isIndicOrRtlScript(sp.script);
                              const mathHtml = renderPdfMathHtml(sp.text);
                              const spanStyle = {
                                left: `${sp.left_pct}%`,
                                top: `${sp.top_pct}%`,
                                maxWidth: `${sp.maxWidthPct}%`,
                                minHeight: `${sp.height_pct}%`,
                                fontSize: `${Math.max(8, indic ? sp.font_size_px * 0.92 : sp.font_size_px * 0.96)}px`,
                                fontFamily: scriptToFontFamily(sp.script),
                                fontFeatureSettings: '"kern" 1, "liga" 1, "clig" 1',
                                fontWeight: sp.bold ? 700 : 400,
                                fontStyle: sp.italic ? "italic" : "normal",
                                lineHeight: 1.28,
                                transformOrigin: "left top",
                              };
                              return mathHtml ? (
                                <span
                                  key={`${idx}_${sp.left_pct}_${sp.top_pct}`}
                                  dir={sp.rtl ? "rtl" : "ltr"}
                                  className="absolute overflow-hidden whitespace-normal break-words leading-tight text-slate-900 selection:bg-yellow-300/45"
                                  style={spanStyle}
                                  dangerouslySetInnerHTML={{ __html: mathHtml }}
                                />
                              ) : (
                                <span
                                  key={`${idx}_${sp.left_pct}_${sp.top_pct}`}
                                  dir={sp.rtl ? "rtl" : "ltr"}
                                  className="absolute overflow-hidden whitespace-normal break-words leading-tight text-slate-900 selection:bg-yellow-300/45"
                                  style={spanStyle}
                                >
                                  {sp.text}
                                </span>
                              );
                            })
                          : layoutTextItems.map((item, idx) => {
                              const safeLeft = Math.max(0, Math.min(98.5, item.leftPct));
                              const safeTop = Math.max(0, Math.min(98.5, item.topPct));
                              const mathHtml = renderPdfMathHtml(item.text);
                              const spanStyle = {
                                left: `${safeLeft}%`,
                                top: `${safeTop}%`,
                                maxWidth: `${Math.max(1, 100 - safeLeft)}%`,
                                height: `${item.heightPct}%`,
                                fontSize: `${Math.max(8, item.fontSizePx)}px`,
                                fontFamily: "var(--font-sans)",
                                fontFeatureSettings: '"kern" 1, "liga" 1, "clig" 1',
                                fontWeight: item.bold ? 700 : 400,
                                fontStyle: item.italic ? "italic" : "normal",
                                transformOrigin: "left top",
                              };
                              return mathHtml ? (
                                <span
                                  key={`${idx}_${item.leftPct}_${item.topPct}`}
                                  className="absolute overflow-hidden whitespace-normal break-words leading-none text-slate-900 selection:bg-yellow-300/45"
                                  style={spanStyle}
                                  dangerouslySetInnerHTML={{ __html: mathHtml }}
                                />
                              ) : (
                                <span
                                  key={`${idx}_${item.leftPct}_${item.topPct}`}
                                  className="absolute overflow-hidden whitespace-normal break-words leading-none text-slate-900 selection:bg-yellow-300/45"
                                  style={spanStyle}
                                >
                                  {item.text}
                                </span>
                              );
                            })}
                      </>
                    )}

                    {/* SVG Markup Layer (Pen, Box, Underline) */}
                    <svg
                      viewBox="0 0 100 100"
                      preserveAspectRatio="none"
                      className="pointer-events-none absolute inset-0 h-full w-full"
                    >
                      {pageMarkups.map((mk) => {
                        const stroke = colorObj(mk.color).stroke;
                        if (mk.kind === "box" && mk.points.length >= 2) {
                          const [x1, y1] = mk.points[0];
                          const [x2, y2] = mk.points[1];
                          return (
                            <rect
                              key={mk.id}
                              x={Math.min(x1, x2)}
                              y={Math.min(y1, y2)}
                              width={Math.abs(x2 - x1)}
                              height={Math.abs(y2 - y1)}
                              fill="none"
                              stroke={stroke}
                              strokeWidth="0.45"
                              style={{ pointerEvents: tool === "erase" ? "all" : "none", cursor: "pointer" }}
                              onClick={async () => {
                                if (tool === "erase") {
                                  const updated = await tauriApi.deleteNcertMarkup(activeBook.id, mk.id);
                                  updateBookInList(updated);
                                }
                              }}
                            />
                          );
                        }
                        if (mk.kind === "underline" && mk.points.length >= 2) {
                          const [x1, y1] = mk.points[0];
                          const [x2] = mk.points[1];
                          return (
                            <line
                              key={mk.id}
                              x1={x1}
                              y1={y1}
                              x2={x2}
                              y2={y1}
                              stroke={stroke}
                              strokeWidth="0.55"
                              style={{ pointerEvents: tool === "erase" ? "all" : "none", cursor: "pointer" }}
                              onClick={async () => {
                                if (tool === "erase") {
                                  const updated = await tauriApi.deleteNcertMarkup(activeBook.id, mk.id);
                                  updateBookInList(updated);
                                }
                              }}
                            />
                          );
                        }
                        return (
                          <polyline
                            key={mk.id}
                            fill="none"
                            stroke={stroke}
                            strokeWidth="0.5"
                            strokeLinecap="round"
                            strokeLinejoin="round"
                            points={mk.points.map((p) => `${p[0]},${p[1]}`).join(" ")}
                            style={{ pointerEvents: tool === "erase" ? "all" : "none", cursor: "pointer" }}
                            onClick={async () => {
                              if (tool === "erase") {
                                const updated = await tauriApi.deleteNcertMarkup(activeBook.id, mk.id);
                                updateBookInList(updated);
                              }
                            }}
                          />
                        );
                      })}
                    </svg>
                  </div>
                ) : (
                  <SurfaceCard className="mx-auto max-w-lg p-8 text-center">
                    <BookOpen className="mx-auto h-8 w-8 text-[var(--accent-primary)]" />
                    <h4 className="mt-3 text-base font-semibold">
                      Ready to Read Chapter {selectedChapter}
                    </h4>
                    <p className="mt-1 text-xs text-[var(--text-secondary)]">
                      {pdfError ||
                        "Download the official NCERT chapter PDF or attach any local PDF to read with npm-pdfreader, highlight text, and draw markups."}
                    </p>
                    <div className="mt-5 flex flex-wrap justify-center gap-3">
                      {(/\?[a-z0-9]+=0-/i.test(activeBook.payload.ncert_portal_url) || /\.pdf(\?|$)/i.test(activeBook.payload.ncert_portal_url)) ? (
                        <button
                          onClick={handleDownloadChapter}
                          className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-2 text-xs font-medium text-[var(--text-on-accent)]"
                        >
                          <Download className="h-3.5 w-3.5" /> Fetch Ch.{selectedChapter} from NCERT
                        </button>
                      ) : (
                        <button
                          type="button"
                          onClick={() => openExternalUrl(activeBook.payload.ncert_portal_url)}
                          className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-2 text-xs font-medium text-[var(--text-on-accent)]"
                        >
                          <ExternalLink className="h-3.5 w-3.5" /> Open Textbook Portal
                        </button>
                      )}
                      <button
                        onClick={handleAttachLocalPdf}
                        className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-4 py-2 text-xs font-medium"
                      >
                        <Upload className="h-3.5 w-3.5" /> Attach Local PDF
                      </button>
                    </div>
                  </SurfaceCard>
                )}
              </div>
            </div>

            {/* Right Sidebar: Docked on desktop (>=lg), slide-over drawer on phone/tablet */}
            {showSidebar && (
              <>
                <div
                  className="fixed inset-0 z-40 bg-black/40 lg:hidden"
                  onClick={() => setShowSidebar(false)}
                />
                <aside className="fixed inset-y-0 right-0 z-50 w-[min(90vw,340px)] shrink-0 overflow-y-auto border-l border-[var(--border-default)] bg-[var(--bg-sidebar)] p-4 pb-[max(1rem,var(--safe-bottom))] pt-[max(1rem,var(--safe-top))] shadow-2xl space-y-4 lg:static lg:z-auto lg:w-80 lg:pt-4 lg:shadow-none">
                  <div className="flex items-center justify-between lg:hidden">
                    <span className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
                      Notes &amp; Highlights
                    </span>
                    <button
                      type="button"
                      onClick={() => setShowSidebar(false)}
                      aria-label="Close Notes panel"
                      className="rounded p-1 hover:bg-[var(--bg-hover)]"
                    >
                      <X className="h-4 w-4" />
                    </button>
                  </div>
              <div>
                <h4 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
                  Add Margin Note
                </h4>
                <form onSubmit={addNote} className="mt-2 space-y-2 rounded-[var(--radius-md)] bg-[var(--bg-surface)] p-3 border border-[var(--border-subtle)]">
                  <div className="flex items-center gap-2 text-xs">
                    <span>Page:</span>
                    <input
                      type="number"
                      min={1}
                      value={newNotePage}
                      onChange={(e) => setNewNotePage(Number(e.target.value))}
                      className="w-20 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                    />
                  </div>
                  <textarea
                    rows={2}
                    value={newNote}
                    onChange={(e) => setNewNote(e.target.value)}
                    placeholder="Add teaching margin note…"
                    className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] p-2 text-xs"
                  />
                  <button
                    type="submit"
                    className="inline-flex w-full items-center justify-center gap-1 rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
                  >
                    <Plus className="h-3.5 w-3.5" /> Save Note to Vault
                  </button>
                </form>
              </div>

              <div>
                {(() => {
                  const bookHighlights = activeBook.payload.highlights ?? [];
                  const expandableIds = bookHighlights
                    .filter((h) => h.text.length > 60 || h.text.includes("\n"))
                    .map((h) => h.id);
                  const allExpanded =
                    expandableIds.length > 0 &&
                    expandableIds.every((id) => expandedHighlightIds.has(id));
                  return (
                    <>
                      <div className="flex items-center justify-between gap-2">
                        <h4 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
                          Highlights ({bookHighlights.length}) &amp; Markups ({activeBook.payload.markups?.length ?? 0})
                        </h4>
                        {expandableIds.length > 0 && (
                          <button
                            type="button"
                            onClick={() =>
                              setExpandedHighlightIds(allExpanded ? new Set() : new Set(expandableIds))
                            }
                            className="shrink-0 text-[10px] font-medium text-[var(--accent-primary)] hover:underline"
                          >
                            {allExpanded ? "Collapse all" : "Expand all"}
                          </button>
                        )}
                      </div>
                      <div className="mt-2 space-y-1.5">
                        {bookHighlights.map((hl) => {
                          const isExpandable = hl.text.length > 60 || hl.text.includes("\n");
                          const isExpanded = expandedHighlightIds.has(hl.id);
                          const accentHex = colorObj(hl.color).hex;
                          return (
                            <div
                              key={hl.id}
                              onClick={() => {
                                setCurrentPage(hl.page);
                                setFocusedItemId(hl.id);
                                if (focusTimerRef.current !== null) window.clearTimeout(focusTimerRef.current);
                                focusTimerRef.current = window.setTimeout(() => setFocusedItemId(null), 2000);
                              }}
                              className={`flex cursor-pointer items-start justify-between gap-2 rounded border p-2 text-xs transition hover:bg-[var(--bg-hover)] ${
                                focusedItemId === hl.id
                                  ? "border-[var(--accent-primary)] bg-[var(--bg-active)]"
                                  : "border-[var(--border-subtle)] bg-[var(--bg-surface)]"
                              }`}
                            >
                              <div className="min-w-0 flex-1">
                                <div className="flex items-center justify-between gap-2">
                                  <span
                                    className="inline-block rounded px-1.5 py-0.5 text-[10px] font-medium text-slate-900"
                                    style={{ backgroundColor: accentHex }}
                                  >
                                    Page {hl.page}
                                  </span>
                                  <div className="flex items-center gap-1">
                                    {isExpandable && (
                                      <button
                                        type="button"
                                        aria-expanded={isExpanded}
                                        aria-label={
                                          isExpanded
                                            ? "Collapse highlighted text"
                                            : "Expand highlighted text"
                                        }
                                        title={isExpanded ? "Collapse text" : "Show full text"}
                                        onClick={(e) => {
                                          e.stopPropagation();
                                          toggleHighlightExpanded(hl.id);
                                        }}
                                        className="rounded p-0.5 text-[var(--text-muted)] hover:bg-[var(--bg-active)] hover:text-[var(--text-primary)]"
                                      >
                                        {isExpanded ? (
                                          <ChevronUp className="h-3.5 w-3.5" />
                                        ) : (
                                          <ChevronDown className="h-3.5 w-3.5" />
                                        )}
                                      </button>
                                    )}
                                    <button
                                      type="button"
                                      aria-label="Delete highlight"
                                      onClick={async (e) => {
                                        e.stopPropagation();
                                        const updated = await tauriApi.deleteNcertHighlight(
                                          activeBook.id,
                                          hl.id
                                        );
                                        updateBookInList(updated);
                                      }}
                                      className="rounded p-0.5 text-[var(--text-muted)] hover:text-[var(--status-danger)]"
                                    >
                                      <Trash2 className="h-3.5 w-3.5" />
                                    </button>
                                  </div>
                                </div>
                                <p
                                  onClick={(e) => {
                                    if (!isExpandable) return;
                                    if (window.getSelection()?.toString()) return;
                                    e.stopPropagation();
                                    toggleHighlightExpanded(hl.id);
                                  }}
                                  className={`mt-1.5 text-[var(--text-primary)] leading-relaxed ${
                                    isExpanded
                                      ? "select-text whitespace-pre-wrap break-words rounded border-l-2 bg-[var(--bg-canvas)] px-2 py-1.5"
                                      : "line-clamp-2 break-words"
                                  }`}
                                  style={isExpanded ? { borderLeftColor: accentHex } : undefined}
                                >
                                  {hl.text}
                                </p>
                                {isExpandable && (
                                  <button
                                    type="button"
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      toggleHighlightExpanded(hl.id);
                                    }}
                                    className="mt-1 text-[10px] font-medium text-[var(--accent-primary)] hover:underline"
                                  >
                                    {isExpanded ? "Show less" : "Show more"}
                                  </button>
                                )}
                              </div>
                            </div>
                          );
                        })}
                  {(activeBook.payload.markups ?? []).map((mk) => (
                    <div
                      key={mk.id}
                      onClick={() => {
                        setCurrentPage(mk.page);
                        setFocusedItemId(mk.id);
                        if (focusTimerRef.current !== null) window.clearTimeout(focusTimerRef.current);
                        focusTimerRef.current = window.setTimeout(() => setFocusedItemId(null), 2000);
                      }}
                      className={`flex cursor-pointer items-center justify-between rounded border p-2 text-xs hover:bg-[var(--bg-hover)] ${
                        focusedItemId === mk.id
                          ? "border-[var(--accent-primary)] bg-[var(--bg-active)]"
                          : "border-[var(--border-subtle)] bg-[var(--bg-surface)]"
                      }`}
                    >
                      <span>
                        Page {mk.page} • {mk.kind} ({mk.color})
                      </span>
                      <button
                        onClick={async (e) => {
                          e.stopPropagation();
                          const updated = await tauriApi.deleteNcertMarkup(activeBook.id, mk.id);
                          updateBookInList(updated);
                        }}
                        className="text-[var(--text-muted)] hover:text-[var(--status-danger)]"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  ))}
                      </div>
                    </>
                  );
                })()}
              </div>

              <div>
                <h4 className="text-xs font-semibold uppercase tracking-wide text-[var(--text-secondary)]">
                  Margin Notes ({activeBook.payload.annotations.length})
                </h4>
                <div className="mt-2 space-y-2">
                  {activeBook.payload.annotations.map((ann) => (
                    <div
                      key={ann.id}
                      onClick={() => setCurrentPage(ann.page)}
                      className="cursor-pointer rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2.5 text-xs hover:bg-[var(--bg-hover)]"
                    >
                      <div className="flex items-center justify-between text-[var(--text-muted)]">
                        <span>Page {ann.page}</span>
                        <button
                          onClick={async (e) => {
                            e.stopPropagation();
                            const updated = await tauriApi.deleteNcertAnnotation(activeBook.id, ann.id);
                            updateBookInList(updated);
                          }}
                          className="hover:text-[var(--status-danger)]"
                        >
                          <Trash2 className="h-3 w-3" />
                        </button>
                      </div>
                      <p className="mt-1">{ann.note_text}</p>
                    </div>
                  ))}
                </div>
              </div>
                </aside>
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
};
