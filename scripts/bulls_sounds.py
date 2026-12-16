"""Bulls and Cows' sounds, made with Tymbal: a pen writing a digit on squared paper (three
takes, so no two digits sound alike) and a mark dabbed beside a guess. Every sound is
synthesized; nothing is sampled. Paper is soft and dry: mostly fine grain, a little tick where
the pen lands, a small room.

    python scripts/bulls_sounds.py
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from tymbal import fx
from tymbal.core import SR

sys.path.insert(0, str(Path(__file__).resolve().parent))
from chess_sounds import OUT, buffer, put, trim, write_wav  # noqa: E402


def grain(seconds: float, low: float, high: float, seed: int) -> np.ndarray:
    """Band-limited noise with the uneven grain of a pen on paper."""
    rng = np.random.default_rng(seed)
    n = int(seconds * SR)
    x = rng.standard_normal(n)
    # The fibres: the level jumps a little every few milliseconds.
    steps = np.repeat(rng.uniform(0.45, 1.0, n // 96 + 1), 96)[:n]
    x = x * steps
    x = fx.lowpass(np.stack([x, x], axis=1), fc=high, order=2)
    return x - fx.lowpass(x, fc=low, order=1)


def shape(n: int, attack: float, hold: float, release: float) -> np.ndarray:
    t = np.arange(n) / SR
    a = np.clip(t / attack, 0, 1)
    r = np.where(t < attack + hold, 1.0, np.exp(-(t - attack - hold) / release))
    return (a * r)[:, None]


def in_room(x: np.ndarray) -> np.ndarray:
    return fx.fdn_reverb(x, rt60=0.25, size_ms=6.0, damping=0.6, predelay=0.002, mix=0.12, mod=1.0,
                         lowcut=300.0, highcut=8000.0)


def level(x: np.ndarray, peak_db: float) -> np.ndarray:
    return x * (10 ** (peak_db / 20.0) / max(np.abs(x).max(), 1e-9))


def pencil(seed: int) -> np.ndarray:
    """A digit written: the pen lands with a tick, then a short stroke of grain."""
    b = buffer(0.16)
    length = 0.07 + 0.012 * (seed % 3)
    stroke = grain(length, 1400.0, 6800.0, seed) * shape(int(length * SR), 0.006, length * 0.5, 0.018)
    put(b, stroke, 0.004, 0.9)
    tick = grain(0.012, 2500.0, 9000.0, seed + 11) * shape(int(0.012 * SR), 0.0008, 0.0, 0.003)
    put(b, tick, 0.0, 0.6)
    return level(in_room(b), -18.0)


def mark() -> np.ndarray:
    """A mark dabbed beside the guess: a softer, shorter press."""
    b = buffer(0.1)
    dab = grain(0.035, 900.0, 4800.0, 7) * shape(int(0.035 * SR), 0.003, 0.008, 0.01)
    put(b, dab, 0.0, 0.8)
    return level(in_room(b), -21.0)


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    sounds = {f"pencil_{i + 1}": pencil(i + 1) for i in range(3)}
    sounds["mark"] = mark()
    for name, x in sounds.items():
        x = trim(x)
        write_wav(OUT / f"{name}.wav", x)
        peak = 20 * np.log10(np.abs(x).max())
        print(f"{name:<9} {len(x) / SR:5.3f} s  peak {peak:6.1f} dB")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
