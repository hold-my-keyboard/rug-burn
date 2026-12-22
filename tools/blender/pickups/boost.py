# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Boost pickup: a blue nitro bottle with a brass valve, a gauge and a window full of glowing gas."""

import toymodel as rm
import toyparts as rp
from mathutils import Vector

BLUE = "#1f5fc4"
CREAM = "#f4ead2"
RED = "#d3221b"
BLACK = "#17181b"
GLOW = "#27d3ff"
R = 0.52
LEAN = rp.turn(-24, "Y") @ rp.Matrix.Translation((0, 0, -0.10))


def bottle():
    # The wall has a waist where the gas shows.
    wall = [(0, -1.12), (0.30, -1.12), (0.42, -1.07), (R, -0.94), (R, -0.30), (R - 0.05, -0.27), (R - 0.05, 0.05), (R, 0.08), (R, 0.55), (0.46, 0.76), (0.28, 0.92), (0.17, 0.965), (0.17, 1.02), (0, 1.02)]
    parts = [rp.lathe(wall, "EnamelMetal", BLUE, 36, [0, 0.04, 0.05, 0.06, 0.01, 0, 0, 0.01, 0.10, 0.10, 0.06, 0.02, 0, 0], 2)]
    # Standing ring.
    parts.append(rp.lathe([(0.30, -1.20), (0.36, -1.20), (0.40, -1.02), (0.30, -1.02)], "Gunmetal", None, 28, closed=True))
    # Gas behind a cage of eight bars.
    parts.append(rp.lathe([(R - 0.06, -0.275), (R - 0.035, -0.275), (R - 0.02, -0.11), (R - 0.035, 0.055), (R - 0.06, 0.055)], "ColorGlow", GLOW, 36, closed=True))
    for k in range(8):
        parts.append(rp.move(rp.box((0.045, 0.06, 0.37), "Chrome", None, (R - 0.018, 0, -0.11), 0.012, 1), rp.turn(45 * k + 22.5)))
    for z in (-0.30, 0.08):
        parts.append(rp.lathe([(R - 0.02, z - 0.025), (R + 0.018, z - 0.025), (R + 0.018, z + 0.025), (R - 0.02, z + 0.025)], "Chrome", None, 36, 0.01, 1, True))
    # Cream band with the name, and a pair of racing stripes.
    parts.append(rp.lathe([(R - 0.02, 0.16), (R + 0.008, 0.16), (R + 0.008, 0.52), (R - 0.02, 0.52)], "EnamelMetal", CREAM, 36, closed=True))
    for angle in (0, 180):
        parts += rp.wrap([rp.text("BOOST", 0.21, 0.02, "EnamelMetal", BLACK, font="BlackItalic", spacing=1.04)], R + 0.007, (0, 0), angle)[:1]
        rp.move(parts[-1], (0, 0, 0.34))
        for k in range(3):
            arrow = [(-0.115, -0.07), (0, 0.02), (0.115, -0.07), (0.115, 0.0), (0, 0.09), (-0.115, 0.0)]
            chevron = rp.wrap([rp.slab(arrow, 0.022, "EnamelMetal", CREAM if k < 2 else RED, edge=0.0)], R + 0.004, (0, 0), angle)[0]
            parts.append(rp.move(chevron, (0, 0, -0.79 + 0.135 * k)))
    return parts


def valve():
    """Brass body, red handwheel, outlet with a cap on a chain, gauge."""
    parts = [rp.lathe([(0, 0.98), (0.14, 0.98), (0.14, 1.07), (0.095, 1.09), (0.095, 1.26), (0, 1.26)], "Brass", None, 6, [0, 0, 0, 0.0, 0, 0]),
             rp.rod((0, 0, 1.24), (0, 0, 1.38), 0.035, "Chrome", None, 12)]
    parts.append(rp.ring(0.20, 0.036, "ColorPlastic", RED, 26, 8, at=(0, 0, 1.39)))
    for k in range(4):
        parts.append(rp.move(rp.rod((0.03, 0, 1.385), (0.19, 0, 1.39), 0.024, "ColorPlastic", RED, 8), rp.turn(90 * k + 20)))
    parts.append(rp.lathe([(0, 1.36), (0.055, 1.36), (0.05, 1.42), (0, 1.425)], "Brass", None, 12))
    # Outlet that glows inside.
    parts.append(rp.rod((0.06, 0, 1.17), (0.25, 0, 1.17), 0.062, "Brass", None, 14, 0.01))
    parts.append(rp.lathe([(0.05, 0), (0.085, 0), (0.085, 0.07), (0.05, 0.07)], "Brass", None, 6, closed=True, at=(0.22, 0, 1.17), z=(1, 0, 0)))
    parts.append(rp.disc(0.052, 0.03, "ColorGlow", GLOW, 14, 0, at=(0.262, 0, 1.17), z=(1, 0, 0)))
    # Gauge on the other side, looking up and out.
    parts.append(rp.rod((-0.06, 0, 1.17), (-0.22, 0, 1.20), 0.036, "Brass", None, 10))
    m = rp.frame((-0.27, 0, 1.27), (-0.45, 0, 1), (0, 1, 0))
    face = [rp.lathe([(0, -0.07), (0.12, -0.07), (0.15, -0.03), (0.15, 0.03), (0.125, 0.03), (0.125, 0.012), (0, 0.012)], "Chrome", None, 24, [0, 0.02, 0.012, 0.01, 0, 0, 0], 1),
            rp.disc(0.122, 0.008, "ColorPlastic", CREAM, 20, 0, at=(0, 0, 0.013)),
            rp.box((0.013, 0.115, 0.01), "ColorPlastic", RED, (0.022, 0.025, 0.021), 0, x=(1, 0.75, 0))]
    for k in range(7):
        a = rp.math.radians(210 - 40 * k)
        face.append(rp.box((0.028, 0.010, 0.008), "ColorPlastic", BLACK, (0.095 * rp.math.cos(a), 0.095 * rp.math.sin(a), 0.018), 0, x=(rp.math.cos(a), rp.math.sin(a), 0)))
    parts += [rp.move(p, m) for p in face]
    return parts


rm.tk.start()
rm.part("Body", [rp.move(p, LEAN) for p in bottle() + valve()])
rm.finish("pickups/boost", {"front": (165, 14, 1.0), "back": (-25, 24, 1.0), "far": (165, 25, 0.35)})
