"""Cuts a sheet of cards made on a transparent background into one PNG per card.

Every card is an island of opaque pixels. The islands are found, sorted into the sheet's
grid (6 columns by 3 rows), checked for size and proportion, and written out under the
names below. Small specks are ignored.

    python scripts/cards_cut.py SHEET.png OUT_DIR [--width 1000]
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

GRID = [
    ["Ks", "Kh", "Kd", "Kc", "As", "Ah"],
    ["Qs", "Qh", "Qd", "Qc", "Ad", "Ac"],
    ["Js", "Jh", "Jd", "Jc", "back", "blank"],
]


def islands(alpha: np.ndarray) -> list[tuple[slice, slice]]:
    solid = alpha > 96
    # Close small gaps inside a card (thin see-through details) before labelling.
    solid = ndimage.binary_closing(solid, iterations=2)
    labels, n = ndimage.label(solid)
    boxes = ndimage.find_objects(labels)
    area = ndimage.sum(solid, labels, range(1, n + 1))
    biggest = max(area) if n else 0
    return [b for b, a in zip(boxes, area) if a > biggest * 0.2]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("sheet")
    ap.add_argument("out")
    ap.add_argument("--width", type=int, default=0, help="scale every card to this width (default: as drawn)")
    args = ap.parse_args()
    image = Image.open(args.sheet).convert("RGBA")
    rgba = np.asarray(image)
    found = islands(rgba[..., 3])
    report = {"sheet": args.sheet, "size": image.size, "islands": len(found), "cards": []}
    if len(found) != 18:
        print(json.dumps(report, indent=1))
        print(f"expected 18 cards, found {len(found)}", file=sys.stderr)
        return 2
    # Rows by vertical centre, then columns by horizontal centre.
    centres = [((b[0].start + b[0].stop) / 2, (b[1].start + b[1].stop) / 2, b) for b in found]
    centres.sort(key=lambda c: c[0])
    rows = [sorted(centres[i * 6:(i + 1) * 6], key=lambda c: c[1]) for i in range(3)]
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    # One size for all: the sheet's own (the model draws a little taller than poker cards).
    ws = sorted(b[1].stop - b[1].start for b in found)
    hs = sorted(b[0].stop - b[0].start for b in found)
    width, height = ws[len(ws) // 2], hs[len(hs) // 2]
    if args.width:
        width, height = args.width, round(args.width * height / width)
    report["card"] = [width, height]
    for r, row in enumerate(rows):
        for c, (_, _, box) in enumerate(row):
            name = GRID[r][c]
            card = image.crop((box[1].start, box[0].start, box[1].stop, box[0].stop))
            w, h = card.size
            report["cards"].append({"name": name, "w": w, "h": h, "aspect": round(w / h, 3)})
            card.resize((width, height), Image.LANCZOS).save(out / f"{name}.png")
    print(json.dumps(report, indent=1))
    off = [c for c in report["cards"] if abs(c["w"] - width) > width * 0.02 or abs(c["h"] - height) > height * 0.02]
    if off:
        print(f"size off: {[c['name'] for c in off]}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
