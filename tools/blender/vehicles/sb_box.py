# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Slabside: the cargo box. Riveted walls, corrugated roof with a pit for a launcher, roller door, ladder,
vents, spare tyre, patches."""

import math

import bigrig_chassis as C
import bigrig_gear as G
import bigrig_kit as K
import bigrig_skin as S
import sb_layout as L
from bigrig_kit import Bag, frame, lerp, wall
from mathutils import Matrix, Vector

RIGHT = (-1, 0, 0)
BACK = (0, 1, 0)       # looking at the rear of the truck, into it
DOWN = (0, 0, -1)
YELLOW = "ColorPlastic#f0b414"
WOOD = "ColorPlastic#9a6a3c"
DOOR_Y = L.BOX_Y0 + 0.09
SPARE = Vector((-0.72, -3.55, L.BOX_Z1 + 0.02))


def box_skin():
    zs = [L.BOX_Z0, 1.75, 2.0, 2.4, 2.9, 3.4, 3.8, 4.05] + [L.BOX_Z1 - 0.1 + 0.1 * math.sin(a) for a in [math.pi / 2 * i / 4 for i in range(1, 5)]]
    return S.Skin([L.box_slice(z) for z in zs], inside=(0, -1.9, 2.9))


def shell():
    """The four walls with arches for the rear wheels and the opening of the roller door."""
    skin = box_skin()
    cuts = Bag()
    for sx in (-1, 1):
        for y in L.REAR_Y:
            cuts.lathe("BlackPlastic", [(L.BOX_ARCH_R, 1.2), (L.BOX_ARCH_R, 2.2)], (0, y, L.SQUEEZED_Z), (sx, 0, 0), 60)
    x0, x1, z0, z1 = L.DOOR
    y = L.BOX_Y0
    pts, _ = skin.trace(K.fillet([(x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1)], 0.05, 3), BACK, 0.0, True)
    S.add_hole(cuts, pts, BACK, 0.2, 0.3)
    return Bag().absorb(S.relax(S.boolean(skin.shell("box", 0.08, "BodyPaint", "BlackPlastic"), cuts))), skin


def walls(skin):
    """What is riveted onto the walls: battens, rails, stripe, arch lips, patches."""
    right = Bag()

    def up(y, z0, z1, n=8):
        return skin.trace([(3, y, lerp(z0, z1, i / n)) for i in range(n + 1)], RIGHT)

    def along(z, y0, y1, n=14):
        return skin.trace([(3, lerp(y0, y1, i / n), z) for i in range(n + 1)], RIGHT)

    # battens with rivets at both ends of the calm middle panel
    for y in (0.36, -0.94, -2.7, -4.1):
        pts, nn = up(y, 2.33, 4.06)
        right.sweep("BodyPaint", [(-0.075, -0.02), (0.075, -0.02), (0.062, 0.024), (-0.062, 0.024)], pts, nn)
        pts, nn = up(y, 2.42, 3.88)
        S.rivet_line(right, "ZincAlloy", [p + n * 0.02 for p, n in zip(pts, nn)], nn, 0.16, r=0.031, h=0.024)
    # cant rail and rub rail
    y0, y1 = L.BOX_Y0 + 0.1, L.BOX_Y1 - 0.1
    pts, nn = along(4.03, y0, y1)
    right.sweep("BodyPaint", [(-0.06, -0.02), (0.06, -0.02), (0.05, 0.03), (-0.05, 0.03)], pts, nn)
    S.rivet_line(right, "ZincAlloy", [p + n * 0.026 for p, n in zip(pts, nn)], nn, 0.2, r=0.031, h=0.024)
    pts, nn = along(2.24, y0, y1)
    right.sweep("BlackPlastic", [(-0.07, -0.02), (0.07, -0.02), (0.06, 0.05), (0.02, 0.07), (-0.02, 0.07), (-0.06, 0.05)], pts, nn)
    # stripe in the accent colour, at the height of the cab's stripe
    for a, b in ((0.27, -0.85), (-1.03, -2.61), (-2.79, -4.01)):
        pts, nn = along(2.87, a, b)
        right.sweep("TrimPaint", [(-0.055, -0.02), (0.055, -0.02), (0.05, 0.016), (-0.05, 0.016)], pts, nn)
    # lips and mudguards over the rear wheels
    for y in L.REAR_Y:
        reach = 53
        lip = [(3, q, z) for q, z in L.arch(y, L.SQUEEZED_Z, L.BOX_ARCH_R + 0.02, 90 - reach, 90 + reach, 14)]
        pts, nn = skin.trace(lip, RIGHT)
        right.sweep("BlackPlastic", [(-0.05, -0.03), (0.05, -0.03), (0.055, 0.03), (0.015, 0.09), (-0.045, 0.1), (-0.065, 0.07)], pts, nn)
        path = [(1.22, q, z) for q, z in L.arch(y, L.SQUEEZED_Z, L.BOX_ARCH_R + 0.02, 24, 156, 14)]
        normals = [(0, q - y, z - L.SQUEEZED_Z) for _, q, z in path]
        right.sweep("BlackPlastic", [(-0.42, 0.0), (0.42, 0.0), (0.42, 0.035), (-0.42, 0.035)], path, normals)
    # lashing rings along the rub rail
    for y in (0.0, -1.35, -2.2, -3.1, -3.75):
        p, n = skin.cast((3, y, 2.24), RIGHT)
        ring = [p + n * 0.09 + Vector((0, 0.045 * math.sin(a), -0.045 + 0.045 * math.cos(a))) for a in [math.tau * i / 10 for i in range(10)]]
        right.tube("ZincAlloy", ring, 0.014, 5, closed=True)
        right.box("ZincAlloy", (0, 0.0, 0.075), (0.07, 0.045, 0.05), 0.0, m=wall(p, n))
    bag = Bag().both(right)
    # battle damage: patches that do not match, one side each
    right_side = [((-3.4, 3.35), (0.86, 0.6), 5, "ZincAlloy"), ((-0.3, 2.55), (0.62, 0.42), -4, "ZincAlloy"), ((-3.05, 2.62), (0.5, 0.36), 0, "TrimPaint")]
    left_side = [((-3.62, 2.6), (0.7, 0.46), -6, "ZincAlloy"), ((-0.32, 3.45), (0.72, 0.66), 3, "TrimPaint")]
    for sx, patches in ((1, right_side), (-1, left_side)):
        for (y, z), (w, h), turn, slot in patches:
            c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
            corners = [(3 * sx, y + a * c - b * s, z + a * s + b * c) for a, b in ((-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2))]
            G.patch(bag, skin, corners, (-sx, 0, 0), slot, 0.03, 0.03)
    return bag


def tools_on_walls(skin):
    """A shovel clamped to the left wall and a tow rope hung up on the right one."""
    bag = Bag()
    z = 1.93
    # shovel: wooden shaft, steel blade with a socket, D-shaped grip
    p, n = skin.cast((-3, -0.1, z), (1, 0, 0))
    x = p.x - 0.065
    bag.tube(WOOD, [(x, -0.42, z), (x, 0.42, z)], 0.03, 8)
    bag.tube("ZincAlloy", [(x, -0.28, z), (x, -0.46, z)], 0.036, 8, taper=1.15)
    rows = []
    for y, half, lift in ((-0.4, 0.035, 0.0), (-0.47, 0.14, 0.02), (-0.7, 0.155, 0.02), (-0.82, 0.1, 0.012), (-0.88, 0.02, 0.0)):
        dish = [(-1, 0.03), (-0.5, 0.008), (0, 0.0), (0.5, 0.008), (1, 0.03)]
        outer = [(x + 0.012 - lift - d, y, z + half * s) for s, d in dish]
        rows.append(outer + [(q[0] + 0.026, q[1], q[2]) for q in reversed(outer)])
    bag.loft("ZincAlloy", rows)
    grip = [(x, 0.4, z), (x, 0.46, z - 0.075), (x, 0.58, z - 0.075), (x, 0.58, z + 0.075), (x, 0.46, z + 0.075), (x, 0.4, z)]
    bag.tube("ColorPlastic#c4241c", grip, 0.022, 6, corner=0.025, k=2)
    for y in (-0.14, 0.24):
        bag.box("BlackPlastic", (x + 0.03, y, z), (0.1, 0.07, 0.14), 0.014)
        bag.box("ZincAlloy", (x - 0.035, y, z), (0.02, 0.09, 0.1), 0.006)
        bag.bolt("ZincAlloy", (x - 0.042, y, z + 0.055), (-1, 0, 0), 0.022, 0.02, washer=False)
    # rope: three flat turns over two pegs, with an eye and a hook at the ends
    p, n = skin.cast((3, -0.1, z), RIGHT)
    x = p.x
    for k in range(3):
        a, b, h = -0.62 + 0.012 * k, 0.4 - 0.012 * k, 0.1 + 0.05 * k
        turn = [(x + 0.045, b, z + h), (x + 0.045, a, z + h), (x + 0.045, a - 0.02 * k, z - h - 0.012 * k), (x + 0.045, b + 0.02 * k, z - h - 0.012 * k)]
        bag.tube("ColorPlastic#c9b48a", turn, 0.024, 6, corner=h * 0.95, k=5, closed=True)
    for y in (-0.52, 0.3):
        bag.box("BlackPlastic", (x + 0.03, y, z), (0.1, 0.07, 0.42), 0.014)
        bag.box("BlackPlastic", (x + 0.085, y, z + 0.12), (0.03, 0.07, 0.2), 0.01)
    bag.tube("ColorPlastic#c9b48a", [(x + 0.07, -0.3, z + 0.19), (x + 0.08, -0.22, z + 0.02), (x + 0.075, -0.2, z - 0.12)], 0.024, 6, corner=0.05)
    bag.tube("ColorPlastic#c4241c", [(x + 0.075, -0.2, z - 0.1), (x + 0.075, -0.2, z - 0.2), (x + 0.075, -0.12, z - 0.24), (x + 0.075, -0.08, z - 0.17)], 0.024, 6, corner=0.04, k=3, round_ends=True)
    return bag


def front_wall(skin):
    """Corrugated bulkhead towards the cab."""
    bag = Bag()
    y = L.BOX_Y1 - 0.02
    pts = []
    n = 16
    for i in range(n):
        x = lerp(-1.44, 1.44, i / n)
        w = 2.88 / n
        pts += [(x, 0.0), (x + w * 0.2, 0.05), (x + w * 0.5, 0.05), (x + w * 0.7, 0.0)]
    pts += [(1.44, 0.0), (1.44, -0.04), (-1.44, -0.04)]
    bag.loft("BodyPaint", [[(x, y + d, z) for x, d in pts] for z in (1.8, 4.04)])
    return bag


# ---------------------------------------------------------------------------------------------
# Roof


def corrugated(bag, slot, x0, x1, y0, y1, z, step=0.17, h=0.045):
    """A sheet with ribs across the truck."""
    n = max(2, round((y1 - y0) / step))
    w = (y1 - y0) / n
    pts = []
    for i in range(n):
        y = y0 + w * i
        pts += [(y, 0.0), (y + w * 0.22, h), (y + w * 0.5, h), (y + w * 0.72, 0.0)]
    pts += [(y1, 0.0), (y1, -0.05), (y0, -0.05)]
    bag.loft(slot, [[(x, y, z + d) for y, d in pts] for x in (x0, x1)])


def roof():
    """Corrugated sheets before and behind a pit whose floor carries the launcher; vents, hatch, rails."""
    bag = Bag()
    y0, y1, hw, floor = L.PIT
    z = L.BOX_Z1 - 0.045
    corrugated(bag, "BodyPaint", -1.5, 1.5, L.BOX_Y0 + 0.12, y0 - 0.05, z)
    corrugated(bag, "BodyPaint", -1.5, 1.5, y1 + 0.05, L.BOX_Y1 - 0.12, z)
    for sx in (-1, 1):
        x = sx * (hw + 1.53) / 2
        bag.box("BodyPaint", (x, (y0 + y1) / 2, z - 0.02), (1.53 - hw, y1 - y0 + 0.1, 0.05), 0.0)
        # walls and armoured rim of the pit
        bag.box("BodyPaint", (sx * (hw + 0.03), (y0 + y1) / 2, (floor + L.BOX_Z1) / 2), (0.06, y1 - y0 + 0.12, L.BOX_Z1 - floor + 0.1), 0.0)
        bag.box("ZincAlloy", (sx * (hw + 0.03), (y0 + y1) / 2, L.BOX_Z1 + 0.03), (0.13, y1 - y0 + 0.19, 0.07), 0.018)
    for y, s in ((y0 - 0.03, 1), (y1 + 0.03, -1)):
        bag.box("BodyPaint", (0, y, (floor + L.BOX_Z1) / 2), (hw * 2 - 0.0, 0.06, L.BOX_Z1 - floor + 0.1), 0.0)
        bag.box("ZincAlloy", (0, y, L.BOX_Z1 + 0.028), (hw * 2 - 0.06, 0.13, 0.066), 0.018)
        for k in range(9):
            bag.rivet("ZincAlloy", (lerp(-1.1, 1.1, k / 8), y, L.BOX_Z1 + 0.06), (0, 0, 1), 0.03, 0.022)
    for sx in (-1, 1):
        for k in range(10):
            bag.rivet("ZincAlloy", (sx * (hw + 0.03), lerp(y0 + 0.1, y1 - 0.1, k / 9), L.BOX_Z1 + 0.064), (0, 0, 1), 0.03, 0.022)
    # floor of the pit: planks between steel skids, and the ring a launcher is bolted to
    yc, long = (y0 + y1) / 2, y1 - y0
    bag.box("BlackPlastic", (0, yc, floor - 0.08), (hw * 2 + 0.04, long + 0.04, 0.1), 0.0)
    planks = 8
    w = hw * 2 / planks
    for k in range(planks):
        bag.box(WOOD, (-hw + w * (k + 0.5), yc, floor - 0.05), (w - 0.035, long - 0.02, 0.1), 0.016)
        for y in (y0 + 0.14, y1 - 0.14):
            bag.rivet("ZincAlloy", (-hw + w * (k + 0.5), y, floor - 0.002), (0, 0, 1), 0.03, 0.016)
    for k in (2, 6):
        bag.box("ZincAlloy", (-hw + w * k, yc, floor - 0.03), (0.09, long - 0.02, 0.08), 0.014)
    bag.lathe("BrushedSteel", [(0.3, -0.03), (0.46, -0.03), (0.46, 0.012), (0.3, 0.012)], (0, L.RACK_MOUNT.y, floor), sides=32, loop=True)
    for k in range(8):
        a = math.tau * (k + 0.5) / 8
        bag.bolt("ZincAlloy", (0.38 * math.cos(a), L.RACK_MOUNT.y + 0.38 * math.sin(a), floor + 0.008), (0, 0, 1), 0.028, 0.02, washer=False)
    for sx in (-1, 1):
        for y in (y0 + 0.2, y1 - 0.2):
            G.lifting_eye(bag, Vector((sx * (hw - 0.16), y, floor)), Vector((0, 0, 1)), 0.9)
    # mushroom vents, hatch and spare wheel on the rear roof
    top = L.BOX_Z1
    for x, y in ((0.46, -3.0), (1.08, -3.0)):
        bag.lathe("ZincAlloy", [(0.14, -0.06), (0.14, 0.1), (0.225, 0.095), (0.235, 0.11), (0.232, 0.13), (0.19, 0.165), (0.1, 0.19), (0.0, 0.197)], (x, y, top), sides=22)
        for k in range(8):
            a = math.tau * k / 8
            bag.box("InteriorDark", (x + 0.14 * math.cos(a), y + 0.14 * math.sin(a), top + 0.055), (0.012, 0.055, 0.05), 0.0, rot=(0, 0, math.degrees(a)))
    bag.prism("BlackPlastic", K.rrect(0.94, 0.84, 0.08), Matrix.Translation((0.76, -3.85, top - 0.03)), 0.06, 0.01)
    bag.prism("BodyPaint", K.rrect(0.86, 0.76, 0.08), Matrix.Translation((0.76, -3.85, top)), 0.085, 0.024)
    for sx in (-0.2, 0.2):
        bag.tube("ZincAlloy", [(0.76 + sx, -4.05, top + 0.06), (0.76 + sx, -4.05, top + 0.13), (0.76 + sx, -3.9, top + 0.13), (0.76 + sx, -3.9, top + 0.06)], 0.016, 6, corner=0.03)
        bag.box("ZincAlloy", (0.76 + sx, -3.45, top + 0.05), (0.13, 0.12, 0.06), 0.012)
    spare_wheel(bag)
    return bag


def spare_wheel(bag):
    """A spare tyre flat on the roof, with tread blocks, dished rim and two straps."""
    r, w = 0.64, 0.42
    c = SPARE
    prof = [(0.36, 0.03), (0.4, 0.0), (0.54, 0.0), (0.61, 0.05), (r, 0.11), (r, w - 0.11), (0.61, w - 0.05), (0.54, w), (0.4, w), (0.36, w - 0.03)]
    bag.lathe("TireRubber", prof, c, sides=40, loop=True)
    for i in range(24):
        a = math.tau * i / 24
        m = Matrix.Translation(c) @ Matrix.Rotation(a, 4, "Z")
        for k, z in enumerate((0.13, 0.29)):
            bag.box("TireRubber", (r + 0.005, 0.035 * (1 if k else -1), z), (0.05, 0.1, 0.12), 0.0, m=m)
    rim = [(0.0, 0.1), (0.1, 0.1), (0.12, 0.13), (0.24, 0.13), (0.3, 0.25), (0.345, w - 0.05), (0.38, w - 0.02), (0.38, w - 0.06), (0.36, 0.05)]
    bag.lathe("ZincAlloy", rim, c, sides=30)
    for i in range(6):
        a = math.tau * i / 6
        bag.bolt("ZincAlloy", c + Vector((0.18 * math.cos(a), 0.18 * math.sin(a), 0.13)), (0, 0, 1), 0.03, 0.03, washer=False)
    for sx in (-0.26, 0.26):
        # the strap follows the tread and the shoulder of the tyre down to an eye on the roof
        half = [(0.74, 0.0, 0.7), (0.64, 0.1, 0.25), (0.632, 0.31, 0.2), (0.57, 0.392, 1.0), (0.48, w + 0.01, 3.0), (0.36, w + 0.014, 9.0)]
        rows = [(c + Vector((sx, -y, z)), Vector((0, -1, lean)).normalized()) for y, z, lean in half]
        rows += [(c + Vector((sx, y, z)), Vector((0, 1, lean)).normalized()) for y, z, lean in reversed(half)]
        bag.sweep(YELLOW, [(-0.036, -0.004), (0.036, -0.004), (0.036, 0.014), (-0.036, 0.014)], [r[0] for r in rows], [r[1] for r in rows])
        bag.box("ZincAlloy", c + Vector((sx, -0.02, w + 0.03)), (0.1, 0.16, 0.05), 0.01)
        bag.tube("ZincAlloy", [c + Vector((sx - 0.045, -0.02, w + 0.05)), c + Vector((sx + 0.045, -0.02, w + 0.05))], 0.02, 6)
        for sy in (-1, 1):
            bag.box("ZincAlloy", c + Vector((sx, sy * 0.76, -0.005)), (0.11, 0.09, 0.06), 0.012)


# ---------------------------------------------------------------------------------------------
# Rear


def rear(skin):
    """Roller door with badge and lock bars, corner irons, ladder, header lights."""
    bag = Bag()
    x0, x1, z0, z1 = L.DOOR
    y = DOOR_Y
    # curtain: one ribbed sheet
    n = 15
    w = (z1 - z0 + 0.06) / n
    pts = []
    for i in range(n):
        z = z0 - 0.03 + w * i
        pts += [(z, 0.0), (z + w * 0.12, 0.028), (z + w * 0.62, 0.034), (z + w * 0.86, 0.0)]
    pts += [(z1 + 0.03, 0.0), (z1 + 0.03, -0.04), (z0 - 0.03, -0.04)]
    bag.loft("TrimPaint", [[(x, y - d, z) for z, d in pts] for x in (x0 - 0.03, x1 + 0.03)])
    # bottom bar with warning stripes, handles, seal
    back = (0, -1, 0)
    xc, half = (x0 + x1) / 2, (x1 - x0) / 2
    bag.box("BlackPlastic", (xc, y - 0.04, z0 + 0.1), (half * 2 - 0.02, 0.05, 0.2), 0.012)
    face = S.Skin([[(x, y - 0.066, z) for z in (z0, z0 + 0.2)] for x in (x0, x1)], closed=False, inside=(0, 0, 2))
    G.hazard(bag, face, x0 + 0.06, x1 - 0.06, z0 + 0.1, 0.07, BACK, YELLOW)
    for x in (xc - 0.55, xc + 0.55):
        bag.tube("Chrome", [(x - 0.12, y - 0.05, z0 + 0.32), (x - 0.12, y - 0.12, z0 + 0.32), (x + 0.12, y - 0.12, z0 + 0.32), (x + 0.12, y - 0.05, z0 + 0.32)], 0.02, 6, corner=0.04)
        for d in (-0.12, 0.12):
            bag.lathe("Chrome", [(0.045, 0.02), (0.045, 0.05), (0.03, 0.06)], (x + d, y, z0 + 0.32), back, 10)
    # round steel plate with the maker's badge
    at = Vector((xc, y - 0.034, 3.12))
    bag.lathe("ZincAlloy", [(0.0, -0.01), (0.47, -0.01), (0.47, 0.018), (0.44, 0.03), (0.0, 0.03)], at, back, 40)
    for i in range(10):
        a = math.tau * i / 10
        bag.rivet("ZincAlloy", at + Vector((0.41 * math.cos(a), -0.028, 0.41 * math.sin(a))), back, 0.028, 0.02)
    G.badge(bag, wall(at + Vector((0, -0.028, 0)), back), 0.33)
    # frame round the opening
    for x in (x0 - 0.05, x1 + 0.05):
        bag.box("BlackPlastic", (x, L.BOX_Y0 - 0.004, (z0 + z1) / 2), (0.1, 0.09, z1 - z0 + 0.2), 0.015)
    bag.box("BlackPlastic", (xc, L.BOX_Y0 - 0.008, z1 + 0.05), (x1 - x0 + 0.24, 0.1, 0.1), 0.015)
    bag.box("ZincAlloy", (xc, L.BOX_Y0 - 0.02, z0 - 0.06), (x1 - x0 + 0.24, 0.16, 0.08), 0.02)
    # corner irons, riveted
    for sx in (-1, 1):
        x = sx * 1.565
        for z_a, z_b in ((1.66, 4.0),):
            bag.box("ZincAlloy", (x, L.BOX_Y0 + 0.0, (z_a + z_b) / 2), (0.16, 0.05, z_b - z_a), 0.012)
            bag.box("ZincAlloy", (sx * (L.BOX_HW + 0.012), L.BOX_Y0 + 0.13, (z_a + z_b) / 2), (0.06, 0.24, z_b - z_a), 0.012)
            for k in range(9):
                z = lerp(z_a + 0.1, z_b - 0.1, k / 8)
                bag.rivet("ZincAlloy", (x, L.BOX_Y0 - 0.024, z), back, 0.03, 0.022)
                bag.rivet("ZincAlloy", (sx * (L.BOX_HW + 0.04), L.BOX_Y0 + 0.16, z), (sx, 0, 0), 0.03, 0.022)
    # ladder beside the door
    lx, ly = 1.27, L.BOX_Y0 - 0.13
    for sx in (-0.15, 0.15):
        bag.tube("ZincAlloy", [(lx + sx, L.BOX_Y0 + 0.02, 1.72), (lx + sx, ly, 1.8), (lx + sx, ly, 4.32), (lx + sx, L.BOX_Y0 + 0.1, 4.46), (lx + sx, L.BOX_Y0 + 0.32, 4.44), (lx + sx, L.BOX_Y0 + 0.36, 4.18)], 0.026, 8, corner=0.07)
    for k in range(8):
        z = lerp(1.92, 4.22, k / 7)
        bag.cyl("ZincAlloy", (lx - 0.15, ly, z), (lx + 0.15, ly, z), 0.021, sides=7, bevel=0.0)
    # three marker lights in the header
    for x in (xc - 0.25, xc, xc + 0.25):
        bag.box("BlackPlastic", (x, L.BOX_Y0 - 0.01, 4.075), (0.18, 0.05, 0.075), 0.012)
        bag.box("TaillightLens", (x, L.BOX_Y0 - 0.032, 4.075), (0.13, 0.03, 0.045), 0.01)
    return bag


def beacon():
    """A rotating beacon, modelled around its foot: rubber base, reflector, amber dome with a cap."""
    bag = Bag()
    bag.lathe("BlackPlastic", [(0.0, -0.03), (0.15, -0.03), (0.15, 0.02), (0.13, 0.05), (0.0, 0.05)], sides=20)
    bag.lathe("Chrome", [(0.05, 0.04), (0.035, 0.1), (0.05, 0.16), (0.0, 0.16)], sides=12)
    bag.lathe("SignalLens", [(0.12, 0.04), (0.122, 0.06), (0.118, 0.17), (0.1, 0.215), (0.0, 0.225)], sides=20)
    bag.lathe("BlackPlastic", [(0.0, 0.215), (0.06, 0.215), (0.055, 0.24), (0.0, 0.245)], sides=14)
    for i in range(6):
        a = math.tau * i / 6
        bag.box("Chrome", (0.125 * math.cos(a), 0.125 * math.sin(a), 0.11), (0.012, 0.012, 0.13), 0.0)
    return bag


WHIP = Vector((-1.42, 0.42, L.BOX_Z1 + 0.01))
BEACONS = [Vector((sx * 1.4, L.BOX_Y0 + 0.24, L.BOX_Z1 - 0.01)) for sx in (-1, 1)]
