"""Finishes the vintage deck from the cards cut out of the sheet (scripts/cards_cut.py):
the corner letters of every face, and the number cards 2 to 10, so all 52 match.

- A number card is its suit's ace with the big centre symbol cleared away (paper from the
  blank face laid over it), so it keeps the ace's gilded frame and small corner suits.
- Its pips are the sheet's own suit symbol, lifted from the king's panel, set in the
  classic layouts.
- The corner letters are Playfair Display Bold (SIL Open Font License), in the suit's own
  ink, set in the patch of paper the sheet left above each small corner suit.

    python scripts/cards_numbers.py CUT_DIR OUT_DIR
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage

ROOT = Path(__file__).resolve().parents[1]
FONT = ROOT / "art" / "fonts" / "PlayfairDisplay.ttf"
SUITS = "shdc"
RED = {"h", "d"}

# Where the pips stand, as parts of the pip field (0..1 across, 0..1 down).
PIPS = {
    2: [(0.5, 0.0), (0.5, 1.0)],
    3: [(0.5, 0.0), (0.5, 0.5), (0.5, 1.0)],
    4: [(0, 0), (1, 0), (0, 1), (1, 1)],
    5: [(0, 0), (1, 0), (0.5, 0.5), (0, 1), (1, 1)],
    6: [(0, 0), (1, 0), (0, 0.5), (1, 0.5), (0, 1), (1, 1)],
    7: [(0, 0), (1, 0), (0.5, 0.25), (0, 0.5), (1, 0.5), (0, 1), (1, 1)],
    8: [(0, 0), (1, 0), (0.5, 0.25), (0, 0.5), (1, 0.5), (0.5, 0.75), (0, 1), (1, 1)],
    9: [(0, 0), (1, 0), (0, 1 / 3), (1, 1 / 3), (0.5, 0.5), (0, 2 / 3), (1, 2 / 3), (0, 1), (1, 1)],
    10: [(0, 0), (1, 0), (0.5, 1 / 6), (0, 1 / 3), (1, 1 / 3), (0, 2 / 3), (1, 2 / 3), (0.5, 5 / 6), (0, 1), (1, 1)],
}
COURT = {11: "J", 12: "Q", 13: "K", 14: "A"}


def rgb_of(card: Image.Image) -> np.ndarray:
    return np.asarray(card.convert("RGB")).astype(int)


def ink_mask(rgb: np.ndarray, red: bool) -> np.ndarray:
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    if red:
        return (r - g > 70) & (r - b > 60) & (g < 120)
    return (r < 85) & (g < 85) & (b < 85)


def paper_of(card: Image.Image) -> np.ndarray:
    rgb = rgb_of(card)
    h, w = rgb.shape[:2]
    return np.median(rgb[int(h * 0.4):int(h * 0.6), int(w * 0.3):int(w * 0.7)].reshape(-1, 3), axis=0)


def find(card: Image.Image, red: bool, area: tuple[float, float, float, float], solid: float = 0.35, score: bool = False):
    """The largest solid island of the suit's ink inside `area` (fractions x0, y0, x1, y1):
    its box in pixels and its own mask (and, with `score`, how evenly inked it is)."""
    rgb = rgb_of(card)
    h, w = rgb.shape[:2]
    x0, y0, x1, y1 = int(area[0] * w), int(area[1] * h), int(area[2] * w), int(area[3] * h)
    mask = ink_mask(rgb[y0:y1, x0:x1], red)
    labels, n = ndimage.label(ndimage.binary_closing(mask, iterations=1))
    best, best_area = None, 0
    for k, (ys, xs) in enumerate(ndimage.find_objects(labels), start=1):
        part = labels[ys, xs] == k
        filled = ndimage.binary_fill_holes(part)
        a = int(filled.sum())
        if a / part.size < solid or a < 40:
            continue
        if a > best_area:
            best, best_area = (k, ys, xs), a
    if best is None:
        raise LookupError(f"no suit found in {area}")
    k, ys, xs = best
    box = (x0 + xs.start, y0 + ys.start, x0 + xs.stop, y0 + ys.stop)
    own = np.zeros((h, w), bool)
    own[y0:y1, x0:x1] = labels == k
    if score:
        filled = ndimage.binary_fill_holes(own[box[1]:box[3], box[0]:box[2]])
        even = mask[box[1] - y0:box[3] - y0, box[0] - x0:box[2] - x0][filled].mean()
        return box, own, float(even) * best_area
    return box, own


def lift(card: Image.Image, red: bool, box, own: np.ndarray, paper: np.ndarray) -> Image.Image:
    """A suit symbol lifted onto transparency: its own ink, a soft edge, nothing beside it."""
    rgb = rgb_of(card)
    pad = max(3, (box[2] - box[0]) // 16)
    x0, y0, x1, y1 = box[0] - pad, box[1] - pad, box[2] + pad, box[3] + pad
    crop = rgb[y0:y1, x0:x1].astype(float)
    near = ndimage.binary_dilation(own[y0:y1, x0:x1], iterations=pad)
    ink = np.median(crop[own[y0:y1, x0:x1]].reshape(-1, 3), axis=0)
    span = max(np.linalg.norm(ink - paper), 1.0)
    cover = np.clip(np.linalg.norm(crop - paper, axis=-1) / span, 0, 1)
    cover = np.clip((cover - 0.25) / 0.5, 0, 1)
    cover = cover * cover * (3 - 2 * cover) * near
    colour = np.where(cover[..., None] > 0.95, crop, ink)
    sprite = np.zeros((*cover.shape, 4), np.uint8)
    sprite[..., :3] = np.clip(colour, 0, 255).astype(np.uint8)
    sprite[..., 3] = (cover * 255).astype(np.uint8)
    return Image.fromarray(sprite, "RGBA")


def cleared(ace: Image.Image, blank: Image.Image) -> Image.Image:
    """The ace with its centre symbol gone, and its faint ghost too: the whole inside of the
    card, a rounded panel clear of the frame and the corners, is the blank's plain paper,
    matched in tone and feathered into the ace's."""
    a, b = rgb_of(ace).astype(float), rgb_of(blank).astype(float)
    h, w = a.shape[:2]
    # A rounded panel: x 0.088..0.912, y 0.1..0.9, corners rounded by 0.17 of the width.
    x0, x1, y0, y1, r = w * 0.088, w * 0.912, h * 0.1, h * 0.9, w * 0.17
    yy, xx = np.mgrid[0:h, 0:w].astype(float)
    dx = np.maximum(np.maximum(x0 + r - xx, xx - (x1 - r)), 0)
    dy = np.maximum(np.maximum(y0 + r - yy, yy - (y1 - r)), 0)
    outside = np.hypot(dx, dy) - r
    inner = np.minimum.reduce([xx - x0, x1 - xx, yy - y0, y1 - yy])
    edge = np.where((dx > 0) & (dy > 0), -outside, inner)
    feather = w * 0.018
    alpha = np.clip(edge / feather, 0, 1)
    alpha = alpha * alpha * (3 - 2 * alpha)
    # The two corner indices stay as the ace has them.
    keep = np.zeros((h, w), bool)
    keep[: int(h * 0.3), : int(w * 0.14)] = True
    keep[int(h * 0.7):, int(w * 0.86):] = True
    keep = ndimage.gaussian_filter(keep.astype(float), sigma=w * 0.006)
    alpha = alpha * (1 - np.clip(keep * 2, 0, 1))
    ring = (edge > -feather) & (edge < 0)
    shift = np.median(a[ring], axis=0) - np.median(b[ring], axis=0)
    out = a * (1 - alpha[..., None]) + (b + shift) * alpha[..., None]
    rgba = np.asarray(ace.convert("RGBA")).copy()
    rgba[..., :3] = np.clip(out, 0, 255).astype(np.uint8)
    return Image.fromarray(rgba, "RGBA")


def letters(card: Image.Image, text: str, top, bottom, colour) -> Image.Image:
    """The rank above the top-left corner suit, and below the bottom-right one, turned."""
    sw = top[2] - top[0]
    cap = sw * (1.04 if len(text) == 1 else 0.88)
    font = ImageFont.truetype(str(FONT), max(8, round(cap / 0.708)))
    font.set_variation_by_name("Bold")
    gap = (top[3] - top[1]) * 0.4
    out = card.copy()
    layer = Image.new("RGBA", card.size, (0, 0, 0, 0))
    ImageDraw.Draw(layer).text(((top[0] + top[2]) / 2, top[1] - gap), text, font=font, fill=(*colour, 255), anchor="ms")
    out.alpha_composite(layer)
    # The bottom-right one: drawn upright at the mirrored place, then turned in place.
    w, h = card.size
    mirrored = (w - bottom[2], h - bottom[3], w - bottom[0], h - bottom[1])
    layer = Image.new("RGBA", card.size, (0, 0, 0, 0))
    ImageDraw.Draw(layer).text(((mirrored[0] + mirrored[2]) / 2, mirrored[1] - gap), text, font=font, fill=(*colour, 255), anchor="ms")
    out.alpha_composite(layer.rotate(180))
    return out


def number(template: Image.Image, pip: Image.Image, rank: int) -> Image.Image:
    w, h = template.size
    card = template.copy()
    left, right = w * 0.34, w * 0.66
    top, bottom = h * 0.19, h * 0.81
    if rank in (2, 3):
        left = right = w * 0.5
    size = w * (0.165 if rank <= 3 else 0.15 if rank <= 8 else 0.138)
    p = pip.resize((round(size), round(size * pip.height / pip.width)), Image.LANCZOS)
    for fx, fy in PIPS[rank]:
        x = left + (right - left) * fx
        y = top + (bottom - top) * fy
        sprite = p.rotate(180) if fy > 0.5 else p
        card.alpha_composite(sprite, (round(x - sprite.width / 2), round(y - sprite.height / 2)))
    return card


def main() -> int:
    cut, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    blank = Image.open(cut / "blank.png").convert("RGBA")
    paper = paper_of(blank)
    corner_top = (0.0, 0.08, 0.15, 0.34)
    corner_bottom = (0.85, 0.66, 1.0, 0.92)
    for s in SUITS:
        red = s in RED
        # The pip: the most evenly inked of the three courts' panel symbols.
        options = []
        for court in "KQJ":
            face = Image.open(cut / f"{court}{s}.png").convert("RGBA")
            try:
                options.append((*find(face, red, (0.03, 0.03, 0.45, 0.32), solid=0.45, score=True), face, court))
            except LookupError:
                pass
        box, own, _, face, court = max(options, key=lambda o: o[2])
        pip = lift(face, red, box, own, paper)
        ink = tuple(int(v) for v in np.median(rgb_of(face)[own], axis=0))
        print(f"{s}: pip from {court}, {box[2] - box[0]}x{box[3] - box[1]} px")
        ace = Image.open(cut / f"A{s}.png").convert("RGBA")
        template = cleared(ace, blank)
        for rank in range(2, 15):
            text = COURT.get(rank, str(rank))
            name = f"{'T' if rank == 10 else text}{s}"
            card = number(template, pip, rank) if rank <= 10 else Image.open(cut / f"{text}{s}.png").convert("RGBA")
            top, _ = find(card, red, corner_top)
            bottom, _ = find(card, red, corner_bottom)
            letters(card, text, top, bottom, ink).save(out / f"{name}.png")
    blank.save(out / "blank.png")
    Image.open(cut / "back.png").save(out / "back.png")
    print(f"52 faces and the back in {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
