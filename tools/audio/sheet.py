#!/usr/bin/env python3
"""Pictures of many sounds at once: wave on top, spectrum below, numbers above.

    tools/audio/sheet.py OUT.png raw  NAME_PART [NAME_PART ...]   all takes of these sounds
    tools/audio/sheet.py OUT.png done NAME_PART [NAME_PART ...]   the finished files
    tools/audio/sheet.py OUT.png files FILE [FILE ...]
    tools/audio/sheet.py OUT.png notes NAME_PART [NAME_PART ...]  raw takes from 0 to 700 Hz, for motors

Nobody can listen while this library is made, so this and the numbers of cut.py are how takes are judged. The
spectrum runs from 30 Hz at the bottom to 20 kHz at the top, one line per octave from 62 Hz.
"""

import struct
import subprocess
import sys
import zlib
from pathlib import Path

import numpy as np

import dsp
from takes import Shelf

CELL_W, WAVE_H, SPEC_H, TEXT_H = 300, 34, 96, 26
GAP = 6
COLUMNS = 5
_GLYPHS = {}


def glyphs(size=11):
    """A strip of letters drawn once by ffmpeg."""
    if not _GLYPHS:
        letters = "".join(chr(c) for c in range(32, 127))
        width = 7
        font = subprocess.run(["fc-match", "-f", "%{file}", "monospace"], capture_output=True, text=True).stdout
        filters = ",".join(
            f"drawtext=fontfile='{font}':expansion=none:fontsize={size}:fontcolor=white:x={i * width}:y_align=font:y=0:text='{_escape(c)}'"
            for i, c in enumerate(letters)
            if c != " "
        )
        size_px = f"{len(letters) * width}x13"
        command = ["ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"color=black:s={size_px}", "-vf", filters]
        raw = subprocess.run(
            command + ["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "gray", "-"], capture_output=True, check=True
        ).stdout
        strip = np.frombuffer(raw, np.uint8).reshape(13, -1)
        for i, c in enumerate(letters):
            _GLYPHS[c] = strip[:, i * width : (i + 1) * width]
    return _GLYPHS


def _escape(c):
    return {"'": "'\\''", "\\": "\\\\\\\\", ":": "\\:", ",": "\\,", ";": "\\;", "%": "\\%"}.get(c, c)


def write(image, x, y, text, color=(235, 235, 235)):
    letters = glyphs()
    for i, c in enumerate(text[: CELL_W // 7]):
        g = letters.get(c, letters["?"])[:, :, None] / 255.0
        spot = image[y : y + 13, x + i * 7 : x + i * 7 + 7]
        spot[:] = spot * (1 - g) + np.array(color) * g


def heat(v):
    """Dark blue over red to yellow, v in 0..1."""
    v = np.clip(v, 0, 1)
    stops = np.array([[4, 6, 18], [40, 20, 90], [150, 35, 100], [235, 95, 50], [252, 200, 80], [255, 255, 230]])
    at = v * (len(stops) - 1)
    low = np.minimum(at.astype(int), len(stops) - 2)
    part = (at - low)[..., None]
    return stops[low] * (1 - part) + stops[low + 1] * part


def draw_notes(x, lines, top_hz=700):
    """One cell with the harmonics of a motor: linear from 0 Hz at the bottom, one line every 100 Hz."""
    cell = np.zeros((TEXT_H + 200, CELL_W, 3))
    for i, line in enumerate(lines[:2]):
        write(cell, 1, i * 13, line, (255, 225, 130) if i == 0 else (190, 200, 210))
    size = 1 << 14
    power, freq = dsp.spectrogram(x, size, max(256, (len(x) - size) // CELL_W))
    rows = np.searchsorted(freq, np.linspace(0, top_hz, 200))
    column = np.linspace(0, power.shape[1] - 1, CELL_W).astype(int)
    grid = power[rows][:, column]
    # Take the slope of the spectrum out, so that high harmonics show as well as low ones.
    grid = grid - dsp.moving_mean(np.percentile(grid, 60, axis=1), 40)[:, None]
    picture = heat((grid + 8) / 38)
    picture[(np.arange(0, top_hz, 100) / top_hz * 199).astype(int)] += 25
    cell[TEXT_H:] = picture[::-1]
    return cell


def draw(x, lines, seconds=None):
    """One cell. `seconds` fixes the time scale, else the sound fills the cell."""
    cell = np.zeros((TEXT_H + WAVE_H + SPEC_H, CELL_W, 3))
    for i, line in enumerate(lines[:2]):
        write(cell, 1, i * 13, line, (255, 225, 130) if i == 0 else (190, 200, 210))
    span = int((seconds or len(x) / dsp.RATE) * dsp.RATE)
    y = np.zeros(max(span, 1))
    y[: min(span, len(x))] = x[:span]
    edges = np.linspace(0, len(y), CELL_W + 1).astype(int)
    peak = np.abs(y).max() + 1e-9
    middle = TEXT_H + WAVE_H // 2
    for c in range(CELL_W):
        part = y[edges[c] : max(edges[c + 1], edges[c] + 1)]
        top, low = part.max() / peak, part.min() / peak
        cell[int(middle - top * (WAVE_H // 2 - 1)) : int(middle - low * (WAVE_H // 2 - 1)) + 1, c] = (120, 200, 140)
    size = 2048
    hop = max(64, len(y) // (CELL_W * 2))
    power, freq = dsp.spectrogram(np.concatenate([np.zeros(size // 2), y, np.zeros(size // 2)]), size, hop)
    rows = 30 * (20_000 / 30) ** (np.arange(SPEC_H) / (SPEC_H - 1))
    row = np.clip(np.searchsorted(freq, rows), 0, len(freq) - 1)
    column = np.linspace(0, power.shape[1] - 1, CELL_W).astype(int)
    grid = power[row][:, column]
    top = np.percentile(power, 99.9)
    picture = heat((grid - top + 75) / 75)
    for octave in range(1, 10):
        r = int(np.log2(31.25 * 2**octave / 30) / np.log2(20_000 / 30) * (SPEC_H - 1))
        if r < SPEC_H:
            picture[r] = picture[r] * 0.8 + 45
    cell[TEXT_H + WAVE_H :] = picture[::-1]
    return cell


def save_png(path, image):
    data = np.clip(image, 0, 255).astype(np.uint8)
    height, width, _ = data.shape
    raw = b"".join(b"\0" + data[r].tobytes() for r in range(height))

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    Path(path).write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 6)) + chunk(b"IEND", b"")
    )


def sheet(path, cells, columns=COLUMNS):
    height, width, _ = cells[0].shape
    rows = -(-len(cells) // columns)
    image = np.full((rows * (height + GAP), columns * (width + GAP), 3), 28.0)
    for i, cell in enumerate(cells):
        r, c = divmod(i, columns)
        image[r * (height + GAP) : r * (height + GAP) + height, c * (width + GAP) : c * (width + GAP) + width] = cell
    save_png(path, image)


def main(out, mode, parts):
    cells = []
    if mode == "files":
        for name in parts:
            x = dsp.to_mono(dsp.load(name))
            cells.append(draw(x, [Path(name).stem, f"{len(x) / dsp.RATE:.2f}s"]))
    elif mode in ("raw", "notes"):
        shelf = Shelf()
        for sound in shelf.find(parts):
            for take in shelf.takes_of(sound):
                x = dsp.to_mono(shelf.wave(take))
                facts = [sound.name, f"{take[:7]} {shelf.short_facts(x)}"]
                cells.append(draw_notes(x, facts) if mode == "notes" else draw(x, facts))
    else:
        import build

        for take, x in build.finished(parts):
            cells.append(draw(dsp.to_mono(x), [take["label"], take["facts"]]))
    if not cells:
        sys.exit("nothing found")
    sheet(out, cells)
    print(f"{out}: {len(cells)} sounds")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3:])
