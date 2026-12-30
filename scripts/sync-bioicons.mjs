#!/usr/bin/env node
/**
 * MCraft Bioicons Offline Asset Sync & Sanitization Script
 * Source: https://github.com/duerrsimon/bioicons.git
 *
 * Walks static/icons/<license>/<category>/<author>/*.svg directly on disk
 * (avoiding upstream Issue #372 where icons.json omits/breaks entries),
 * sanitizes SVGs, computes viewBox aspect ratios, and writes:
 *   - public/bioicons/svgs/<license>/<category>/<author>/<file>.svg
 *   - public/bioicons/manifest.json
 *   - public/bioicons/ATTRIBUTION.md
 *
 * Flags:
 *   --local-dir <path>   Read from an already-cloned local Bioicons repo
 *   --permissive-only    Restrict output to cc-0, mit, and bsd icons only
 */

import fs from "node:fs";
import fsp from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const REPO_ROOT = path.resolve(__dirname, "..");
const OUT_ROOT = path.join(REPO_ROOT, "public", "bioicons");
const OUT_SVGS = path.join(OUT_ROOT, "svgs");
const OUT_MANIFEST = path.join(OUT_ROOT, "manifest.json");
const OUT_ATTRIBUTION = path.join(OUT_ROOT, "ATTRIBUTION.md");

const BIOICONS_REPO_URL = "https://github.com/duerrsimon/bioicons.git";
const PERMISSIVE_LICENSES = new Set(["cc-0", "mit", "bsd"]);

function parseArgs(argv) {
  let localDir = null;
  let permissiveOnly = false;

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--permissive-only") {
      permissiveOnly = true;
    } else if (arg === "--local-dir") {
      const next = argv[i + 1];
      if (!next || next.startsWith("--")) {
        throw new Error("Missing path value after --local-dir");
      }
      localDir = path.resolve(next);
      i += 1;
    } else if (arg.startsWith("--local-dir=")) {
      localDir = path.resolve(arg.slice("--local-dir=".length));
    }
  }

  return { localDir, permissiveOnly };
}

function sanitizeSvg(raw) {
  let s = raw;
  // Strip dangerous block tags
  s = s.replace(/<script\b[^>]*>[\s\S]*?<\/script\s*>/gi, "");
  s = s.replace(/<script\b[^>]*\/\s*>/gi, "");
  s = s.replace(/<foreignObject\b[^>]*>[\s\S]*?<\/foreignObject\s*>/gi, "");
  s = s.replace(/<foreignObject\b[^>]*\/\s*>/gi, "");
  s = s.replace(
    /<(iframe|object|embed|audio|video)\b[^>]*>[\s\S]*?<\/\1\s*>/gi,
    ""
  );
  s = s.replace(/<(iframe|object|embed|audio|video)\b[^>]*\/\s*>/gi, "");
  // Strip <image> tags referencing external http(s) URLs
  s = s.replace(
    /<image\b[^>]*(?:xlink:href|href)\s*=\s*(?:"\s*https?:\/\/[^"]*"|'\s*https?:\/\/[^']*')[^>]*(?:\/\s*>|>[\s\S]*?<\/image\s*>)/gi,
    ""
  );
  // Strip inline event handlers on[a-z]+=
  s = s.replace(/\s+on[a-z]+\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)/gi, "");
  // Strip javascript: URIs
  s = s.replace(
    /\s+(?:xlink:href|href|src)\s*=\s*(?:"\s*javascript:[^"]*"|'\s*javascript:[^']*')/gi,
    ""
  );
  // Strip external http(s) href/xlink:href/src attributes
  s = s.replace(
    /\s+(?:xlink:href|href|src)\s*=\s*(?:"\s*https?:\/\/[^"]*"|'\s*https?:\/\/[^']*')/gi,
    ""
  );
  // Strip external CSS url(http(s)://...)
  s = s.replace(/url\(\s*['"]?\s*https?:\/\/[^)'"]*['"]?\s*\)/gi, "none");
  // Neutralize any stray unclosed <script tag
  if (/<script\b/i.test(s)) {
    s = s.replace(/<script\b/gi, "&lt;script");
  }
  return s.trim();
}

function parseLength(value) {
  if (!value) return null;
  const match = String(value)
    .trim()
    .match(/^([+-]?\d*\.?\d+(?:[eE][+-]?\d+)?)(px|pt|pc|mm|cm|in|em|rem)?$/i);
  if (!match) return null;
  const num = Number.parseFloat(match[1]);
  if (!Number.isFinite(num) || num <= 0) return null;
  const unit = (match[2] || "px").toLowerCase();
  const unitFactor = {
    px: 1,
    pt: 96 / 72,
    pc: 16,
    mm: 96 / 25.4,
    cm: 96 / 2.54,
    in: 96,
    em: 16,
    rem: 16,
  };
  return num * (unitFactor[unit] ?? 1);
}

function ensureViewBoxAndAspectRatio(svgText) {
  const svgTagMatch = svgText.match(/<svg\b([^>]*)>/i);
  if (!svgTagMatch) {
    return { svg: svgText, aspectRatio: 1.0 };
  }

  const attrs = svgTagMatch[1];
  const viewBoxMatch = attrs.match(/\bviewBox\s*=\s*["']([^"']+)["']/i);
  if (viewBoxMatch) {
    const parts = viewBoxMatch[1]
      .trim()
      .split(/[\s,]+/)
      .map((p) => Number.parseFloat(p));
    if (parts.length === 4 && parts[2] > 0 && parts[3] > 0) {
      const ratio = Number((parts[2] / parts[3]).toFixed(4));
      return {
        svg: svgText,
        aspectRatio: Number.isFinite(ratio) && ratio > 0 ? ratio : 1.0,
      };
    }
  }

  const widthMatch = attrs.match(/\bwidth\s*=\s*["']([^"']+)["']/i);
  const heightMatch = attrs.match(/\bheight\s*=\s*["']([^"']+)["']/i);
  const width = parseLength(widthMatch?.[1]);
  const height = parseLength(heightMatch?.[1]);

  if (width && height) {
    const vbAttr = ` viewBox="0 0 ${Number(width.toFixed(2))} ${Number(height.toFixed(2))}"`;
    let nextSvg = svgText;
    if (viewBoxMatch) {
      nextSvg = svgText.replace(viewBoxMatch[0], vbAttr.trim());
    } else {
      const updatedOpenTag = `<svg${attrs}${vbAttr}>`;
      nextSvg = svgText.replace(svgTagMatch[0], updatedOpenTag);
    }
    const ratio = Number((width / height).toFixed(4));
    return {
      svg: nextSvg,
      aspectRatio: Number.isFinite(ratio) && ratio > 0 ? ratio : 1.0,
    };
  }

  return { svg: svgText, aspectRatio: 1.0 };
}

function humanizeSlug(slug) {
  const cleaned = slug
    .replace(/[_-]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  if (!cleaned) return slug;
  return cleaned.charAt(0).toUpperCase() + cleaned.slice(1);
}

function tokenize(...parts) {
  const tokens = new Set();
  for (const part of parts) {
    if (!part) continue;
    for (const raw of String(part)
      .toLowerCase()
      .split(/[^a-z0-9]+/)) {
      if (raw.length >= 2) {
        tokens.add(raw);
      }
    }
  }
  return Array.from(tokens);
}

async function loadAuthorsMap(iconsRoot) {
  const authorsPath = path.join(iconsRoot, "authors.json");
  const map = new Map();
  if (!fs.existsSync(authorsPath)) return map;

  try {
    const raw = JSON.parse(await fsp.readFile(authorsPath, "utf8"));
    if (Array.isArray(raw)) {
      for (const item of raw) {
        if (!item || typeof item !== "object") continue;
        const name = item.name || item.author || item.id;
        const url = item.url || item.link || item.website || item.twitter || undefined;
        if (name) {
          const cleanUrl =
            typeof url === "string" && /^https?:\/\//i.test(url) ? url : undefined;
          map.set(String(name), { name: String(name), url: cleanUrl });
          map.set(String(name).toLowerCase(), { name: String(name), url: cleanUrl });
          const slug = String(name).replace(/\s+/g, "_").toLowerCase();
          map.set(slug, { name: String(name), url: cleanUrl });
        }
      }
    } else if (raw && typeof raw === "object") {
      for (const [key, val] of Object.entries(raw)) {
        if (typeof val === "string") {
          const cleanUrl = /^https?:\/\//i.test(val) ? val : undefined;
          map.set(key, { name: key, url: cleanUrl });
          map.set(key.toLowerCase(), { name: key, url: cleanUrl });
        } else if (val && typeof val === "object") {
          const url = val.url || val.link || val.website || undefined;
          const cleanUrl =
            typeof url === "string" && /^https?:\/\//i.test(url) ? url : undefined;
          const displayName = val.name || key;
          map.set(key, { name: String(displayName), url: cleanUrl });
          map.set(key.toLowerCase(), { name: String(displayName), url: cleanUrl });
        }
      }
    }
  } catch (err) {
    console.warn(`[sync:bioicons] Warning: could not parse authors.json: ${err.message}`);
  }
  return map;
}

async function listDirents(dirPath) {
  try {
    return await fsp.readdir(dirPath, { withFileTypes: true });
  } catch {
    return [];
  }
}

async function main() {
  const { localDir, permissiveOnly } = parseArgs(process.argv.slice(2));
  let tempDir = null;
  let sourceRepoRoot = localDir;

  try {
    if (!sourceRepoRoot) {
      tempDir = path.join(os.tmpdir(), `mcraft-bioicons-sync-${Date.now()}`);
      console.log(`[sync:bioicons] Cloning ${BIOICONS_REPO_URL} (depth 1)...`);
      execFileSync(
        "git",
        ["clone", "--depth", "1", BIOICONS_REPO_URL, tempDir],
        { stdio: "inherit" }
      );
      sourceRepoRoot = tempDir;
    } else {
      console.log(`[sync:bioicons] Reading local Bioicons repo at ${sourceRepoRoot}`);
    }

    const iconsRoot = path.join(sourceRepoRoot, "static", "icons");
    if (!fs.existsSync(iconsRoot)) {
      throw new Error(`Expected directory not found: ${iconsRoot}`);
    }

    const authorsMap = await loadAuthorsMap(iconsRoot);

    // Clean destination so stale SVGs are removed cleanly
    await fsp.rm(OUT_ROOT, { recursive: true, force: true });
    await fsp.mkdir(OUT_SVGS, { recursive: true });

    const icons = [];
    const categoryCounts = new Map();
    const licenseCounts = new Map();
    const authorStats = new Map(); // key: author folder/name -> { name, url, count, licenses: Set }
    const seenIds = new Set();

    const licenseEntries = (await listDirents(iconsRoot))
      .filter((d) => d.isDirectory())
      .map((d) => d.name)
      .sort();

    for (const license of licenseEntries) {
      if (permissiveOnly && !PERMISSIVE_LICENSES.has(license.toLowerCase())) {
        continue;
      }
      const licenseDir = path.join(iconsRoot, license);
      const categoryEntries = (await listDirents(licenseDir))
        .filter((d) => d.isDirectory())
        .map((d) => d.name)
        .sort();

      for (const category of categoryEntries) {
        const categoryDir = path.join(licenseDir, category);
        const authorEntries = (await listDirents(categoryDir))
          .filter((d) => d.isDirectory())
          .map((d) => d.name)
          .sort();

        for (const author of authorEntries) {
          const authorDir = path.join(categoryDir, author);
          const files = (await listDirents(authorDir))
            .filter((d) => d.isFile() && d.name.toLowerCase().endsWith(".svg"))
            .map((d) => d.name)
            .sort();

          if (files.length === 0) continue;

          const destDir = path.join(OUT_SVGS, license, category, author);
          await fsp.mkdir(destDir, { recursive: true });

          const authorInfo =
            authorsMap.get(author) ??
            authorsMap.get(author.toLowerCase()) ??
            authorsMap.get(author.replace(/[_-]+/g, " ").toLowerCase()) ?? {
              name: author.replace(/[_-]+/g, " ").trim(),
              url: undefined,
            };

          for (const filename of files) {
            const srcPath = path.join(authorDir, filename);
            const rawSvg = await fsp.readFile(srcPath, "utf8");
            const sanitized = sanitizeSvg(rawSvg);
            if (!sanitized || !/<svg\b/i.test(sanitized)) {
              continue;
            }

            const { svg: finalSvg, aspectRatio } = ensureViewBoxAndAspectRatio(sanitized);
            const destPath = path.join(destDir, filename);
            await fsp.writeFile(destPath, finalSvg, "utf8");

            const basename = filename.slice(0, -4);
            const id = `${license}/${category}/${author}/${basename}`;
            if (seenIds.has(id)) continue;
            seenIds.add(id);

            const name = humanizeSlug(basename);
            const categoryLabel = humanizeSlug(category);
            const relPath = [license, category, author, filename].join("/");
            const tags = tokenize(name, category, categoryLabel, author, authorInfo.name, license);

            icons.push({
              id,
              name,
              category,
              categoryLabel,
              license,
              author,
              ...(authorInfo.url ? { authorUrl: authorInfo.url } : {}),
              path: relPath,
              aspectRatio,
              tags,
            });

            categoryCounts.set(category, (categoryCounts.get(category) ?? 0) + 1);
            licenseCounts.set(license, (licenseCounts.get(license) ?? 0) + 1);

            const existingAuthor = authorStats.get(author) ?? {
              name: authorInfo.name || author,
              url: authorInfo.url,
              count: 0,
              licenses: new Set(),
            };
            existingAuthor.count += 1;
            existingAuthor.licenses.add(license);
            authorStats.set(author, existingAuthor);
          }
        }
      }
    }

    icons.sort((a, b) => a.name.localeCompare(b.name) || a.id.localeCompare(b.id));

    const categories = Array.from(categoryCounts.entries())
      .map(([id, count]) => ({
        id,
        label: humanizeSlug(id),
        count,
      }))
      .sort((a, b) => b.count - a.count || a.label.localeCompare(b.label));

    const licenses = Array.from(licenseCounts.entries())
      .map(([id, count]) => ({ id, count }))
      .sort((a, b) => b.count - a.count || a.id.localeCompare(b.id));

    const syncedAt = new Date().toISOString();
    const manifest = {
      version: 1,
      sourceRepo: "https://github.com/duerrsimon/bioicons",
      syncedAt,
      totalIcons: icons.length,
      categories,
      licenses,
      icons,
    };

    await fsp.writeFile(OUT_MANIFEST, JSON.stringify(manifest), "utf8");

    const attributionLines = [
      "# Bioicons Attribution & License Notice",
      "",
      `Icons in \`public/bioicons/svgs/\` were synced from [duerrsimon/bioicons](https://github.com/duerrsimon/bioicons) on ${syncedAt}.`,
      "",
      `- **Total Icons:** ${icons.length.toLocaleString("en-US")}`,
      `- **Mode:** ${permissiveOnly ? "Permissive only (CC0 / MIT / BSD)" : "Full library (all licenses)"}`,
      "",
      "## License Breakdown",
      "",
      "| License | Icons |",
      "|---|---|",
      ...licenses.map((l) => `| \`${l.id}\` | ${l.count.toLocaleString("en-US")} |`),
      "",
      "## Authors",
      "",
      "| Author | Icons | Licenses | Link |",
      "|---|---|---|---|",
      ...Array.from(authorStats.entries())
        .sort((a, b) => b[1].count - a[1].count || a[1].name.localeCompare(b[1].name))
        .map(([, stat]) => {
          const lic = Array.from(stat.licenses).sort().join(", ");
          const link = stat.url ? `[Website](${stat.url})` : "—";
          return `| ${stat.name} | ${stat.count} | ${lic} | ${link} |`;
        }),
      "",
      "Each icon retains its exact `license`, `author`, and `authorUrl` metadata inside `manifest.json`.",
      "",
    ];

    await fsp.writeFile(OUT_ATTRIBUTION, attributionLines.join("\n"), "utf8");

    console.log(
      `[sync:bioicons] Done! Synced ${icons.length} SVGs across ${categories.length} categories and ${licenses.length} licenses.`
    );
    console.log(
      `[sync:bioicons] Licenses: ${licenses.map((l) => `${l.id}=${l.count}`).join(", ")}`
    );
  } finally {
    if (tempDir && fs.existsSync(tempDir)) {
      await fsp.rm(tempDir, { recursive: true, force: true });
    }
  }
}

main().catch((err) => {
  console.error(`[sync:bioicons] Failed: ${err.message}`);
  process.exit(1);
});
