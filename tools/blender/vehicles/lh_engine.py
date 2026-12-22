# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Longhaul: the inline six under the butterfly hood, with radiator and fan. Seen when the hood is gone."""

import math

import bigrig_kit as K
import bigrig_skin as S
import lh_layout as L
from bigrig_kit import Bag, frame, lerp
from mathutils import Matrix, Vector

Y0, Y1 = 1.75, 3.75          # block
BLOCK_Z, HEAD_Z, COVER_Z = (1.55, 2.28), 2.46, 2.66
FAN = Vector((0, 4.12, 2.22))
RADIATOR_Y = 4.42


def engine():
    bag = Bag()
    ym, ly = (Y0 + Y1) / 2, Y1 - Y0
    # block with ribs, sump, head
    bag.box("TrimPaint", (0, ym, sum(BLOCK_Z) / 2), (0.62, ly, BLOCK_Z[1] - BLOCK_Z[0]), 0.05)
    for i in range(7):
        y = lerp(Y0 + 0.12, Y1 - 0.12, i / 6)
        bag.box("TrimPaint", (0, y, 1.94), (0.7, 0.06, 0.6), 0.0)
    bag.box("BrushedSteel", (0, ym, 2.31), (0.66, ly + 0.03, 0.05), 0.01)
    bag.box("TrimPaint", (0, ym, (HEAD_Z + 2.33) / 2), (0.6, ly - 0.02, HEAD_Z - 2.33), 0.02)
    # three ribbed valve covers with hand nuts
    for k in range(3):
        y = lerp(Y0 + 0.34, Y1 - 0.34, k / 2)
        bag.prism("Chrome", K.rrect(0.46, 0.58, 0.08, 3), Matrix.Translation((0, y, HEAD_Z - 0.01)), 0.17, 0.05)
        for x in (-0.12, 0, 0.12):
            bag.box("Chrome", (x, y, HEAD_Z + 0.165), (0.04, 0.44, 0.03), 0.0)
        for d in (-0.2, 0.2):
            bag.lathe("BlackPlastic", [(0.045, 0.0), (0.045, 0.035), (0.03, 0.05), (0, 0.05)], (0.0, y + d, HEAD_Z + 0.17), sides=8)
        bag.tube("ColorPlastic#e07a1c", [(-0.3, y - 0.16, 2.4), (-0.42, y - 0.1, 2.48), (-0.42, y + 0.1, 2.48), (-0.3, y + 0.16, 2.4)], 0.02, 6, corner=0.05)
    # exhaust side (right): six stubs into a log, a turbo at the rear, the pipe down
    log = [(0.52, Y1 - 0.2, 2.24), (0.52, Y0 + 0.35, 2.24), (0.52, Y0 + 0.02, 2.3)]
    bag.tube("ZincAlloy", log, 0.085, 12, corner=0.1)
    for i in range(6):
        y = lerp(Y0 + 0.24, Y1 - 0.24, i / 5)
        bag.tube("ZincAlloy", [(0.28, y, 2.4), (0.45, y, 2.4), (0.52, y, 2.26)], 0.055, 8, corner=0.07, k=2)
        bag.box("ZincAlloy", (0.31, y, 2.4), (0.03, 0.17, 0.12), 0.0)
    t = Vector((0.55, Y0 - 0.12, 2.42))
    _volute(bag, "Gunmetal", t, 0.17)
    _volute(bag, "BrushedSteel", t + Vector((0, 0.24, 0)), 0.19)
    bag.lathe("ZincAlloy", [(0.08, -0.02), (0.08, 0.2)], t, (0, 1, 0), 14)
    bag.pipe("BrushedSteel", t + Vector((0, 0.32, 0)), t + Vector((0, 0.44, 0)), 0.115, 0.09, 18)
    bag.tube("Gunmetal", [t + Vector((0, -0.05, -0.02)), t + Vector((0, -0.2, -0.02)), t + Vector((0.0, -0.2, -0.75))], 0.085, 10, corner=0.12)
    # charge air: a polished pipe over the covers to the intake side
    bag.tube("Chrome", [t + Vector((0.0, 0.22, 0.17)), t + Vector((0, 0.22, 0.42)), (-0.5, Y0 + 0.12, 2.84), (-0.5, Y0 + 0.12, 2.5)], 0.075, 14, corner=0.16, k=5)
    # intake side (left): plenum with runners, filters, pump, dipstick
    bag.prism("BrushedSteel", K.rrect(0.24, ly - 0.5, 0.07, 3), Matrix.Translation((-0.5, ym, 2.36)), 0.2, 0.04)
    for i in range(6):
        y = lerp(Y0 + 0.36, Y1 - 0.36, i / 5)
        bag.tube("BrushedSteel", [(-0.28, y, 2.4), (-0.42, y, 2.44)], 0.05, 8)
    for i, y in enumerate((ym - 0.15, ym + 0.15)):
        bag.lathe("ColorPlastic#e8a51c", [(0.0, 0.0), (0.1, 0.01), (0.115, 0.04), (0.115, 0.3), (0.1, 0.33), (0.0, 0.33)], (-0.45, y, 1.86), sides=16)
        bag.lathe("ZincAlloy", [(0.09, 0.32), (0.13, 0.33), (0.13, 0.39), (0.0, 0.39)], (-0.45, y, 1.86), sides=16)
    bag.lathe("Gunmetal", [(0.0, 0.0), (0.12, 0.0), (0.13, 0.03), (0.13, 0.3), (0.1, 0.34), (0, 0.34)], (-0.47, Y0 + 0.2, 1.9), (0, 1, 0), 16)
    bag.tube("Chrome", [(-0.34, Y0 + 0.5, 1.8), (-0.42, Y0 + 0.5, 2.3), (-0.42, Y0 + 0.5, 2.62)], 0.018, 6)
    bag.lathe("ColorPlastic#e8a51c", [(0.045, 0), (0.045, 0.03), (0.02, 0.05)], (-0.42, Y0 + 0.5, 2.6), sides=10)
    # front: timing cover, pulleys and belts
    bag.prism("ZincAlloy", K.fillet([(-0.3, 1.6), (0.3, 1.6), (0.24, 2.4), (-0.24, 2.4)], 0.09, 3), Matrix(((1, 0, 0, 0), (0, 0, 1, Y1 - 0.02), (0, 1, 0, 0), (0, 0, 0, 1))), 0.09, 0.02)
    wheels = [((0, 1.78), 0.17), ((0, 2.22), 0.12), ((-0.36, 2.2), 0.1), ((0.36, 2.0), 0.09)]
    for (x, z), r in wheels:
        bag.lathe("BrushedSteel", [(0.0, 0.06), (r, 0.06), (r, 0.09), (r - 0.03, 0.11), (r, 0.13), (r, 0.16), (r * 0.5, 0.16), (r * 0.45, 0.13), (0, 0.13)], (x, Y1, z), (0, 1, 0), 14)
    for a, b in ((0, 1), (0, 2), (1, 3)):
        _belt(bag, wheels[a], wheels[b], Y1 + 0.11)
    bag.lathe("ZincAlloy", [(0.0, 0.0), (0.12, 0.0), (0.13, 0.03), (0.13, 0.22), (0.1, 0.25), (0, 0.25)], (-0.36, Y1 + 0.06, 2.2), (0, -1, 0), 16)
    # water: upper and lower hose with clamps
    _hose(bag, [(0.1, Y1 - 0.15, 2.5), (0.1, Y1 + 0.12, 2.72), (0.2, RADIATOR_Y - 0.05, 2.78)])
    _hose(bag, [(0.32, Y1 - 0.1, 1.75), (0.45, Y1 + 0.2, 1.72), (0.45, RADIATOR_Y - 0.04, 1.72)])
    radiator(bag)
    return bag


def _volute(bag, slot, at, r):
    """Snail-shaped housing of a turbo. Fitting, given the maker's mark."""
    path, radii = [], []
    for i in range(12):
        t = i / 11
        a = math.radians(90 - 320 * t)
        path.append(at + Vector((r * 0.78 * math.cos(a), 0, r * 0.78 * math.sin(a))))
        radii.append(lerp(0.09, 0.045, t))
    rings = []
    for p, (a, b), q in zip(path, K.transported(path), radii):
        rings.append([p + (a * math.cos(math.tau * j / 8) + b * math.sin(math.tau * j / 8)) * q for j in range(8)])
    bag.loft(slot, rings)
    bag.lathe(slot, [(0, -0.075), (r * 0.8, -0.07), (r * 0.8, 0.07), (0, 0.075)], at, (0, 1, 0), 18)


def _belt(bag, a, b, y):
    """A flat belt around two pulleys."""
    (pa, ra), (pb, rb) = a, b
    pa, pb = Vector(pa), Vector(pb)
    d = pb - pa
    base = math.atan2(d.y, d.x)
    off = math.acos((ra - rb) / d.length)
    pts = [pa + Vector((math.cos(base + t), math.sin(base + t))) * ra for t in [lerp(off, math.tau - off, i / 8) for i in range(9)]]
    pts += [pb + Vector((math.cos(base + t), math.sin(base + t))) * rb for t in [lerp(-off, off, i / 6) for i in range(7)]]
    center = sum(pts, Vector((0, 0))) / len(pts)
    path = [Vector((p.x, y, p.y)) for p in pts]
    normals = [Vector((p.x - center.x, 0, p.y - center.y)) for p in pts]
    bag.sweep("TireRubber", [(-0.025, -0.012), (0.025, -0.012), (0.025, 0.02), (-0.025, 0.02)], path, normals, closed=True)


def _hose(bag, path):
    bag.tube("BlackPlastic", path, 0.07, 9, corner=0.12, k=4)
    for a, b in ((path[0], path[1]), (path[-1], path[-2])):
        a, b = Vector(a), Vector(b)
        d = (b - a).normalized()
        bag.lathe("ZincAlloy", [(0.072, 0.03), (0.082, 0.03), (0.082, 0.07), (0.072, 0.07)], a, d, 14, loop=True)


def radiator(bag):
    """Core with fins between two tanks, side posts, shroud ring around the fan."""
    y = RADIATOR_Y
    bag.box("BlackPlastic", (0, y + 0.06, 2.24), (1.2, 0.12, 0.98), 0.0)
    for i in range(12):
        bag.box("BrushedSteel", (0, y - 0.004, lerp(1.8, 2.68, i / 11)), (1.16, 0.02, 0.02), 0.0)
    for z in (1.7, 2.78):
        bag.box("Copper", (0, y + 0.06, z), (1.24, 0.2, 0.17), 0.04)
    for x in (-0.62, 0.62):
        bag.box("BlackPlastic", (x, y + 0.06, 2.24), (0.06, 0.18, 1.2), 0.015)
    bag.lathe("Chrome", [(0.09, 0), (0.09, 0.05), (0.07, 0.07), (0, 0.07)], (0.0, y + 0.06, 2.86), sides=14)
    bag.lathe("BlackPlastic", [(0.47, -0.16), (0.5, -0.16), (0.52, 0.02), (0.49, 0.02)], (FAN.x, y, FAN.z), (0, 1, 0), 28, loop=True)


def fan(at=FAN, size=1.0):
    """Seven curved blades on a hub, turning around the length of the truck."""
    bag = Bag()
    c = Matrix.Translation(at) @ Matrix.Scale(size, 4)
    bag.lathe("BrushedSteel", [(0.0, -0.09), (0.07, -0.09), (0.12, -0.05), (0.12, 0.04), (0.08, 0.07), (0, 0.08)], sides=18, m=c @ frame((0, 0, 0), (0, 1, 0)))
    for i in range(7):
        m = c @ Matrix.Rotation(math.tau * i / 7, 4, "Y")
        rows = []
        for t, w, twist in ((0.1, 0.1, 40), (0.2, 0.17, 36), (0.32, 0.21, 30), (0.41, 0.2, 25), (0.45, 0.13, 22)):
            a = math.radians(twist)
            d, u = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
            p = Vector((0, 0, t))
            top = [m @ (p + d * w * q + u * (0.012 + 0.035 * (1 - 4 * q * q))) for q in (-0.5, -0.17, 0.17, 0.5)]
            low = [m @ (p + d * w * q + u * (-0.012 + 0.035 * (1 - 4 * q * q))) for q in (0.5, 0.17, -0.17, -0.5)]
            rows.append(top + low)
        bag.loft("ColorPlastic#e8a51c", rows)
    return bag
