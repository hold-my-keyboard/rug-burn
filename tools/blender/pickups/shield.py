# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Shield pickup: a toy knight's shield, curved tin with a brass rim, a snail crest quartered in blue and white,
and a glowing gem in the boss."""

import toymodel as rm
import toyparts as rp
from mathutils import Vector

BLUE = "#2458b5"
WHITE = "#f1eee4"
GLOW = "#d9f1ff"
BEND = 1.55


def outline(shrink=0.0):
    """A heater shield: straight top with a slight dip, sides that run to a point."""
    half = [(0.0, 1.02), (0.45, 1.06), (0.98, 1.16), (0.98, 0.45), (0.90, -0.05), (0.70, -0.52), (0.38, -0.95), (0.0, -1.28)]
    top = rp.smooth_path([(x, y, 0) for x, y in half[:3]], 3)
    side = rp.smooth_path([(x, y, 0) for x, y in half[2:]], 4)
    right = [(p[0], p[1]) for p in top[:-1]] + [(p[0], p[1]) for p in side]
    full = right + [(-x, y) for x, y in right[-2:0:-1]]
    full = full[::-1]
    if rp.area(full) < 0:
        full = full[::-1]
    return rp.offset(full, shrink) if shrink else full


def quarter(sx, sy, shrink):
    """The part of the face in one quarter: cut by hand, both edges straight."""
    pts = [p for p in outline(shrink)]
    keep = []
    for (x0, y0), (x1, y1) in zip(pts, pts[1:] + pts[:1]):
        inside = lambda x, y: x * sx >= 0 and (y - 0.12) * sy >= 0
        if inside(x0, y0):
            keep.append((x0, y0))
        for axis, level in ((0, 0.0), (1, 0.12)):
            a, b = (x0, y0)[axis] - level, (x1, y1)[axis] - level
            if a * b < 0:
                t = a / (a - b)
                q = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t)
                if q[1 - axis] * (sx if axis else sy) >= (0 if axis else 0.12 * sy) - 1e-6:
                    keep.append(q)
    keep.append((0.0, 0.12))
    keep.sort(key=lambda p: rp.math.atan2(p[1] - 0.45 * sy - 0.12, p[0] - 0.4 * sx))
    return keep


def curved(parts):
    """Bends flat pieces around an upright axis behind the shield."""
    out = rp.wrap(parts, BEND, (0, BEND), 0, 0.16)
    return [rp.move(p, (0, 0, 0)) for p in out]


def front():
    flat = [rp.slab(outline(), 0.07, "EnamelMetal", WHITE, edge=0.0)]
    for sx, sy in ((-1, 1), (1, -1)):
        flat.append(rp.slab(quarter(sx, sy, 0.10), 0.03, "EnamelMetal", BLUE, edge=0.0, at=(0, 0, 0.036)))
    # Brass cross bars over the seams.
    flat.append(rp.slab(rp.rect(0.075, 2.12, 0.0, (0, -0.10)), 0.05, "Brass", None, edge=0.012, at=(0, 0, 0.045)))
    flat.append(rp.slab(rp.rect(1.80, 0.075, 0.0, (0, 0.12)), 0.05, "Brass", None, edge=0.012, at=(0, 0, 0.045)))
    parts = curved(flat)
    bend = lambda x, y, lift: Vector(((BEND + lift) * rp.math.sin(x / BEND), BEND - (BEND + lift) * rp.math.cos(x / BEND), y))
    rim = [bend(x, y, 0.0) for x, y in outline(0.03)]
    parts.append(rp.round_shape(rp.sweep(rim, [(0.075 * a, 0.062 * b) for a, b in rp.circle(1.0, 8)], "Brass", None, True, up=(0, -1, 0))))
    # Studs on the rim.
    ring = outline(0.03)
    total = sum((Vector(b) - Vector(a)).length for a, b in zip(ring, ring[1:] + ring[:1]))
    walked, next_at = 0.0, 0.12
    for a, b in zip(ring, ring[1:] + ring[:1]):
        a, b = Vector(a), Vector(b)
        step = (b - a).length
        while next_at <= walked + step:
            q = a.lerp(b, (next_at - walked) / step)
            n = Vector((rp.math.sin(q.x / BEND), -rp.math.cos(q.x / BEND), 0))
            parts.append(rp.rivet(bend(q.x, q.y, 0.052), n, 0.034, "Chrome", None, 7))
            next_at += total / 22
        walked += step
    return parts


def boss():
    """A brass dome around a faceted gem."""
    m = rp.frame((0, -0.05, 0.12), (0, -1, 0), (1, 0, 0))
    parts = [rp.lathe([(0, 0), (0.40, 0), (0.41, 0.03), (0.33, 0.10), (0.285, 0.105), (0.285, 0.13), (0, 0.13)], "Brass", None, 32, [0, 0.01, 0.02, 0.03, 0.01, 0.01, 0], 2)]
    for k in range(8):
        a = rp.TAU * (k + 0.5) / 8
        parts.append(rp.rivet((0.352 * rp.math.cos(a), 0.352 * rp.math.sin(a), 0.075), (0.5 * rp.math.cos(a), 0.5 * rp.math.sin(a), 1), 0.026, "Chrome", None, 8))
    parts.append(rp.lathe([(0, 0.10), (0.235, 0.10), (0.235, 0.15), (0.13, 0.245), (0, 0.245)], "ColorGlow", GLOW, 8))
    for k in range(4):
        claw = [(0.285, 0.10), (0.27, 0.17), (0.205, 0.195)]
        parts.append(rp.move(rp.hose([(x, 0, z) for x, z in claw], 0.026, "Brass", None, 7, 3), rp.turn(90 * k + 45)))
    return [rp.move(p, m) for p in parts]


def back():
    """Leather arm straps, a light strip along the inside so that the back reads as well."""
    parts = []
    for z in (0.52, -0.22):
        path = [(-0.52, 0.10, z), (-0.40, 0.24, z), (0.0, 0.40, z), (0.40, 0.24, z), (0.52, 0.10, z)]
        path = rp.smooth_path(path, 4)
        parts.append(rp.sweep(path, rp.rect(0.022, 0.16, 0.01, steps=1), "Leather", None, up=(0, 0, 1)))
        for x in (-0.50, 0.50):
            parts.append(rp.bolt((x, 0.125, z), (0, 1, 0), 0.035, 0.03, washer=False))
    parts.append(rp.box((0.10, 0.03, 0.05), "Brass", None, (0.1, 0.395, 0.52), 0.008, 1))
    parts.append(rp.disc(0.30, 0.03, "ColorGlow", GLOW, 28, 0.008, at=(0, 0.05, 0.12), z=(0, 1, 0)))
    parts.append(rp.ring(0.31, 0.03, "Brass", None, 28, 7, at=(0, 0.055, 0.12), z=(0, 1, 0)))
    return parts


rm.tk.start()
tilt = rp.turn(-8, "X")
rm.part("Body", [rp.move(p, tilt) for p in front() + boss() + back()])
rm.finish("pickups/shield", {"front": (155, 12, 1.0), "back": (-25, 16, 1.0), "far": (165, 25, 0.35)})
