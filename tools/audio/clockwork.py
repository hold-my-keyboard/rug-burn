"""A clockwork motor at any speed, put together from the single ticks of one recording.

No take held a steady tick rate, but one of a toy running down has some thirty clean ticks. Laid out at an exact rate
over the whir of the same kind of toy they make four loops that are one and the same motor.
"""

import numpy as np

import dsp
from takes import Shelf

RATE = dsp.RATE
SECONDS = 4.0
TICK = 0.05


def ticks(raw, strikes):
    """The clean ticks of a take, all equally loud, from dull to bright."""
    x = dsp.filtered(dsp.to_mono(raw), dsp.highpass(120), False)
    found = strikes(x)
    result = []
    for start, end, peak in found:
        if peak < found[0][2] - 9 or end - start < 0.02 * RATE:
            continue
        piece = x[max(0, start - 24) : min(end, start + int(TICK * RATE))].copy()
        piece = dsp.fade_out(dsp.fade_in(piece, 0.0005), min(0.02, len(piece) / RATE * 0.6))
        piece = np.pad(piece, (0, int(TICK * RATE) + 32 - len(piece)))
        result.append(piece / np.sqrt(np.sum(piece**2)))
    freq = np.fft.rfftfreq(len(result[0]), 1 / RATE)
    power = np.abs(np.fft.rfft(result)) ** 2
    bright = (power * freq).sum(axis=1) / power.sum(axis=1)
    # A knock against the table would be heard again and again.
    deep = 10 * np.log10(power[:, freq < 700].sum(axis=1) / power.sum(axis=1))
    return [result[i] for i in np.argsort(bright) if deep[i] < np.median(deep) + 4]


def running(raw, strikes, rate, bed, bed_level):
    """An endless loop [1, samples] that ticks `rate` times a second. `bed`: id of the take with the whir."""
    found = ticks(raw, strikes)
    dull, bright = found[: len(found) // 2], found[len(found) // 2 :]
    random = np.random.default_rng(64)
    # Two teeth of the escapement take turns, and one turn of the wheel has eight.
    count = round(SECONDS * rate / 8) * 8
    frames = round(count / rate * RATE)
    wheel = 10 ** (random.uniform(-2.0, 0.0, 8) / 20)
    loop = np.zeros(frames)
    for i in range(count):
        choice = (dull, bright)[i % 2]
        tick = choice[random.integers(len(choice))] * wheel[i % 8] * 10 ** (random.uniform(-0.8, 0.8) / 20)
        at = int(round((i + random.uniform(-0.012, 0.012)) * RATE / rate))
        np.add.at(loop, np.arange(at, at + len(tick)) % frames, tick)
    whir = dsp.filtered(dsp.to_mono(Shelf().wave(bed)), dsp.highpass(200), False)
    blend = int(0.4 * RATE)
    begin = max(0, (len(whir) - frames - blend) // 2)
    part = whir[begin : begin + frames + blend]
    ramp = np.sin((np.arange(blend) + 0.5) / blend * np.pi / 2)
    body = part[:frames].copy()
    body[:blend] = body[:blend] * ramp + part[frames : frames + blend] * ramp[::-1]
    body *= np.sqrt(np.mean(loop**2) / np.mean(body**2)) * dsp.gain(bed_level)
    # Begin in the quiet between two ticks.
    return np.roll(loop + body, round(0.4 * RATE / rate))[None, :]
