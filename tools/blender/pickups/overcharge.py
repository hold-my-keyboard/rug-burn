# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Overcharge pickup: a fat battery that holds far more than it should."""

import toymodel as rm
import toyparts as rp
from mathutils import Vector

VIOLET = "#5a2a9d"
YELLOW = "#f2b81d"
BLACK = "#17181b"
GLOW = "#ff3df0"
R = 0.66
LOW, HIGH = -1.12, 0.86


def cell():
    parts = [rp.lathe([(0, LOW + 0.03), (R - 0.05, LOW + 0.03), (R, LOW + 0.09), (R, HIGH - 0.09), (R - 0.05, HIGH - 0.03), (0, HIGH - 0.03)], "EnamelMetal", VIOLET, 40, [0, 0.03, 0.03, 0.03, 0.03, 0], 2)]
    # Rolled chrome ends, the plus pole on a white collar.
    for z, s in ((LOW, 1), (HIGH, -1)):
        parts.append(rp.lathe([(R - 0.16, z), (R - 0.02, z), (R + 0.02, z + s * 0.05), (R + 0.02, z + s * 0.13), (R - 0.04, z + s * 0.15), (R - 0.16, z + s * 0.12)], "Chrome", None, 36, [0, 0.03, 0.02, 0.02, 0, 0], 1, True))
    parts.append(rp.lathe([(0, HIGH - 0.05), (R - 0.14, HIGH - 0.05), (R - 0.20, HIGH + 0.02), (0, HIGH + 0.02)], "ColorPlastic", BLACK, 32, [0, 0, 0.02, 0]))
    parts.append(rp.lathe([(0, HIGH), (0.25, HIGH), (0.25, HIGH + 0.13), (0.21, HIGH + 0.17), (0, HIGH + 0.17)], "Chrome", None, 24, [0, 0, 0.03, 0.02, 0], 2))
    # Yellow belt with the bolt, on both sides.
    parts.append(rp.lathe([(R - 0.02, -0.42), (R + 0.008, -0.42), (R + 0.008, 0.34), (R - 0.02, 0.34)], "EnamelMetal", YELLOW, 40, closed=True))
    for z in (-0.46, 0.38):
        parts.append(rp.lathe([(R - 0.02, z - 0.02), (R + 0.012, z - 0.02), (R + 0.012, z + 0.02), (R - 0.02, z + 0.02)], "EnamelMetal", BLACK, 40, closed=True))
    bolt = [(0.10, 0.33), (-0.20, -0.05), (-0.03, -0.05), (-0.10, -0.33), (0.20, 0.07), (0.03, 0.07)]
    wide = [(0.125, 0.385), (-0.275, -0.095), (-0.075, -0.095), (-0.155, -0.40), (0.275, 0.115), (0.075, 0.115)]
    for angle in (0, 180):
        for outline, thick, slot, color in ((wide, 0.03, "EnamelMetal", BLACK), (bolt, 0.07, "ColorGlow", GLOW)):
            parts.append(rp.move(rp.wrap([rp.slab(outline, thick, slot, color, edge=0.0)], R + 0.012, (0, 0), angle)[0], (0, 0, -0.04)))
        plus = [(-0.035, 0.09), (-0.035, 0.035), (-0.09, 0.035), (-0.09, -0.035), (-0.035, -0.035), (-0.035, -0.09), (0.035, -0.09), (0.035, -0.035), (0.09, -0.035), (0.09, 0.035), (0.035, 0.035), (0.035, 0.09)]
        parts.append(rp.move(rp.wrap([rp.slab(plus, 0.026, "EnamelMetal", YELLOW, edge=0.0)], R + 0.004, (0, 0), angle)[0], (0, 0, 0.56)))
        parts.append(rp.move(rp.wrap([rp.slab(rp.rect(0.19, 0.07), 0.026, "EnamelMetal", YELLOW, edge=0.0)], R + 0.004, (0, 0), angle)[0], (0, 0, -0.68)))
    # Charge bars between chrome fins at both sides.
    for side in (-1, 1):
        for k in range(4):
            bar = rp.slab(rp.rect(0.30, 0.10, 0.03), 0.05, "ColorGlow", GLOW, edge=0.012)
            parts.append(rp.move(rp.wrap([bar], R + 0.022, (0, 0), 90 * side)[0], (0, 0, -0.30 + 0.165 * k)))
        frame = rp.slab(rp.rect(0.42, 0.74, 0.06), 0.05, "Gunmetal", None, [rp.rect(0.345, 0.655, 0.04)], 0.012)
        parts.append(rp.move(rp.wrap([frame], R + 0.02, (0, 0), 90 * side)[0], (0, 0, -0.05)))
    return parts


def spark(points, radius=0.022):
    """A frozen flash: a kinked line."""
    return rp.sweep(points, rp.circle(radius, 5), "ColorGlow", GLOW, scale=[0.35] + [1.0] * (len(points) - 2) + [0.35])


def crown():
    """Copper horns on the top cap with charge jumping between them."""
    parts = [rp.lathe([(0.27, HIGH + 0.02), (0.34, HIGH + 0.02), (0.34, HIGH + 0.075), (0.27, HIGH + 0.075)], "Copper", None, 28, 0.012, 1, True)]
    tips = []
    for k in range(3):
        a = rp.TAU * (k / 3 + 0.08)
        c, s = rp.math.cos(a), rp.math.sin(a)
        parts.append(rp.hose([(0.31 * c, 0.31 * s, HIGH + 0.05), (0.40 * c, 0.40 * s, HIGH + 0.20), (0.34 * c, 0.34 * s, HIGH + 0.36), (0.24 * c, 0.24 * s, HIGH + 0.45)], 0.028, "Copper", None, 8, 4))
        tips.append(Vector((0.235 * c, 0.235 * s, HIGH + 0.46)))
        parts.append(rp.ball(0.052, "Chrome", None, tips[-1], 12, 7))
    pole = Vector((0, 0, HIGH + 0.17))
    for k, tip in enumerate(tips):
        a, b = tip, pole + Vector((0.05 * (k - 1), 0.04, 0))
        side = Vector((0.05, -0.04, 0.03)) * (1 if k % 2 else -1)
        parts.append(spark([a, a.lerp(b, 0.3) + side, a.lerp(b, 0.45) - side * 0.6, a.lerp(b, 0.72) + side * 0.7, b]))
    return parts


rm.tk.start()
lean = rp.turn(10, "Y") @ rp.Matrix.Translation((0, 0, -0.05))
rm.part("Body", [rp.move(p, lean) for p in cell() + crown()])
rm.finish("pickups/overcharge", {"front": (165, 14, 1.0), "side": (75, 20, 1.0), "far": (165, 25, 0.35)})
