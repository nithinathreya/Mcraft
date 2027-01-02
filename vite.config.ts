import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import path from "path";

export default defineConfig({
  plugins: [react()],
  define: {
    "process.env.IS_PREACT": JSON.stringify("false"),
  },
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "./src"),
    },
  },
  clearScreen: false,
  esbuild: {
    drop: process.env.NODE_ENV === "production" ? ["console", "debugger"] : [],
  },
  build: {
    target: "es2022",
    sourcemap: false,
    minify: "esbuild",
    // Lazy-loaded @excalidraw/excalidraw is a single upstream ~4.76 MB offline bundle
    // excluded from modulePreload; keep warning limit just above it so real regressions warn.
    chunkSizeWarningLimit: 5000,
    modulePreload: {
      resolveDependencies: (_filename, deps) =>
        deps.filter(
          (d) =>
            !d.includes("vendor-excalidraw") &&
            !d.includes("vendor-jsxgraph") &&
            !d.includes("vendor-katex") &&
            !d.includes("vendor-editor") &&
            !d.includes("vendor-pdfjs") &&
            !d.includes("vendor-pdf-lib") &&
            !d.includes("vendor-motion") &&
            !d.includes("cytoscape") &&
            !d.includes("cynefin") &&
            !d.includes("swimlanes") &&
            !d.includes("Diagram") &&
            !d.includes("StemLabView") &&
            !d.includes("MindMapView") &&
            !d.includes("StudyPlanView") &&
            !d.includes("NcertHubView")
        ),
    },
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (!id.includes("node_modules")) return undefined;
          if (
            id.includes("/node_modules/react/") ||
            id.includes("/node_modules/react-dom/") ||
            id.includes("/node_modules/scheduler/") ||
            id.includes("/node_modules/zustand/")
          ) {
            return "vendor-react";
          }
          if (id.includes("@excalidraw")) {
            return "vendor-excalidraw";
          }
          if (id.includes("/node_modules/jsxgraph/")) {
            return "vendor-jsxgraph";
          }
          if (id.includes("katex")) {
            return "vendor-katex";
          }
          if (id.includes("@tiptap") || id.includes("prosemirror")) {
            return "vendor-editor";
          }
          if (id.includes("pdfjs-dist")) {
            return "vendor-pdfjs";
          }
          if (id.includes("pdf-lib")) {
            return "vendor-pdf-lib";
          }
          if (id.includes("framer-motion")) {
            return "vendor-motion";
          }
          if (id.includes("lucide-react")) {
            return "vendor-icons";
          }
          return undefined;
        },
      },
    },
  },
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
});
