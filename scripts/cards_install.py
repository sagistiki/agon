"""Copies the finished vintage deck (art/cards/deck, from scripts/cards_numbers.py) into
crates/game-cards/assets at the size the games embed: 52 faces and the back, in 256
colours (dithered), which at this size look the same and take a seventh of the room.

    python scripts/cards_install.py [--width 360]
"""
from __future__ import annotations

import argparse
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
DECK = ROOT / "art" / "cards" / "deck"
OUT = ROOT / "crates" / "game-cards" / "assets"


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--width", type=int, default=360)
    args = ap.parse_args()
    names = [f"{r}{s}" for s in "shdc" for r in "23456789TJQKA"] + ["back"]
    for name in names:
        card = Image.open(DECK / f"{name}.png").convert("RGBA")
        height = round(args.width * card.height / card.width)
        small = card.resize((args.width, height), Image.LANCZOS)
        small = small.quantize(256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.FLOYDSTEINBERG)
        small.save(OUT / f"{name}.png", optimize=True)
    card = Image.open(OUT / "As.png")
    print(f"{len(names)} cards of {card.width} x {card.height} written to {OUT}")
    tags()


def tags() -> None:
    """A large rank and suit on a paper plate, one per card, for pictures a model reads
    (where the corner letters would be a few pixels tall)."""
    import numpy as np
    from PIL import ImageDraw, ImageFont

    font = ImageFont.truetype(str(ROOT / "art" / "fonts" / "PlayfairDisplay.ttf"), 120)
    font.set_variation_by_name("Bold")
    for s in "shdc":
        # The suit from the card itself: the deck's own pip, cut from the two of the suit.
        two = Image.open(DECK / f"2{s}.png").convert("RGBA")
        w, h = two.size
        pip = two.crop((int(w * 0.38), int(h * 0.12), int(w * 0.62), int(h * 0.27)))
        a = np.asarray(pip).astype(int)
        paper = np.median(a[:4, :4, :3].reshape(-1, 3), axis=0)
        cover = np.clip((np.linalg.norm(a[..., :3] - paper, axis=-1) - 25) / 60, 0, 1)
        ink = np.median(a[..., :3][cover > 0.9].reshape(-1, 3), axis=0).astype(int)
        sprite = np.zeros_like(a)
        sprite[..., :3] = ink
        sprite[..., 3] = (cover * 255).astype(int)
        suit = Image.fromarray(sprite.astype(np.uint8), "RGBA")
        bbox = suit.getbbox()
        suit = suit.crop(bbox)
        mark = np.asarray(suit).copy()
        mark[..., :3] = 255
        side = max(suit.width, suit.height)
        square = Image.new("RGBA", (side, side), (255, 255, 255, 0))
        square.alpha_composite(Image.fromarray(mark, "RGBA"), ((side - suit.width) // 2, (side - suit.height) // 2))
        square.resize((96, 96), Image.LANCZOS).save(OUT / f"mark-{s}.png", optimize=True)
        for r in "23456789TJQKA":
            text = "10" if r == "T" else r
            plate = Image.new("RGBA", (150, 240), (0, 0, 0, 0))
            d = ImageDraw.Draw(plate)
            d.rounded_rectangle((0, 0, 149, 239), 22, fill=(250, 244, 228, 255), outline=(120, 96, 50, 255), width=4)
            size = 104 if len(text) == 1 else 84
            f = font.font_variant(size=size)
            f.set_variation_by_name("Bold")
            d.text((75, 108), text, font=f, fill=(*ink.tolist(), 255), anchor="ms")
            sw = 84
            sh = round(sw * suit.height / suit.width)
            if sh > 96:
                sh, sw = 96, round(96 * suit.width / suit.height)
            plate.alpha_composite(suit.resize((sw, sh), Image.LANCZOS), (75 - sw // 2, 128))
            plate.quantize(256, method=Image.Quantize.FASTOCTREE).save(OUT / f"tag-{r}{s}.png", optimize=True)
    print("52 tags written")


if __name__ == "__main__":
    main()
