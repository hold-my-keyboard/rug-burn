"""Follows the note of an engine through a recording.

A motor's sound is a comb: every firing order is a multiple of one slow note. `follow` finds that note every
hundredth of a second, even while it climbs, by looking for the comb that fits best and never jumping far.
"""

import numpy as np

from dsp import RATE

HOP = 480
SIZE = 4096
PAD = 16384
STEPS = 60  # per octave


def _whitened(x):
    """Log spectrum of every moment with its slow shape taken out: only the teeth of the comb stay."""
    frames = max(1, (len(x) + HOP) // HOP)
    padded = np.concatenate([np.zeros(SIZE // 2), x, np.zeros(SIZE)])
    index = np.arange(SIZE) + HOP * np.arange(frames)[:, None]
    window = np.hanning(SIZE)
    spectrum = np.abs(np.fft.rfft(padded[index] * window, PAD, axis=1))[:, : PAD // 6]
    log = np.log(spectrum + 1e-3 * spectrum.max() + 1e-9)
    # A moving mean 220 Hz wide.
    width = int(220 / RATE * PAD) | 1
    total = np.cumsum(np.pad(log, ((0, 0), (1, 0))), axis=1)
    at = np.arange(log.shape[1])
    low, high = np.clip(at - width // 2, 0, None), np.clip(at + width // 2 + 1, None, log.shape[1])
    return log - (total[:, high] - total[:, low]) / (high - low)


def follow(x, lowest=28.0, highest=900.0, teeth=14, stiff=0.05, near=None):
    """(times, hz, strength). `near` = [(second, hz), ...] ties the path to notes known from elsewhere."""
    comb = _whitened(np.asarray(x, float))
    hz = lowest * 2 ** (np.arange(int(np.log2(highest / lowest) * STEPS)) / STEPS)
    scale = PAD / RATE
    score = np.zeros((len(comb), len(hz)))
    weight = 0.0
    for k in range(1, teeth + 1):
        w = k**-0.5
        at = hz * k * scale
        inside = at < comb.shape[1] - 2
        i = np.minimum(at.astype(int), comb.shape[1] - 2)
        f = at - i
        tooth = comb[:, i] * (1 - f) + comb[:, i + 1] * f
        gap_at = hz * (k - 0.5) * scale
        j = np.minimum(gap_at.astype(int), comb.shape[1] - 2)
        g = gap_at - j
        gap = comb[:, j] * (1 - g) + comb[:, j + 1] * g
        score += w * np.where(inside, tooth - 0.6 * gap, 0.0)
        weight += w
    score /= weight
    if near:
        times, notes = np.array([n[0] for n in near]), np.array([n[1] for n in near])
        line = np.exp(np.interp(np.arange(len(comb)) * HOP / RATE, times, np.log(notes)))
        score -= 1.5 * np.abs(np.log2(hz[None, :] / line[:, None]))
    # The best path: a motor cannot jump an octave, it can only climb or fall. Fast moves cost far more than slow ones.
    reach = 7
    moves = np.arange(-reach, reach + 1)
    price = stiff * moves**2
    best = score[0].copy()
    came = np.zeros(score.shape, np.int8)
    for t in range(1, len(score)):
        shifted = np.full((len(moves), len(hz)), -1e9)
        for m, move in enumerate(moves):
            if move >= 0:
                shifted[m, move:] = best[: len(hz) - move] - price[m]
            else:
                shifted[m, :move] = best[-move:] - price[m]
        pick = np.argmax(shifted, axis=0)
        came[t] = moves[pick]
        best = shifted[pick, np.arange(len(hz))] + score[t]
    path = np.zeros(len(score), int)
    path[-1] = int(np.argmax(best))
    for t in range(len(score) - 1, 0, -1):
        path[t - 1] = path[t] - came[t][path[t]]
    strength = score[np.arange(len(score)), path]
    # Finer than the grid, and smooth.
    note = hz[path]
    kernel = np.hanning(15)
    kernel /= kernel.sum()
    smooth = np.exp(np.convolve(np.pad(np.log(note), 7, mode="edge"), kernel, mode="valid"))
    return np.arange(len(score)) * HOP / RATE, smooth, strength
