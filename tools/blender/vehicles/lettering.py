# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""A small stroke alphabet for embossed and engraved lettering, as polylines on a grid 4 wide and 6 high.

Our own drawing: chamfered bowls and even strokes, like letters stamped into sheet metal.
"""

import numpy as np

from sculpt import path2

ROUND_O = [(1.2, 0), (2.8, 0), (4, 1.2), (4, 4.8), (2.8, 6), (1.2, 6), (0, 4.8), (0, 1.2), (1.2, 0)]
GLYPHS = {
    "A": [[(0, 0), (0, 4.4), (1.4, 6), (2.6, 6), (4, 4.4), (4, 0)], [(0, 2.3), (4, 2.3)]],
    "B": [[(0, 0), (0, 6), (2.9, 6), (3.8, 5.2), (3.8, 4.1), (2.9, 3.2), (0, 3.2)],
          [(2.9, 3.2), (4, 2.3), (4, 1), (2.9, 0), (0, 0)]],
    "C": [[(4, 4.8), (2.8, 6), (1.2, 6), (0, 4.8), (0, 1.2), (1.2, 0), (2.8, 0), (4, 1.2)]],
    "D": [[(0, 0), (0, 6), (2.6, 6), (4, 4.6), (4, 1.4), (2.6, 0), (0, 0)]],
    "E": [[(3.8, 6), (0, 6), (0, 0), (3.8, 0)], [(0, 3.1), (3.2, 3.1)]],
    "F": [[(3.8, 6), (0, 6), (0, 0)], [(0, 3.1), (3.2, 3.1)]],
    "G": [[(4, 4.8), (2.8, 6), (1.2, 6), (0, 4.8), (0, 1.2), (1.2, 0), (2.8, 0), (4, 1.2), (4, 2.8), (2.4, 2.8)]],
    "H": [[(0, 0), (0, 6)], [(4, 0), (4, 6)], [(0, 3.1), (4, 3.1)]],
    "I": [[(0, 0), (0, 6)]],
    "K": [[(0, 0), (0, 6)], [(4, 6), (0, 2.5)], [(1.4, 3.7), (4, 0)]],
    "L": [[(0, 6), (0, 0), (3.7, 0)]],
    "M": [[(0, 0), (0, 6), (2.3, 3), (4.6, 6), (4.6, 0)]],
    "N": [[(0, 0), (0, 6), (4, 0), (4, 6)]],
    "O": [ROUND_O],
    "P": [[(0, 0), (0, 6), (2.8, 6), (4, 5), (4, 3.6), (2.8, 2.6), (0, 2.6)]],
    "R": [[(0, 0), (0, 6), (2.8, 6), (4, 5), (4, 3.7), (2.8, 2.7), (0, 2.7)], [(2.1, 2.7), (4, 0)]],
    "S": [[(4, 5), (2.9, 6), (1.1, 6), (0, 5), (0, 4), (1.1, 3.1), (2.9, 3.1), (4, 2.2), (4, 1), (2.9, 0), (1.1, 0),
           (0, 1)]],
    "T": [[(0, 6), (4, 6)], [(2, 6), (2, 0)]],
    "U": [[(0, 6), (0, 1.2), (1.2, 0), (2.8, 0), (4, 1.2), (4, 6)]],
    "V": [[(0, 6), (2, 0), (4, 6)]],
    "X": [[(0, 0), (4, 6)], [(0, 6), (4, 0)]],
    "Y": [[(0, 6), (2, 3), (4, 6)], [(2, 3), (2, 0)]],
    "0": [ROUND_O],
    "1": [[(0, 4.6), (1.5, 6), (1.5, 0)]],
    "2": [[(0, 4.8), (1.2, 6), (2.8, 6), (4, 4.8), (4, 3.8), (0, 0), (4, 0)]],
    "4": [[(3, 0), (3, 6), (0, 2), (4, 2)]],
    "6": [[(3.8, 5.4), (2.8, 6), (1.2, 6), (0, 4.8), (0, 1.2), (1.2, 0), (2.8, 0), (4, 1.2), (4, 2.4), (2.8, 3.5),
           (0, 3.5)]],
    "8": [[(1.1, 3.2), (0, 4.2), (0, 5), (1.1, 6), (2.9, 6), (4, 5), (4, 4.2), (2.9, 3.2), (1.1, 3.2), (0, 2.2), (0, 1),
           (1.1, 0), (2.9, 0), (4, 1), (4, 2.2), (2.9, 3.2)]],
    ":": [[(0, 1.3), (0, 1.6)], [(0, 4.1), (0, 4.4)]],
    "-": [[(0, 3), (2.4, 3)]],
}


def strokes(text, height, at=(0.0, 0.0), spacing=1.9):
    """Polylines of a line of text centred on `at`; `height` is the height of the capitals."""
    s = height / 6
    lines, pen = [], 0.0
    for letter in text:
        if letter == " ":
            pen += 2.6
            continue
        glyph = GLYPHS[letter]
        lines += [[(pen + x, y) for x, y in line] for line in glyph]
        pen += max(x for line in glyph for x, _ in line) + spacing
    shift = (pen - spacing) / 2
    return [[(at[0] + (x - shift) * s, at[1] + (y - 3) * s) for x, y in line] for line in lines]


def written(u, v, lines, weight):
    """2D distance to strokes of half thickness `weight`; cheap far away from the text."""
    pts = np.array([p for line in lines for p in line])
    lo, hi = pts.min(axis=0) - 3 * weight, pts.max(axis=0) + 3 * weight
    out = np.maximum(np.maximum(lo[0] - u, u - hi[0]), np.maximum(lo[1] - v, v - hi[1])) + 2 * weight
    near = out < 2 * weight
    if near.any():
        un, vn = u[near], v[near]
        best = None
        for line in lines:
            d = path2(un, vn, line)
            best = d if best is None else np.minimum(best, d)
        out = out.astype(un.dtype)
        out[near] = best - weight
    return out
