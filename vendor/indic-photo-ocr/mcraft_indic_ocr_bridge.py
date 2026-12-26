#!/usr/bin/env python3
"""
MCraft Offline Neural Indic OCR Sidecar Bridge (powered by Bhashini-IITJ/IndicPhotoOCR).
Runs 3-stage pipeline locally (TextBPN++ detection -> ViT script ID -> PARSeq recognition)
with automatic Apple Silicon MPS / CUDA / CPU acceleration and zero external uploads.
"""

import argparse
import json
import os
import sys
from typing import Any, Dict, List, Tuple


def select_device(requested: str) -> str:
    if requested != "auto":
        return requested
    try:
        import torch  # type: ignore

        if hasattr(torch.backends, "mps") and torch.backends.mps.is_available():
            return "mps"
        if torch.cuda.is_available():
            return "cuda"
    except Exception:
        pass
    return "cpu"


def polygon_to_bbox(poly: Any) -> Tuple[int, int, int, int]:
    xs = [float(p[0]) for p in poly]
    ys = [float(p[1]) for p in poly]
    left = int(round(min(xs)))
    top = int(round(min(ys)))
    right = int(round(max(xs)))
    bottom = int(round(max(ys)))
    return left, top, max(1, right - left), max(1, bottom - top)


def cluster_lines_and_sort(words: List[Dict[str, Any]]) -> List[Dict[str, Any]]:
    if not words:
        return []
    heights = sorted(w["height"] for w in words if w["height"] > 0)
    median_h = heights[len(heights) // 2] if heights else 24
    tol = max(8.0, 0.55 * median_h)

    sorted_y = sorted(words, key=lambda w: (w["top"] + w["height"] / 2.0, w["left"]))
    lines: List[List[Dict[str, Any]]] = []
    line_centers: List[float] = []

    for w in sorted_y:
        cy = w["top"] + w["height"] / 2.0
        placed = False
        for idx, lc in enumerate(line_centers):
            if abs(cy - lc) <= tol:
                lines[idx].append(w)
                line_centers[idx] = (line_centers[idx] * (len(lines[idx]) - 1) + cy) / len(lines[idx])
                placed = True
                break
        if not placed:
            lines.append([w])
            line_centers.append(cy)

    out: List[Dict[str, Any]] = []
    for line_idx, line_words in enumerate(lines, start=1):
        line_words.sort(key=lambda w: w["left"])
        for w in line_words:
            w["line_num"] = line_idx
            out.append(w)
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description="MCraft IndicPhotoOCR Bridge")
    parser.add_argument("--images", nargs="+", required=True, help="List of PNG/JPG page paths")
    parser.add_argument("--lang", default="auto", help="Language hint or 'auto'")
    parser.add_argument("--batch-size", type=int, default=32)
    parser.add_argument("--device", default="auto")
    args = parser.parse_args()

    device = select_device(args.device)

    try:
        from PIL import Image  # type: ignore
        from IndicPhotoOCR.ocr import OCR  # type: ignore
    except Exception as exc:
        sys.stderr.write(f"IndicPhotoOCR import failed: {exc}\n")
        return 2

    identifier_lang = "auto" if args.lang == "auto" else args.lang
    try:
        ocr_system = OCR(device=device, identifier_lang=identifier_lang, verbose=False)
    except TypeError:
        ocr_system = OCR(device=device)

    pages_out: List[Dict[str, Any]] = []
    for page_idx, img_path in enumerate(args.images):
        if not os.path.exists(img_path):
            continue
        with Image.open(img_path) as im:
            rgb = im.convert("RGB")
            img_w, img_h = rgb.size

        detections = ocr_system.detect(img_path)
        raw_words: List[Dict[str, Any]] = []

        for poly in detections or []:
            left, top, width, height = polygon_to_bbox(poly)
            crop = rgb.crop((max(0, left), max(0, top), min(img_w, left + width), min(img_h, top + height)))
            if args.lang == "auto":
                detected_lang = ocr_system.identify(crop)
            else:
                # Allow bilingual code-switching with English while keeping primary script
                cand = ocr_system.identify(crop)
                detected_lang = cand if cand in (args.lang, "english") else args.lang

            try:
                res = ocr_system.recognise(crop, detected_lang, return_confidence=True)
                if isinstance(res, (tuple, list)) and len(res) >= 2:
                    text, conf = str(res[0]), float(res[1])
                else:
                    text, conf = str(res), 0.85
            except TypeError:
                text = str(ocr_system.recognise(crop, detected_lang))
                conf = 0.85

            text = text.strip()
            if not text:
                continue
            raw_words.append(
                {
                    "text": text,
                    "confidence": max(0.0, min(1.0, conf)),
                    "script": str(detected_lang),
                    "line_num": 1,
                    "left": left,
                    "top": top,
                    "width": width,
                    "height": height,
                }
            )

        pages_out.append(
            {
                "page_index": page_idx,
                "image_width": img_w,
                "image_height": img_h,
                "words": cluster_lines_and_sort(raw_words),
            }
        )

    sys.stdout.write(json.dumps({"engine": "indicphotoocr", "device": device, "pages": pages_out}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
