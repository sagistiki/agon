"""The chess game's sounds, made with Tymbal (https://github.com/sagistiki/tymbal).

Every sound is synthesized: wooden pieces on a wooden board in a small room, and a soft
mallet instrument for the moments that matter (check, promotion, the end). Nothing is sampled.

    python scripts/chess_sounds.py

writes the WAV files the app embeds (crates/game-sound/assets/sounds/), a preview of all of them
in a row (docs/sounds-preview.mp3) and prints what was measured.
"""
from __future__ import annotations

import subprocess
import sys
import wave
from pathlib import Path

import numpy as np
from tymbal import fx, measure as M
from tymbal.core import SR, hz, lp1, to_stereo
from tymbal.synths import modal_voice

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "crates" / "game-sound" / "assets" / "sounds"
PREVIEW = ROOT / "docs" / "sounds-preview.mp3"

# A turned wooden piece set down on a board: a short bar with a felt base. The modes are a
# small block's (close to a marimba bar's, far shorter), the knock is the felt.
PIECE = dict(modes=[(1.0, 1.0, 0.11), (2.71, 0.55, 0.065), (5.2, 0.26, 0.04), (8.4, 0.09, 0.022)],
             thump=0.30, thump_fc=1400.0, hard=0.5, decay_track=0.3, attack=0.0025, fade=0.02, gain=0.6)
# The board answering under it: lower, duller, a little longer.
BOARD = dict(modes=[(1.0, 1.0, 0.16), (2.3, 0.3, 0.07), (4.1, 0.08, 0.04)],
             thump=0.18, thump_fc=420.0, hard=0.3, decay_track=0.2, attack=0.004, fade=0.03, gain=0.5)
# A soft mallet on a wooden bar (a marimba played gently), for check, promotion and the end.
BAR = dict(modes=[(1.0, 1.0, 1.5), (3.93, 0.22, 0.45), (9.6, 0.05, 0.16)],
           thump=0.07, thump_fc=1300.0, hard=0.4, attack=0.004, fade=0.08, gain=0.5)
# The same bar an octave under with a slower swell: warmth under the last chord.
WARM = dict(modes=[(1.0, 1.0, 2.6), (4.0, 0.12, 0.8)],
            thump=0.0, hard=0.2, attack=0.02, fade=0.3, gain=0.5)


def buffer(seconds: float) -> np.ndarray:
    return np.zeros((int(seconds * SR), 2))


def put(buf: np.ndarray, voice: np.ndarray, at: float, gain: float = 1.0, pan: float = 0.0) -> None:
    """Adds a voice at a time in seconds, a little to one side."""
    start = int(at * SR)
    voice = to_stereo(voice)[: max(0, len(buf) - start)]
    left, right = 1.0 - max(0.0, pan), 1.0 + min(0.0, pan)
    buf[start:start + len(voice), 0] += voice[:, 0] * gain * left
    buf[start:start + len(voice), 1] += voice[:, 1] * gain * right


def set_down(buf: np.ndarray, at: float, pitch: float, vel: float, seed: int, pan: float = 0.0) -> None:
    """One piece meeting the board: the piece's knock, and the board under it 3 ms later."""
    put(buf, modal_voice(pitch, 0.1, PIECE, vel, seed), at, 1.0, pan)
    put(buf, modal_voice(pitch * 0.42, 0.1, BOARD, vel, seed + 1), at + 0.003, 0.55, pan)


def in_room(x: np.ndarray, mix: float = 0.3, top: float = 7500.0) -> np.ndarray:
    """A small quiet room around it, the top rounded off: close, soft, not dry."""
    x = fx.lowpass(x, fc=top, order=1)
    return fx.fdn_reverb(x, rt60=0.5, size_ms=10.0, damping=0.45, predelay=0.004, mix=mix, mod=2.0,
                         lowcut=180.0, highcut=6500.0)


def in_hall(x: np.ndarray, mix: float = 0.26, rt60: float = 1.6) -> np.ndarray:
    x = fx.lowpass(x, fc=6800.0, order=1)
    return fx.fdn_reverb(x, rt60=rt60, size_ms=24.0, damping=0.42, predelay=0.012, mix=mix, mod=3.0,
                         lowcut=160.0, highcut=7000.0)


def move(seed: int, pitch: float) -> np.ndarray:
    b = buffer(0.22)
    set_down(b, 0.004, pitch, 0.72, seed, pan=(seed % 3 - 1) * 0.12)
    return in_room(b)


def capture() -> np.ndarray:
    """Piece against piece, a light click, then the taker set down more firmly."""
    b = buffer(0.3)
    put(b, modal_voice(1180.0, 0.05, PIECE, 0.42, 21), 0.004, 0.5, pan=-0.15)
    set_down(b, 0.062, 372.0, 0.95, 22, pan=0.1)
    return in_room(b, mix=0.3)


def castle() -> np.ndarray:
    """Two pieces, one after the other: the king, then the rook over it."""
    b = buffer(0.42)
    set_down(b, 0.004, 396.0, 0.7, 31, pan=-0.2)
    set_down(b, 0.150, 452.0, 0.66, 33, pan=0.2)
    return in_room(b)


def check() -> np.ndarray:
    """Two soft bars, a rising minor third: a tap on the shoulder, not an alarm."""
    b = buffer(1.0)
    set_down(b, 0.004, 430.0, 0.62, 41)
    put(b, modal_voice(hz("A4"), 0.5, BAR, 0.6, 42), 0.05, 0.75)
    put(b, modal_voice(hz("C5"), 0.6, BAR, 0.7, 43), 0.19, 0.8)
    return in_hall(b, mix=0.24, rt60=1.1)


def promotion() -> np.ndarray:
    """The pawn set down, then four bars climbing a major chord."""
    b = buffer(1.5)
    set_down(b, 0.004, 430.0, 0.66, 51)
    for i, (note, vel) in enumerate([("G4", 0.55), ("C5", 0.6), ("E5", 0.66), ("G5", 0.74)]):
        put(b, modal_voice(hz(note), 0.5, BAR, vel, 52 + i), 0.06 + i * 0.085, 0.7,
            pan=-0.2 + i * 0.13)
    return in_hall(b, mix=0.28, rt60=1.5)


def game_start() -> np.ndarray:
    """Two bars, a fifth apart: the board is set."""
    b = buffer(1.1)
    put(b, modal_voice(hz("D4"), 0.5, BAR, 0.55, 61), 0.004, 0.75, pan=-0.12)
    put(b, modal_voice(hz("A4"), 0.6, BAR, 0.6, 62), 0.16, 0.75, pan=0.12)
    return in_hall(b, mix=0.24, rt60=1.2)


def game_end() -> np.ndarray:
    """The last piece set down, then a slow chord that settles: it is over, gently."""
    b = buffer(2.6)
    set_down(b, 0.004, 352.0, 0.85, 71)
    for i, (note, vel) in enumerate([("D4", 0.6), ("A4", 0.56), ("D5", 0.6), ("F#5", 0.66)]):
        put(b, modal_voice(hz(note), 1.6, BAR, vel, 72 + i), 0.09 + i * 0.13, 0.62,
            pan=-0.24 + i * 0.16)
    put(b, modal_voice(hz("D3"), 2.0, WARM, 0.6, 79), 0.09, 0.5)
    return in_hall(b, mix=0.32, rt60=2.2)


def illegal() -> np.ndarray:
    """A piece put back: two dull, low knocks with no ring. No, said quietly."""
    b = buffer(0.36)
    dull = dict(PIECE, modes=[(1.0, 1.0, 0.07), (2.4, 0.2, 0.03)], thump=0.36, thump_fc=500.0)
    put(b, modal_voice(196.0, 0.06, dull, 0.7, 81), 0.004, 1.0)
    put(b, modal_voice(174.0, 0.06, dull, 0.62, 82), 0.118, 0.9)
    return in_room(lp1(b, 1900.0), mix=0.16, top=3200.0)


# name -> (sound, peak in dBFS). Moves happen all the time, so they sit lowest.
SOUNDS = {
    "move_1": (lambda: move(11, 412.0), -12.0),
    "move_2": (lambda: move(12, 398.0), -12.0),
    "move_3": (lambda: move(13, 430.0), -12.0),
    "capture": (capture, -9.5),
    "castle": (castle, -11.5),
    "check": (check, -11.0),
    "promotion": (promotion, -10.5),
    "game_start": (game_start, -12.0),
    "game_end": (game_end, -10.0),
    "illegal": (illegal, -13.0),
}


def trim(x: np.ndarray, floor_db: float = -66.0) -> np.ndarray:
    """Cuts the silence after the tail and fades the last 30 ms."""
    level = np.abs(x).max(axis=1)
    above = np.nonzero(level > 10 ** (floor_db / 20.0) * level.max())[0]
    end = min(len(x), above[-1] + int(0.03 * SR)) if len(above) else len(x)
    x = x[:end].copy()
    n = min(len(x), int(0.03 * SR))
    x[-n:] *= np.linspace(1.0, 0.0, n)[:, None]
    return x


def write_wav(path: Path, x: np.ndarray) -> None:
    pcm = (np.clip(x, -1.0, 1.0) * 32767.0).round().astype("<i2")
    with wave.open(str(path), "wb") as f:
        f.setnchannels(2)
        f.setsampwidth(2)
        f.setframerate(SR)
        f.writeframes(pcm.tobytes())


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    PREVIEW.parent.mkdir(parents=True, exist_ok=True)
    row = []
    problems = []
    print(f"{'sound':<11} {'len s':>6} {'peak dB':>8} {'centroid Hz':>12} {'>5k dB':>7} {'decay s':>8} {'DC':>8}")
    for name, (make, peak_db) in SOUNDS.items():
        x = trim(make())
        x = x - x.mean(axis=0)
        x *= 10 ** (peak_db / 20.0) / np.abs(x).max()
        write_wav(OUT / f"{name}.wav", x)
        top = M.band_db(x, 5000, 20000) - M.band_db(x, 100, 5000)
        centroid = M.centroid(x)
        print(f"{name:<11} {len(x) / SR:>6.2f} {20 * np.log10(np.abs(x).max()):>8.1f} {centroid:>12.0f} "
              f"{top:>7.1f} {M.decay_time(x):>8.2f} {abs(x.mean()):>8.5f}")
        # Soft means little energy above 5 kHz; not dry means the room is still there after the hit.
        if top > -18.0:
            problems.append(f"{name}: {top:.1f} dB above 5 kHz against the rest (wanted under -18)")
        if not np.isfinite(x).all():
            problems.append(f"{name}: not finite")
        row.append(x)
        row.append(np.zeros((int(0.55 * SR), 2)))
    preview = np.concatenate(row)
    wav = PREVIEW.with_suffix(".wav")
    write_wav(wav, preview)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(wav), "-b:a", "160k", str(PREVIEW)], check=True)
    wav.unlink()
    for problem in problems:
        print("problem:", problem)
    print(f"{len(SOUNDS)} sounds in {OUT.relative_to(ROOT)}, preview in {PREVIEW.relative_to(ROOT)}")
    return 2 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
