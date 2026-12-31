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


def slopes(comb):
    """How far the whole comb moves from one moment to the next, in steps, and how sure that is, 0..1. When a motor
    climbs, all its teeth climb by the same share, so this needs no idea of the note, and no octave can fool it."""
    near, reach = 2, 18
    hz = 70 * 2 ** (np.arange(int(5.6 * STEPS)) / STEPS)
    at = hz * PAD / RATE
    i = at.astype(int)
    rows = comb[:, i] * (1 - (at - i)) + comb[:, i + 1] * (at - i)
    rows = rows - rows.mean(axis=1, keepdims=True)
    rows = rows / (np.linalg.norm(rows, axis=1, keepdims=True) + 1e-9)
    shifts = np.arange(-reach, reach + 1)
    fit = np.zeros((len(rows), len(shifts)))
    before, after = rows[: -2 * near], rows[2 * near :]
    for k, shift in enumerate(shifts):
        a, b = (before[:, : len(hz) - shift], after[:, shift:]) if shift >= 0 else (before[:, -shift:], after[:, :shift])
        fit[near:-near, k] = np.sum(a * b, axis=1)
    kernel = np.hanning(9)[1:-1]
    fit = np.apply_along_axis(lambda line: np.convolve(line, kernel / kernel.sum(), "same"), 0, fit)
    k = np.clip(np.argmax(fit, axis=1), 1, len(shifts) - 2)
    row = np.arange(len(fit))
    left, middle, right = fit[row, k - 1], fit[row, k], fit[row, k + 1]
    bend = left - 2 * middle + right
    peak = shifts[k] + np.where(np.abs(bend) > 1e-9, 0.5 * (left - right) / np.where(np.abs(bend) > 1e-9, bend, 1), 0)
    return peak / (2 * near), np.clip((middle - 0.12) / 0.3, 0.0, 1.0)


def line(x, lowest, highest, stiff=0.035):
    """(times, hz, level): the strongest line in the sound of a motor between two notes, which is what an ear calls its
    note. `level` is 0 where the line is the loudest thing below 700 Hz, and -1 where it is 30 dB weaker."""
    x = np.asarray(x, float)
    frames = max(1, (len(x) + HOP) // HOP)
    padded = np.concatenate([np.zeros(SIZE // 2), x, np.zeros(SIZE)])
    spectrum = np.abs(np.fft.rfft(padded[np.arange(SIZE) + HOP * np.arange(frames)[:, None]] * np.hanning(SIZE), PAD, axis=1))
    scale = PAD / RATE
    db = 20 * np.log10(spectrum[:, : int(1500 * scale)] + 1e-9)
    db = np.clip((db - db[:, int(18 * scale) : int(700 * scale)].max(axis=1, keepdims=True)) / 30, -1, 0)
    hz = lowest * 2 ** (np.arange(int(np.log2(highest / lowest) * STEPS)) / STEPS)
    score = np.zeros((len(db), len(hz)))
    # Its first overtone tells it from a hum.
    for k, weight in ((1, 1.0), (2, 0.3), (3, 0.15)):
        at = np.minimum(hz * k * scale, db.shape[1] - 2)
        i = at.astype(int)
        score += weight * (db[:, i] * (1 - (at - i)) + db[:, i + 1] * (at - i))
    path = _best_path(score, len(hz), stiff)
    level = db[np.arange(len(db)), np.minimum(np.round(hz[path] * scale).astype(int), db.shape[1] - 1)]
    return np.arange(len(db)) * HOP / RATE, _finer(hz[path]), level


def _best_path(score, notes, stiff, reach=7):
    """A motor cannot jump an octave, it can only climb or fall. Fast moves cost far more than slow ones."""
    moves = np.arange(-reach, reach + 1)
    price = stiff * moves**2
    best = score[0].copy()
    came = np.zeros(score.shape, np.int8)
    for t in range(1, len(score)):
        shifted = np.full((len(moves), notes), -1e9)
        for m, move in enumerate(moves):
            if move >= 0:
                shifted[m, move:] = best[: notes - move] - price[m]
            else:
                shifted[m, :move] = best[-move:] - price[m]
        pick = np.argmax(shifted, axis=0)
        came[t] = moves[pick]
        best = shifted[pick, np.arange(notes)] + score[t]
    path = np.zeros(len(score), int)
    path[-1] = int(np.argmax(best))
    for t in range(len(score) - 1, 0, -1):
        path[t - 1] = path[t] - came[t][path[t]]
    return path


def _finer(note):
    """Finer than the grid, and smooth."""
    kernel = np.hanning(15)
    kernel /= kernel.sum()
    return np.exp(np.convolve(np.pad(np.log(note), 7, mode="edge"), kernel, mode="valid"))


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
    path = _best_path(score, len(hz), stiff)
    return np.arange(len(score)) * HOP / RATE, _finer(hz[path]), score[np.arange(len(score)), path]
