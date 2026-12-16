"""Dots and Boxes' and Hex's sounds, made with Tymbal. Every sound is synthesized; nothing is
sampled.

- Dots and Boxes (the wooden pegboard): a painted stick laid between two pegs, a light knock
  of wood on wood (two takes); a wooden tile dropped into a box, a deeper clack.
- Hex (the ceramic tiles): a tile taking its glaze, a small ceramic tink, and the same a
  fourth lower for the model's; the winning chain, a soft chord rung tile by tile.
- Go (the kaya board): a slate stone set down, the bright click of stone on thick wood with
  the board's short hollow knock under it (two takes); stones taken off, a few stones clicked
  softly into the bowl's lid.

    python scripts/board_sounds.py        # all of them
    python scripts/board_sounds.py go     # Go's only
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from tymbal import fx
from tymbal.core import SR

sys.path.insert(0, str(Path(__file__).resolve().parent))
from chess_sounds import OUT, buffer, put, trim, write_wav  # noqa: E402


def level(x: np.ndarray, peak_db: float) -> np.ndarray:
    return x * (10 ** (peak_db / 20.0) / max(np.abs(x).max(), 1e-9))


def modes(freqs: list[float], decays: list[float], gains: list[float], seconds: float, seed: int) -> np.ndarray:
    """A struck body: decaying partials, each with a slightly random phase, in stereo."""
    rng = np.random.default_rng(seed)
    t = np.arange(int(seconds * SR)) / SR
    x = np.zeros_like(t)
    for f, d, g in zip(freqs, decays, gains):
        x += g * np.sin(2 * np.pi * f * t + rng.uniform(0, 2 * np.pi)) * np.exp(-t / d)
    # The first instant softened, so the strike does not click.
    x *= np.clip(t / 0.0008, 0, 1)
    return np.stack([x, x], axis=1)


def burst(seconds: float, low: float, high: float, seed: int) -> np.ndarray:
    """The contact: a short band of noise."""
    rng = np.random.default_rng(seed)
    n = int(seconds * SR)
    x = rng.standard_normal(n) * np.exp(-np.arange(n) / (n * 0.25))
    x = fx.lowpass(np.stack([x, x], axis=1), fc=high, order=2)
    return x - fx.lowpass(x, fc=low, order=1)


def table(x: np.ndarray) -> np.ndarray:
    """A wooden board on a table in a small room."""
    return fx.fdn_reverb(x, rt60=0.22, size_ms=7.0, damping=0.65, predelay=0.002, mix=0.1, mod=1.0,
                         lowcut=180.0, highcut=7000.0)


def stick(take: int) -> np.ndarray:
    """A painted stick set down between two pegs: a light, dry knock."""
    b = buffer(0.14)
    k = 1.0 + 0.04 * (take - 1)
    put(b, modes([820 * k, 1530 * k, 2610 * k], [0.022, 0.014, 0.008], [1.0, 0.55, 0.3], 0.12, take), 0.0, 0.8)
    put(b, burst(0.01, 1600.0, 7000.0, take + 20), 0.0, 0.45)
    return level(table(b), -20.0)


def tile() -> np.ndarray:
    """A wooden tile dropped into its box: deeper and fuller than a stick."""
    b = buffer(0.2)
    put(b, modes([380, 910, 1640], [0.05, 0.03, 0.016], [1.0, 0.5, 0.25], 0.18, 3), 0.0, 0.9)
    put(b, burst(0.014, 700.0, 4800.0, 31), 0.0, 0.4)
    return level(table(b), -19.0)


def ceramic(x: np.ndarray) -> np.ndarray:
    return fx.fdn_reverb(x, rt60=0.5, size_ms=9.0, damping=0.4, predelay=0.003, mix=0.16, mod=1.5,
                         lowcut=400.0, highcut=11000.0)


def glaze(base: float, seed: int) -> np.ndarray:
    """A ceramic tile taking its glaze: a small bright tink, inharmonic like a tile."""
    b = buffer(0.42)
    put(b, modes([base, base * 2.76, base * 5.4], [0.16, 0.07, 0.03], [1.0, 0.35, 0.15], 0.4, seed), 0.0, 0.8)
    put(b, burst(0.004, 3000.0, 11000.0, seed + 5), 0.0, 0.2)
    return level(ceramic(b), -21.0)


def chain() -> np.ndarray:
    """The winning chain: a soft major chord rung tile by tile."""
    b = buffer(1.4)
    for i, f in enumerate([1046.5, 1318.5, 1568.0, 2093.0]):
        put(b, modes([f, f * 2.76], [0.55, 0.2], [1.0, 0.25], 1.0, 40 + i), 0.07 * i, 0.55)
    return level(ceramic(b), -20.0)


def kaya(x: np.ndarray) -> np.ndarray:
    """A thick kaya board on a table in a quiet room: short and warm."""
    return fx.fdn_reverb(x, rt60=0.26, size_ms=8.0, damping=0.6, predelay=0.002, mix=0.11, mod=1.0,
                         lowcut=160.0, highcut=7500.0)


def go_stone(take: int) -> np.ndarray:
    """A slate stone set on a kaya board: the stone's bright click, the board's knock under it."""
    b = buffer(0.2)
    k = 1.0 + 0.035 * (take - 1)
    put(b, modes([2600 * k, 4150 * k], [0.008, 0.005], [1.0, 0.35], 0.05, 60 + take), 0.0, 0.42)
    put(b, modes([540 * k, 1210 * k, 2080 * k], [0.042, 0.024, 0.012], [1.0, 0.45, 0.2], 0.16, 70 + take), 0.0006, 0.9)
    put(b, burst(0.005, 1500.0, 6000.0, 80 + take), 0.0, 0.4)
    return level(kaya(b), -20.0)


def go_take() -> np.ndarray:
    """Stones taken off: a few stones clicked together into the bowl's lid, softly."""
    b = buffer(0.45)
    for i, (at, f, g) in enumerate([(0.0, 2900, 0.9), (0.055, 3200, 0.7), (0.1, 2750, 0.55), (0.17, 3050, 0.4)]):
        put(b, modes([f, f * 1.58], [0.011, 0.007], [1.0, 0.3], 0.06, 90 + i), at, g * 0.6)
        put(b, burst(0.004, 1800.0, 6000.0, 100 + i), at, 0.3 * g)
    # The lid under them: a hollow wooden knock.
    put(b, modes([300, 720], [0.06, 0.03], [1.0, 0.35], 0.12, 110), 0.0, 0.6)
    return level(kaya(b), -22.0)


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    go = {
        "stone_1": go_stone(1),
        "stone_2": go_stone(2),
        "stones_taken": go_take(),
    }
    if sys.argv[1:] == ["go"]:
        for name, x in go.items():
            x = trim(x)
            write_wav(OUT / f"{name}.wav", x)
            peak = 20 * np.log10(np.abs(x).max())
            print(f"{name:<12} {len(x) / SR:5.3f} s  peak {peak:6.1f} dB")
        return 0
    sounds = {
        "stick_1": stick(1),
        "stick_2": stick(2),
        "tile": tile(),
        "glaze": glaze(2350.0, 11),
        # A fourth lower, for the model's tiles.
        "glaze_low": glaze(2350.0 * 0.75, 12),
        "chain": chain(),
        **go,
    }
    for name, x in sounds.items():
        x = trim(x)
        write_wav(OUT / f"{name}.wav", x)
        peak = 20 * np.log10(np.abs(x).max())
        print(f"{name:<10} {len(x) / SR:5.3f} s  peak {peak:6.1f} dB")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
