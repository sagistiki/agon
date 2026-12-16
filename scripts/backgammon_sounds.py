"""The backgammon sounds that chess does not already have, made with Tymbal.

Two dice thrown on a wooden board: small hard cubes knocking and settling, in a small room.
Every sound is synthesized; nothing is sampled. (Checkers moving, hits and the end of a game
use the wooden knocks and the bars of scripts/chess_sounds.py.)

    python scripts/backgammon_sounds.py
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from tymbal import fx, measure as M
from tymbal.core import SR
from tymbal.synths import modal_voice

sys.path.insert(0, str(Path(__file__).resolve().parent))
from chess_sounds import OUT, BOARD, buffer, put, trim, write_wav  # noqa: E402

# A die: a small dense cube. Higher and shorter than a chess piece, with a hard edge.
DIE = dict(modes=[(1.0, 1.0, 0.045), (2.9, 0.6, 0.03), (5.7, 0.3, 0.018), (9.3, 0.12, 0.012)],
           thump=0.34, thump_fc=2400.0, hard=0.55, decay_track=0.25, attack=0.0015, fade=0.012, gain=0.6)


def throw(seed: int) -> np.ndarray:
    """Two dice: each knocks a few times, the gaps closing and the knocks fading, then rests."""
    rng = np.random.default_rng(seed)
    b = buffer(0.95)
    for die, pan in ((0, -0.22), (1, 0.2)):
        pitch = 1250.0 * (1.0 + 0.11 * die) * rng.uniform(0.96, 1.04)
        at = 0.004 + die * rng.uniform(0.02, 0.05)
        gap = rng.uniform(0.085, 0.115)
        level = 1.0
        for k in range(int(rng.integers(5, 8))):
            v = modal_voice(pitch * rng.uniform(0.93, 1.07), 0.03, DIE, 0.55 + 0.4 * level, seed * 31 + die * 7 + k)
            put(b, v, at, 0.9 * level, pan)
            # The board answering under the harder knocks.
            if level > 0.4:
                put(b, modal_voice(180.0 * rng.uniform(0.9, 1.1), 0.08, BOARD, level, seed + k), at + 0.002, 0.42 * level, pan)
            at += gap
            gap *= rng.uniform(0.62, 0.78)
            level *= rng.uniform(0.66, 0.8)
            if at > 0.6:
                break
    b = fx.lowpass(b, fc=8500.0, order=1)
    return fx.fdn_reverb(b, rt60=0.5, size_ms=10.0, damping=0.45, predelay=0.004, mix=0.28, mod=2.0,
                         lowcut=180.0, highcut=6500.0)


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    problems = []
    print(f"{'sound':<8} {'len s':>6} {'peak dB':>8} {'centroid Hz':>12} {'>5k dB':>7} {'knocks':>7}")
    for i, seed in enumerate((5, 12), start=1):
        x = trim(throw(seed))
        x = x - x.mean(axis=0)
        x *= 10 ** (-11.0 / 20.0) / np.abs(x).max()
        write_wav(OUT / f"dice_{i}.wav", x)
        top = M.band_db(x, 5000, 20000) - M.band_db(x, 100, 5000)
        bumps = M.env_bumps(x, rise_db=3.0)
        knocks = bumps if isinstance(bumps, (int, float)) else len(bumps)
        print(f"dice_{i:<3} {len(x) / SR:>6.2f} {20 * np.log10(np.abs(x).max()):>8.1f} {M.centroid(x):>12.0f} {top:>7.1f} {knocks:>7}")
        if top > -6.0:
            problems.append(f"dice_{i}: {top:.1f} dB above 5 kHz against the rest (wanted under -6: hard, not hissy)")
    for problem in problems:
        print("problem:", problem)
    return 2 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
