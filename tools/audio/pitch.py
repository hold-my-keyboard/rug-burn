"""The note of a motor: follows it through a take, finds the stretch where it holds, and takes the wobble out."""

from dataclasses import dataclass

import numpy as np

import dsp

RATE = dsp.RATE
HARMONICS = 14
# Steps of the search, per octave.
FINE = 120


@dataclass
class Run:
    """A stretch of a take with a steady note."""

    start: int
    end: int
    hz: float
    # Standard deviation of the note as a share.
    wobble: float
    # How far its harmonics stand out of the noise between them, dB.
    clear: float
    times: np.ndarray
    notes: np.ndarray


def follow(x, low, high):
    """The note between `low` and `high` Hz over the time of a take: (sample positions, Hz, clearness in dB)."""
    size = 1 << int(np.clip(np.ceil(np.log2(RATE / low * 9)), 13, 15))
    size = min(size, 1 << int(np.log2(max(len(x), 2))))
    hop = RATE // 25
    power, freq = dsp.spectrogram(x, size, hop)
    # Lines against what lies between them: above the median of the surroundings.
    width = max(7, int(1.6 * low / freq[1]))
    trend = np.stack([dsp.moving_mean(column, width) for column in power.T], axis=1)
    lines = np.clip(power - trend, -4, 22)
    steps = np.geomspace(low, high, int(np.log2(high / low) * FINE) + 1)
    score = np.zeros((len(steps), lines.shape[1]))
    total = 0.0
    for k in range(1, HARMONICS + 1):
        at = steps * k / freq[1]
        if at[-1] >= len(freq) - 2:
            break
        i = at.astype(int)
        part = (at - i)[:, None]
        weight = 1 / np.sqrt(k)
        score += weight * (lines[i] * (1 - part) + lines[i + 1] * part)
        total += weight
    score /= total
    # The best path through the scores: a note may move, but not jump.
    best = score[:, 0].copy()
    back = np.zeros(score.shape, dtype=int)
    reach = 6
    index = np.arange(len(steps))
    for t in range(1, score.shape[1]):
        options = np.full((2 * reach + 1, len(steps)), -np.inf)
        for d in range(-reach, reach + 1):
            source = index + d
            ok = (source >= 0) & (source < len(steps))
            options[d + reach, ok] = best[source[ok]] - 0.12 * abs(d)
        pick = np.argmax(options, axis=0)
        back[:, t] = np.clip(index + pick - reach, 0, len(steps) - 1)
        best = options[pick, index] + score[:, t]
    path = np.zeros(score.shape[1], dtype=int)
    path[-1] = int(np.argmax(best))
    for t in range(score.shape[1] - 1, 0, -1):
        path[t - 1] = back[path[t], t]
    times = np.arange(score.shape[1]) * hop + size // 2
    return times, steps[path], score[path, np.arange(score.shape[1])]


def steady_run(x, note, wide=0.5):
    """The best stretch of a take whose note stays put, near `note` Hz (within `wide` octaves). None without one."""
    low, high = note * 2**-wide, note * 2**wide
    times, notes, clear = follow(x, low, high)
    env = dsp.envelope(x, 0.15)[np.minimum(times, len(x) - 1)]
    loud = np.percentile(env, 95)
    best = None
    count = len(times)
    shortest = 30  # 1.2 s
    for length in range(shortest, count + 1, 6):
        for start in range(0, count - length + 1, 3):
            part = slice(start, start + length)
            middle = np.median(notes[part])
            drift = np.std(notes[part]) / middle
            if drift > 0.05:
                continue
            level = np.percentile(env[part], 95) - np.percentile(env[part], 5)
            quiet = loud - np.median(env[part])
            if level > 9:
                continue
            seconds = length / 25
            worth = (
                float(np.mean(clear[part]))
                + 1.6 * np.log2(min(seconds, 5.0))
                - drift * 60
                - max(0.0, level - 3) * 0.35
                - max(0.0, quiet - 6) * 0.15
                - abs(np.log2(middle / note)) * 2.0
            )
            if best is None or worth > best[0]:
                best = (worth, start, start + length, middle, drift)
    if best is None:
        return None
    _, a, b, middle, drift = best
    half = RATE // 50
    return Run(
        max(0, int(times[a]) - half), min(len(x), int(times[b - 1]) + half), float(middle), float(drift),
        float(np.mean(clear[a:b])), times[a:b], notes[a:b],
    )  # fmt: skip


def steadied(x, note, wide=0.5):
    """The steady stretch of a take with the wobble of its note taken out.

    x is [channels, samples]. Returns (wave, note in Hz, Run) or None.
    """
    mix = x.mean(axis=0)
    run = steady_run(mix, note, wide)
    if run is None:
        return None
    piece = x[:, run.start : run.end]
    times = run.times - run.start
    smooth = np.convolve(np.pad(run.notes, 3, mode="edge"), np.ones(7) / 7, "valid")
    middle = float(np.median(smooth))
    if run.wobble > 0.002:
        # Read the wave at a speed that keeps the note at its middle.
        n = piece.shape[1]
        speed = np.interp(np.arange(n), times, middle / smooth)
        position = np.concatenate([[0.0], np.cumsum(speed)[:-1]])
        position = position[position < n - 1]
        piece = np.stack([dsp.sinc_read(channel, position) for channel in piece])
    return piece, refine(piece.mean(axis=0), middle), run


def refine(x, f0):
    """Sharpens a note by comparing the wave with itself more and more turns later."""
    y = dsp.brickwall(x, min(3000, max(600, f0 * 10)))[0]
    period = RATE / f0
    for turns in (3, 8, 20):
        lag = period * turns
        if lag * 2 > len(y):
            break
        reach = max(2, int(period * 0.03 * turns)) if turns == 3 else max(2, int(period * 0.25))
        lags = np.arange(int(lag) - reach, int(lag) + reach + 2)
        n = min(len(y) - int(lags[-1]) - 1, RATE * 4)
        size = dsp._fast_size(n + int(lags[-1]) + 2)
        a = np.fft.rfft(y[:n], size)
        b = np.fft.rfft(y[: n + int(lags[-1])], size)
        cross = np.fft.irfft(b * np.conj(a), size)[lags]
        i = int(np.argmax(cross))
        if i in (0, len(cross) - 1):
            break
        left, middle, right = cross[i - 1 : i + 2]
        shift = 0.5 * (left - right) / (left - 2 * middle + right - 1e-12)
        period = (lags[i] + shift) / turns
    return float(RATE / period)
