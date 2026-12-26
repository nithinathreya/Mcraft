import React, { useCallback, useEffect, useImperativeHandle, useRef, useState } from "react";
import { CanvasToolbar, type RustCanvasTool } from "./CanvasToolbar";

interface PathSeg {
  op: "m" | "l" | "q" | "c" | "z";
  x?: number;
  y?: number;
  cx?: number;
  cy?: number;
  cx1?: number;
  cy1?: number;
  cx2?: number;
  cy2?: number;
}

type DrawOp =
  | {
      op: "strokePath";
      commands: PathSeg[];
      color: string;
      width: number;
      dash: number[];
      opacity: number;
      cx: number;
      cy: number;
      angle: number;
    }
  | {
      op: "fillPath";
      commands: PathSeg[];
      color: string;
      opacity: number;
      cx: number;
      cy: number;
      angle: number;
    }
  | {
      op: "textRun";
      id: string;
      lines: string[];
      x: number;
      y: number;
      width: number;
      height: number;
      fontSize: number;
      fontFamily: number;
      color: string;
      align: CanvasTextAlign;
      verticalAlign: string;
      lineHeight: number;
      cx: number;
      cy: number;
      angle: number;
      opacity: number;
    }
  | {
      op: "imageDraw";
      fileId: string;
      x: number;
      y: number;
      width: number;
      height: number;
      cx: number;
      cy: number;
      angle: number;
      opacity: number;
    }
  | {
      op: "frameOutline";
      name: string;
      x: number;
      y: number;
      width: number;
      height: number;
      opacity: number;
    };

interface RenderBatch {
  backgroundColor: string;
  camera: { scrollX: number; scrollY: number; zoom: number };
  gridSize: number | null;
  ops: DrawOp[];
  selection: {
    boxes: { x: number; y: number; width: number; height: number }[];
    handles: { kind: string; x: number; y: number }[];
    marquee: { x: number; y: number; width: number; height: number } | null;
  };
}

interface TextEditorRect {
  elementId: string;
  text: string;
  x: number;
  y: number;
  width: number;
  height: number;
  fontSize: number;
  color: string;
  angle: number;
}

export interface WasmCanvasEngineLike {
  load_scene_json(elementsJson: string, appStateJson: string): void;
  get_elements_json(): string;
  get_app_state_json(): string;
  set_tool(tool: string): void;
  set_style(strokeColor: string, bgColor: string, strokeWidth: number, roughness: number): void;
  pointer_down(sx: number, sy: number, shift: boolean): void;
  pointer_move(sx: number, sy: number): void;
  pointer_up(): void;
  double_click(sx: number, sy: number): void;
  wheel(sx: number, sy: number, deltaY: number, ctrlOrMeta: boolean, deltaX: number): void;
  get_active_text_editor_json(): string;
  commit_text_edit(elementId: string, text: string, measuredW: number, measuredH: number): void;
  delete_selected(): void;
  undo(): boolean;
  redo(): boolean;
  fit_to_viewport(width: number, height: number, padding: number): void;
  render_frame_json(width: number, height: number): string;
  import_mermaid(source: string): string;
  export_svg_string(filesJson: string, padding: number): string;
}

export interface RustCanvasHandle {
  getSceneElements: () => unknown[];
  getAppState: () => Record<string, unknown>;
  updateScene: (elements: unknown[], appState?: Record<string, unknown>) => void;
  importMermaid: (source: string) => unknown[];
  exportSvg: (files: Record<string, unknown>, padding?: number) => string;
  exportPngBlob: () => Promise<Blob | null>;
  fitToViewport: () => void;
}

interface RustCanvasHostProps {
  engine: WasmCanvasEngineLike;
  initialElements: unknown[];
  initialAppState?: Record<string, unknown>;
  files?: Record<string, { id: string; mimeType: string; dataURL: string; created: number }>;
  theme: "light" | "dark";
  onChange?: (elements: unknown[], appState: Record<string, unknown>) => void;
}

function replayPath(ctx: CanvasRenderingContext2D, segs: PathSeg[]) {
  ctx.beginPath();
  for (const s of segs) {
    if (s.op === "m") ctx.moveTo(s.x ?? 0, s.y ?? 0);
    else if (s.op === "l") ctx.lineTo(s.x ?? 0, s.y ?? 0);
    else if (s.op === "q") ctx.quadraticCurveTo(s.cx ?? 0, s.cy ?? 0, s.x ?? 0, s.y ?? 0);
    else if (s.op === "c") ctx.bezierCurveTo(s.cx1 ?? 0, s.cy1 ?? 0, s.cx2 ?? 0, s.cy2 ?? 0, s.x ?? 0, s.y ?? 0);
    else if (s.op === "z") ctx.closePath();
  }
}

function fontCss(family: number, size: number): string {
  const stack =
    family === 3
      ? '"JetBrains Mono", ui-monospace, monospace'
      : '"Plus Jakarta Sans", "Inter", "Noto Sans Devanagari", "Noto Sans Kannada", "Noto Sans Tamil", "Noto Sans Telugu", sans-serif';
  return `${size}px ${stack}`;
}

export const RustCanvasHost = React.forwardRef<RustCanvasHandle, RustCanvasHostProps>(
  ({ engine, initialElements, initialAppState, files = {}, theme, onChange }, ref) => {
    const containerRef = useRef<HTMLDivElement | null>(null);
    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const imageCacheRef = useRef<Map<string, HTMLImageElement>>(new Map());
    const rafRef = useRef<number | null>(null);
    const dirtyRef = useRef(true);

    const [tool, setTool] = useState<RustCanvasTool>("select");
    const [strokeColor, setStrokeColor] = useState(theme === "dark" ? "#f1f5f9" : "#1e293b");
    const [bgColor, setBgColor] = useState("transparent");
    const [strokeWidth, setStrokeWidth] = useState(2);
    const [roughness, setRoughness] = useState(1);
    const [editor, setEditor] = useState<TextEditorRect | null>(null);
    const [editorValue, setEditorValue] = useState("");

    const requestDraw = useCallback(() => {
      dirtyRef.current = true;
    }, []);

    const emitChange = useCallback(() => {
      if (!onChange) return;
      try {
        const els = JSON.parse(engine.get_elements_json()) as unknown[];
        const st = JSON.parse(engine.get_app_state_json()) as Record<string, unknown>;
        onChange(els, st);
      } catch {
        // ignore transient JSON parse
      }
    }, [engine, onChange]);

    useEffect(() => {
      engine.load_scene_json(
        JSON.stringify(initialElements ?? []),
        JSON.stringify(initialAppState ?? {})
      );
      const rect = containerRef.current?.getBoundingClientRect();
      if (rect && rect.width > 0 && rect.height > 0 && (initialElements?.length ?? 0) > 0) {
        engine.fit_to_viewport(rect.width, rect.height, 48);
      }
      requestDraw();
    }, [engine, initialElements, initialAppState, requestDraw]);

    useEffect(() => {
      engine.set_tool(tool);
    }, [engine, tool]);

    useEffect(() => {
      engine.set_style(strokeColor, bgColor, strokeWidth, roughness);
    }, [engine, strokeColor, bgColor, strokeWidth, roughness]);

    useEffect(() => {
      for (const [id, f] of Object.entries(files)) {
        if (!imageCacheRef.current.has(id) && f.dataURL) {
          const img = new Image();
          img.onload = () => requestDraw();
          img.src = f.dataURL;
          imageCacheRef.current.set(id, img);
        }
      }
    }, [files, requestDraw]);

    useImperativeHandle(ref, () => ({
      getSceneElements: () => JSON.parse(engine.get_elements_json()) as unknown[],
      getAppState: () => JSON.parse(engine.get_app_state_json()) as Record<string, unknown>,
      updateScene: (elements, appState) => {
        engine.load_scene_json(JSON.stringify(elements), JSON.stringify(appState ?? {}));
        requestDraw();
        emitChange();
      },
      importMermaid: (source) => {
        const els = JSON.parse(engine.import_mermaid(source)) as unknown[];
        const rect = containerRef.current?.getBoundingClientRect();
        if (rect) engine.fit_to_viewport(rect.width, rect.height, 48);
        requestDraw();
        emitChange();
        return els;
      },
      exportSvg: (fileMap, padding = 24) => engine.export_svg_string(JSON.stringify(fileMap), padding),
      exportPngBlob: () =>
        new Promise((resolve) => {
          const canvas = canvasRef.current;
          if (!canvas) return resolve(null);
          canvas.toBlob((blob) => resolve(blob), "image/png");
        }),
      fitToViewport: () => {
        const rect = containerRef.current?.getBoundingClientRect();
        if (rect) {
          engine.fit_to_viewport(rect.width, rect.height, 48);
          requestDraw();
        }
      },
    }));

    useEffect(() => {
      const renderLoop = () => {
        const canvas = canvasRef.current;
        const container = containerRef.current;
        if (canvas && container && dirtyRef.current) {
          dirtyRef.current = false;
          const dpr = window.devicePixelRatio || 1;
          const w = container.clientWidth;
          const h = container.clientHeight;
          if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
            canvas.width = Math.round(w * dpr);
            canvas.height = Math.round(h * dpr);
          }
          const ctx = canvas.getContext("2d");
          if (ctx) {
            const batch = JSON.parse(engine.render_frame_json(w, h)) as RenderBatch;
            ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
            ctx.fillStyle = theme === "dark" && batch.backgroundColor === "#ffffff" ? "#0f172a" : batch.backgroundColor || "#ffffff";
            ctx.fillRect(0, 0, w, h);

            ctx.save();
            ctx.translate(batch.camera.scrollX, batch.camera.scrollY);
            ctx.scale(batch.camera.zoom, batch.camera.zoom);

            for (const op of batch.ops) {
              ctx.save();
              if ("opacity" in op) ctx.globalAlpha = op.opacity;
              if ("angle" in op && Math.abs(op.angle) > 1e-6) {
                ctx.translate(op.cx, op.cy);
                ctx.rotate(op.angle);
                ctx.translate(-op.cx, -op.cy);
              }
              if (op.op === "fillPath") {
                replayPath(ctx, op.commands);
                ctx.fillStyle = op.color;
                ctx.fill();
              } else if (op.op === "strokePath") {
                replayPath(ctx, op.commands);
                ctx.strokeStyle = op.color;
                ctx.lineWidth = op.width;
                ctx.lineCap = "round";
                ctx.lineJoin = "round";
                ctx.setLineDash(op.dash);
                ctx.stroke();
              } else if (op.op === "textRun") {
                ctx.font = fontCss(op.fontFamily, op.fontSize);
                ctx.fillStyle = op.color;
                ctx.textAlign = op.align;
                ctx.textBaseline = "top";
                const totalH = op.lines.length * op.fontSize * op.lineHeight;
                const startY = op.y + Math.max(0, (op.height - totalH) * 0.5);
                const tx = op.align === "center" ? op.x + op.width * 0.5 : op.align === "right" ? op.x + op.width : op.x;
                op.lines.forEach((line, idx) => {
                  ctx.fillText(line, tx, startY + idx * op.fontSize * op.lineHeight);
                });
              } else if (op.op === "imageDraw") {
                const img = imageCacheRef.current.get(op.fileId);
                if (img && img.complete) {
                  ctx.drawImage(img, op.x, op.y, op.width, op.height);
                }
              } else if (op.op === "frameOutline") {
                ctx.strokeStyle = "#94a3b8";
                ctx.lineWidth = 1.5 / batch.camera.zoom;
                ctx.setLineDash([6 / batch.camera.zoom, 4 / batch.camera.zoom]);
                ctx.strokeRect(op.x, op.y, op.width, op.height);
                ctx.setLineDash([]);
                ctx.fillStyle = "#64748b";
                ctx.font = `12px sans-serif`;
                ctx.fillText(op.name, op.x + 6, op.y - 6);
              }
              ctx.restore();
            }

            // Selection boxes & resize handles
            const invZ = 1 / batch.camera.zoom;
            ctx.strokeStyle = "#4f46e5";
            ctx.lineWidth = 1.5 * invZ;
            for (const b of batch.selection.boxes) {
              ctx.strokeRect(b.x, b.y, b.width, b.height);
            }
            for (const h of batch.selection.handles) {
              const hs = 6 * invZ;
              ctx.fillStyle = "#ffffff";
              ctx.fillRect(h.x - hs * 0.5, h.y - hs * 0.5, hs, hs);
              ctx.strokeRect(h.x - hs * 0.5, h.y - hs * 0.5, hs, hs);
            }
            if (batch.selection.marquee) {
              const m = batch.selection.marquee;
              ctx.fillStyle = "rgba(79, 70, 229, 0.1)";
              ctx.fillRect(m.x, m.y, m.width, m.height);
              ctx.strokeRect(m.x, m.y, m.width, m.height);
            }
            ctx.restore();
          }
        }
        rafRef.current = window.requestAnimationFrame(renderLoop);
      };
      rafRef.current = window.requestAnimationFrame(renderLoop);
      return () => {
        if (rafRef.current !== null) window.cancelAnimationFrame(rafRef.current);
      };
    }, [engine, theme]);

    const syncEditor = () => {
      const parsed = JSON.parse(engine.get_active_text_editor_json()) as TextEditorRect | null;
      setEditor(parsed);
      if (parsed) setEditorValue(parsed.text);
    };

    const commitEditor = () => {
      if (!editor) return;
      const ctx = canvasRef.current?.getContext("2d");
      let measuredW = 0;
      let measuredH = 0;
      if (ctx) {
        const lines = editorValue.split("\n");
        ctx.font = fontCss(1, 15);
        for (const l of lines) {
          measuredW = Math.max(measuredW, ctx.measureText(l).width + 8);
        }
        measuredH = lines.length * 15 * 1.25;
      }
      engine.commit_text_edit(editor.elementId, editorValue, measuredW, measuredH);
      setEditor(null);
      requestDraw();
      emitChange();
    };

    useEffect(() => {
      const onKey = (e: KeyboardEvent) => {
        if (editor) return;
        const mod = e.metaKey || e.ctrlKey;
        if (mod && e.key.toLowerCase() === "z") {
          e.preventDefault();
          if (e.shiftKey ? engine.redo() : engine.undo()) {
            requestDraw();
            emitChange();
          }
          return;
        }
        if (e.key === "Delete" || e.key === "Backspace") {
          engine.delete_selected();
          requestDraw();
          emitChange();
          return;
        }
        const map: Record<string, RustCanvasTool> = {
          v: "select",
          h: "hand",
          r: "rectangle",
          o: "ellipse",
          d: "diamond",
          a: "arrow",
          l: "line",
          p: "freedraw",
          t: "text",
          f: "frame",
          e: "eraser",
        };
        const next = map[e.key.toLowerCase()];
        if (next && !mod && !(e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement)) {
          setTool(next);
        }
      };
      window.addEventListener("keydown", onKey);
      return () => window.removeEventListener("keydown", onKey);
    }, [editor, engine, emitChange, requestDraw]);

    return (
      <div ref={containerRef} className="relative h-full w-full overflow-hidden select-none">
        <CanvasToolbar
          tool={tool}
          onToolChange={setTool}
          strokeColor={strokeColor}
          onStrokeColorChange={setStrokeColor}
          bgColor={bgColor}
          onBgColorChange={setBgColor}
          strokeWidth={strokeWidth}
          onStrokeWidthChange={setStrokeWidth}
          roughness={roughness}
          onRoughnessChange={setRoughness}
          onUndo={() => {
            if (engine.undo()) {
              requestDraw();
              emitChange();
            }
          }}
          onRedo={() => {
            if (engine.redo()) {
              requestDraw();
              emitChange();
            }
          }}
          onFit={() => {
            const rect = containerRef.current?.getBoundingClientRect();
            if (rect) {
              engine.fit_to_viewport(rect.width, rect.height, 48);
              requestDraw();
            }
          }}
          onDelete={() => {
            engine.delete_selected();
            requestDraw();
            emitChange();
          }}
        />
        <canvas
          ref={canvasRef}
          className="h-full w-full block cursor-crosshair"
          onPointerDown={(e) => {
            if (editor) commitEditor();
            const r = e.currentTarget.getBoundingClientRect();
            e.currentTarget.setPointerCapture(e.pointerId);
            engine.pointer_down(e.clientX - r.left, e.clientY - r.top, e.shiftKey);
            syncEditor();
            requestDraw();
          }}
          onPointerMove={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            engine.pointer_move(e.clientX - r.left, e.clientY - r.top);
            requestDraw();
          }}
          onPointerUp={(e) => {
            if (e.currentTarget.hasPointerCapture(e.pointerId)) {
              e.currentTarget.releasePointerCapture(e.pointerId);
            }
            engine.pointer_up();
            requestDraw();
            emitChange();
          }}
          onDoubleClick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            engine.double_click(e.clientX - r.left, e.clientY - r.top);
            syncEditor();
            requestDraw();
          }}
          onWheel={(e) => {
            e.preventDefault();
            const r = e.currentTarget.getBoundingClientRect();
            engine.wheel(e.clientX - r.left, e.clientY - r.top, e.deltaY, e.ctrlKey || e.metaKey, e.deltaX);
            requestDraw();
          }}
        />
        {editor && (
          <textarea
            autoFocus
            value={editorValue}
            onChange={(e) => setEditorValue(e.target.value)}
            onBlur={commitEditor}
            onKeyDown={(e) => {
              if (e.key === "Escape" || (e.key === "Enter" && (e.metaKey || e.ctrlKey))) {
                e.preventDefault();
                commitEditor();
              }
            }}
            style={{
              position: "absolute",
              left: editor.x,
              top: editor.y,
              minWidth: Math.max(120, editor.width),
              minHeight: Math.max(30, editor.height),
              fontSize: Math.max(12, editor.fontSize),
              color: editor.color,
              transform: editor.angle ? `rotate(${editor.angle}rad)` : undefined,
              fontFamily:
                '"Plus Jakarta Sans", "Noto Sans Devanagari", "Noto Sans Kannada", "Noto Sans Tamil", sans-serif',
            }}
            className="z-30 resize bg-white/80 dark:bg-slate-900/80 border border-indigo-500 rounded px-1.5 py-0.5 outline-none shadow"
          />
        )}
      </div>
    );
  }
);
RustCanvasHost.displayName = "RustCanvasHost";
