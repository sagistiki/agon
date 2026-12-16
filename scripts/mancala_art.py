"""Mancala's art, look A (carved teak, glass stones), picked by Sagi on 15.12: the board with
its twelve pits and two stores, and a glass stone in six colours. Writes PNGs into
games/mancala/app/assets/, which the game embeds. The places match games/mancala/app/src/
layout.rs (the board is 15 by 5.6 units).

    python scripts/mancala_art.py
"""
import math, random
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

# The board is 15 by 5.6 units; a unit is U pixels in the picture.
U = 136
W, H = int(15 * U), int(5.6 * U)
S = 1

def grain(w, h, base, dark, seed, waves=6.0, stretch=0.004):
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:h, 0:w].astype(float)
    n = np.zeros((h, w))
    for k in range(5):
        f = rng.uniform(0.6, 1.4) * (k + 1)
        n += np.sin(y * stretch * 40 * f + np.sin(x * 0.002 * f + rng.uniform(0, 6)) * waves + rng.uniform(0, 6)) / (k + 1)
    n += rng.normal(0, 0.15, (h, w))
    n = (n - n.min()) / (n.max() - n.min())
    base, dark = np.array(base, float), np.array(dark, float)
    img = base[None, None, :] * (1 - n[..., None] * 0.55) + dark[None, None, :] * (n[..., None] * 0.55)
    return Image.fromarray(img.clip(0, 255).astype(np.uint8), "RGB").convert("RGBA")

def slate(w, h, seed):
    rng = np.random.default_rng(seed)
    n = rng.normal(0, 1, (h // 8, w // 8))
    img = Image.fromarray(((n - n.min()) / (n.max() - n.min()) * 255).astype(np.uint8)).resize((w, h), Image.BICUBIC)
    a = np.asarray(img).astype(float) / 255
    base = np.array([52, 58, 64.0]); light = np.array([78, 86, 92.0])
    out = base * (1 - a[..., None]) + light * a[..., None]
    out += rng.normal(0, 3, (h, w, 1))
    return Image.fromarray(out.clip(0, 255).astype(np.uint8), "RGB").convert("RGBA")

def rounded_mask(w, h, box, r):
    m = Image.new("L", (w, h), 0)
    ImageDraw.Draw(m).rounded_rectangle(box, r, fill=255)
    return m

def hollow(img, box, depth, rim, ellipse=True):
    """A carved hollow: darker toward the upper left edge (shadow), lighter low right."""
    x0, y0, x1, y1 = box
    w, h = x1 - x0, y1 - y0
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    shape = d.ellipse if ellipse else (lambda b, fill: d.rounded_rectangle(b, min(w, h) // 2, fill=fill))
    # the inside: darker
    shape((x0, y0, x1, y1), fill=(0, 0, 0, int(90 * depth)))
    # inner shadow at the top left
    sh = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ds = ImageDraw.Draw(sh)
    sshape = ds.ellipse if ellipse else (lambda b, fill: ds.rounded_rectangle(b, min(w, h) // 2, fill=fill))
    sshape((x0, y0, x1, y1), fill=(0, 0, 0, int(150 * depth)))
    cut = Image.new("L", img.size, 0)
    dc = ImageDraw.Draw(cut)
    off = int(min(w, h) * 0.12)
    (dc.ellipse if ellipse else (lambda b, fill: dc.rounded_rectangle(b, min(w, h) // 2, fill=fill)))((x0 + off, y0 + off, x1 + off // 2, y1 + off // 2), fill=255)
    sh.putalpha(Image.fromarray(np.minimum(np.asarray(sh.split()[3]), 255 - np.asarray(cut))))
    sh = sh.filter(ImageFilter.GaussianBlur(min(w, h) * 0.05))
    # a light rim at the lower right
    rimg = Image.new("RGBA", img.size, (0, 0, 0, 0))
    dr = ImageDraw.Draw(rimg)
    (dr.ellipse if ellipse else (lambda b, outline, width: dr.rounded_rectangle(b, min(w, h) // 2, outline=outline, width=width)))((x0, y0, x1, y1), outline=rim, width=max(2, int(min(w, h) * 0.03)))
    rimg = rimg.filter(ImageFilter.GaussianBlur(2))
    mask = Image.new("L", img.size, 0)
    (ImageDraw.Draw(mask).ellipse if ellipse else (lambda b, fill: ImageDraw.Draw(mask).rounded_rectangle(b, min(w, h) // 2, fill=fill)))((x0, y0, x1, y1), fill=255)
    img.alpha_composite(layer)
    inside = Image.new("RGBA", img.size, (0, 0, 0, 0))
    inside.paste(sh, (0, 0), mask)
    img.alpha_composite(inside)
    img.alpha_composite(rimg)

def stone(img, cx, cy, r, colour, kind, rng):
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    # shadow
    sh = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ImageDraw.Draw(sh).ellipse((cx - r + r * 0.25, cy - r + r * 0.35, cx + r + r * 0.25, cy + r + r * 0.35), fill=(0, 0, 0, 110))
    img.alpha_composite(sh.filter(ImageFilter.GaussianBlur(r * 0.35)))
    if kind == "glass":
        c = np.array(colour)
        for k in range(14, 0, -1):
            t = k / 14
            col = tuple(int(v) for v in (c * (0.55 + 0.45 * (1 - t)) ))
            rr = r * t
            d.ellipse((cx - rr + (1 - t) * r * 0.1, cy - rr + (1 - t) * r * 0.1, cx + rr, cy + rr), fill=col + (235,))
        d.ellipse((cx - r * 0.55, cy - r * 0.6, cx - r * 0.05, cy - r * 0.2), fill=(255, 255, 255, 150))
        d.ellipse((cx + r * 0.15, cy + r * 0.25, cx + r * 0.55, cy + r * 0.6), fill=tuple(min(255, int(v * 1.4)) for v in colour) + (120,))
    elif kind == "pebble":
        c = np.array(colour)
        a, b = r * rng.uniform(0.85, 1.1), r * rng.uniform(0.75, 0.95)
        rot = rng.uniform(0, 180)
        peb = Image.new("RGBA", (int(r * 4), int(r * 4)), (0, 0, 0, 0))
        dp = ImageDraw.Draw(peb)
        for k in range(12, 0, -1):
            t = k / 12
            col = tuple(int(v) for v in (c * (0.7 + 0.35 * (1 - t))))
            dp.ellipse((r * 2 - a * t - (1 - t) * r * 0.2, r * 2 - b * t - (1 - t) * r * 0.2, r * 2 + a * t, r * 2 + b * t), fill=col + (255,))
        peb = peb.rotate(rot, resample=Image.BICUBIC)
        layer.alpha_composite(peb, (int(cx - r * 2), int(cy - r * 2)))
        d = ImageDraw.Draw(layer)
        d.ellipse((cx - r * 0.45, cy - r * 0.5, cx - r * 0.05, cy - r * 0.25), fill=(255, 255, 255, 60))
    else:  # seed (bean)
        c = np.array(colour)
        a, b = r * 1.15, r * 0.72
        rot = rng.uniform(0, 180)
        peb = Image.new("RGBA", (int(r * 4), int(r * 4)), (0, 0, 0, 0))
        dp = ImageDraw.Draw(peb)
        for k in range(12, 0, -1):
            t = k / 12
            col = tuple(int(v) for v in (c * (0.6 + 0.5 * (1 - t))))
            dp.ellipse((r * 2 - a * t, r * 2 - b * t, r * 2 + a * t, r * 2 + b * t), fill=col + (255,))
        dp.line((r * 2 - a * 0.1, r * 2 - b * 0.55, r * 2 + a * 0.1, r * 2 - b * 0.55), fill=(40, 25, 15, 160), width=max(1, int(r * 0.12)))
        dp.ellipse((r * 2 - a * 0.5, r * 2 - b * 0.6, r * 2 - a * 0.1, r * 2 - b * 0.2), fill=(255, 240, 210, 70))
        peb = peb.rotate(rot, resample=Image.BICUBIC)
        layer.alpha_composite(peb, (int(cx - r * 2), int(cy - r * 2)))
    img.alpha_composite(layer)

def stones_in(img, box, count, palette, kind, rng, r):
    x0, y0, x1, y1 = box
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    rx, ry = (x1 - x0) / 2 - r * 1.2, (y1 - y0) / 2 - r * 1.2
    placed = []
    for i in range(count):
        for _ in range(200):
            a = rng.uniform(0, 2 * math.pi); d = math.sqrt(rng.uniform(0, 1))
            x, y = cx + math.cos(a) * rx * d, cy + math.sin(a) * ry * d
            if all((x - px) ** 2 + (y - py) ** 2 > (r * 1.55) ** 2 for px, py in placed) or _ > 150:
                placed.append((x, y)); break
    for (x, y) in sorted(placed, key=lambda p: p[1]):
        stone(img, x, y, r, palette[rng.integers(len(palette))], kind, rng)


from pathlib import Path
OUT = Path(__file__).resolve().parent.parent / "games" / "mancala" / "app" / "assets"
OUT.mkdir(parents=True, exist_ok=True)

def u(v):
    return int(round(v * U))

def board_picture():
    w, h = W, H
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    box = (u(0.4), u(0.4), u(14.6), u(5.2))
    body = grain(w, h, (176, 112, 58), (110, 62, 28), 3)
    rim = (255, 220, 170, 90)
    mask = rounded_mask(w, h, box, u(0.7))
    shadow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle((box[0] + u(0.12), box[1] + u(0.22), box[2] + u(0.12), box[3] + u(0.22)), u(0.7), fill=(0, 0, 0, 120))
    img.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(u(0.18))))
    img.paste(body, (0, 0), mask)
    bev = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(bev).rounded_rectangle(box, u(0.7), outline=(255, 255, 255, 50), width=u(0.04))
    img.alpha_composite(bev.filter(ImageFilter.GaussianBlur(u(0.02))))
    for sb in [(u(0.8), u(1.0), u(2.3), u(4.6)), (u(12.7), u(1.0), u(14.2), u(4.6))]:
        hollow(img, sb, 1.0, rim, ellipse=False)
    pw = (12.2 - 2.8) / 6
    for row in (1.792, 3.808):
        for i in range(6):
            cx = 2.8 + pw * (i + 0.5)
            hollow(img, (u(cx - 0.658), u(row - 0.605), u(cx + 0.658), u(row + 0.605)), 1.0, rim, ellipse=True)
    img.save(OUT / "board.png", optimize=True)

PALETTE = [(60, 120, 210), (50, 160, 120), (220, 150, 40), (200, 60, 70), (150, 90, 200), (40, 170, 190)]

def stones():
    r = 60
    for k, colour in enumerate(PALETTE):
        img = Image.new("RGBA", (2 * r + 8, 2 * r + 8), (0, 0, 0, 0))
        d = ImageDraw.Draw(img)
        cx = cy = r + 4
        c = np.array(colour)
        for s in range(30, 0, -1):
            t = s / 30
            col = tuple(int(v) for v in (c * (0.55 + 0.45 * (1 - t))))
            rr = r * t
            off = (1 - t) * rr * 0.6
            d.ellipse((cx - rr + off, cy - rr + off, cx + rr, cy + rr), fill=col + (240,))
        glow = Image.new("RGBA", img.size, (0, 0, 0, 0))
        dg = ImageDraw.Draw(glow)
        dg.ellipse((cx + r * 0.1, cy + r * 0.2, cx + r * 0.62, cy + r * 0.66), fill=tuple(min(255, int(v * 1.5)) for v in colour) + (110,))
        img.alpha_composite(glow.filter(ImageFilter.GaussianBlur(r * 0.12)))
        hi = Image.new("RGBA", img.size, (0, 0, 0, 0))
        ImageDraw.Draw(hi).ellipse((cx - r * 0.58, cy - r * 0.64, cx - r * 0.06, cy - r * 0.22), fill=(255, 255, 255, 170))
        img.alpha_composite(hi.filter(ImageFilter.GaussianBlur(r * 0.06)))
        img.save(OUT / f"stone-{k}.png", optimize=True)

board_picture()
stones()
print("board and six stones written to", OUT)
