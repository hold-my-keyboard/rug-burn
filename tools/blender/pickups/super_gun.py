# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Supercharger for the main weapon: a fat brass round with a red tip and glowing coils around its case."""

import toymodel as rm
import toyparts as rp

RED = "#d3221b"
BLACK = "#17181b"
GLOW = "#ffc01a"
LEAN = rp.turn(20, "Y") @ rp.Matrix.Translation((0, 0, 0.02))
R = 0.50


def case():
    wall = [(0, -1.22), (0.44, -1.22), (0.56, -1.17), (0.56, -1.05), (0.42, -1.00), (0.42, -0.92), (R, -0.86), (R, 0.30), (0.40, 0.46), (0.40, 0.56), (0, 0.56)]
    parts = [rp.lathe(wall, "Brass", None, 40, [0, 0.03, 0.03, 0.03, 0.03, 0.03, 0.03, 0.08, 0.06, 0.01, 0], 2)]
    # The primer in its base, for whoever flies up from below.
    parts.append(rp.disc(0.15, 0.03, "Chrome", None, 20, 0.01, at=(0, 0, -1.23), z=(0, 0, -1)))
    return parts


def tip():
    nose = [(0, 0.54), (0.385, 0.54), (0.385, 0.66), (0.33, 0.88), (0.21, 1.10), (0.08, 1.23), (0, 1.25)]
    return [
        rp.lathe(nose, "EnamelMetal", RED, 40, [0, 0.01, 0.10, 0.12, 0.12, 0.04, 0], 2),
        rp.lathe([(0.375, 0.56), (0.41, 0.56), (0.41, 0.62), (0.375, 0.62)], "Chrome", None, 40, 0.01, 1, True),
    ]


def coils():
    """Three rings of light between black clamps."""
    parts = []
    for z in (-0.62, -0.27, 0.08):
        parts.append(rp.ring(R + 0.035, 0.065, "ColorGlow", GLOW, 40, 10, at=(0, 0, z)))
    for k in range(4):
        clamp = rp.box((0.13, 0.17, 1.0), "ColorPlastic", BLACK, (R + 0.055, 0, -0.27), 0.03, 2)
        parts.append(rp.move(clamp, rp.turn(45 + 90 * k)))
    return parts


rm.tk.start()
rm.part("Body", [rp.move(p, LEAN) for p in case() + tip() + coils()])
rm.finish("pickups/super_gun", {"front": (165, 14, 1.0), "back": (-25, 24, 1.0), "far": (165, 25, 0.35)})
