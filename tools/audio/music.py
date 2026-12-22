"""Finds the beat of a piece of music and cuts loops out of it that start and end on a bar."""

import numpy as np

import dsp

RATE = dsp.RATE
HOP = 240


def onsets(x):
    """How much new sound begins, 200 times a second."""
    mono = x.mean(axis=0)
    size = 1024
    padded = np.pad(mono, (size // 2, size))
    frames = np.lib.stride_tricks.sliding_window_view(padded, size)[::HOP][: len(mono) // HOP]
    level = np.log(np.abs(np.fft.rfft(frames * np.hanning(size), axis=1)) + 1e-3)
    flux = np.maximum(np.diff(level, axis=0, prepend=level[:1]), 0).mean(axis=1)
    return flux - dsp.moving_mean(flux, 200)


def beat(x, around, spread=0.05):
    """(beats a minute, time of a beat in seconds, how sharply the grid fits)."""
    flux = onsets(x)
    rate = RATE / HOP
    n = len(flux)
    spectrum = np.fft.rfft(flux, 1 << 20)
    freq = np.fft.rfftfreq(1 << 20, 1 / rate)
    # Beats and their halves and quarters must line up over the whole piece.
    best = max(
        np.arange(around * (1 - spread), around * (1 + spread), 0.01),
        key=lambda bpm: sum(np.abs(np.interp(bpm / 60 * k, freq, np.abs(spectrum))) for k in (1, 2, 4)),
    )
    period = 60 / best
    phases = np.arange(0, period, 0.0025)
    score = [flux[np.minimum((np.arange(p, n / rate - 0.01, period) * rate).round().astype(int), n - 1)].mean() for p in phases]
    return float(best), float(phases[int(np.argmax(score))]), float(max(score) / flux.std())


def chroma(x, start, seconds):
    """Strength of the twelve tones in a stretch, for comparing chords."""
    part = x.mean(axis=0)[int(start * RATE) : int((start + seconds) * RATE)]
    power = np.abs(np.fft.rfft(part * np.hanning(len(part)))) ** 2
    freq = np.fft.rfftfreq(len(part), 1 / RATE)
    use = (freq > 60) & (freq < 1500)
    tone = np.round(12 * np.log2(freq[use] / 440)).astype(int) % 12
    result = np.sqrt(np.bincount(tone, power[use], 12))
    return result / np.linalg.norm(result)


def bars(x, bpm, start=0.0):
    """Facts about every bar: time, level of bass, middle and top in dB, how busy it is, and its three main tones."""
    bar = 240 / bpm
    names = "A A# B C C# D D# E F F# G G#".split()
    mono, flux = x.mean(axis=0), onsets(x)
    for i in range(int((x.shape[1] / RATE - start) / bar)):
        first, last = int((start + i * bar) * RATE), int((start + (i + 1) * bar) * RATE)
        power = np.abs(np.fft.rfft(mono[first:last] * np.hanning(last - first))) ** 2
        freq = np.fft.rfftfreq(last - first, 1 / RATE)
        level = [10 * np.log10(power[(freq >= a) & (freq < b)].sum() / (last - first) + 1e-12) for a, b in ((30, 160), (160, 2000), (4000, 16000))]
        busy = flux[first // HOP : last // HOP].clip(0).mean() * 100
        tones = chroma(x, start + i * bar, bar)
        yield i, start + i * bar, *level, busy, " ".join(names[t] for t in np.argsort(tones)[::-1][:3])


def at_the_seam(x, bpm):
    """How much new sound begins when a loop of whole bars starts over, against its other bar lines."""
    bar = 240 / bpm * RATE
    count = round(x.shape[1] / bar)
    twice = onsets(np.concatenate([x[:, -int(2 * bar) :], x[:, : int(2 * bar)]], axis=1))
    middle = int(2 * bar) // HOP
    seam = twice[middle - 6 : middle + 7].max()
    flux = onsets(x)
    usual = [flux[round(i * bar / HOP) - 6 : round(i * bar / HOP) + 7].max() for i in range(1, count)]
    return float(seam / np.mean(usual))
