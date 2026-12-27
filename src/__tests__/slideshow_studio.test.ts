import { describe, it, expect } from "vitest";
import fs from "node:fs";
import path from "node:path";
import {
  flattenIrSlides,
  getMaxFragmentStep,
  getSlideThemeById,
  irToMarkdownDraft,
  type SlideDeckIr,
} from "../modules/slideshow/slideBridge";

const SAMPLE_IR: SlideDeckIr = {
  schema_version: 1,
  title: "Optics",
  theme_id: "meadow",
  aspect_ratio: "16:9",
  default_transition: "slide",
  auto_slide_ms: 0,
  columns: [
    {
      id: "c1",
      slides: [
        {
          id: "s1",
          title: "Reflection",
          layout: "title",
          auto_animate: true,
          notes: "Draw ray diagram on board",
          elements: [
            {
              id: "e1",
              kind: "textbox",
              rect: [60, 40, 840, 80],
              z_index: 1,
              text: "Reflection",
              bold: true,
              italic: false,
              underline: false,
              align: "center",
            },
            {
              id: "e2",
              kind: "textbox",
              rect: [80, 160, 600, 60],
              z_index: 2,
              text: "Angle i = Angle r",
              bold: false,
              italic: false,
              underline: false,
              align: "left",
              fragment_order: 2,
              fragment_effect: "fade-up",
            },
          ],
        },
        {
          id: "s2",
          title: "Mirror Formula",
          layout: "titleAndContent",
          auto_animate: false,
          notes: "",
          elements: [
            {
              id: "e3",
              kind: "math",
              rect: [80, 120, 800, 80],
              z_index: 1,
              text: "$$\\frac{1}{f} = \\frac{1}{v} + \\frac{1}{u}$$",
              bold: false,
              italic: false,
              underline: false,
              align: "center",
            },
          ],
        },
      ],
    },
  ],
};

describe("Slide Studio Reveal.js IR helpers & invariants", () => {
  it("flattens 2D slides and computes fragment steps", () => {
    const flat = flattenIrSlides(SAMPLE_IR);
    expect(flat.length).toBe(2);
    expect(flat[0].h).toBe(0);
    expect(flat[0].v).toBe(0);
    expect(flat[1].h).toBe(0);
    expect(flat[1].v).toBe(1);
    expect(getMaxFragmentStep(flat[0].slide)).toBe(2);
    expect(getMaxFragmentStep(flat[1].slide)).toBe(0);
  });

  it("serializes IR to Markdown preserving math, fragments, vertical split, and notes", () => {
    const md = irToMarkdownDraft(SAMPLE_IR);
    expect(md).toContain("--");
    expect(md).toContain("$$\\frac{1}{f}");
    expect(md).toContain('class="fragment"');
    expect(md).toContain("Note: Draw ray diagram on board");
    expect(getSlideThemeById("meadow").id).toBe("meadow");
  });

  it("removes dead WASM iframe and static PNG Date.now flicker from DeckEngineHost", () => {
    const host = fs.readFileSync(
      path.resolve("src/modules/slideshow/DeckEngineHost.tsx"),
      "utf8"
    );
    expect(host).not.toContain("/slide-engine/index.html");
    expect(host).not.toContain("Date.now()");
    expect(host).toContain("InteractiveSlideCanvas");
    expect(host).toContain("SlideStageRenderer");
  });

  it("exposes 8 resize handles, table cell editor, No Fill, and Send Backward in InteractiveSlideCanvas", () => {
    const canvas = fs.readFileSync(
      path.resolve("src/modules/slideshow/InteractiveSlideCanvas.tsx"),
      "utf8"
    );
    expect(canvas).toContain('dir="auto"');
    expect(canvas).toContain('"nw"');
    expect(canvas).toContain('"se"');
    expect(canvas).toContain('mode: "n"');
    expect(canvas).toContain('mode: "w"');
    expect(canvas).toContain("tableDraft");
    expect(canvas).toContain("No Fill");
    expect(canvas).toContain("Send Backward");
    expect(canvas).toContain("Edit Chart Data");
  });

  it("renders pictures, SVG charts, SVG shape presets, CSS transitions, and 2-frame FLIP in SlideStageRenderer", () => {
    const renderer = fs.readFileSync(
      path.resolve("src/modules/slideshow/SlideStageRenderer.tsx"),
      "utf8"
    );
    expect(renderer).toContain("SlideChartSvg");
    expect(renderer).toContain("SVG_SHAPE_PATHS");
    expect(renderer).toContain("slideTransitions.css");
    expect(renderer).toContain("requestAnimationFrame");
    expect(renderer).toContain("slideIrReadMediaDataUrl");
    expect(renderer).toContain("background_image_relpath");
  });

  it("removes dead inspectedDeck state and wires native IR actions in SlideStudioView", () => {
    const studio = fs.readFileSync(
      path.resolve("src/modules/slideshow/SlideStudioView.tsx"),
      "utf8"
    );
    expect(studio).not.toContain("inspectedDeck");
    expect(studio).toContain("slideshow:ir-updated");
    expect(studio).toContain("slideIrSaveMedia");
    expect(studio).toContain("handleReorderIrSlides");
  });

  it("preserves GFM tables, pictures, and charts in irToMarkdownDraft", () => {
    const rich: SlideDeckIr = {
      ...SAMPLE_IR,
      columns: [
        {
          id: "c1",
          slides: [
            {
              id: "s1",
              title: "Rich Slide",
              layout: "titleAndContent",
              auto_animate: false,
              notes: "",
              elements: [
                {
                  id: "t1",
                  kind: "table",
                  rect: [40, 80, 400, 120],
                  z_index: 1,
                  bold: false,
                  italic: false,
                  underline: false,
                  align: "left",
                  table_cells: [
                    ["Col A", "Col B"],
                    ["1", "2"],
                  ],
                },
                {
                  id: "p1",
                  kind: "picture",
                  rect: [460, 80, 300, 200],
                  z_index: 2,
                  bold: false,
                  italic: false,
                  underline: false,
                  align: "center",
                  image_relpath: "media/diagram.png",
                },
                {
                  id: "ch1",
                  kind: "chart",
                  rect: [40, 240, 400, 240],
                  z_index: 3,
                  bold: false,
                  italic: false,
                  underline: false,
                  align: "center",
                  chart_data: {
                    chart_type: "pie",
                    title: "Budget",
                    categories: ["A", "B"],
                    series: [{ name: "S1", values: [60, 40] }],
                  },
                },
              ],
            },
          ],
        },
      ],
    };
    const md = irToMarkdownDraft(rich);
    expect(md).toContain("| Col A | Col B |");
    expect(md).toContain("<!-- mcraft:picture media/diagram.png -->");
    expect(md).toContain("<!-- mcraft:chart ");
  });

  it("supports Android touch gestures, safe-area layout, and School LAN presenter/export/import", () => {
    const studio = fs.readFileSync(path.resolve("src/modules/slideshow/SlideStudioView.tsx"), "utf8");
    const host = fs.readFileSync(path.resolve("src/modules/slideshow/DeckEngineHost.tsx"), "utf8");
    const canvas = fs.readFileSync(path.resolve("src/modules/slideshow/InteractiveSlideCanvas.tsx"), "utf8");
    const renderer = fs.readFileSync(path.resolve("src/modules/slideshow/SlideStageRenderer.tsx"), "utf8");
    const exporter = fs.readFileSync(path.resolve("src/modules/slideshow/SlideExportModal.tsx"), "utf8");
    const presenter = fs.readFileSync(path.resolve("src/modules/slideshow/PresenterViewWindow.tsx"), "utf8");
    const rpc = fs.readFileSync(path.resolve("src-tauri/src/engines/school_lan_rpc.rs"), "utf8");
    const rpcExt = fs.readFileSync(path.resolve("src-tauri/src/engines/school_lan_rpc_ext.rs"), "utf8");

    expect(studio).toContain("lanSyncRevisions.notes");
    expect(studio).toContain("uploadFileForLan");
    expect(studio).toContain("onTouchStart");
    expect(studio).toContain("safe-bottom");
    expect(studio).toContain("?presenter=1");
    expect(host).toContain("useViewport");
    expect(host).toContain("md:w-44");
    expect(canvas).toContain("touch-none");
    expect(canvas).toContain("setPointerCapture");
    expect(renderer).toContain("aspect-video w-full rounded-[var(--radius-md)]");
    expect(exporter).toContain("downloadTicketForCurrentMode");
    expect(presenter).toContain("onPointerMove");
    expect(presenter).toContain("lanSyncRevisions.notes");
    expect(rpc).toContain('"get_slide_mcp_config"');
    expect(rpc).toContain('arg_str(args, &["deckId", "deck_id", "id"])');
    expect(rpcExt).toContain('"slide_ir_export_html"');
    expect(rpcExt).toContain('"import_presentation_file"');
    expect(rpcExt).toContain("register_download_ticket");
    expect(rpcExt).toContain("resolve_lan_upload_ref");
  });
});
