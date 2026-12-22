"""Makes a clean recording hit like an arcade machine: more snap, a bass that drops, and overdrive.

A generator gives polite recordings. These steps are what a sound designer does to them by hand, in this order; every one
is an option of the catalogue (see `cut.py`) and works on a finished cut, so the levels are dB against its loudest moment:

    snap      dB: lifts the first hundredth of a second out of what follows
    crack     (dB, Hz): a click of noise around that frequency right at the start
    boom      (from Hz, to Hz, seconds, dB): a bass that falls, with harmonics so that small speakers show it too
    scoop     dB: takes the mud between 220 and 520 Hz down
    bright    dB: lifts everything above 3 kHz
    grit      dB: pushes the whole sound into a soft ceiling; bass and the rest bend apart, so neither rattles the other
    sampler   Hz: the worn edge of an old sampler at this rate, mixed under the clean sound
"""

import numpy as np

import dsp

RATE = dsp.RATE
OPTIONS = ("snap", "crack", "boom", "scoop", "bright", "grit", "sampler")
# Where the overdrive splits bass from the rest, Hz.
SPLIT = 170.0


def wanted(options):
    return any(name in options for name in OPTIONS)


def forged(x, options, wrap=False, seed=64):
    """`x` is one channel or [channels, samples]. `wrap` keeps a loop a loop: no snap, no bass, no crack there."""
    if x.ndim == 2:
        return np.stack([forged(side, options, wrap, seed) for side in x])
    top = loudest(x)
    if top < 1e-6:
        return x
    x = x / top
    if not wrap:
        if "snap" in options:
            x = _snapped(x, options["snap"])
        hit = int(np.argmax(dsp.envelope(x, 0.003)))
        if "crack" in options:
            x = _cracked(x, hit, *options["crack"], seed)
        if "boom" in options:
            x = _boomed(x, hit, *options["boom"])
    sections = []
    if "scoop" in options:
        sections += dsp.peaking(340, -options["scoop"], 0.9)
    if "bright" in options:
        sections += dsp.shelf(3000, options["bright"], high=True)
    if sections:
        x = dsp.filtered(x, sections, wrap)
    if "sampler" in options:
        x = x + 0.5 * sampled(x, options["sampler"])
    if "grit" in options:
        x = driven(x, options["grit"], wrap)
    return x * top


def loudest(x, seconds=0.05):
    """The level of the loudest moment, as a factor."""
    return float(np.sqrt(dsp.moving_mean(x**2, seconds * RATE).max()))


def _snapped(x, decibels):
    """What rises faster than a slow follower can keep up with is the attack: that part gets louder."""
    fast, slow = dsp.envelope(x, 0.002), dsp.envelope(x, 0.045)
    late = np.concatenate([np.full(int(0.012 * RATE), slow[0]), slow])[: len(x)]
    rising = np.clip((fast - late) / 18, 0, 1)
    return x * dsp.gain(dsp.moving_mean(rising, 0.002 * RATE) * decibels)


def _cracked(x, hit, decibels, hz, seed):
    n = min(len(x) - hit, int(0.05 * RATE))
    if n < 200:
        return x
    noise = np.random.default_rng(seed).standard_normal(n + 512)
    noise = dsp.filtered(noise, dsp.highpass(hz * 0.6) + dsp.lowpass(min(hz * 1.9, 19_000)))[256 : 256 + n]
    time = np.arange(n) / RATE
    click = noise / np.sqrt(np.mean(noise**2)) * np.exp(-time / 0.0045) * np.minimum(time / 0.0003, 1)
    begin = max(0, hit - int(0.002 * RATE))
    x = x.copy()
    x[begin : begin + n] += click * dsp.gain(decibels)
    return x


def _boomed(x, hit, start, end, seconds, decibels):
    n = int((seconds * 1.6 + 0.05) * RATE)
    time = np.arange(n) / RATE
    pitch = end + (start - end) * np.exp(-time / (0.22 * seconds))
    wave = np.sin(2 * np.pi * np.cumsum(pitch) / RATE)
    shape = np.minimum(time / 0.004, 1) * np.exp(-((time / seconds) ** 1.6) * 2.6)
    # Bent, so that its overtones carry the note where a small speaker cannot reach.
    bass = np.tanh(2.2 * wave * shape) * np.minimum(1, shape * 6)
    bass = bass / loudest(bass) * dsp.gain(decibels)
    begin = max(0, hit - int(0.004 * RATE))
    y = np.zeros(max(len(x), begin + n))
    y[: len(x)] = x
    y[begin : begin + n] += bass
    return y


def sampled(x, rate):
    """Held samples and eight bits, as a machine of 1990 would play it."""
    step = max(1, round(RATE / rate))
    held = np.repeat(x[::step], step)[: len(x)]
    top = np.abs(held).max() + 1e-9
    return np.round(held / top * 96) / 96 * top


def driven(x, decibels, wrap=False):
    """Overdrive: bass and the rest bend apart from each other."""
    low = dsp.filtered(dsp.filtered(x, dsp.lowpass(SPLIT), wrap)[::-1], dsp.lowpass(SPLIT), wrap)[::-1]
    high = x - low
    push = dsp.gain(decibels)
    return _ceiling(low * push) * 0.95 + _ceiling(high * push)


def _ceiling(x):
    """tanh at four times the rate: at the usual one its overtones would fold back as whistles."""
    n = len(x)
    size = dsp._fast_size(n + 512)
    spectrum = np.fft.rfft(x, size)
    wide = np.zeros(2 * size + 1, complex)
    wide[: len(spectrum)] = spectrum
    fine = np.tanh(np.fft.irfft(wide, 4 * size) * 4)
    back = np.fft.rfft(fine)[: size // 2 + 1] / 4
    return np.fft.irfft(back, size)[:n]
