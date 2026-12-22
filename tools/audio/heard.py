#!/usr/bin/env python3
"""Which recordings can be heard in a match?

    rug_burn --offscreen --fixed-step --mute --sound MATCH.wav ...
    tools/audio/heard.py MATCH.wav [NAME_PART ...]

Lays every file of the library over the recording of the match at every moment and prints where it fits: 1.00 means
that nothing else was to be heard there, chance stays below about 0.1. Finds what the mixer plays at its own speed
(announcer, music, interface, signals). Motors and tyres are played at changing speeds and cannot be found this way.
"""

import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

import dsp
import vorbis
from manifest import ASSETS, read_manifest

RATE = dsp.RATE
SURE = 0.2
# Long files are looked for in pieces.
PIECE = 6 * RATE


def prepared(x):
    """Only what lies between 150 Hz and 7 kHz, made flatter, so that a bass or a hum does not fit everywhere."""
    size = dsp._fast_size(len(x) + RATE)
    freq = np.fft.rfftfreq(size, 1 / RATE)
    shape = np.clip(np.log2(np.maximum(freq, 1) / 150) + 0.5, 0, 1) * np.clip(np.log2(7000 / np.maximum(freq, 1)) + 0.5, 0, 1)
    return np.fft.irfft(np.fft.rfft(x, size) * shape * np.sqrt(freq / 1000), size)[: len(x)]


def _open(path):
    global MATCH, SPECTRUM, SIZE, ENERGY
    MATCH = prepared(dsp.to_mono(dsp.load(path)))
    SIZE = dsp._fast_size(len(MATCH) + PIECE)
    SPECTRUM = np.fft.rfft(MATCH, SIZE)
    ENERGY = np.concatenate([[0.0], np.cumsum(MATCH**2)])


def look(job):
    name, file = job
    whole = prepared(dsp.to_mono(vorbis.read(ASSETS / file)))
    best = (0.0, 0.0, 0.0)
    for start in range(0, max(1, len(whole) - RATE // 5), PIECE):
        x = whole[start : start + PIECE]
        if len(x) < RATE // 5 or len(x) >= len(MATCH):
            continue
        fit = np.fft.irfft(SPECTRUM * np.conj(np.fft.rfft(x, SIZE)), SIZE)[: len(MATCH) - len(x)]
        there = ENERGY[len(x) : len(MATCH)] - ENERGY[: len(MATCH) - len(x)]
        # Where the match is almost silent anything would fit.
        floor = ENERGY[-1] / len(MATCH) * len(x) * 1e-3
        fit = np.abs(fit) / np.sqrt(np.maximum(there, floor) * np.sum(x**2))
        i = int(np.argmax(fit))
        best = max(best, (float(fit[i]), i / RATE, start / RATE))
    return name, file, *best


def main():
    path, *parts = sys.argv[1:]
    parts = parts or ["voice/", "music/", "game/", "ui/"]
    jobs = [
        (name, take["file"])
        for name, entry in read_manifest().items()
        if any(part in name for part in parts)
        for take in entry["takes"]
    ]
    with ProcessPoolExecutor(6, initializer=_open, initargs=(path,)) as pool:
        found = sorted(pool.map(look, jobs, chunksize=4), key=lambda f: f[3])
    sure = [f for f in found if f[2] >= SURE]
    for name, file, fit, at, inside in sure:
        print(f"{at:7.2f} s  {fit:.2f}  {file}{f' from {inside:.0f} s on' if inside else ''}")
    rest = max((f[2] for f in found if f[2] < SURE), default=0.0)
    print(f"{len(sure)} of {len(jobs)} files heard in {Path(path).name}; the best of the others fits {rest:.2f}")


if __name__ == "__main__":
    main()
