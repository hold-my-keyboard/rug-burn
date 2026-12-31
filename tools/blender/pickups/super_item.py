# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Supercharger for the tactical item: a fat toy rocket, cream and red, with a porthole and a flame that glows."""

import toymodel as rm
import toyparts as rp

CREAM = "#f4ead2"
RED = "#d3221b"
GLOW = "#ff3a2a"
LEAN = rp.turn(18, "Y") @ rp.Matrix.Translation((0, 0, 0.04))


def hull():
    """A cigar with a red nose and two rings."""
    body = [(0, -0.62), (0.30, -0.62), (0.40, -0.52), (0.50, -0.18), (0.52, 0.16), (0.46, 0.50), (0.45, 0.52), (0, 0.52)]
    nose = [(0, 0.52), (0.46, 0.52), (0.37, 0.80), (0.22, 1.03), (0.07, 1.16), (0, 1.17)]
    parts = [
        rp.lathe(body, "EnamelMetal", CREAM, 36, [0, 0.03, 0.04, 0.2, 0.2, 0.01, 0.01, 0], 2),
        rp.lathe(nose, "EnamelMetal", RED, 36, [0, 0.01, 0.1, 0.1, 0.04, 0], 2),
        rp.lathe([(0.03, 1.13), (0.06, 1.13), (0.03, 1.27), (0, 1.28), (0, 1.13)], "Chrome", None, 12),
    ]
    for z, r in ((0.50, 0.455), (-0.40, 0.435)):
        parts.append(rp.lathe([(r - 0.03, z - 0.03), (r + 0.025, z - 0.03), (r + 0.025, z + 0.03), (r - 0.03, z + 0.03)], "Chrome", None, 36, 0.01, 1, True))
    return parts


def portholes():
    parts = []
    for side in (1, -1):
        at = (0, 0.505 * side, 0.16)
        parts.append(rp.ring(0.19, 0.045, "Chrome", None, 28, 10, at=at, z=(0, side, 0)))
        parts.append(rp.disc(0.18, 0.03, "ColorGlow", GLOW, 24, 0, at=at, z=(0, side, 0)))
    return parts


def fins():
    shape = [(0.36, -0.20), (0.62, -0.46), (0.80, -0.98), (0.72, -1.04), (0.36, -0.62)]
    parts = []
    for k in range(4):
        fin = rp.slab([(x, z) for x, z in shape], 0.09, "EnamelMetal", RED, edge=0.02)
        parts.append(rp.move(rp.move(fin, rp.turn(90, "X")), rp.turn(45 + 90 * k)))
    return parts


def fire():
    bell = [(0.17, -0.60), (0.24, -0.60), (0.31, -0.82), (0.27, -0.82)]
    tongue = [(0, -0.72), (0.24, -0.78), (0.25, -0.90), (0.14, -1.12), (0, -1.30)]
    return [
        rp.lathe(bell, "Gunmetal", None, 28, closed=True),
        rp.lathe(tongue, "ColorGlow", GLOW, 24, [0, 0.03, 0.08, 0.05, 0], 2),
    ]


rm.tk.start()
rm.part("Body", [rp.move(p, LEAN) for p in hull() + portholes() + fins() + fire()])
rm.finish("pickups/super_item", {"front": (165, 14, 1.0), "back": (-25, 24, 1.0), "far": (165, 25, 0.35)})
