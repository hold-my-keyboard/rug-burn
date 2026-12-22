"""Signal tools for the recorded sound library. Needs numpy and ffmpeg, nothing else.

Sounds are float64 arrays shaped [channels, samples] or [samples], at 48 kHz.
"""

import subprocess

import numpy as np

import vorbis

RATE = 48_000
SILENCE = -120.0


# ---- files ----


def load(path, channels=2):
    """Decodes any file to 48 kHz."""
    command = [
        "ffmpeg", "-v", "error", "-nostdin", "-i", str(path),
        "-af", f"aresample={RATE}:resampler=soxr:precision=28",
        "-ac", str(channels), "-f", "f32le", "-",
    ]  # fmt: skip
    data = subprocess.run(command, capture_output=True, check=True).stdout
    return np.frombuffer(data, np.float32).reshape(-1, channels).T.astype(np.float64)


def save_ogg(path, x, quality):
    """Writes Ogg Vorbis with its exact length."""
    vorbis.write(path, np.atleast_2d(x), RATE, quality)


def to_mono(x):
    """One channel for sounds that have a place in the world.

    The middle of the two sides, unless they differ so much that adding them would cancel parts or
    colour the sound like a comb. Then the louder side alone is the cleaner recording.
    """
    if x.ndim == 1:
        return x
    if x.shape[0] == 1:
        return x[0]
    left, right = x
    power_left, power_right = np.mean(left**2), np.mean(right**2)
    if min(power_left, power_right) < 1e-12:
        return left if power_left > power_right else right
    if np.mean(left * right) / np.sqrt(power_left * power_right) > 0.7:
        return (left + right) / 2
    return left if power_left >= power_right else right


# ---- level ----


def db(value):
    return 20 * np.log10(np.maximum(np.abs(value), 1e-6))


def gain(decibels):
    return 10 ** (decibels / 20)


def moving_mean(x, width):
    """Mean over a centred window, same length as x."""
    width = max(1, int(width))
    total = np.cumsum(np.concatenate([[0.0], x]))
    index = np.arange(len(x))
    low = np.clip(index - width // 2, 0, len(x))
    high = np.clip(index - width // 2 + width, 0, len(x))
    return (total[high] - total[low]) / np.maximum(high - low, 1)


def envelope(x, seconds=0.005):
    """Loudness over time: RMS in a short window, in dB."""
    return 10 * np.log10(np.maximum(moving_mean(x**2, seconds * RATE), 1e-12))


def true_peak(x):
    """Highest point of the wave between the samples too, in dBTP."""
    best = 0.0
    chunk, pad = 1 << 16, 256
    for channel in np.atleast_2d(x):
        for start in range(0, len(channel), chunk):
            part = channel[max(0, start - pad) : start + chunk + pad]
            size = len(part)
            padded = np.concatenate([part, np.zeros((-size) % 64 + 64)])
            spectrum = np.fft.rfft(padded)
            wide = np.zeros(2 * len(padded) + 1, complex)
            wide[: len(spectrum)] = spectrum
            fine = np.fft.irfft(wide, 4 * len(padded)) * 4
            best = max(best, np.abs(fine[: 4 * size]).max(initial=0.0))
    return float(db(best))


# ---- filters ----


def _response(sections, size):
    z = np.exp(-2j * np.pi * np.arange(size // 2 + 1) / size)
    h = np.ones_like(z)
    for b, a in sections:
        h *= (b[0] + b[1] * z + b[2] * z**2) / (a[0] + a[1] * z + a[2] * z**2)
    return h


def filtered(x, sections, wrap=False):
    """Runs biquads forward in time, computed in the frequency domain.

    `wrap` treats x as an endless loop, so a filtered loop still fits its own start.
    """
    x = np.asarray(x)
    if x.ndim == 2:
        return np.stack([filtered(c, sections, wrap) for c in x])
    size = len(x) if wrap else _fast_size(len(x) + RATE)
    return np.fft.irfft(np.fft.rfft(x, size) * _response(sections, size), size)[: len(x)]


def _fast_size(n):
    size = 1
    while size < n:
        size *= 2
    return min((size * f // 8 for f in (5, 6, 8) if size * f // 8 >= n), default=size)


def _bell(hz, q):
    w = 2 * np.pi * hz / RATE
    return np.cos(w), np.sin(w) / (2 * q)


def highpass(hz, q=0.7071):
    c, alpha = _bell(hz, q)
    return [(((1 + c) / 2, -(1 + c), (1 + c) / 2), (1 + alpha, -2 * c, 1 - alpha))]


def lowpass(hz, q=0.7071):
    c, alpha = _bell(hz, q)
    return [(((1 - c) / 2, 1 - c, (1 - c) / 2), (1 + alpha, -2 * c, 1 - alpha))]


def peaking(hz, decibels, q=1.0):
    c, alpha = _bell(hz, q)
    a = 10 ** (decibels / 40)
    return [((1 + alpha * a, -2 * c, 1 - alpha * a), (1 + alpha / a, -2 * c, 1 - alpha / a))]


def shelf(hz, decibels, high):
    c, alpha = _bell(hz, 0.7071)
    a = 10 ** (decibels / 40)
    root = 2 * np.sqrt(a) * alpha
    s = -1 if high else 1
    b = (
        a * ((a + 1) - s * (a - 1) * c + root),
        s * 2 * a * ((a - 1) - s * (a + 1) * c),
        a * ((a + 1) - s * (a - 1) * c - root),
    )
    d = (
        (a + 1) + s * (a - 1) * c + root,
        -s * 2 * ((a - 1) + s * (a + 1) * c),
        (a + 1) + s * (a - 1) * c - root,
    )
    return [(b, d)]


def cleaned(x, depth, size=2048):
    """Turns the steady noise under a take down by up to `depth` dB and keeps what stands out from it, like a bird over
    a breeze. The noise is what every frequency has in its quieter moments."""
    hop, bins = size // 4, 5
    window = np.sin(np.pi * (np.arange(size) + 0.5) / size)
    padded = np.pad(x, (size, 2 * size))
    count = (len(padded) - size) // hop + 1
    index = np.arange(size) + hop * np.arange(count)[:, None]
    spectra = np.fft.rfft(padded[index] * window, axis=1)
    power = np.abs(spectra) ** 2
    power = np.stack([moving_mean(row, bins) for row in power])
    power = np.stack([moving_mean(column, 3) for column in power.T], axis=1)
    noise = np.percentile(power[4:-8], 25, axis=0) * 3.0
    keep = np.clip(1 - noise / np.maximum(power, 1e-20), gain(-depth), 1.0)
    # Changes from frame to frame would twitter.
    keep = np.stack([moving_mean(column, 3) for column in keep.T], axis=1)
    pieces = np.fft.irfft(spectra * keep, size, axis=1) * window
    out = np.zeros(len(padded))
    for start, piece in zip(index[:, 0], pieces):
        out[start : start + size] += piece
    return out[size : size + len(x)] / 2


# ---- loudness, ITU-R BS.1770 ----

_K_WEIGHT = [
    ((1.53512485958697, -2.69169618940638, 1.19839281085285), (1.0, -1.69065929318241, 0.73248077421585)),
    ((1.0, -2.0, 1.0), (1.0, -1.99004745483398, 0.99007225036621)),
]
_BLOCK = 0.4


def _block_power(x, hop):
    x = np.atleast_2d(x)
    weighted = np.sum(filtered(x, _K_WEIGHT) ** 2, axis=0)
    size = int(_BLOCK * RATE)
    if len(weighted) < size:
        weighted = np.concatenate([weighted, np.zeros(size - len(weighted))])
    total = np.cumsum(np.concatenate([[0.0], weighted]))
    starts = np.arange(0, len(weighted) - size + 1, max(1, int(hop * RATE)))
    return (total[starts + size] - total[starts]) / size


def _lufs(power):
    return -0.691 + 10 * np.log10(np.maximum(power, 1e-12))


def loudness_steady(x):
    """Integrated loudness (LUFS) with the usual gates. For loops, music and long lines."""
    power = _block_power(x, 0.1)
    keep = power[_lufs(power) > -70]
    if len(keep) == 0:
        return SILENCE
    keep = keep[_lufs(keep) > _lufs(keep.mean()) - 10]
    return float(_lufs(keep.mean()))


def loudness_burst(x):
    """The loudest 0.4 seconds (LUFS). For hits and shots; shorter sounds count as padded with silence."""
    return float(_lufs(_block_power(x, 0.01).max()))


# ---- shaping ----


def fade_in(x, seconds):
    n = min(x.shape[-1], int(seconds * RATE))
    y = x.copy()
    y[..., :n] *= 0.5 - 0.5 * np.cos(np.pi * (np.arange(n) + 0.5) / max(n, 1))
    return y


def fade_out(x, seconds):
    n = min(x.shape[-1], int(seconds * RATE))
    y = x.copy()
    if n:
        y[..., -n:] *= 0.5 + 0.5 * np.cos(np.pi * (np.arange(n) + 0.5) / n)
    return y


def limit(x, ceiling, look=0.0015, release=0.06, wrap=False):
    """Turns down only what sticks out above `ceiling` (dB), before it happens, without a click."""
    x2 = np.atleast_2d(x)
    top = gain(ceiling)
    level = np.max(np.abs(x2), axis=0)
    if level.max(initial=0.0) <= top:
        return x
    need = np.minimum(1.0, top / np.maximum(level, 1e-9))
    pad = int(0.25 * RATE)
    need = np.pad(need, pad, mode="wrap" if wrap and len(need) > pad else "edge")
    reach = int(look * RATE)
    hold = need.copy()
    step = 1
    while step <= reach:  # sliding minimum in both directions, doubling the reach
        shifted_back = np.concatenate([hold[step:], np.ones(step)])
        shifted_on = np.concatenate([np.ones(step), hold[:-step]])
        hold = np.minimum(hold, np.minimum(shifted_back, shifted_on))
        step *= 2
    # Come back slowly: the release is an exponential towards 1, taken block by block.
    block = 24
    blocks = np.minimum.reduceat(hold, np.arange(0, len(hold), block))
    keep = np.exp(-block / RATE / release)
    smooth = np.empty_like(blocks)
    state = 1.0
    for i, value in enumerate(blocks):
        state = min(value, 1 - (1 - state) * keep)
        smooth[i] = state
    slow = np.repeat(smooth, block)[: len(hold)]
    # Every value within `reach` already allows for the peak, so this mean cannot let it through.
    curve = moving_mean(np.minimum(hold, slow), max(3, reach))
    y = x2 * curve[pad:-pad]
    y = np.clip(y, -top, top)
    return y if np.ndim(x) == 2 else y[0]


def centred(x):
    """Takes the average out of a short sound without moving its silent ends."""
    n = x.shape[-1]
    window = np.sin(np.pi * (np.arange(n) + 0.5) / n) ** 2
    return x - window * (x.sum(axis=-1, keepdims=True) / window.sum())


def resampled(x, factor):
    """Plays x `factor` times faster (pitch goes up with it). Band-limited."""
    if abs(factor - 1) < 1e-6:
        return x
    n = x.shape[-1]
    out = int(round(n / factor))
    pad = 2048
    padded = np.pad(np.atleast_2d(x), ((0, 0), (pad, pad)))
    if factor > 1:  # keep what would fold back out
        padded = brickwall(padded, 0.5 * RATE / factor * 0.96)
    position = pad + np.arange(out) * factor
    y = np.stack([sinc_read(c, position) for c in padded])
    return y if np.ndim(x) == 2 else y[0]


def brickwall(x, hz):
    x = np.atleast_2d(x)
    n = x.shape[-1]
    f = np.fft.rfftfreq(n, 1 / RATE)
    mask = np.clip((hz * 1.04 - f) / (hz * 0.04), 0, 1)
    return np.fft.irfft(np.fft.rfft(x) * mask, n)


def sinc_read(x, position, taps=32):
    """Reads x at fractional positions."""
    base = np.floor(position).astype(np.int64)
    frac = position - base
    out = np.zeros(len(position))
    window_width = taps // 2
    for k in range(-window_width + 1, window_width + 1):
        t = k - frac
        weight = np.sinc(t) * (0.5 + 0.5 * np.cos(np.pi * np.clip(t / window_width, -1, 1)))
        out += weight * x[np.clip(base + k, 0, len(x) - 1)]
    return out


# ---- spectrum ----


def spectrogram(x, size=2048, hop=512):
    """Power in dB, [frequency, time], and the frequencies."""
    if len(x) < size:
        x = np.pad(x, (0, size - len(x)))
    window = np.hanning(size)
    count = 1 + (len(x) - size) // hop
    index = np.arange(size) + hop * np.arange(count)[:, None]
    power = np.abs(np.fft.rfft(x[index] * window, axis=1)) ** 2 / np.sum(window) ** 2 * 4
    return 10 * np.log10(np.maximum(power.T, 1e-14)), np.fft.rfftfreq(size, 1 / RATE)


def bands(x, per_octave=3, low=40.0, high=18_000.0):
    """Average level per band in dB: the colour of a sound in a few numbers."""
    size = min(max(len(x), 2048), 1 << 17)
    power, freq = spectrogram(x, size=min(size, 8192), hop=min(size, 8192) // 2)
    mean = np.mean(10 ** (power / 10), axis=1)
    edges = low * 2 ** (np.arange(0, int(np.log2(high / low) * per_octave) + 2) / per_octave)
    total = np.cumsum(np.concatenate([[0.0], mean]))
    at = np.interp(edges, np.concatenate([freq, [freq[-1] * 1.01]]), total)
    return 10 * np.log10(np.maximum(np.diff(at), 1e-14)), np.sqrt(edges[:-1] * edges[1:])
