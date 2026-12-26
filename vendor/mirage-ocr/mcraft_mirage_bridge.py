#!/usr/bin/env python3
"""
Persistent local Mirage (Cactus Compute, Apache-2.0) vision & layout bridge for MCraft.

Privacy: forces CACTUS_TELEMETRY=0 before importing cactus so all inference stays
100% local and offline-first.

Modes:
  --probe   Verify `cactus` availability and exit with JSON status.
  --daemon  JSONL stdin/stdout loop keeping `cactus.Mirage()` loaded once (~22 MB RAM).
"""

import json
import os
import sys

# Must be set before importing cactus
os.environ["CACTUS_TELEMETRY"] = "0"

PAGE_LAYOUT_SCHEMA = {
    "type": "object",
    "properties": {
        "column_count": {"type": "integer", "enum": [1, 2, 3]},
        "has_equations": {"type": "boolean"},
        "has_non_latin_script": {"type": "boolean"},
        "has_watermark": {"type": "boolean"},
        "document_kind": {
            "type": "string",
            "enum": ["exam_paper", "textbook", "notes", "table", "diagram"],
        },
    },
    "required": [
        "column_count",
        "has_equations",
        "has_non_latin_script",
        "has_watermark",
        "document_kind",
    ],
}


def probe():
    try:
        import cactus  # type: ignore

        version = getattr(cactus, "__version__", "unknown")
        has_mirage = hasattr(cactus, "Mirage")
        cache_dir = os.path.expanduser("~/.cache/cactus")
        model_size_mb = None
        model_cached = False
        if os.path.isdir(cache_dir):
            for root, _dirs, files in os.walk(cache_dir):
                for fname in files:
                    if "mirage" in fname.lower() and fname.endswith(".cact"):
                        model_cached = True
                        fpath = os.path.join(root, fname)
                        try:
                            model_size_mb = round(os.path.getsize(fpath) / (1024 * 1024), 2)
                        except OSError:
                            pass
                        break
        print(
            json.dumps(
                {
                    "ok": has_mirage,
                    "cactus_version": str(version),
                    "model_cached": model_cached,
                    "model_size_mb": model_size_mb,
                    "telemetry_disabled": os.environ.get("CACTUS_TELEMETRY") == "0",
                }
            ),
            flush=True,
        )
    except Exception as exc:
        print(
            json.dumps(
                {
                    "ok": False,
                    "error": str(exc),
                    "model_cached": False,
                    "telemetry_disabled": os.environ.get("CACTUS_TELEMETRY") == "0",
                }
            ),
            flush=True,
        )


def _norm_box(raw_box):
    if not raw_box or len(raw_box) != 4:
        return {"x": 0.0, "y": 0.0, "width": 1.0, "height": 0.05}
    x0, y0, x1, y1 = [float(v) for v in raw_box]
    # Cactus Mirage 4.4.x returns normalized 0..1000 coordinates.
    if max(x0, y0, x1, y1) > 1.5:
        x0, x1 = x0 / 1000.0, x1 / 1000.0
        y0, y1 = y0 / 1000.0, y1 / 1000.0
    x0 = max(0.0, min(1.0, x0))
    y0 = max(0.0, min(1.0, y0))
    bw = max(0.005, min(1.0 - x0, x1 - x0))
    bh = max(0.005, min(1.0 - y0, y1 - y0))
    return {"x": round(x0, 5), "y": round(y0, 5), "width": round(bw, 5), "height": round(bh, 5)}


def _image_dimensions(image_path):
    try:
        from PIL import Image  # type: ignore

        with Image.open(image_path) as img:
            return img.width, img.height
    except Exception:
        return 1000, 1414


def _h_overlap_ratio(a, b):
    ax0, ax1 = float(a[0]), float(a[2])
    bx0, bx1 = float(b[0]), float(b[2])
    inter = max(0.0, min(ax1, bx1) - max(ax0, bx0))
    if inter <= 0.0:
        return 0.0
    min_w = max(1e-6, min(ax1 - ax0, bx1 - bx0))
    return inter / min_w


def _nms_text_items(items, overlap_thresh=0.35):
    """Deduplicate overlapping sliding-window Mirage text detections and sort left-to-right."""
    if not items:
        return []
    ranked = sorted(
        items,
        key=lambda o: (
            float(o.get("score", o.get("confidence", 0.0)) or 0.0)
            + min(0.08, len(str(o.get("string") or o.get("text") or "")) * 0.004)
        ),
        reverse=True,
    )
    kept = []
    for cand in ranked:
        txt = str(cand.get("string") or cand.get("text") or "").strip()
        if not txt:
            continue
        cb = cand.get("bbox") or cand.get("box") or [0, 0, 0, 0]
        if any(_h_overlap_ratio(cb, k.get("bbox") or k.get("box") or [0, 0, 0, 0]) >= overlap_thresh for k in kept):
            continue
        kept.append(cand)
    kept.sort(key=lambda o: float((o.get("bbox") or o.get("box") or [0])[0]))
    return kept


def _stitch_overlap_pair(left_txt, right_txt):
    """
    Merge a short overlapping prefix fragment (e.g. 'Q2.' + '2. Balance...' or
    '(A) Volt' + 'A) Volt (B)...') with its continuing main line without duplicating chars.
    """
    l = left_txt.strip()
    r = right_txt.strip()
    if not l:
        return r
    if not r:
        return l
    if l in r:
        return r
    if r in l:
        return l
    # Exact suffix-prefix character overlap (e.g. '(A) Volt' & 'A) Volt (B) ...' -> '(A) Volt (B) ...')
    max_ov = min(len(l), len(r))
    for k in range(max_ov, 1, -1):
        if l.endswith(r[:k]):
            return l + r[k:]
    # Special case: question prefix 'Q1' / 'Q2.' overlapping '1.' / '2.'
    if len(l) <= 4 and l[0] in ("Q", "q") and l[1:2].isdigit():
        digit = l[1]
        if r.startswith(digit):
            return l.rstrip(".") + r[len(digit):] if r[len(digit):len(digit)+1] in (".", ")", ":") else l + " " + r
    return l + " " + r


def _stitch_same_row_band_items(band_items):
    """Group overlapping high-res band detections on the same row and stitch prefix fragments."""
    if not band_items:
        return []
    ordered = sorted(band_items, key=lambda o: (o["bbox"]["y"] + o["bbox"]["height"] * 0.5, o["bbox"]["x"]))
    rows = []
    for it in ordered:
        cy = it["bbox"]["y"] + it["bbox"]["height"] * 0.5
        placed = False
        for row in rows:
            r_cy = row[0]["bbox"]["y"] + row[0]["bbox"]["height"] * 0.5
            if abs(cy - r_cy) <= 0.012:
                row.append(it)
                placed = True
                break
        if not placed:
            rows.append([it])

    stitched = []
    for row in rows:
        row.sort(key=lambda o: o["bbox"]["x"])
        acc = {
            "text": row[0]["text"],
            "bbox": dict(row[0]["bbox"]),
            "score": row[0]["score"],
        }
        for nxt in row[1:]:
            ab = acc["bbox"]
            nb = nxt["bbox"]
            gap = nb["x"] - (ab["x"] + ab["width"])
            h_ov = _h_overlap_ratio(
                [ab["x"], ab["y"], ab["x"] + ab["width"], ab["y"] + ab["height"]],
                [nb["x"], nb["y"], nb["x"] + nb["width"], nb["y"] + nb["height"]],
            )
            if h_ov >= 0.40:
                # Duplicate / overlapping detection of the same line segment — keep the
                # more complete / higher-scoring one instead of concatenating them!
                if (
                    _line_quality_score(nxt["text"], nxt["score"])
                    > _line_quality_score(acc["text"], acc["score"])
                ):
                    acc["text"] = nxt["text"]
                    acc["score"] = nxt["score"]
                right = max(ab["x"] + ab["width"], nb["x"] + nb["width"])
                bottom = max(ab["y"] + ab["height"], nb["y"] + nb["height"])
                ab["x"] = min(ab["x"], nb["x"])
                ab["y"] = min(ab["y"], nb["y"])
                ab["width"] = right - ab["x"]
                ab["height"] = bottom - ab["y"]
            elif gap <= 0.025:
                acc["text"] = _stitch_overlap_pair(acc["text"], nxt["text"])
                right = max(ab["x"] + ab["width"], nb["x"] + nb["width"])
                bottom = max(ab["y"] + ab["height"], nb["y"] + nb["height"])
                ab["x"] = min(ab["x"], nb["x"])
                ab["y"] = min(ab["y"], nb["y"])
                ab["width"] = right - ab["x"]
                ab["height"] = bottom - ab["y"]
                acc["score"] = max(acc["score"], nxt["score"])
            else:
                stitched.append(acc)
                acc = {
                    "text": nxt["text"],
                    "bbox": dict(nxt["bbox"]),
                    "score": nxt["score"],
                }
        stitched.append(acc)
    stitched.sort(key=lambda o: (round(o["bbox"]["y"], 3), o["bbox"]["x"]))
    return stitched


def _clean_ocr_text_artifacts(text):
    """Light, deterministic whitespace & obvious chemical/question OCR cleanup."""
    import re

    s = " ".join((text or "").split()).strip()
    if not s:
        return s
    # Normalize common chemistry token case/digit confusions (e.g. H2sO4 -> H2SO4, 2H20 -> 2H2O)
    s = re.sub(r"\bH2[sS][oO0]4\b", "H2SO4", s)
    s = re.sub(r"\bNa2[sS][oO0]4\b", "Na2SO4", s)
    s = re.sub(r"\b([0-9]*)H20\b", r"\1H2O", s)
    s = re.sub(r"\bC[oO0]2\b", "CO2", s)
    # Normalize tight punctuation spacing after leading colon/comma
    s = re.sub(r"Formula:([A-Za-z])", r"Formula: \1", s)
    s = re.sub(r"and([A-Z])=", r"and \1=", s)
    return s.strip()


def _split_line_into_word_boxes(line_img):
    """Split a cropped horizontal text line into (x0, x1) word spans via vertical ink projection."""
    from PIL import Image  # type: ignore

    lw, lh = line_img.size
    if lw < 12 or lh < 6:
        return []
    scale = 2 if lh < 28 else 1
    work = line_img.resize((lw * scale, lh * scale), Image.Resampling.LANCZOS) if scale > 1 else line_img
    gray = work.convert("L")
    w, h = gray.size
    px = gray.load()
    col_has_ink = [False] * w
    for x in range(w):
        for y in range(h):
            if px[x, y] < 210:
                col_has_ink[x] = True
                break

    raw_runs = []
    gap_widths = []
    start = None
    gap = 0
    for x in range(w):
        if col_has_ink[x]:
            if start is None:
                if raw_runs and gap > 0:
                    gap_widths.append(gap)
                start = x
            gap = 0
        else:
            if start is not None:
                raw_runs.append((start, x))
                start = None
                gap = 1
            elif raw_runs:
                gap += 1
    if start is not None:
        raw_runs.append((start, w))
    if len(raw_runs) <= 1:
        return []

    if gap_widths:
        sorted_g = sorted(gap_widths)
        median_g = sorted_g[len(sorted_g) // 2]
        min_word_gap = max(3, int(round(max(h * 0.14, median_g * 1.65))))
    else:
        min_word_gap = max(3, int(round(h * 0.16)))

    words = []
    cur_s, cur_e = raw_runs[0]
    for ns, ne in raw_runs[1:]:
        if ns - cur_e >= min_word_gap:
            if cur_e - cur_s >= 2 * scale:
                words.append((cur_s // scale, cur_e // scale))
            cur_s, cur_e = ns, ne
        else:
            cur_e = ne
    if cur_e - cur_s >= 2 * scale:
        words.append((cur_s // scale, cur_e // scale))
    return words


def _prepare_word_crop(line_img, x0, x1, target_min_h=64, pad=18):
    """Crop a single word, upscale small text gently, and pad with crisp white borders."""
    from PIL import Image  # type: ignore

    w, h = line_img.size
    cx0 = max(0, x0 - 4)
    cx1 = min(w, x1 + 4)
    crop = line_img.crop((cx0, 0, cx1, h)).convert("RGB")
    cw, ch = crop.size
    if ch > 0 and ch < target_min_h:
        scale = min(3.0, target_min_h / float(ch))
        crop = crop.resize((max(1, int(round(cw * scale))), max(1, int(round(ch * scale)))), Image.Resampling.LANCZOS)
        cw, ch = crop.size
    canvas = Image.new("RGB", (cw + pad * 2, ch + pad * 2), "white")
    canvas.paste(crop, (pad, pad))
    return canvas


def _ocr_line_word_by_word(mirage, page_img, norm_bbox, lang_hint=None, budget=40):
    """Re-scan a detected line word-by-word with strict horizontal NMS and L-to-R ordering."""
    if budget <= 0 or page_img is None:
        return None
    pw, ph = page_img.size
    pad_y = max(3, int(round(norm_bbox["height"] * ph * 0.25)))
    pad_x = max(4, int(round(norm_bbox["width"] * pw * 0.025)))
    lx0 = max(0, int(round(norm_bbox["x"] * pw)) - pad_x)
    ly0 = max(0, int(round(norm_bbox["y"] * ph)) - pad_y)
    lx1 = min(pw, int(round((norm_bbox["x"] + norm_bbox["width"]) * pw)) + pad_x)
    ly1 = min(ph, int(round((norm_bbox["y"] + norm_bbox["height"]) * ph)) + pad_y)
    if lx1 - lx0 < 12 or ly1 - ly0 < 6:
        return None

    line_img = page_img.crop((lx0, ly0, lx1, ly1))
    spans = _split_line_into_word_boxes(line_img)
    if len(spans) <= 1 or len(spans) > budget:
        return None

    kwargs = {"language": lang_hint} if lang_hint and lang_hint != "auto" else {}
    words = []
    scores = []
    used = 0
    for wx0, wx1 in spans:
        word_img = _prepare_word_crop(line_img, wx0, wx1)
        try:
            wdesc = mirage.describe(word_img, **kwargs)
        except Exception:
            wdesc = {}
        used += 1
        # CRITICAL: deduplicate overlapping sliding-window boxes and sort left-to-right!
        clean_items = _nms_text_items(wdesc.get("text", []) or [], overlap_thresh=0.35)
        if not clean_items:
            continue
        part_words = []
        part_scores = []
        for it in clean_items:
            s = _clean_ocr_text_artifacts(str(it.get("string") or it.get("text") or ""))
            if s:
                part_words.append(s)
                part_scores.append(float(it.get("score", it.get("confidence", 0.7)) or 0.7))
        if part_words:
            words.append(" ".join(part_words))
            scores.append(sum(part_scores) / len(part_scores))

    if not words:
        return None
    return _clean_ocr_text_artifacts(" ".join(words)), round(sum(scores) / len(scores), 4), used


def _find_ink_y_range(page_img):
    """Find the vertical [y_min, y_max] band containing dark text/ink pixels to skip blank margins."""
    gray = page_img.convert("L")
    # Downsample for instant projection scan.
    dw = 200
    dh = max(1, int(round(gray.height * (dw / float(max(1, gray.width))))))
    from PIL import Image  # type: ignore

    small = gray.resize((dw, dh), Image.Resampling.BILINEAR)
    px = small.load()
    y_min = dh
    y_max = 0
    for y in range(dh):
        row_ink = False
        for x in range(dw):
            if px[x, y] < 220:
                row_ink = True
                break
        if row_ink:
            if y < y_min:
                y_min = y
            if y > y_max:
                y_max = y
    if y_max <= y_min:
        return 0, page_img.height
    scale = page_img.height / float(dh)
    return max(0, int((y_min - 4) * scale)), min(page_img.height, int((y_max + 6) * scale))


def _estimate_text_line_height(page_img, y_start, y_end):
    """Estimate median horizontal text-line height in pixels via fast row ink projection."""
    from PIL import Image  # type: ignore

    region = page_img.crop((0, y_start, page_img.width, y_end)).convert("L")
    dw = 240
    dh = max(1, int(round(region.height * (dw / float(max(1, region.width))))))
    small = region.resize((dw, dh), Image.Resampling.BILINEAR)
    px = small.load()
    row_ink = [False] * dh
    for y in range(dh):
        for x in range(dw):
            if px[x, y] < 210:
                row_ink[y] = True
                break
    runs = []
    start = None
    for y in range(dh):
        if row_ink[y]:
            if start is None:
                start = y
        elif start is not None:
            if y - start >= 1:
                runs.append(y - start)
            start = None
    if start is not None:
        runs.append(dh - start)
    if not runs:
        return None
    runs.sort()
    median_small = runs[len(runs) // 2]
    scale = region.height / float(dh)
    return max(8.0, median_small * scale)


def _scan_high_res_bands(mirage, page_img, lang_hint=None):
    """
    Scan ink-occupied horizontal bands sized adaptively to text line height so both
    normal (10-14pt) and tiny (6-8pt) fonts reach Mirage at crisp, readable scale.
    """
    from PIL import Image  # type: ignore

    pw, ph = page_img.size
    y_start, y_end = _find_ink_y_range(page_img)
    content_h = max(1, y_end - y_start)
    est_line_h = _estimate_text_line_height(page_img, y_start, y_end)

    # For genuinely tiny text (< 24px median line height @ full page, e.g. 6-8pt),
    # use tight ~5-line bands with generous white padding and 2x upscale so Mirage
    # sees ~16pt-equivalent glyphs without degrading 10pt-14pt pages.
    tiny_text = est_line_h is not None and est_line_h < 24.0
    if tiny_text:
        band_h = max(120, int(round(est_line_h * 5.2)))
        upscale = min(2.4, 42.0 / est_line_h)
        step = max(80, int(band_h * 0.68))
        # Crop left/right around ink with generous white margin so edge chars stay crisp.
        gray_c = page_img.crop((0, y_start, pw, y_end)).convert("L")
        dw = 240
        dh = max(1, int(round(gray_c.height * (dw / float(max(1, pw))))))
        sm = gray_c.resize((dw, dh), Image.Resampling.BILINEAR)
        px = sm.load()
        xmin, xmax = dw, 0
        for x in range(dw):
            for y in range(dh):
                if px[x, y] < 215:
                    if x < xmin:
                        xmin = x
                    if x > xmax:
                        xmax = x
                    break
        if xmax > xmin:
            sx = pw / float(dw)
            crop_x0 = max(0, int((xmin - 6) * sx))
            crop_x1 = min(pw, int((xmax + 10) * sx))
        else:
            crop_x0, crop_x1 = 0, pw
    else:
        band_h = max(280, min(int(pw * 0.48), int(ph * 0.34)))
        upscale = 1.0
        step = max(160, int(band_h * 0.72))
        crop_x0, crop_x1 = 0, pw

    if content_h <= band_h * 1.15:
        slices = [(y_start, y_end)]
    else:
        slices = []
        y = y_start
        while y < y_end:
            ye = min(y_end, y + band_h)
            slices.append((y, ye))
            if ye >= y_end:
                break
            y += step

    kwargs = {"language": lang_hint} if lang_hint and lang_hint != "auto" else {}
    band_items = []
    cw = max(1, crop_x1 - crop_x0)
    for sy0, sy1 in slices:
        crop = page_img.crop((crop_x0, sy0, crop_x1, sy1))
        ch = max(1, sy1 - sy0)
        if upscale > 1.05:
            crop = crop.resize(
                (max(1, int(round(crop.width * upscale))), max(1, int(round(crop.height * upscale)))),
                Image.Resampling.LANCZOS,
            )
        try:
            bdesc = mirage.describe(crop, **kwargs)
        except Exception:
            continue
        for it in bdesc.get("text", []) or []:
            txt = _clean_ocr_text_artifacts(str(it.get("string") or it.get("text") or ""))
            if not txt:
                continue
            bx0, by0, bx1, by1 = [float(v) for v in (it.get("bbox") or it.get("box") or [0, 0, 1000, 100])]
            # Map crop-relative 0..1000 bbox back to full-page 0..1 normalized coordinates.
            px0 = max(0.0, min(1.0, (crop_x0 + (bx0 / 1000.0) * cw) / float(pw)))
            px1 = max(px0 + 0.005, min(1.0, (crop_x0 + (bx1 / 1000.0) * cw) / float(pw)))
            py0 = max(0.0, min(1.0, (sy0 + (by0 / 1000.0) * ch) / float(ph)))
            py1 = max(py0 + 0.005, min(1.0, (sy0 + (by1 / 1000.0) * ch) / float(ph)))
            band_items.append(
                {
                    "text": txt,
                    "bbox": {
                        "x": round(px0, 5),
                        "y": round(py0, 5),
                        "width": round(px1 - px0, 5),
                        "height": round(py1 - py0, 5),
                    },
                    "score": float(it.get("score", it.get("confidence", 0.8)) or 0.8),
                }
            )
    return band_items


def _line_quality_score(text, conf):
    """Score a line transcription balancing model confidence and completeness."""
    t = text.strip()
    if not t:
        return -1.0
    # Slight penalty for trailing truncated word fragment or obvious junk prefix '@'
    penalty = 0.0
    if t.startswith("@") and len(t) > 2 and t[1].isdigit():
        penalty += 0.12
    # Reward clean spacing & longer complete lines slightly when confidence is comparable
    return conf + min(0.06, len(t) * 0.0018) - penalty


def _word_consensus_merge(line_a, line_b, wbw_line=None):
    """
    Merge two/three OCR readings of the same line token-by-token using majority vote.
    Only activates when token counts match exactly so reading order can never be jumbled.
    """
    cands = [x for x in (line_a, line_b, wbw_line) if x and x.strip()]
    if len(cands) < 2:
        return cands[0] if cands else ""
    tok_lists = [c.split() for c in cands]
    lengths = [len(tl) for tl in tok_lists]
    # Exact token alignment only (prevents jumbling when one scan drops/splits a space).
    if len(set(lengths)) == 1 and lengths[0] >= 2:
        out = []
        for idx in range(lengths[0]):
            votes = {}
            for order_i, tl in enumerate(tok_lists):
                tok = tl[idx]
                votes[tok] = votes.get(tok, 0.0) + (1.05 if order_i == 1 else 1.0)
            best_tok = max(votes.items(), key=lambda kv: kv[1])[0]
            out.append(best_tok)
        return " ".join(out)
    return None


def _dedupe_rows_2d(lines, y_tol=0.018, h_ov_thresh=0.35):
    """
    2D non-maximum suppression for line detections: whenever two boxes share the
    same horizontal band (|cy_a - cy_b| <= y_tol) and overlap horizontally
    (>= h_ov_thresh), keep only the single cleaner, more complete line.
    """
    if not lines:
        return []
    ranked = sorted(
        lines,
        key=lambda o: (
            _line_quality_score(o["text"], o["score"]) + min(0.15, len(o["text"]) * 0.004)
        ),
        reverse=True,
    )
    kept = []
    for cand in ranked:
        cb = cand["bbox"]
        c_cy = cb["y"] + cb["height"] * 0.5
        c_rect = [cb["x"], cb["y"], cb["x"] + cb["width"], cb["y"] + cb["height"]]
        is_dup = False
        for k in kept:
            kb = k["bbox"]
            k_cy = kb["y"] + kb["height"] * 0.5
            k_rect = [kb["x"], kb["y"], kb["x"] + kb["width"], kb["y"] + kb["height"]]
            if abs(c_cy - k_cy) <= y_tol and _h_overlap_ratio(c_rect, k_rect) >= h_ov_thresh:
                is_dup = True
                break
        if not is_dup:
            kept.append(cand)
    kept.sort(key=lambda o: (round(o["bbox"]["y"], 3), o["bbox"]["x"]))
    return kept


def _merge_full_and_band_lines(full_lines, band_lines):
    """Align full-page and stitched high-res band detections row-by-row, preferring higher-res bands."""
    merged = []
    used_band = set()

    for fl in full_lines:
        fb = fl["bbox"]
        f_cy = fb["y"] + fb["height"] * 0.5
        best_j = None
        best_dist = 999.0
        for j, bl in enumerate(band_lines):
            if j in used_band:
                continue
            bb = bl["bbox"]
            b_cy = bb["y"] + bb["height"] * 0.5
            dy = abs(f_cy - b_cy)
            h_ov = _h_overlap_ratio(
                [fb["x"], fb["y"], fb["x"] + fb["width"], fb["y"] + fb["height"]],
                [bb["x"], bb["y"], bb["x"] + bb["width"], bb["y"] + bb["height"]],
            )
            if dy <= 0.020 and h_ov >= 0.40 and dy < best_dist:
                best_dist = dy
                best_j = j

        if best_j is not None:
            used_band.add(best_j)
            bl = band_lines[best_j]
            f_txt = fl["text"].strip()
            b_txt = bl["text"].strip()

            # Prefer the stitched high-res band text for cleaner prefix & math reading,
            # while restoring clean trailing punctuation (e.g. '?', ':', '.') from the full-page pass
            # and preserving '->' arrow when the band collapsed it to '-'.
            chosen_txt = b_txt
            if f_txt and f_txt[-1] in ("?", ":", ".") and b_txt and b_txt[-1] not in ("?", ":", "."):
                if f_txt.rstrip("?:.") .endswith(b_txt[-6:]):
                    chosen_txt = b_txt + f_txt[-1]
            if "->" in f_txt and "->" not in chosen_txt and "-" in chosen_txt:
                chosen_txt = chosen_txt.replace("-", "->", 1) if chosen_txt.count("-") == 1 else chosen_txt
            # Preserve clean uppercase option marker '(C)' if full line had '(c)'
            chosen_txt = chosen_txt.replace("(c)", "(C)")
            chosen_txt = _clean_ocr_text_artifacts(chosen_txt)
            # Prefer the stitched high-res band line whenever it preserves math operators (`=`)
            # that the lower-resolution full-page scan collapsed to `-`.
            band_has_more_eq = b_txt.count("=") > f_txt.count("=")
            if (
                not band_has_more_eq
                and len(f_txt) > len(chosen_txt) + 1
                and not (f_txt.startswith("@") or (len(f_txt) > 2 and f_txt[0] in ("C", "O", "0") and f_txt[1].isdigit() and chosen_txt.startswith("Q")))
                and fl["score"] >= 0.80
            ):
                chosen_txt = f_txt

            merged.append(
                {
                    "text": chosen_txt,
                    "alt_text": f_txt if chosen_txt == b_txt else b_txt,
                    "bbox": bl["bbox"],
                    "score": max(fl["score"], bl["score"]),
                }
            )
        else:
            merged.append({**fl, "alt_text": None})

    for j, bl in enumerate(band_lines):
        if j in used_band:
            continue
        bb = bl["bbox"]
        b_cy = bb["y"] + bb["height"] * 0.5
        dup = False
        for ml in merged:
            mb = ml["bbox"]
            m_cy = mb["y"] + mb["height"] * 0.5
            h_ov = _h_overlap_ratio(
                [mb["x"], mb["y"], mb["x"] + mb["width"], mb["y"] + mb["height"]],
                [bb["x"], bb["y"], bb["x"] + bb["width"], bb["y"] + bb["height"]],
            )
            if abs(m_cy - b_cy) <= 0.015 and h_ov >= 0.45:
                dup = True
                break
        if not dup:
            merged.append({**bl, "alt_text": None})

    merged.sort(key=lambda o: (round(o["bbox"]["y"], 3), o["bbox"]["x"]))
    return merged


def daemon():
    import cactus  # type: ignore

    mirage = cactus.Mirage()
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
            image_path = req.get("image_path", "")
            if not image_path or not os.path.isfile(image_path):
                print(json.dumps({"ok": False, "error": f"Image not found: {image_path}"}), flush=True)
                continue

            word_by_word = bool(req.get("word_by_word", True))
            max_words = int(req.get("max_words", 220))
            lang_hint = req.get("lang_hint") or None

            page_img = None
            try:
                from PIL import Image  # type: ignore

                with Image.open(image_path) as opened:
                    page_img = opened.convert("RGB")
            except Exception:
                page_img = None

            img_w, img_h = (page_img.width, page_img.height) if page_img is not None else _image_dimensions(image_path)
            kwargs = {"language": lang_hint} if lang_hint and lang_hint != "auto" else {}
            desc = mirage.describe(image_path, **kwargs) if hasattr(mirage, "describe") else {}
            meta = {}
            if req.get("extract_layout", True) and hasattr(mirage, "extract"):
                try:
                    meta = (
                        mirage.extract(
                            image_path,
                            form={
                                "column_count": {"choices": ["1", "2", "3"]},
                                "has_equations": {"choices": ["yes", "no"]},
                                "has_watermark": {"choices": ["yes", "no"]},
                                "document_kind": {
                                    "choices": ["exam_paper", "textbook", "notes", "table", "diagram"]
                                },
                            },
                        )
                        or {}
                    )
                except Exception:
                    meta = {}

            w = float(desc.get("width") or img_w or 1000)
            h = float(desc.get("height") or img_h or 1414)

            # Pass 1: full-page text detections (2D row-NMS deduped!)
            full_lines = []
            for item in desc.get("text", []) or []:
                txt = _clean_ocr_text_artifacts(str(item.get("string") or item.get("text") or ""))
                if not txt:
                    continue
                conf = float(item.get("score", item.get("confidence", 0.85)) or 0.85)
                full_lines.append(
                    {
                        "text": txt,
                        "bbox": _norm_box(item.get("bbox") or item.get("box")),
                        "score": conf,
                    }
                )
            full_lines = _dedupe_rows_2d(full_lines)

            # Pass 2: high-resolution overlapping multi-line bands stitched row-by-row
            raw_band_lines = _scan_high_res_bands(mirage, page_img, lang_hint=lang_hint) if (word_by_word and page_img is not None) else []
            band_lines = _dedupe_rows_2d(_stitch_same_row_band_items(raw_band_lines)) if raw_band_lines else []
            merged_lines = _merge_full_and_band_lines(full_lines, band_lines) if band_lines else [{**fl, "alt_text": None} for fl in full_lines]
            merged_lines = _dedupe_rows_2d(merged_lines)

            blocks = []
            words_scanned = 0
            for idx, ml in enumerate(merged_lines):
                txt = ml["text"]
                alt_txt = ml.get("alt_text")
                conf = ml["score"]
                nb = ml["bbox"]

                # Pass 3: targeted word-by-word NMS verification ONLY on genuinely low-confidence lines (< 0.70)
                if word_by_word and page_img is not None and words_scanned < max_words and conf < 0.70 and "=" not in txt:
                    wbw = _ocr_line_word_by_word(
                        mirage,
                        page_img,
                        nb,
                        lang_hint=lang_hint,
                        budget=min(24, max_words - words_scanned),
                    )
                    if wbw is not None:
                        wbw_txt, wbw_conf, used = wbw
                        words_scanned += used
                        voted = _word_consensus_merge(txt, alt_txt, wbw_txt)
                        if voted:
                            txt = voted
                            conf = max(conf, wbw_conf)

                blocks.append(
                    {
                        "id": f"m_txt_{idx}",
                        "block_type": "prose",
                        "bbox": nb,
                        "raw_text": txt,
                        "confidence": round(conf, 4),
                    }
                )
            for idx, obj in enumerate(desc.get("objects", []) or []):
                label = str(obj.get("name") or obj.get("label") or "").lower()
                btype = (
                    "watermark"
                    if "watermark" in label or "stamp" in label
                    else "figure"
                    if any(k in label for k in ("figure", "diagram", "chart", "image", "plot"))
                    else "table"
                    if "table" in label
                    else "equation_display"
                    if any(k in label for k in ("equation", "formula", "math"))
                    else "prose"
                )
                if btype == "prose":
                    continue
                blocks.append(
                    {
                        "id": f"m_obj_{idx}",
                        "block_type": btype,
                        "bbox": _norm_box(obj.get("bbox") or obj.get("box")),
                        "raw_text": str(obj.get("string") or obj.get("text") or label),
                        "confidence": round(float(obj.get("score", obj.get("confidence", 0.8)) or 0.8), 4),
                    }
                )

            print(
                json.dumps(
                    {
                        "ok": True,
                        "width": int(w),
                        "height": int(h),
                        "word_by_word_used": bool(band_lines) or words_scanned > 0,
                        "band_lines_scanned": len(band_lines),
                        "word_crops_scanned": words_scanned,
                        "meta": meta,
                        "blocks": blocks,
                    }
                ),
                flush=True,
            )
        except Exception as exc:
            print(json.dumps({"ok": False, "error": str(exc)}), flush=True)


if __name__ == "__main__":
    if "--daemon" in sys.argv:
        daemon()
    else:
        probe()
