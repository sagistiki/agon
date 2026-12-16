"""The card table's furniture: clay chips of 5, 25, 100 and 500, and the felt table in its
wooden rail, seen from above. Writes PNGs into crates/game-cards/assets/, which the games
embed. The deck itself comes from the vintage sheet: scripts/cards_cut.py,
scripts/cards_numbers.py and scripts/cards_install.py.

    python scripts/cards.py
"""
import math, random
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont

S = 3
SERIF = "/System/Library/Fonts/Supplemental/Baskerville.ttc"
IVORY = (252, 250, 244)
OUT = Path(__file__).resolve().parent.parent / "crates" / "game-cards" / "assets"
OUT.mkdir(parents=True, exist_ok=True)


def font(path, px, index=0):
    return ImageFont.truetype(path, int(px * S), index=index)


def felt(w, h):
    base = (24, 104, 70)
    img = Image.new("RGBA", (w * S, h * S), base + (255,))
    noise = Image.effect_noise((w * S, h * S), 18).convert("L")
    dark = Image.new("RGBA", img.size, tuple(int(c * 0.84) for c in base) + (255,))
    img = Image.composite(img, dark, noise.point(lambda v: 140 + v // 3))
    glow = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ImageDraw.Draw(glow).ellipse((w * S * 0.1, h * S * 0.05, w * S * 0.9, h * S * 0.95), fill=(255, 255, 255, 34))
    img.alpha_composite(glow.filter(ImageFilter.GaussianBlur(90 * S)))
    v = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ImageDraw.Draw(v).rectangle((0, 0, w * S, h * S), outline=(0, 0, 0, 120), width=50 * S)
    img.alpha_composite(v.filter(ImageFilter.GaussianBlur(50 * S)))
    return img


def chip(value):
    colour = {5: (190, 36, 40), 25: (30, 120, 70), 100: (30, 30, 36), 500: (110, 50, 140)}[value]
    size = 64
    img = Image.new("RGBA", (size * S, size * S), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    c, r = size * S / 2, size * S / 2 - S
    d.ellipse((c - r, c - r, c + r, c + r), fill=colour, outline=tuple(int(v * 0.6) for v in colour), width=S)
    for k in range(6):
        a0 = k * 60 - 12
        d.pieslice((c - r, c - r, c + r, c + r), a0, a0 + 24, fill=IVORY)
    d.ellipse((c - r * 0.74, c - r * 0.74, c + r * 0.74, c + r * 0.74), fill=colour)
    d.ellipse((c - r * 0.66, c - r * 0.66, c + r * 0.66, c + r * 0.66), outline=IVORY, width=int(1.2 * S))
    d.text((c, c), str(value), fill=IVORY, font=font(SERIF, 15, 1), anchor="mm")
    return img


for v in (5, 25, 100, 500):
    chip(v).resize((128, 128), Image.LANCZOS).save(OUT / f"chip-{v}.png", optimize=True)

# The table: a felt oval in a wooden rail, seen from above.
TW, TH = 1600, 1000
t = Image.new("RGBA", (TW * 2, TH * 2), (0, 0, 0, 0))
rail = Image.new("RGBA", t.size, (0, 0, 0, 0))
rd = ImageDraw.Draw(rail)
random.seed(3)
for yy in range(t.height):
    k = 1 + 0.08 * math.sin(yy * 0.012 + math.sin(yy * 0.003) * 3) + random.uniform(-0.02, 0.02)
    rd.line([(0, yy), (t.width, yy)], fill=tuple(min(255, int(c * k)) for c in (96, 56, 32)) + (255,))
mask = Image.new("L", t.size, 0)
ImageDraw.Draw(mask).rounded_rectangle((20, 20, t.width - 20, t.height - 20), 460, fill=255)
t.paste(rail, (0, 0), mask)
# A highlight along the rail's top and a shadow inside it.
hl = Image.new("RGBA", t.size, (0, 0, 0, 0))
ImageDraw.Draw(hl).rounded_rectangle((26, 26, t.width - 26, t.height - 26), 456, outline=(255, 230, 190, 70), width=6)
t.alpha_composite(hl.filter(ImageFilter.GaussianBlur(3)))
inset = 110
fe = felt(TW, TH).resize(t.size)
fmask = Image.new("L", t.size, 0)
ImageDraw.Draw(fmask).rounded_rectangle((inset, inset, t.width - inset, t.height - inset), 360, fill=255)
t.paste(fe, (0, 0), fmask)
sh = Image.new("RGBA", t.size, (0, 0, 0, 0))
ImageDraw.Draw(sh).rounded_rectangle((inset, inset, t.width - inset, t.height - inset), 360, outline=(0, 0, 0, 150), width=26)
t.alpha_composite(sh.filter(ImageFilter.GaussianBlur(14)))
# A betting line: a thin gold oval inside the felt.
line = Image.new("RGBA", t.size, (0, 0, 0, 0))
ImageDraw.Draw(line).rounded_rectangle((inset + 210, inset + 190, t.width - inset - 210, t.height - inset - 190), 250, outline=(214, 178, 96, 120), width=4)
t.alpha_composite(line)
t.resize((TW, TH), Image.LANCZOS).save(OUT / "table.png", optimize=True)
print("chips and table written to", OUT)
