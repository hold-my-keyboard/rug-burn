"""Motors on tape: stretches of raw takes in which an engine climbs, falls or holds its speed, with the note it has at
every moment.

The game runs along such a stretch for as long as its note fits and then jumps to another one that knows the note, see
crates/sound_gen/src/live/climb.rs. So all stretches of a motor must be equally loud from end to end and have one
colour, and the note must be right everywhere.

The option `tape` of a sound lists them:
    (take, from, to, [(second, Hz), ...])   seconds in the take; the notes were found by ear and by eye and keep `pulls`
                                            from following an overtone
    (take, from, to, [...], "back")         the same played backwards: a motor that runs down becomes one that climbs. The
                                            ear follows the strongest lines of a motor, and they are the same both ways
    (sound, times)                          a finished loop of the same motor, as a held note. `times` puts its note on
                                            the overtone that the takes were followed by
"""

import numpy as np

import cut
import dsp
import pulls
from catalog import SOUNDS

RATE = dsp.RATE
# A head may run on for this long past the ends of a stretch, seconds.
MARGIN = 0.25
# Loudness of a stretch at every moment (root mean square), and how slowly it is evened out, seconds.
EVEN = 0.16
SLOW = 0.30
# How far the colour of a stretch is bent towards that of the first one, dB.
BEND = 9.0
# The curve of notes may be off by this share of an octave where points are left out.
ROUGH = 0.004
# Loops are laid end to end until they last this long, seconds.
LOOP_SECONDS = 8.0


def pieces(sound, shelf):
    """[(label, Cut, prompt, None)], one for every stretch."""
    result, like, raw = [], None, None
    for part in sound.cut["tape"]:
        if len(part) == 2:
            label, wave, notes = _loop(*part, shelf)
            if like is not None and raw is not None:
                wave = evened(matched(wave, like, 6.0))
        else:
            ident, start, stop, near, *back = part
            label = f"{ident}@{start:g}{'~-1' if back else ''}"
            raw = dsp.to_mono(shelf.wave(ident))
            times, hz, _ = pulls.follow(raw, lowest=12.0, near=near)
            wave = evened(raw)
            if like is not None:
                wave = evened(matched(wave, like))
            first = max(0, int((start - MARGIN) * RATE))
            last = min(len(raw), int((stop + MARGIN) * RATE))
            wave = wave[first:last]
            times = times - first / RATE
            if back:
                wave, times, hz = wave[::-1], (len(wave) / RATE - times)[::-1], hz[::-1]
            notes = _simple(times, hz, len(wave) / RATE)
        if like is None:
            like = wave if len(part) == 2 else evened(raw)
        # Motors with crooked waves come out of the compressor off the middle.
        if "thimble" not in sound.name:
            wave = cut.without_hiss(wave, cut.HISS["engine"])
        piece = cut.Cut(_faded(_leveled(dsp.filtered(wave, dsp.highpass(14)))))
        piece.curve = notes
        ident = label.split("#")[0].split("@")[0]
        result.append((label, piece, shelf.prompt(sound, ident), None))
    return result


def _loop(name, times, shelf):
    """A loop of the catalogue, cut again and laid end to end."""
    from build import candidates, ranked

    sound = next(s for s in SOUNDS if s.name == name)
    label, piece = ranked(sound, candidates(sound, shelf))[0]
    size = int(LOOP_SECONDS * RATE)
    wave = np.tile(piece.wave, size // len(piece.wave) + 1)[:size]
    return label, evened(wave), [(0.0, round(piece.hz * times, 2))]


def held(x, note, start, stop, near):
    """A motor that climbs or falls between `start` and `stop`, read at such a speed that it stays at `note`: [1, samples]."""
    times, hz, _ = pulls.follow(x, lowest=12.0, near=near)
    size = int((stop - start) * RATE)
    speed = note / np.interp(start + np.arange(size) / RATE, times, hz)
    position = start * RATE + np.concatenate([[0.0], np.cumsum(speed)])
    return np.atleast_2d(evened(dsp.sinc_read(x, position[position < stop * RATE])))


def evened(x):
    """Equally loud from end to end: how loud a motor is, the game decides."""
    power = np.sqrt(dsp.moving_mean(x**2, int(SLOW * RATE)))
    return x * EVEN / np.maximum(power, 0.05 * power.max())


def _colour(x, size=8192):
    """Level of 26 bands from 60 Hz to 14 kHz, dB."""
    frames = x[: len(x) // size * size].reshape(-1, size) * np.hanning(size)
    power = (np.abs(np.fft.rfft(frames, axis=1)) ** 2).mean(axis=0)
    freq = np.fft.rfftfreq(size, 1 / RATE)
    centres = np.geomspace(60, 14_000, 26)
    levels = [10 * np.log10(power[(freq > c / 1.13) & (freq < c * 1.13)].mean() + 1e-12) for c in centres]
    return centres, np.array(levels)


def matched(x, like, most=BEND):
    """`x` through a smooth equaliser that gives it the colour of `like`: takes of the same motor differ in microphone
    and room, and one would hear every jump between them."""
    centres, has = _colour(x)
    bend = _colour(like)[1] - has
    bend = np.convolve(np.pad(bend, 2, mode="edge"), np.ones(5) / 5, mode="valid")
    bend = np.clip(bend - np.median(bend), -most, most)
    size = 1024
    freq = np.maximum(np.fft.rfftfreq(size, 1 / RATE), 30)
    impulse = np.fft.irfft(dsp.gain(np.interp(np.log(freq), np.log(centres), bend)))
    impulse = np.roll(impulse, size // 2) * np.hanning(size)
    whole = 1 << int(np.ceil(np.log2(len(x) + size)))
    wave = np.fft.irfft(np.fft.rfft(x, whole) * np.fft.rfft(impulse, whole), whole)
    return wave[size // 2 : size // 2 + len(x)]


def _simple(times, hz, seconds):
    """The curve of notes with as few points as it needs: [(second, Hz), ...]."""
    octaves = np.log2(hz)
    inside = (times >= 0) & (times <= seconds)
    times, octaves = times[inside], octaves[inside]
    keep, open_ = {0, len(times) - 1}, [(0, len(times) - 1)]
    while open_:
        a, b = open_.pop()
        if b - a < 2:
            continue
        line = np.interp(times[a : b + 1], [times[a], times[b]], [octaves[a], octaves[b]])
        off = np.abs(octaves[a : b + 1] - line)
        worst = a + int(np.argmax(off))
        if off.max() > ROUGH and a < worst < b:
            keep.add(worst)
            open_ += [(a, worst), (worst, b)]
    return [(round(float(times[i]), 3), round(float(2 ** octaves[i]), 2)) for i in sorted(keep)]


def _leveled(wave):
    """As loud as the loops, or as its peaks allow. The game brings all of them to the same level again."""
    lift = cut.TARGET["Engine"][1] - dsp.loudness_steady(wave)
    return wave * dsp.gain(min(lift, cut.CEILING - dsp.true_peak(wave)))


def _faded(wave, seconds=0.03):
    size = int(seconds * RATE)
    ramp = 0.5 - 0.5 * np.cos(np.pi * np.arange(size) / size)
    wave = wave.copy()
    wave[:size] *= ramp
    wave[-size:] *= ramp[::-1]
    return wave
