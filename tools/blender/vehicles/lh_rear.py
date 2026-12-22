# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Longhaul: frame and everything behind the cab. Rails, catwalk, fifth wheel, tandem fenders, stacks,
tanks and steps, lights, mud flaps and the under-ride bar."""

import math

import bigrig_chassis as C
import bigrig_gear as G
import bigrig_kit as K
import bigrig_skin as S
import lh_layout as L
import lh_nose
from bigrig_kit import Bag, frame, lerp, wall
from mathutils import Matrix, Vector

RAIL_FACE = L.RAIL_X + 0.1     # outer face of a frame rail
TANK_X, TANK_Z, TANK_R = 1.31, 1.21, 0.45
TANK_Y = (-1.12, 0.92)
BOX_Y = (1.02, 1.8)
STACK = Vector((1.65, -1.97, 2.42))
STACK_TOP = L.EXHAUSTS[1].z
FLAP_Y = -5.0
BAR_Y = -5.16
PLATE = "BlackPlastic"


def rails():
    """The frame with its horns, and the die-cast base below it."""
    bag = C.ladder_frame(L.RAIL_X, L.RAIL_Z0, L.RAIL_Z1, L.FRAME_Y0, 4.45, (-4.85, -3.2, -2.0), (-4.7, -4.4, -3.75, -3.45, -2.95, -2.65, -2.05, -1.75))
    z0, z1, xo, xi = L.RAIL_Z0, L.RAIL_Z1, RAIL_FACE, RAIL_FACE - 0.2
    # the horns drop below the grille to reach the bumper
    right = Bag()
    rows = [(4.4, z0 + 0.01, z1 - 0.01), (4.6, z0 - 0.03, z1 - 0.1), (4.8, 1.12, 1.4), (L.FRAME_Y1, 1.08, 1.34)]
    right.loft(PLATE, [[(xi + 0.01, y, a), (xo - 0.01, y, a), (xo - 0.01, y, b), (xi + 0.01, y, b)] for y, a, b in rows])
    bag.both(right)
    # frame end plate that carries the hitch
    bag.box(PLATE, (0, L.FRAME_Y0, 1.42), (1.5, 0.07, 0.56), 0.02)
    # radiator cross member and the closed floor below the nose
    bag.box(PLATE, (0, 4.7, z0 + 0.12), (1.25, 0.5, 0.2), 0.03)
    y0, y1 = -1.55, 4.75
    outline = K.fillet([(-0.78, y0), (0.78, y0), (0.78, 2.75), (0.66, 3.1), (0.66, y1), (-0.66, y1), (-0.66, 3.1), (-0.78, 2.75)], 0.1, 2)
    C.base_plate(bag, outline, 1.27, [("RUG BURN", 0.4, 0.27), ("LONGHAUL  1:64", -0.4, 0.27)], -0.12, [(0, 3.35), (0, -1.32)], (0.0, 2.75))
    C.gearbox(bag, 1.0, 2.35, 1.27, 0.36)
    # an air tank slung between the rails at the open end
    C.drum(bag, "TrimPaint", (-0.44, -4.62, 1.52), (0.44, -4.62, 1.52), 0.15, 0.05, 18)
    for x in (-0.25, 0.25):
        C.strap(bag, "ZincAlloy", (x, -4.62, 1.52), (1, 0, 0), 0.15, 0.05, (0, 0, 1), 0.014)
    # exhaust pipes moulded into the base, one per side
    right = Bag()
    right.tube("ZincAlloy", [(0.36, 2.9, 1.25), (0.62, 2.5, 1.25), (0.62, -1.4, 1.25), (0.62, -1.62, 1.4)], 0.07, 8, corner=0.15)
    return bag.both(right)


# ---------------------------------------------------------------------------------------------
# Deck and fifth wheel


def deck():
    """Diamond-plate catwalk behind the sleeper, air lines, and the fifth wheel on its frame."""
    bag = Bag()
    z = L.DECK_Z
    y0, y1 = -2.42, -1.72
    bag.box("ZincAlloy", (0, (y0 + y1) / 2, z - 0.03), (1.62, y1 - y0, 0.06), 0.012)
    bag.tread("ZincAlloy", Matrix.Translation((0, (y0 + y1) / 2 - 0.06, z - 0.002)), 1.5, 0.5, 0.125, 0.016)
    for x in (-0.6, 0.6):
        bag.box(PLATE, (x, (y0 + y1) / 2, 1.75), (0.1, 0.5, 0.18), 0.015)
    # air lines: red and blue, from the sleeper's back to couplings on the deck
    wall_y = L.CAB_Y0 - 0.01
    for x, color in ((-0.2, C.RED), (0.2, C.BLUE)):
        C.gladhand(bag, (x, wall_y + 0.02, 3.12), (0, -1, 0), color)
        C.curly_line(bag, color, (x, wall_y - 0.1, 3.08), (x * 0.9, wall_y - 0.13, z), turns=7)
    bag.box("ZincAlloy", (0, wall_y - 0.13, z + 0.03), (0.62, 0.14, 0.08), 0.015)

    # fifth wheel: a greasy horseshoe with a throat that opens to the rear
    c, top, r = L.RACK_MOUNT.y, L.PLATE_Z, 0.72
    arc = [(r * math.cos(a), c + r * math.sin(a) * 0.92) for a in [math.radians(-28 + 236 * i / 22) for i in range(23)]]
    left, right_ = arc[-1], arc[0]
    throat = [(-0.16, c - 0.2)] + [(0.16 * math.cos(a), c + 0.0 + 0.16 * math.sin(a)) for a in [math.pi - math.pi * i / 6 for i in range(7)]] + [(0.16, c - 0.2)]
    outline = arc + [(-0.68, c - 0.86), (-0.44, c - 0.92)] + throat + [(0.44, c - 0.92), (0.68, c - 0.86)]
    bag.prism("Gunmetal", outline, Matrix.Translation((0, 0, top - 0.09)), 0.09, 0.02)
    bag.lathe("BrushedSteel", [(0.165, -0.07), (0.3, -0.07), (0.3, 0.008), (0.165, 0.008)], (0, c, top), sides=24, loop=True)
    for i in range(7):
        a = math.radians(15 + 150 * i / 6)
        bag.box("InteriorDark", (0.52 * math.cos(a), c + 0.5 * math.sin(a), top + 0.001), (0.035, 0.17, 0.012), 0.0, rot=(0, 0, math.degrees(a) - 90))
    # ribs below and the tilting saddle
    bag.box("Gunmetal", (0, c + 0.12, top - 0.15), (1.2, 0.5, 0.14), 0.03)
    for sx in (-1, 1):
        saddle = [(-0.34, 0.0), (0.34, 0.0), (0.17, 0.27), (-0.17, 0.27)]
        m = Matrix(((0, 0, 1, sx * 0.62 - 0.05), (1, 0, 0, c + 0.1), (0, 1, 0, L.RAIL_Z1 - 0.01), (0, 0, 0, 1)))
        bag.prism("ZincAlloy", saddle, m, 0.1, 0.02)
        bag.cyl("Chrome", (sx * 0.62 - 0.08, c + 0.1, 1.9), (sx * 0.62 + 0.08, c + 0.1, 1.9), 0.05, sides=12)
        bag.box(PLATE, (sx * 0.62, c + 0.1, L.RAIL_Z1 + 0.012), (0.24, 1.1, 0.05), 0.012)
    bag.tube("ZincAlloy", [(-0.5, c - 0.35, top - 0.13), (-0.92, c - 0.35, top - 0.13), (-0.98, c - 0.3, top - 0.13)], 0.022, 8, corner=0.05)
    return bag


# ---------------------------------------------------------------------------------------------
# Rear fenders


def fender_line():
    """Side view of the tandem fender's crown: up, over both wheels with a slight dip, and down."""
    a, b = L.REAR_Y
    r = L.WHEEL_R + 0.15
    zc = L.WHEEL_R + L.TRAVEL
    pts = [(a + 0.98, 1.36), (a + 0.93, 1.6)]
    pts += [(a + (r + 0.01) * math.cos(t), zc + r * math.sin(t)) for t in [math.radians(q) for q in (46, 62, 78, 94, 108)]]
    mid = (a + b) / 2
    pts += [(mid + 0.3, 1.93), (mid, 1.9), (mid - 0.3, 1.93)]
    pts += [(b + (r + 0.01) * math.cos(t), zc + r * math.sin(t)) for t in [math.radians(q) for q in (72, 86, 102, 118, 134)]]
    pts += [(b - 0.93, 1.6), (b - 0.97, 1.36)]
    return [Vector((0, y, z)) for y, z in pts]


def rear_fenders():
    line = fender_line()
    # smooth it, then even steps
    fine = []
    for i in range(len(line) - 1):
        p0, p1, p2, p3 = line[max(i - 1, 0)], line[i], line[i + 1], line[min(i + 2, len(line) - 1)]
        fine += [0.5 * ((2 * p1) + (p2 - p0) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t + (3 * p1 - p0 - 3 * p2 + p3) * t**3) for t in (0, 0.25, 0.5, 0.75)]
    fine.append(line[-1])
    total = sum((b - a).length for a, b in zip(fine, fine[1:]))
    path = lh_nose._even(fine, total, 30)
    # the tyres reach from x 0.845 to 1.795 and rise into the fender when the springs are flat
    x0, x1 = 0.8, 1.836
    rings = []
    for i, (p, t) in enumerate(zip(path, K.tangents(path))):
        out = Vector((0, t.z, -t.y))
        if out.dot(p - Vector((0, sum(L.REAR_Y) / 2, 0.4))) < 0:
            out = -out
        prof = [(x0, -0.1), (x0 + 0.01, -0.035), (x0 + 0.05, -0.008)] + [(lerp(x0 + 0.1, x1 - 0.24, i / 5), 0.012 * math.sin(math.pi * i / 5)) for i in range(6)]
        prof += [(x1 - 0.24 + 0.24 * math.sin(a), -0.24 * (1 - math.cos(a))) for a in [math.pi / 2 * i / 6 for i in range(1, 7)]] + [(x1, -0.3)]
        # the side wall gets a little lower towards both ends: softer corners
        low = lerp(0.72, 1.0, K.smooth(min(i, len(path) - 1 - i) / 3))
        rings.append([Vector((x, 0, 0)) + p + out * (d * low if x > x1 - 0.2 else d) for x, d in prof])
    skin = S.Skin(rings, closed=False, inside=(1.35, sum(L.REAR_Y) / 2, 0.8))
    right = Bag().absorb(S.relax(skin.shell("rear fender", 0.03, "BodyPaint", "BlackPlastic"), inside=3.0))
    lh_nose.wire_edge(right, rings, 0.026)
    lh_nose.speed_line(right, skin, [r[5] for r in rings])
    # brackets to the frame
    for y in (-2.75, -3.65):
        right.box(PLATE, (0.75, y, 1.76), (0.16, 0.1, 0.06), 0.012)
        right.box(PLATE, (RAIL_FACE + 0.02, y, 1.68), (0.05, 0.14, 0.24), 0.012)
    left = lh_nose.mirrored(rings)
    return Bag().both(right), [skin, left]


# ---------------------------------------------------------------------------------------------
# Exhaust


def stack_feet():
    """Elbows from the engine room to the stacks and the straps that hold them to the sleeper."""
    right = Bag()
    x, y, z = STACK
    right.tube("Chrome", [(x, y, z + 0.02), (x, y, z - 0.26), (0.72, y, z - 0.26), (0.72, y, 1.6)], 0.095, 14, corner=0.17, k=5)
    for q in (x - 0.35, 1.0):
        right.lathe("ZincAlloy", [(0.1, -0.03), (0.115, -0.03), (0.115, 0.03), (0.1, 0.03)], (q, y, z - 0.26), (1, 0, 0), 16, loop=True)
    for h in (z + 0.33, z + 1.4):
        right.box("Chrome", (x - 0.24, y + 0.09, h), (0.3, 0.05, 0.07), 0.012)
        right.box("Chrome", (1.33, L.CAB_Y0 - 0.02, h), (0.14, 0.08, 0.12), 0.015)
        right.box("Chrome", (1.33, y + 0.09, h), (0.07, 0.14, 0.07), 0.012)
    return Bag().both(right)


# ---------------------------------------------------------------------------------------------
# Tanks, steps, battery box: these can be shot off


def side_part():
    """Right side: fuel tank under straps, two steps, battery box."""
    bag = Bag()
    y0, y1 = TANK_Y
    C.drum(bag, "BrushedSteel", (TANK_X, y0, TANK_Z), (TANK_X, y1, TANK_Z), TANK_R, 0.08, 36)
    for y in (y0 + 0.42, y1 - 0.42):
        C.strap(bag, "Chrome", (TANK_X, y, TANK_Z), (0, 1, 0), TANK_R, 0.1, (0.35, 0, 1), 0.024)
    # filler with cap and chain, and a drain plug
    at = Vector((TANK_X + TANK_R * math.cos(math.radians(48)), y0 + 0.21, TANK_Z + TANK_R * math.sin(math.radians(48))))
    n = Vector((math.cos(math.radians(48)), 0, math.sin(math.radians(48))))
    bag.lathe("Chrome", [(0.09, -0.04), (0.09, 0.03), (0.115, 0.035), (0.115, 0.085), (0.09, 0.1), (0.03, 0.105), (0.03, 0.12), (0, 0.12)], at, n, 18)
    for k in range(2):
        bag.box("Chrome", (0, 0, 0.115), (0.2, 0.03, 0.03), 0.008, m=frame(at, n) @ Matrix.Rotation(math.pi / 2 * k, 4, "Z"))
    # steps on top of the tank
    for y in (-0.62, 0.32):
        z = TANK_Z + TANK_R + 0.07
        bag.box("ZincAlloy", (TANK_X + 0.12, y, z), (0.5, 0.52, 0.05), 0.014)
        bag.tread("ZincAlloy", Matrix.Translation((TANK_X + 0.12, y, z + 0.024)), 0.44, 0.46, 0.115, 0.016)
        bag.box("Chrome", (TANK_X + 0.38, y, z - 0.012), (0.045, 0.54, 0.085), 0.016)
        for d in (-0.2, 0.2):
            bag.box("ZincAlloy", (TANK_X + 0.0, y + d, z - 0.06), (0.3, 0.05, 0.12), 0.01)
    # battery box with a lid and two latches
    b0, b1 = BOX_Y
    yc, w = (b0 + b1) / 2, b1 - b0
    bag.box("BodyPaint", (TANK_X, yc, 1.1), (0.86, w, 0.62), 0.05)
    bag.box("Chrome", (TANK_X, yc, 1.42), (0.92, w + 0.05, 0.11), 0.025)
    bag.tread("Chrome", Matrix.Translation((TANK_X, yc, 1.474)), 0.8, w - 0.08, 0.125, 0.016)
    for y in (yc - 0.2, yc + 0.2):
        G.tee_latch(bag, (TANK_X + 0.43, y, 1.22), Vector((1, 0, 0)))
    for k in range(4):
        bag.box("InteriorDark", (TANK_X + 0.428, yc, 0.9 + 0.055 * k), (0.012, 0.44, 0.024), 0.0)
    return bag


def side_mounts():
    """What is left when a tank is gone: J-brackets, an air tank and its pipes."""
    right = Bag()
    x = RAIL_FACE
    for y in (TANK_Y[0] + 0.42, TANK_Y[1] - 0.42, 1.18, 1.64):
        long = y < 1
        path = [(x + 0.02, y, 1.62), (x + 0.05, y, 0.8), (x + 0.16, y, 0.74), (x + (0.62 if long else 0.5), y, 0.74)]
        path = K.fillet(path, 0.08, 3, closed=False)
        right.sweep(PLATE, [(-0.05, -0.02), (0.05, -0.02), (0.05, 0.02), (-0.05, 0.02)], path, [(1, 0, 0.3)] * len(path))
        for z in (1.45, 1.57):
            right.bolt("ZincAlloy", (x + 0.05, y, z), (1, 0, 0), 0.03, 0.03, washer=False)
    C.drum(right, "TrimPaint", (0.94, -0.45, 1.36), (0.94, 0.3, 1.36), 0.15, 0.05, 18)
    for y in (-0.25, 0.1):
        C.strap(right, "ZincAlloy", (0.94, y, 1.36), (0, 1, 0), 0.15, 0.05, (1, 0, 0.4), 0.014)
    right.tube("Copper", [(0.94, 0.32, 1.36), (0.94, 0.45, 1.36), (0.76, 0.5, 1.5), (0.76, 1.0, 1.5)], 0.02, 6, corner=0.06)
    return Bag().both(right)


# ---------------------------------------------------------------------------------------------
# The very back


def tail():
    """Light bar, hitch, number plate and mud flaps."""
    bag, right = Bag(), Bag()
    zl = L.TAILLIGHTS[1].z
    bag.box("Chrome", (0, BAR_Y + 0.02, zl), (3.3, 0.1, 0.3), 0.035)
    back = (0, -1, 0)
    for x in (0.98, 1.3):
        C.round_lamp(right, (x, BAR_Y - 0.035, zl), back, 0.115, "TaillightLens")
    C.round_lamp(right, (1.545, BAR_Y - 0.035, zl), back, 0.07, "SignalLens")
    for x in (0.52, 0.72):
        right.bolt("ZincAlloy", (x, BAR_Y - 0.03, zl + 0.08), back, 0.03, 0.03, washer=False)
        right.bolt("ZincAlloy", (x, BAR_Y - 0.03, zl - 0.08), back, 0.03, 0.03, washer=False)
    C.pintle(bag, BAR_Y - 0.03, L.REAR_MOUNT)
    # mud flaps on sprung arms, with a chrome weight at the lower edge
    x, w = 1.34, 0.92
    right.box(PLATE, (x - 0.145, FLAP_Y, 1.36), (1.25, 0.07, 0.07), 0.015)
    right.box("TireRubber", (x, FLAP_Y - 0.03, 0.83), (w, 0.045, 0.98), 0.012)
    right.box("Chrome", (x, FLAP_Y - 0.06, 0.42), (w - 0.06, 0.03, 0.14), 0.01)
    for q in (-0.3, 0.0, 0.3):
        right.rivet("Chrome", (x + q, FLAP_Y - 0.053, 1.24), back, 0.03, 0.02)
    bag.both(right)
    # the name, one half on each flap
    for sx, word in ((-1, "LONG"), (1, "HAUL")):
        bag.text("TrimPaint", word, wall((sx * x, FLAP_Y - 0.053, 1.02), back), 0.22, 0.02, 1.2)
    return bag


def rear_bumper():
    """Under-ride bar: a thick chrome tube with rubber step pads, hung on two arms."""
    bag = Bag()
    y, z = -5.36, 0.8
    line = [(-1.62, y + 0.16, z), (-1.45, y, z), (1.45, y, z), (1.62, y + 0.16, z)]
    bag.tube("Chrome", line, 0.1, 16, corner=0.14, k=4, round_ends=True)
    for sx in (-1, 1):
        rows = []
        for q, yy, h in ((0.8, y, 0.09), (1.0, y + 0.05, 0.1), (1.24, y + 0.2, 0.12), (1.5, BAR_Y + 0.02, 0.13)):
            rows.append([(sx * 0.62 - 0.05, yy - h * 0.6, q), (sx * 0.62 + 0.05, yy - h * 0.6, q), (sx * 0.62 + 0.05, yy + h * 0.6, q), (sx * 0.62 - 0.05, yy + h * 0.6, q)])
        bag.loft("BlackPlastic", rows)
        bag.lathe("ZincAlloy", [(0.11, -0.045), (0.125, -0.045), (0.125, 0.045), (0.11, 0.045)], (sx * 0.62, y, z), (1, 0, 0), 16, loop=True)
        for k in range(4):
            bag.box("TireRubber", (sx * (0.88 + 0.14 * k), y, z + 0.095), (0.1, 0.11, 0.03), 0.01)
    bag.box("TrimPaint", (0, y - 0.09, z), (0.72, 0.05, 0.28), 0.03)
    bag.prism("ColorPlastic#e9e4d2", K.rrect(0.62, 0.2, 0.03), wall((0, y - 0.11, z), (0, -1, 0)), 0.02, 0.004)
    bag.text("BlackPlastic", "RB 1-64", wall((0, y - 0.13, z), (0, -1, 0)), 0.17, 0.02, 1.05)
    return bag
