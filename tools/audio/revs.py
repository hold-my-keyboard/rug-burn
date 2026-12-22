#!/usr/bin/env python3
"""Every motor from idle to the top in one picture, blended from its four loops the way the game's mixer does it.

    tools/audio/revs.py OUT.png [SLUG ...]

The speed climbs from the left to the right, the spectrum runs from 30 Hz at the bottom to 8 kHz at the top. In a good
motor all lines rise. A line that falls or steps down where two loops meet means that one of them has a wrong `hz`.
"""

import sys

import numpy as np

import dsp
import sheet
import vorbis
from manifest import ASSETS, read_manifest

RATE = 48_000
WIDE, HIGH = 480, 240


def sweep(loops, seconds=7.0):
    """`loops`: (hz, wave) slow to fast. The numbers are those of crates/sound_gen/src/live/motor.rs."""
    slowest, fastest = loops[0][0], loops[-1][0]
    top = np.clip(fastest * 1.18, slowest * 3.2, slowest * 7.5)
    n = int(seconds * RATE)
    hz = np.linspace(slowest, top, n)
    out = np.zeros(n)
    notes = np.array([h for h, _ in loops])
    above = np.searchsorted(notes, hz, side="right")
    for i, (note, wave) in enumerate(loops):
        gain = np.zeros(n)
        for upper in range(1, len(loops)):
            here = above == upper
            t = np.log(hz / notes[upper - 1]) / np.log(notes[upper] / notes[upper - 1])
            s = np.clip((t - 0.15) / 0.7, 0, 1)
            angle = s * s * (3 - 2 * s) * np.pi / 2
            if i == upper - 1:
                gain[here] = np.cos(angle[here])
            elif i == upper:
                gain[here] = np.sin(angle[here])
        if i == len(loops) - 1:
            gain[above >= len(loops)] = 1.0
        position = np.cumsum(np.clip(hz / note, 0.55, 1.9)) % len(wave)
        level = np.sqrt(np.mean(wave**2)) + 1e-9
        out += gain * np.interp(position, np.arange(len(wave) + 1), np.append(wave, wave[0])) / level
    return out, hz


def picture(title, x):
    cell = np.zeros((HIGH + 14, WIDE, 3))
    sheet.write(cell, 1, 0, title, (255, 225, 130))
    size = 8192
    hop = (len(x) - size) // WIDE
    window = np.hanning(size)
    power = np.stack([np.abs(np.fft.rfft(x[i * hop : i * hop + size] * window)) ** 2 for i in range(WIDE)], axis=1)
    freq = np.arange(power.shape[0]) * RATE / size
    edges = 30 * (8000 / 30) ** (np.arange(HIGH + 1) / HIGH)
    level = np.empty((HIGH, WIDE))
    for row in range(HIGH):
        a, b = np.searchsorted(freq, edges[row : row + 2])
        level[HIGH - 1 - row] = 10 * np.log10(power[a : max(b, a + 1)].max(axis=0) + 1e-9)
    # Against the usual level of its height, or the lows would hide everything.
    level -= dsp.moving_mean(np.median(level, axis=1), 41)[:, None]
    cell[14:] = sheet.heat((level + 6) / 30)
    return cell


def main():
    out, *slugs = sys.argv[1:]
    manifest = read_manifest()
    slugs = slugs or sorted({n.split("/")[1] for n in manifest if n.startswith("engine/") and n.endswith("/idle")})
    cells = []
    for slug in slugs:
        takes = [manifest[f"engine/{slug}/{speed}"]["takes"][0] for speed in ("idle", "low", "mid", "high")]
        loops = sorted(((t["hz"], vorbis.read(ASSETS / t["file"])[0]) for t in takes), key=lambda l: l[0])
        x, _ = sweep(loops)
        cells.append(picture(f"{slug}  {' '.join(f'{hz:.0f}' for hz, _ in loops)} Hz", x))
    columns = 3
    while len(cells) % columns:
        cells.append(np.zeros_like(cells[0]))
    rows = [np.concatenate(cells[i : i + columns], axis=1) for i in range(0, len(cells), columns)]
    sheet.save_png(out, np.concatenate(rows))


if __name__ == "__main__":
    main()
