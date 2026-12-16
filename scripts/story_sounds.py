"""The visual novel's sounds, made with Tymbal. Every sound is synthesized; nothing is sampled.

- The talking voice, after Animal Crossing's "Animalese": a bank of 30 tiny syllables,
  syl_{onset}_{vowel}.wav, that the game plays one per letter (or every second letter) while a
  line types out, sped up 1.5x to 2.5x so that pitch and pace rise together into quick, cute,
  wordless speech. Onsets 0..5: none (a soft glottal start), a voiced plosive (b/d), an
  unvoiced one (p/t: a tiny burst and a breath), a nasal (an m/n hum), a fricative (an s/sh
  hiss going into an h) and a glide (y/l); vowels 0..4: a, e, i, o, u. Each is a sawtooth
  glottal source at 220 Hz through a cascade of four formant resonators (Klatt's way), so a
  vowel is its formants and a consonant is how they move. The formants sit at 0.75 of an
  adult's: 1.8x faster puts them where a child's are, so the vowels stay vowels when sped up.
  Mono, 48 kHz, soft (peaks near -16 dBFS), 70 to 90 ms, starting and ending at silence.
- chapter: a new chapter coming up on an old CRT terminal: a soft electrical thump, the tube's
  hum and a faint whine rising under it.
- send: the line sent: one muted mechanical key.
- docs/voice-preview.wav: babble put together from the bank as the game would play it, the
  narrator at 1.8x, then a character at 2.3x, then the chapter and the send once each.

    python3 scripts/story_sounds.py
"""
from __future__ import annotations

import sys
import wave
from pathlib import Path

import numpy as np
from numba import njit
from tymbal import fx
from tymbal.core import SR, hp1, lp1, noise, osc_saw, svf
from tymbal.synths import modal_voice

sys.path.insert(0, str(Path(__file__).resolve().parent))
from chess_sounds import OUT, ROOT, buffer, put, write_wav  # noqa: E402

PREVIEW = ROOT / "docs" / "voice-preview.wav"

PITCH = 220.0  # the voice's one pitch; the game moves it by playing the syllable faster or slower
SHIFT = 0.75   # formants at 0.75 of an adult's: at 1.8x they land on a child's, at 2.3x a cartoon's
PEAK_DB = -16.0

# Five vowels as Japanese or Spanish has them (Tymbal's sung table, fx.motion.VOWELS, with a
# clearer e and a rounder u): the first four formants of an adult voice, Hz.
VOWELS = "aeiou"
FORMANTS = [
    (750.0, 1250.0, 2600.0, 3500.0),  # a
    (470.0, 1900.0, 2600.0, 3500.0),  # e
    (290.0, 2300.0, 3000.0, 3600.0),  # i
    (480.0, 850.0, 2500.0, 3400.0),   # o
    (330.0, 800.0, 2400.0, 3400.0),   # u
]
BANDWIDTHS = (70.0, 90.0, 150.0, 250.0)  # an adult's, Hz; scaled with the formants
# Where the formants start when a consonant lets go (the "locus"): lips (b, p, m) or tongue
# behind the teeth (d, t, n). Each vowel takes the one farther from its second formant, so the
# glide into the vowel is heard: da be bi do du, ta pe pi to tu, na me mi no nu.
LIPS = (250.0, 900.0, 2200.0, 3300.0)
TEETH = (250.0, 1800.0, 2700.0, 3500.0)
CLOSED = {"a": TEETH, "e": LIPS, "i": LIPS, "o": TEETH, "u": TEETH}
# The glides: a y before the back vowels (ya yo yu), an l before the front ones (le li).
GLIDE_Y = (280.0, 2200.0, 3000.0, 3600.0)
GLIDE_L = (360.0, 1050.0, 2700.0, 3400.0)
GLIDE = {"a": GLIDE_Y, "e": GLIDE_L, "i": GLIDE_L, "o": GLIDE_Y, "u": GLIDE_Y}
# A nasal hum: one low resonance, the rest damped (the mouth is shut, the nose is open).
NASAL = ((270.0, 100.0), (1100.0, 500.0), (2300.0, 700.0), (3400.0, 900.0))

ATTACK = 0.004   # the voice coming in after a consonant
HOLD = 0.036     # the vowel at full voice
RELEASE = 0.022  # and its fade to nothing
TAIL = 0.004     # the resonators settling


# ---------------------------------------------------------------- the voice
@njit(cache=True)
def _resonate(x, f, bw):
    """Klatt's resonator: two poles at f with bandwidth bw (per-sample Hz), unity gain at DC."""
    n = len(x)
    y = np.zeros(n)
    y1 = 0.0
    y2 = 0.0
    for i in range(n):
        c = -np.exp(-2.0 * np.pi * bw[i] / SR)
        b = 2.0 * np.exp(-np.pi * bw[i] / SR) * np.cos(2.0 * np.pi * f[i] / SR)
        a = 1.0 - b - c
        v = a * x[i] + b * y1 + c * y2
        y2 = y1
        y1 = v
        y[i] = v
    return y


def tract(x: np.ndarray, formants: np.ndarray, bandwidths: np.ndarray) -> np.ndarray:
    """The source through the four formants in a row, each moving sample by sample."""
    for k in range(4):
        x = _resonate(x, formants[k] * SHIFT, bandwidths[k] * SHIFT)
    return x


def approach(n: int, start, target, t0: float, tau: float) -> np.ndarray:
    """(4, n) formant tracks: `start` until t0, then gliding to `target` with time constant tau."""
    t = np.arange(n) / SR
    k = np.where(t < t0, 1.0, np.exp(-np.maximum(t - t0, 0.0) / tau))
    s, g = np.atleast_1d(np.asarray(start, float))[:, None], np.atleast_1d(np.asarray(target, float))[:, None]
    return g + (s - g) * k[None, :]


def rise(n: int, at: float, length: float) -> np.ndarray:
    """0 before `at`, a raised-cosine rise to 1 over `length`."""
    t = np.arange(n) / SR
    p = np.clip((t - at) / max(length, 1e-6), 0.0, 1.0)
    return 0.5 - 0.5 * np.cos(np.pi * p)


def bandpassed(n: int, fc: float, q: float, seed: int) -> np.ndarray:
    """White noise through Tymbal's state-variable band-pass, normalised to unit RMS."""
    x = noise(n, np.random.default_rng(seed))
    y = svf(x, np.full(n, fc), float(np.clip(1.0 - 0.5 / q, 0.0, 0.94)), 1)
    return y / (np.sqrt(np.mean(y ** 2)) + 1e-12)


def rms(x: np.ndarray) -> float:
    return float(np.sqrt(np.mean(x ** 2)) + 1e-12)


def syllable(onset: int, v: int) -> np.ndarray:
    """One syllable: the consonant's tracks, then the vowel's; mono, at the bank's level."""
    vowel = VOWELS[v]
    target = FORMANTS[v]
    widths = np.array(BANDWIDTHS)
    seed = 100 + onset * 10 + v
    # When the voice proper starts (after any consonant), and the tracks that shape it.
    voice_on = {0: 0.0, 1: 0.010, 2: 0.014, 3: 0.020, 4: 0.020, 5: 0.0}[onset]
    extra = 0.012 if onset == 5 else 0.0  # the glide takes its time before the vowel holds
    attack = {0: 0.008, 5: 0.006}.get(onset, ATTACK)
    end_voice = voice_on + attack + extra + HOLD + RELEASE
    n = int((end_voice + TAIL) * SR)
    t = np.arange(n) / SR

    formants = approach(n, target, target, 0.0, 1.0)
    bandwidths = np.repeat(widths[:, None], n, axis=1)
    voice = rise(n, voice_on, attack) * (1.0 - rise(n, end_voice - RELEASE, RELEASE))
    closed = np.zeros(n)  # the voice behind a closed mouth: a b's murmur, an m's hum
    closed_db = 0.0       # its level against the vowel's (RMS)
    breath = np.zeros(n)  # noise into the tract: aspiration, an h
    extras = []           # (signal, dB, against the vowel's "peak" or "rms"), added after the tract
    # A little fall in pitch across the syllable (a third of a semitone each side of 220).
    semis = 0.35 - 0.7 * t / t[-1]

    if onset == 0:
        # A soft glottal start: the voice swells in with a breath, a touch low and dark at first.
        formants[0] = approach(n, target[0] * 0.82, target[0], 0.0, 0.006)[0]
        semis = semis - 0.8 * np.exp(-t / 0.012)
        breath = rise(n, 0.0, 0.002) * (1.0 - rise(n, 0.004, 0.008)) * 0.6
    elif onset == 1:
        # b/d: a short murmur behind closed lips or tongue, a small pop, then the formants
        # sliding from the closure into the vowel.
        locus = CLOSED[vowel]
        formants = approach(n, locus, target, voice_on, 0.007)
        bandwidths[1:, t < voice_on] = 1500.0
        formants[0, t < voice_on] = 200.0
        closed, closed_db = rise(n, 0.0, 0.003) * (1.0 - rise(n, voice_on - 0.001, 0.002)), -20.0
        pop = bandpassed(n, 1600.0 if locus == LIPS else 3300.0, 0.9, seed)
        extras.append((pop * rise(n, voice_on - 0.001, 0.0005) * (1.0 - rise(n, voice_on + 0.0005, 0.002)),
                       -15.0, "peak"))
    elif onset == 2:
        # p/t: a tiny burst, a breath through the opening mouth, then the voice.
        locus = CLOSED[vowel]
        formants = approach(n, locus, target, 0.003, 0.007)
        burst = bandpassed(n, 1500.0 if locus == LIPS else 3400.0, 0.8, seed)
        extras.append((burst * rise(n, 0.0, 0.0004) * (1.0 - rise(n, 0.001, 0.002)), -8.0, "peak"))
        breath = rise(n, 0.002, 0.002) * (1.0 - rise(n, voice_on - 0.002, 0.006)) * (1.0 - 0.4 * t / 0.016)
    elif onset == 3:
        # m/n: a hum through the nose, then the mouth opens on the vowel.
        locus = CLOSED[vowel]
        formants = approach(n, locus, target, voice_on, 0.006)
        for k, (f, bw) in enumerate(NASAL):
            formants[k, t < voice_on] = f
            bandwidths[k, t < voice_on] = bw
        closed, closed_db = rise(n, 0.0, 0.005) * (1.0 - rise(n, voice_on - 0.001, 0.003)), -9.0
    elif onset == 4:
        # s/sh then h: a hiss, softening into a breath through the vowel's shape, then the voice.
        locus = TEETH
        formants = approach(n, locus, target, 0.014, 0.007)
        hiss = bandpassed(n, 3300.0, 1.4, seed)
        extras.append((hiss * rise(n, 0.0, 0.006) * (1.0 - rise(n, 0.012, 0.010)), -14.0, "rms"))
        breath = rise(n, 0.010, 0.006) * (1.0 - rise(n, voice_on - 0.002, 0.006)) * 0.8
    elif onset == 5:
        # y/l: the voice starts on the glide's shape, a little quieter, and slides into the vowel.
        locus = GLIDE[vowel]
        tau = 0.009 if locus == GLIDE_Y else 0.006
        formants = approach(n, locus, target, 0.006, tau)
        voice = voice * (0.55 + 0.45 * rise(n, 0.004, 0.018))

    f0 = PITCH * 2.0 ** (semis / 12.0)
    saw = osc_saw(f0, 0.0)
    out = tract(saw * voice, formants, bandwidths)
    # The steady vowel is the reference every other part is measured against.
    steady = slice(int((voice_on + attack + extra + 0.008) * SR), int((end_voice - RELEASE) * SR))
    ref = {"rms": rms(out[steady]), "peak": float(np.abs(out[steady]).max())}
    if closed.any():
        # The same glottis and the same moving tract, so the hum runs straight into the vowel.
        c = tract(saw * closed, formants, bandwidths)
        out += c / rms(c[closed > 0.5]) * ref["rms"] * 10 ** (closed_db / 20.0)
    if breath.any():
        b = tract(noise(n, np.random.default_rng(seed + 1)) * breath, formants, bandwidths)
        out += b / rms(b[breath > 0.5 * breath.max()]) * ref["rms"] * 10 ** (-13.0 / 20.0)
    for x, level, against in extras:
        on = np.abs(x) > 0
        size = rms(x[on]) if against == "rms" else float(np.abs(x).max())
        out += x / size * ref[against] * 10 ** (level / 20.0)
    # Keep it soft: the top rounded off (it is played up to 2.5x higher), no DC.
    out = hp1(lp1(out, 6500.0), 70.0)
    edge = int(0.002 * SR)
    out[-edge:] *= np.linspace(1.0, 0.0, edge)
    return out / ref["rms"]


def heard(x: np.ndarray, speed: float = 1.8) -> float:
    """How loud a clip is to the ear (A-weighted energy, dB) when the game plays it at `speed`."""
    y = np.interp(np.arange(0.0, len(x) - 1, speed), np.arange(len(x)), x)
    f2 = np.fft.rfftfreq(1 << 15, 1.0 / SR) ** 2
    a = 12194.0 ** 2 * f2 ** 2 / ((f2 + 20.6 ** 2) * np.sqrt((f2 + 107.7 ** 2) * (f2 + 737.9 ** 2)) * (f2 + 12194.0 ** 2))
    return float(10 * np.log10(np.sum(np.abs(np.fft.rfft(y, 1 << 15) * a) ** 2) + 1e-20))


def bank() -> dict[str, np.ndarray]:
    """All 30 at one level, the median peak at PEAK_DB. Each vowel's voice has the same RMS;
    then i and u, whose energy sits low where the ear is duller, are brought half way up to a
    and o as heard at 1.8x (open vowels are louder in speech too, but not by 5 dB)."""
    clips = {(o, v): syllable(o, v) for o in range(6) for v in range(5)}
    loud = np.array([heard(clips[0, v]) for v in range(5)])
    lift = -0.5 * (loud - np.median(loud))
    clips = {(o, v): x * 10 ** (lift[v] / 20.0) for (o, v), x in clips.items()}
    gain = 10 ** (PEAK_DB / 20.0) / np.median([np.abs(x).max() for x in clips.values()])
    return {f"syl_{o}_{v}": x * gain for (o, v), x in clips.items()}


# ---------------------------------------------------------------- chapter and send
def in_room(x: np.ndarray, rt60: float = 0.3, mix: float = 0.14) -> np.ndarray:
    return fx.fdn_reverb(x, rt60=rt60, size_ms=8.0, damping=0.55, predelay=0.003, mix=mix, mod=1.0,
                         lowcut=120.0, highcut=6000.0)


def chapter() -> np.ndarray:
    """An old CRT coming on with the next chapter: a soft electrical thump, then the tube's hum
    and a faint whine rising under it, both gone in half a second."""
    rng = np.random.default_rng(7)
    b = buffer(0.62)
    n = len(b)
    t = np.arange(n) / SR
    # The thump: a low tone falling 92 -> 46 Hz with an overtone so small speakers carry it,
    # and a dull knock on it.
    f = 46.0 + 46.0 * np.exp(-t / 0.035)
    phase = 2 * np.pi * np.cumsum(f) / SR
    thump = (np.sin(phase) + 0.4 * np.sin(2.1 * phase)) * np.exp(-t / 0.075) * (1.0 - np.exp(-t / 0.003))
    knock = lp1(noise(n, rng), 520.0) * np.exp(-t / 0.008) * 0.7
    put(b, thump + knock, 0.0, 1.0)
    # The hum: 100 Hz mains with its overtones, buzzing softly as the tube warms, then fading.
    hum = sum(np.sin(2 * np.pi * 100.0 * h * t + h) / h ** 1.3 for h in range(1, 9))
    hum = lp1(hum, 700.0) * rise(n, 0.03, 0.10) * (1.0 - rise(n, 0.22, 0.24)) * 0.14
    put(b, hum, 0.0, 1.0)
    # The whine: a faint tone climbing as the picture comes up, with the hum's flutter in it.
    sweep = 1500.0 * (3600.0 / 1500.0) ** np.clip((t - 0.05) / 0.42, 0.0, 1.0)
    whine = np.sin(2 * np.pi * np.cumsum(sweep) / SR) * (1.0 + 0.25 * np.sin(2 * np.pi * 100.0 * t))
    whine *= rise(n, 0.05, 0.16) * (1.0 - rise(n, 0.36, 0.20)) * 0.045
    put(b, whine, 0.0, 1.0, pan=0.08)
    # A breath of static as the screen charges.
    hiss = noise(n, rng)
    static = (lp1(hiss, 4200.0) - lp1(hiss, 1500.0)) * rise(n, 0.01, 0.02) * np.exp(-np.maximum(t - 0.03, 0) / 0.06)
    put(b, static * 0.05, 0.0, 1.0, pan=-0.1)
    x = in_room(fx.lowpass(b, fc=5200.0, order=2), rt60=0.4, mix=0.16)
    return cut(x, 0.56, 0.08)


def send() -> np.ndarray:
    """One muted mechanical key: a plastic clack on a dampened board, short and close."""
    b = buffer(0.11)
    cap = dict(modes=[(1.0, 1.0, 0.030), (1.71, 0.45, 0.022), (2.83, 0.25, 0.016), (4.3, 0.08, 0.010)],
               thump=0.38, thump_fc=2200.0, hard=0.4, decay_track=0.0, attack=0.0006, fade=0.01, gain=0.6)
    case = dict(modes=[(1.0, 1.0, 0.045), (2.3, 0.3, 0.02)],
                thump=0.25, thump_fc=600.0, hard=0.3, decay_track=0.0, attack=0.0012, fade=0.015, gain=0.6)
    put(b, modal_voice(1240.0, 0.04, cap, 0.75, 3), 0.002, 0.8)
    put(b, modal_voice(330.0, 0.05, case, 0.8, 4), 0.0032, 0.9)
    x = in_room(fx.lowpass(b, fc=5000.0, order=2), rt60=0.15, mix=0.08)
    return cut(x, 0.085, 0.025)


def cut(x: np.ndarray, seconds: float, fade: float) -> np.ndarray:
    """The first `seconds` of a sound, the last `fade` of them faded out."""
    x = x[: int(seconds * SR)].copy()
    edge = int(fade * SR)
    x[-edge:] *= (np.linspace(1.0, 0.0, edge) ** 2)[:, None]
    return x


# ---------------------------------------------------------------- writing and the preview
def write_mono(path: Path, x: np.ndarray) -> None:
    pcm = (np.clip(x, -1.0, 1.0) * 32767.0).round().astype("<i2")
    with wave.open(str(path), "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(SR)
        f.writeframes(pcm.tobytes())


def level(x: np.ndarray, peak_db: float) -> np.ndarray:
    return x * (10 ** (peak_db / 20.0) / max(np.abs(x).max(), 1e-9))


def sped(x: np.ndarray, speed: float) -> np.ndarray:
    """What the game's player does: the clip read `speed` times faster (linear interpolation)."""
    at = np.arange(0.0, len(x) - 1, speed)
    return np.interp(at, np.arange(len(x)), x)


def babble(voice: list[np.ndarray], speed: float, rate: float, sentences: list[int], seed: int) -> np.ndarray:
    """Sentences of syllables at `rate` a second, as the game would trigger them while typing."""
    rng = np.random.default_rng(seed)
    onsets = rng.choice(6, size=sum(sentences), p=[0.12, 0.2, 0.2, 0.18, 0.12, 0.18])
    vowels = rng.choice(5, size=sum(sentences), p=[0.28, 0.18, 0.2, 0.2, 0.14])
    out = np.zeros(int((sum(sentences) / rate + 0.4 * len(sentences) + 1.0) * SR))
    at, i = 0.05, 0
    for s, count in enumerate(sentences):
        question = s % 3 == 1
        for j in range(count):
            # Each sentence starts a little high and drifts down, with small steps around it;
            # a question lifts at its end.
            semis = 1.0 - 2.0 * j / max(count - 1, 1) + rng.uniform(-0.8, 0.8)
            if question and j >= count - 2:
                semis += 2.5 + 1.5 * (j - count + 2)
            gain = 10 ** (rng.uniform(-2.0, 0.5) / 20.0)
            clip = sped(voice[onsets[i] * 5 + vowels[i]], speed * 2 ** (semis / 12.0)) * gain
            start = int(at * SR)
            out[start:start + len(clip)] += clip[: len(out) - start]
            at += rng.uniform(0.9, 1.1) / rate
            i += 1
        at += rng.uniform(0.22, 0.3)  # the end of a sentence
    return out[: int((at + 0.1) * SR)]


def preview(voice: list[np.ndarray], chapter_x: np.ndarray, send_x: np.ndarray) -> np.ndarray:
    narrator = babble(voice, 1.8, 15.5, [12, 8, 15], seed=1)
    character = babble(voice, 2.3, 17.5, [9, 11, 6], seed=2)
    gap = np.zeros(int(0.5 * SR))
    mono = np.concatenate([narrator, gap, character, gap])
    row = [np.stack([mono, mono], axis=1), chapter_x, np.zeros((int(0.6 * SR), 2)), send_x,
           np.zeros((int(0.4 * SR), 2))]
    return np.concatenate(row)


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    voice = bank()
    for name, x in voice.items():
        write_mono(OUT / f"{name}.wav", x)
        print(f"{name:<9} {len(x) / SR * 1000:5.1f} ms  peak {20 * np.log10(np.abs(x).max()):6.1f} dB")
    others = {"chapter": level(chapter(), -14.0), "send": level(send(), -17.0)}
    for name, x in others.items():
        write_wav(OUT / f"{name}.wav", x)
        print(f"{name:<9} {len(x) / SR:5.3f} s   peak {20 * np.log10(np.abs(x).max()):6.1f} dB")
    p = preview(list(voice.values()), others["chapter"], others["send"])
    write_wav(PREVIEW, p)
    print(f"preview   {len(p) / SR:5.2f} s   peak {20 * np.log10(np.abs(p).max()):6.1f} dB  -> "
          f"{PREVIEW.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
