# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Glue dispenser: a bottle of snail glue with a pump, a hose and a nozzle bar across the tail.

Mounted at the tail: the mounting face is y = 0, everything hangs behind it. `Pump` goes down at each shot,
the red bead `Level` sinks in its slot as the bottle empties.
"""

import itemkit as kit
import toymodel as rm
import toyparts as rp
from mathutils import Vector

TEAL = "#2aa79a"
CREAM = "#f3ecd9"
PINK = "#d8397a"
GLUE = "#f7f2e4"
INK = "#3b2350"
Y = -0.52
FLOOR = -0.36
BAR = Vector((0, -1.06, -0.33))


def body_rows():
    """The bottle: (height, half width, half depth, squareness)."""
    return [(FLOOR, 0.375, 0.245, 3.5), (FLOOR + 0.015, 0.40, 0.27, 3.6), (FLOOR + 0.05, 0.42, 0.29, 3.8), (FLOOR + 0.10, 0.425, 0.295, 4.0),
            (0.30, 0.425, 0.295, 4.0), (0.37, 0.41, 0.285, 3.6), (0.43, 0.36, 0.262, 3.0), (0.475, 0.29, 0.232, 2.5), (0.51, 0.215, 0.20, 2.1),
            (0.535, 0.175, 0.175, 2.0), (0.62, 0.17, 0.17, 2.0)]


def ring_at(rows, z, grow=0.0):
    for low, high in zip(rows, rows[1:]):
        if low[0] <= z <= high[0]:
            t = (z - low[0]) / (high[0] - low[0])
            rx, ry, p = (low[i] + (high[i] - low[i]) * t for i in (1, 2, 3))
            return rp.squircle(rx + grow, ry + grow, p, 40, z, (0, Y))
    raise ValueError(z)


def band(rows, z0, z1, grow, slot, color, steps=1):
    """A sleeve that follows the bottle, `grow` thicker."""
    zs = [z0 + (z1 - z0) * i / steps for i in range(steps + 1)]
    rings = [ring_at(rows, zs[0], grow - 0.012)] + [ring_at(rows, zs[0] + 0.006, grow)] + [ring_at(rows, z, grow) for z in zs[1:-1]]
    rings += [ring_at(rows, zs[-1] - 0.006, grow), ring_at(rows, zs[-1], grow - 0.012)]
    return rp.loft(rings, slot, color)


def snail(at, normal, size=1.0):
    """The emblem: a snail with a spiral house, looking to the left."""
    body = [(-0.235, 0.02), (-0.215, -0.045), (-0.15, -0.07), (0.16, -0.07), (0.27, -0.055), (0.20, -0.02), (0.06, -0.01), (-0.10, 0.0),
            (-0.135, 0.05), (-0.17, 0.085), (-0.215, 0.075)]
    out = [rp.slab(rp.fillet([(x * size, y * size) for x, y in body], 0.03 * size, 2), 0.026, "ColorPlastic", PINK, edge=0.008, at=(0, 0, 0.004))]
    for dx, tilt in ((-0.205, -0.045), (-0.17, 0.0)):
        top = Vector(((dx + tilt) * size, 0.165 * size, 0.01))
        out.append(rp.rod((dx * size, 0.06 * size, 0.008), top, 0.0085 * size, "ColorPlastic", PINK, 8))
        out.append(rp.ball(0.019 * size, "ColorPlastic", INK, top, 10, 6))
    out.append(rp.disc(0.125 * size, 0.034, "ColorPlastic", INK, 28, 0.012, at=(0.035 * size, 0.07 * size, 0.006)))
    path, scale = [], []
    for i in range(46):
        a = i / 45 * 2.35 * rp.TAU + 2.6
        r = (0.016 + 0.088 * i / 45) * size
        path.append((0.035 * size + r * rp.math.cos(a), 0.07 * size + r * rp.math.sin(a), 0.024))
        scale.append(0.55 + 0.45 * i / 45)
    out.append(rp.sweep(path, rp.circle(0.0135 * size, 6), "ColorPlastic", CREAM, scale=scale, up=(0, 0, 1)))
    return [rp.move(p, rp.facing(at, normal)) for p in out]


def base():
    rows = body_rows()
    parts = kit.rear_bracket(0.9, 0.72, -0.05, 0.34, 0.9, FLOOR - 0.045)
    # Tray with a turned-up rim.
    parts.append(rp.slab(rp.rect(0.96, 0.70, 0.12, (0, Y)), 0.035, "EnamelMetal", kit.STEEL, edge=0.01, at=(0, 0, FLOOR - 0.012)))
    outer, inner = rp.rect(0.985, 0.725, 0.13, (0, Y)), rp.rect(0.935, 0.675, 0.105, (0, Y))
    parts.append(rp.slab(outer, 0.075, "EnamelMetal", kit.STEEL, [inner], 0.01, at=(0, 0, FLOOR + 0.02)))
    # The bottle, its paper label and the steel strap that holds it.
    parts.append(rp.loft([rp.squircle(rx, ry, p, 40, z, (0, Y)) for z, rx, ry, p in rows], "ColorPlastic", TEAL))
    parts.append(band(rows, -0.17, 0.27, 0.007, "PaperSheet", None))
    parts.append(band(rows, 0.215, 0.262, 0.012, "ColorPlastic", PINK))
    parts.append(band(rows, -0.163, -0.13, 0.012, "ColorPlastic", PINK))
    for side in (-1, 1):
        face = (0, Y + side * 0.301, 0.0)
        parts += [rp.move(p, (0, 0, 0)) for p in snail((face[0], face[1], 0.075), (0, side, 0), 0.92)]
        parts.append(rp.text("SNAIL GLUE", 0.072, 0.02, "ColorPlastic", INK, (0, face[1], -0.055), (0, side, 0), font="BlackItalic", spacing=1.05))
    parts.append(band(rows, -0.285, -0.235, 0.014, "BrushedSteel", None))
    for x in (-0.445, 0.445):
        parts.append(rp.box((0.07, 0.12, 0.085), "BrushedSteel", None, (x, Y, -0.26), 0.014))
        parts.append(rp.screw((x + (0.034 if x > 0 else -0.034), Y, -0.26), (1 if x > 0 else -1, 0, 0), 0.028))
        parts.append(rp.box((0.05, 0.42, 0.045), "BrushedSteel", None, (x, Y + 0.21, -0.26), 0.012))
    # Ribbed screw cap.
    parts.append(rp.lathe([(0, 0.565), (0.225, 0.565), (0.225, 0.70), (0.20, 0.725), (0, 0.725)], "ColorPlastic", PINK, 36, [0, 0.012, 0.012, 0.01, 0], 2, at=(0, Y, 0)))
    for k in range(18):
        a = rp.TAU * k / 18
        parts.append(rp.box((0.018, 0.03, 0.105), "ColorPlastic", PINK, (0.226 * rp.math.cos(a), Y + 0.226 * rp.math.sin(a), 0.635), 0.007, 1, x=(rp.math.cos(a), rp.math.sin(a), 0)))
    parts.append(rp.lathe([(0, 0.70), (0.10, 0.70), (0.085, 0.79), (0, 0.79)], "ColorPlastic", CREAM, 24, [0, 0, 0.012, 0], 2, at=(0, Y, 0)))
    # Glue that ran out under the cap and down the shoulder.
    runs = [((-0.14, Y - 0.15, 0.565), 0.05), ((-0.06, Y - 0.20, 0.56), 0.055), ((0.03, Y - 0.205, 0.565), 0.05), ((-0.19, Y - 0.09, 0.565), 0.04), ((0.11, Y - 0.17, 0.57), 0.04)]
    for x, y, z, r in ((-0.075, 0.225, 0.52, 0.05), (-0.085, 0.25, 0.48, 0.045), (-0.09, 0.27, 0.44, 0.042), (-0.092, 0.285, 0.40, 0.038), (-0.092, 0.296, 0.355, 0.036), (-0.092, 0.302, 0.315, 0.044), (-0.092, 0.304, 0.28, 0.05),
                       (0.05, 0.23, 0.52, 0.042), (0.055, 0.252, 0.475, 0.036), (0.056, 0.272, 0.435, 0.04)):
        runs.append(((x, Y - y, z), r))
    parts.append(rp.goo(runs, "ColorPlastic", GLUE, 0.03, 900))
    # The level gauge on the right side: a slotted steel strip with marks.
    parts += [rp.move(p, rp.facing((0.434, Y + 0.02, 0.04), (1, 0, 0))) for p in (
        rp.slab(rp.rect(0.10, 0.40, 0.03), 0.03, "BrushedSteel", None, [rp.slot_hole(0.33, 0.034, (0, 0), 90)], 0.007),
        rp.slab(rp.rect(0.05, 0.35, 0.01), 0.012, "ColorPlastic", CREAM, at=(0, 0, 0.001)),
        *[rp.box((0.022, 0.008, 0.01), "ColorPlastic", INK, (0.034, -0.12 + 0.08 * i, 0.017), 0.002, 1) for i in range(4)])]
    # Nozzle bar on two arms.
    parts.append(rp.rod(BAR + Vector((-0.70, 0, 0)), BAR + Vector((0.70, 0, 0)), 0.058, "BrushedSteel", None, 20))
    for side in (-1, 1):
        parts.append(rp.lathe([(0, -0.03), (0.074, -0.03), (0.074, 0.03), (0.05, 0.055), (0, 0.055)], "Brass", None, 6, at=BAR + Vector((side * 0.70, 0, 0)), z=(side, 0, 0)))
        parts.append(rp.ring(0.062, 0.017, "Brass", None, 18, 8, at=BAR + Vector((side * 0.34, 0, 0)), z=(1, 0, 0)))
    parts.append(rp.box((0.17, 0.15, 0.15), "Brass", None, BAR, 0.03, 3))
    drops = []
    for i in range(5):
        x = (i - 2) * 0.295
        root = BAR + Vector((x, -0.035, -0.02))
        out = Vector((0, -0.80, -0.6)).normalized()
        parts.append(rp.lathe([(0, 0), (0.062, 0), (0.062, 0.05), (0.05, 0.06), (0.02, 0.185), (0, 0.185)], "ColorPlastic", PINK, 16, [0, 0.008, 0.008, 0.006, 0.006, 0], 1, at=root, z=out))
        tip = root + out * 0.185
        drops.append((tuple(tip), 0.03))
        if i in (0, 3):
            drops += rp.drip(tuple(tip), 0.15 if i else 0.09, 0.03)
    parts.append(rp.goo(drops, "ColorPlastic", GLUE, 0.022, 700))
    parts.append(rp.rod((0, BAR.y, BAR.z + 0.05), (0, BAR.y, BAR.z + 0.13), 0.045, "Brass", None, 6))
    # The hose hangs from a clip on the right shoulder of the bottle.
    path = [(0.0, Y - 0.40, 0.845), (0.0, Y - 0.50, 0.80), (0.13, Y - 0.56, 0.66), (0.30, Y - 0.50, 0.48), (0.37, Y - 0.44, 0.25), (0.33, Y - 0.45, 0.02), (0.14, Y - 0.53, -0.12), (0.0, BAR.y, -0.15), (0.0, BAR.y, BAR.z + 0.10)]
    parts.append(rp.hose(path, 0.036, "StorageBin", None, 10, 7, ribs=0.05, depth=0.13))
    parts.append(rp.ring(0.047, 0.013, "BrushedSteel", None, 16, 6, at=(0.37, Y - 0.445, 0.24), z=(0, 0.15, 1)))
    parts.append(rp.rod((0.37, Y - 0.40, 0.24), (0.33, Y - 0.26, 0.22), 0.012, "BrushedSteel", None, 8))
    return parts


def pump():
    """The head of a soap pump: a stem, a round button and a beak."""
    parts = [rp.rod((0, Y, 0.70), (0, Y, 0.86), 0.042, "Chrome", None, 16)]
    parts.append(rp.lathe([(0, 0.83), (0.07, 0.83), (0.155, 0.87), (0.175, 0.90), (0.175, 0.935), (0.13, 0.965), (0, 0.955)], "ColorPlastic", PINK, 32, [0, 0, 0.02, 0.02, 0.02, 0.03, 0], 3, at=(0, Y, 0)))
    beak = [[(x, Y + y, z) for x, y, z in ring] for ring in (
        rp.squircle(0.055, 0.033, 2.6, 14), rp.squircle(0.05, 0.03, 2.4, 14), rp.squircle(0.042, 0.028, 2.2, 14), rp.squircle(0.04, 0.03, 2.0, 14))]
    spots = [(-0.10, 0.895), (-0.24, 0.90), (-0.355, 0.885), (-0.41, 0.84)]
    tilts = [0, 4, 28, 62]
    rings = []
    for ring, (dy, z), tilt in zip(beak, spots, tilts):
        c, s = rp.math.cos(rp.math.radians(tilt)), rp.math.sin(rp.math.radians(tilt))
        # The section stands upright and leans over more and more towards the tip.
        rings.append([(p[0], Y + dy - (p[1] - Y) * s, z + (p[1] - Y) * c) for p in ring])
    parts.append(rp.loft(rings, "ColorPlastic", PINK))
    return parts


rm.tk.start()
fixed = rm.part("Base", base())
head = rm.part("Pump", pump(), fixed, (0, Y, 0.72))
rm.pose(head, "Open", move=(0, 0, -0.075))
bead = rm.part("Level", [rp.lathe([(0, -0.012), (0.024, -0.012), (0.03, 0.012), (0.018, 0.026), (0, 0.028)], "ColorPlastic", "#d3221b", 14, at=(0.437, Y + 0.02, 0.17), z=(1, 0, 0))], fixed, (0.437, Y + 0.02, 0.17))
rm.pose(bead, "Low", move=(0, 0, -0.265))
rm.socket("Muzzle_0", BAR + Vector((0, -0.2, -0.13)), fixed, (0, -1, -0.5))
rm.finish("weapons/glue_dispenser", {"rear": (150, 20, 1.0), "chase": (180, 38, 1.0), "side": (90, 8, 1.0), "front": (-30, 22, 1.0), "label": (172, 6, 1.9, (0, Y, 0.1)), "bar": (160, 18, 2.0, (0.1, -1.05, -0.25))})
