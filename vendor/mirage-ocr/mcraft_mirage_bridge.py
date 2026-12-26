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

            img_w, img_h = _image_dimensions(image_path)
            desc = mirage.describe(image_path) if hasattr(mirage, "describe") else {}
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

            blocks = []
            for idx, item in enumerate(desc.get("text", []) or []):
                txt = str(item.get("string") or item.get("text") or "").strip()
                if not txt:
                    continue
                conf = float(item.get("score", item.get("confidence", 0.85)) or 0.85)
                blocks.append(
                    {
                        "id": f"m_txt_{idx}",
                        "block_type": "prose",
                        "bbox": _norm_box(item.get("bbox") or item.get("box")),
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
