# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Repair pickup: an old plaster tin with its lid open, sticking plasters and a spanner looking out."""

import toymodel as rm
import toyparts as rp
from mathutils import Vector

CREAM = "#f3ecd9"
GREEN = "#2f9a58"
SKIN = "#e3ab78"
PAD = "#f6ead2"
GLOW = "#3dff7c"
W, D = 2.0, 0.86
LOW, HIGH = -1.05, 0.22


def plaster(length=1.5, width=0.44, ends=(-1, 1)):
    """A sticking plaster standing upright, its middle at the origin, facing -Y. `ends` have breathing holes."""
    m = rp.facing((0, 0, 0), (0, -1, 0))
    parts = [rp.slab(rp.rect(width, length, width * 0.49, steps=5), 0.035, "ColorPlastic", SKIN, edge=0.011)]
    for side in (-1, 1):
        parts.append(rp.slab(rp.rect(width * 0.80, length * 0.27, 0.035, steps=1), 0.022, "Canvas", PAD, edge=0.006, at=(0, 0, side * 0.018)))
    for end in ends:
        for row in range(3):
            for k in range(3):
                dot = (width * 0.22 * (k - 1), end * (length * 0.225 + 0.115 * row))
                parts.append(rp.disc(0.018, 0.045, "InteriorDark", None, 5, 0, at=(*dot, 0)))
    return [rp.move(p, m) for p in parts]


def tin():
    outline, hollow = rp.rect(W, D, 0.26, steps=5), rp.rect(W - 0.09, D - 0.09, 0.215, steps=5)
    parts = [rp.slab(outline, HIGH - LOW, "EnamelMetal", CREAM, [hollow], 0.02, 1, at=(0, 0, (HIGH + LOW) / 2)),
             rp.slab(rp.rect(W - 0.05, D - 0.05, 0.23), 0.05, "EnamelMetal", CREAM, edge=0.012, at=(0, 0, LOW + 0.04))]
    wide = lambda grow: (rp.rect(W + grow, D + grow, 0.26 + grow / 2, steps=5), rp.rect(W - 0.04, D - 0.04, 0.24, steps=5))
    # Rolled rim, a green band, and the light that shows from across the room.
    out, inner = wide(0.05)
    parts.append(rp.slab(out, 0.05, "Chrome", None, [inner], 0.018, 1, at=(0, 0, HIGH - 0.03)))
    out, inner = wide(0.022)
    parts.append(rp.slab(out, 0.16, "EnamelMetal", GREEN, [inner], 0.01, at=(0, 0, HIGH - 0.17)))
    parts.append(rp.slab(out, 0.10, "EnamelMetal", GREEN, [inner], 0.01, at=(0, 0, LOW + 0.24)))
    out, inner = wide(0.05)
    parts.append(rp.slab(out, 0.075, "ColorGlow", GLOW, [inner], 0.02, 1, at=(0, 0, LOW + 0.11)))
    # Two crossed plasters on both faces.
    for side in (-1, 1):
        for turn, lift in ((42, 0.012), (-42, 0.034)):
            for p in plaster(1.06, 0.30, ()):
                p = rp.move(p, rp.turn(turn, "Y"))
                p = rp.move(p, rp.Matrix.Translation((0, -D / 2 - lift, (HIGH + LOW) / 2 + 0.06)))
                parts.append(rp.move(p, rp.turn(180)) if side > 0 else p)
        for row in range(3):
            for k in range(3):
                dot = Vector((0.055 * (k - 1), side * (D / 2 + 0.066), (HIGH + LOW) / 2 + 0.06 + 0.055 * (row - 1)))
                parts.append(rp.disc(0.013, 0.012, "ColorPlastic", GREEN, 6, 0, at=dot, z=(0, side, 0)))
    parts += rp.hinge((0, D / 2 + 0.03, HIGH + 0.0), 0.9, 0.045, (1, 0, 0), "Chrome", 3)
    # A thumb catch.
    parts.append(rp.slab(rp.rect(0.24, 0.10, 0.03), 0.05, "Chrome", None, edge=0.012, at=(0, -D / 2 - 0.02, HIGH - 0.02), z=(0, -1, 0), x=(1, 0, 0)))
    return parts


def lid():
    """Lying shut on the tin; opened by the caller."""
    outline, hollow = rp.rect(W + 0.04, D + 0.04, 0.28, steps=5), rp.rect(W - 0.04, D - 0.04, 0.24, steps=5)
    z = HIGH + 0.02
    parts = [rp.slab(outline, 0.24, "EnamelMetal", GREEN, [hollow], 0.014, at=(0, 0, z + 0.12)),
             rp.slab(outline, 0.045, "EnamelMetal", GREEN, edge=0.02, steps=2, at=(0, 0, z + 0.235))]
    parts.append(rp.slab(rp.rect(W - 0.3, D - 0.28, 0.16), 0.03, "EnamelMetal", CREAM, edge=0.01, at=(0, 0, z + 0.262)))
    for p in plaster(1.05, 0.30):
        parts.append(rp.move(p, rp.Matrix.Translation((0, 0, z + 0.288)) @ rp.turn(-90, "X") @ rp.turn(90, "Y")))
    pivot = Vector((0, D / 2 + 0.03, HIGH))
    return [rp.move(p, rp.turn(-118, "X", pivot)) for p in parts]


def spanner():
    """An open-ended spanner, 2.1 long, upright, its middle at the origin."""
    # A round head with a slot that leans 15 degrees, as on real ones: it gets round in tight corners.
    head, radius, gap = Vector((0, 0.90)), 0.33, 0.135
    arc = lambda a, b, n: [head + radius * Vector((rp.math.cos(rp.math.radians(a + (b - a) * k / n)), rp.math.sin(rp.math.radians(a + (b - a) * k / n)))) for k in range(n + 1)]
    lean = rp.Matrix.Rotation(rp.math.radians(15), 2)
    slot = [head + lean @ Vector(p) for p in ((gap, 0.02), (gap * 0.55, -0.075), (-gap * 0.55, -0.075), (-gap, 0.02))]
    half = rp.math.degrees(rp.math.asin(gap / radius))
    right, left = arc(-70, 105 - half, 11), arc(105 + half, 250, 9)
    shape = [(-0.095, -0.95), (0.095, -0.95), *right, *slot, *left]
    radii = [0.05, 0.05, 0.10] + [0.0] * (len(right) - 2) + [0.03] + [0.03] * 4 + [0.03] + [0.0] * (len(left) - 2) + [0.10]
    body = rp.slab(rp.fillet([tuple(p) for p in shape], radii, 3), 0.13, "Chrome", None, edge=0.03, steps=1)
    groove = rp.slab(rp.slot_hole(1.0, 0.09, (0, -0.15), 90), 0.15, "BrushedSteel", None, edge=0.012)
    return [rp.move(p, rp.facing((0, 0, 0), (0, -1, 0))) for p in (body, groove)]


rm.tk.start()
parts = tin() + lid()
for x, y, z, lean, yaw, size in ((-0.62, 0.10, 0.02, 7, 8, 1.55), (-0.26, -0.12, -0.06, -5, -6, 1.5), (0.02, 0.17, 0.08, 4, 10, 1.6)):
    m = rp.Matrix.Translation((x, y, z)) @ rp.turn(yaw) @ rp.turn(lean, "Y")
    parts += [rp.move(p, m) for p in plaster(size, ends=(1,))]
parts += [rp.move(p, rp.Matrix.Translation((0.52, -0.02, 0.22)) @ rp.turn(-14) @ rp.turn(17, "Y")) for p in spanner()]
rm.part("Body", parts)
rm.finish("pickups/repair", {"front": (150, 16, 1.0), "back": (-35, 14, 1.0), "far": (165, 25, 0.35)})
