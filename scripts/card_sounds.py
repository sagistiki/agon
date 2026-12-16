"""The card table's sounds, made with Tymbal: a card sliding over felt, a card set down, a
shuffle, chips clicking onto a pile, and a pot pulled in. Every sound is synthesized; nothing
is sampled. Felt is soft, so the cards are mostly air and a little snap; the chips are clay,
short and bright, in a small room.

    python scripts/card_sounds.py
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from tymbal import fx, measure as M
from tymbal.core import SR
from tymbal.synths import modal_voice

sys.path.insert(0, str(Path(__file__).resolve().parent))
from chess_sounds import OUT, buffer, put, trim, write_wav  # noqa: E402

# A clay chip: a short bright knock with a quick ring.
CLAY = dict(modes=[(1.0, 1.0, 0.03), (2.4, 0.55, 0.02), (3.9, 0.3, 0.012), (6.2, 0.12, 0.008)],
            thump=0.2, thump_fc=3000.0, hard=0.7, decay_track=0.3, attack=0.0008, fade=0.006, gain=0.55)
# A card's edge on felt: very short, papery.
PAPER = dict(modes=[(1.0, 1.0, 0.012), (2.7, 0.5, 0.008)],
             thump=0.5, thump_fc=1800.0, hard=0.25, decay_track=0.2, attack=0.001, fade=0.004, gain=0.4)


def air(seconds: float, low: float, high: float, seed: int) -> np.ndarray:
    """Band-limited noise: the hiss of card on felt."""
    rng = np.random.default_rng(seed)
    n = int(seconds * SR)
    x = rng.standard_normal(n)
    x = fx.lowpass(np.stack([x, x], axis=1), fc=high, order=2)
    x = x - fx.lowpass(x, fc=low, order=1)
    return x


def envelope(n: int, attack: float, release: float) -> np.ndarray:
    t = np.arange(n) / SR
    a = np.clip(t / max(attack, 1e-4), 0, 1)
    r = np.exp(-np.maximum(t - attack, 0) / release)
    return (a * r)[:, None]


def in_room(x: np.ndarray, mix: float = 0.22) -> np.ndarray:
    return fx.fdn_reverb(x, rt60=0.45, size_ms=9.0, damping=0.5, predelay=0.003, mix=mix, mod=2.0,
                         lowcut=200.0, highcut=7000.0)


def slide(seed: int) -> np.ndarray:
    """A card sliding over the felt and coming to rest: a hiss that rises and fades, a tick at the end."""
    b = buffer(0.3)
    hiss = air(0.16, 900.0, 6500.0, seed)
    hiss *= envelope(len(hiss), 0.03, 0.05)
    put(b, hiss, 0.0, 0.5)
    put(b, modal_voice(2400.0, 0.02, PAPER, 0.5, seed), 0.13, 0.35)
    return in_room(b, 0.18)


def place(seed: int) -> np.ndarray:
    """A card set down flat: a soft pat of air and a small snap."""
    b = buffer(0.25)
    pat = air(0.05, 300.0, 3500.0, seed)
    pat *= envelope(len(pat), 0.002, 0.012)
    put(b, pat, 0.0, 0.8)
    put(b, modal_voice(1900.0, 0.02, PAPER, 0.7, seed + 1), 0.002, 0.5)
    return in_room(b, 0.2)


def shuffle(seed: int) -> np.ndarray:
    """A riffle: two halves let go card by card, quicker toward the end, then squared up."""
    rng = np.random.default_rng(seed)
    b = buffer(0.9)
    at, gap = 0.0, 0.022
    for k in range(42):
        pan = -0.25 if k % 2 == 0 else 0.25
        put(b, modal_voice(2600.0 * rng.uniform(0.85, 1.15), 0.012, PAPER, 0.4 + 0.3 * rng.random(), seed + k), at, 0.35, pan)
        at += gap * rng.uniform(0.8, 1.2)
        gap *= 0.985
    # Squared up: a soft knock of the whole deck.
    knock = air(0.05, 150.0, 1200.0, seed + 99) * envelope(int(0.05 * SR), 0.002, 0.015)
    put(b, knock, at + 0.06, 0.9)
    return in_room(b, 0.2)


def chips(seed: int, count: int) -> np.ndarray:
    """Chips set on a pile: a few clicks close together, each a little different."""
    rng = np.random.default_rng(seed)
    b = buffer(0.45)
    at = 0.0
    for k in range(count):
        pitch = 3100.0 * rng.uniform(0.9, 1.12)
        put(b, modal_voice(pitch, 0.04, CLAY, 0.6 + 0.35 * rng.random(), seed + k), at, 0.6, rng.uniform(-0.2, 0.2))
        at += rng.uniform(0.025, 0.05)
    return in_room(b, 0.24)


def pull(seed: int) -> np.ndarray:
    """A pot pulled in: chips sliding together over felt, many small clicks over a hiss."""
    rng = np.random.default_rng(seed)
    b = buffer(0.7)
    hiss = air(0.4, 500.0, 4000.0, seed) * envelope(int(0.4 * SR), 0.05, 0.12)
    put(b, hiss, 0.0, 0.35)
    for k in range(16):
        at = 0.02 + rng.random() * 0.35
        put(b, modal_voice(3000.0 * rng.uniform(0.85, 1.2), 0.03, CLAY, 0.3 + 0.4 * rng.random(), seed + k), at, 0.4, rng.uniform(-0.3, 0.3))
    return in_room(b, 0.26)


def main() -> int:
    sounds = {
        "card_slide_1": slide(3), "card_slide_2": slide(8),
        "card_place_1": place(4), "card_place_2": place(9),
        "shuffle": shuffle(5),
        "chips_1": chips(6, 2), "chips_2": chips(7, 3), "chips_3": chips(11, 4),
        "pot": pull(12),
    }
    print(f"{'sound':<14} {'len s':>6} {'centroid Hz':>12}")
    for name, x in sounds.items():
        x = trim(x)
        x = x - x.mean(axis=0)
        x *= 10 ** (-12.0 / 20.0) / max(np.abs(x).max(), 1e-9)
        write_wav(OUT / f"{name}.wav", x)
        print(f"{name:<14} {len(x) / SR:>6.2f} {M.centroid(x):>12.0f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
