# Experimental: `mcraft-canvas` (Pure-Rust + WASM Whiteboard Engine)

This folder archives the experimental pure-Rust + WASM Excalidraw-compatible whiteboard engine while MCraft uses `@excalidraw/excalidraw` in production for Mind Maps.

## Contents
- `crates/mcraft-canvas-core/` — Pure-Rust schema, rough geometry, spatial hit-testing, arrow binding, undo/redo, Mermaid Sugiyama DAG layout, curriculum templates, legacy migration, and SVG exporter.
- `crates/mcraft-canvas-wasm/` — `wasm-bindgen` facade (`CanvasEngine`).
- `wasm-pkg/` — Compiled `wasm32-unknown-unknown` release bundle (`mcraft_canvas_wasm_bg.wasm`, ~405 KB).
- `ui/` — `RustCanvasHost.tsx` and `CanvasToolbar.tsx`.
- `tauri/mindmap_export.rs` — Native SVG/PDF (`lopdf`) exporter helper.

## Rebuilding WASM
```bash
PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$HOME/.cargo/bin:$PATH" \
  wasm-pack build experimental/mcraft-canvas/crates/mcraft-canvas-wasm \
  --target web --out-dir ../../../../experimental/mcraft-canvas/wasm-pkg --release
```
