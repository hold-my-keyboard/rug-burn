# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Slabside: the flat face. Access panel with grille, engine bay behind it, headlamps with guards, mirrors,
and the bumper."""

import math

import bigrig_chassis as C
import bigrig_gear as G
import bigrig_kit as K
import bigrig_skin as S
import sb_cab
import sb_layout as L
from bigrig_kit import Bag, frame, lerp, wall
from mathutils import Matrix, Vector

FRONT = (0, -1, 0)
YELLOW = "ColorPlastic#f0b414"
FAN = Vector((0, 4.17, 2.26))


def panel_part(skin):
    """Part_Hood: the access panel. A riveted frame, a deep grille and the name in chrome letters."""
    bag = Bag()
    hw, z0, z1 = L.PANEL
    zs = [lerp(z0 - 0.02, z1 + 0.02, i / 8) for i in range(9)]
    xs = [lerp(-hw - 0.02, hw + 0.02, i / 12) for i in range(13)]
    # the plate lies in its opening, a hair behind the armour around it
    rows = []
    for z in zs:
        hits = [skin.cast((x, 7, z), FRONT) for x in xs]
        rows.append([p - n * 0.012 for p, n in hits])
    sheet = S.Skin(rows, closed=False, inside=(0, 3, 2.2))
    frame_ = Bag()
    outline, _ = sheet.trace(sb_cab.face_panel(-0.014), FRONT, 0.12, True)
    frame_.loft("BodyPaint", [[p + Vector((0, 0.3, 0)) for p in outline], [p - Vector((0, 0.3, 0)) for p in outline]])
    plate = S.boolean(sheet.shell("panel", 0.07, "BodyPaint", "BlackPlastic"), frame_, "INTERSECT")
    mouth = Bag()
    grille = K.fillet([(-0.76, 5, 1.8), (0.76, 5, 1.8), (0.76, 5, 2.48), (-0.76, 5, 2.48)], 0.09, 4)
    pts, nn = sheet.trace(grille, FRONT, 0.12, True)
    S.add_hole(mouth, pts, FRONT)
    bag.absorb(S.relax(S.boolean(plate, mouth)))
    bag.sweep("BlackPlastic", S.GASKET, pts, nn, closed=True)
    # horizontal bars, thick and tilted, with a dark mesh behind them
    for k in range(6):
        z = lerp(1.87, 2.41, k / 5)
        rings = []
        for x in (-0.78, -0.4, 0, 0.4, 0.78):
            p, n = sheet.cast((x, 7, z), FRONT)
            rings.append([p + n * a + Vector((0, 0, b)) for a, b in ((-0.07, 0.035), (-0.075, 0.015), (0.0, -0.035), (0.028, -0.03), (0.03, -0.01), (0.0, 0.01))])
        bag.loft("ZincAlloy", rings)
    p, n = sheet.cast((0, 7, 2.14), FRONT)
    for x in (-0.38, 0.38):
        q, nq = sheet.cast((x, 7, 2.14), FRONT)
        bag.box("BlackPlastic", (0, 0, -0.06), (0.05, 0.7, 0.05), 0.0, m=wall(q, nq))
    G.badge(bag, frame(p + n * 0.025, n, (1, 0, 0)), 0.21)
    # the name
    q, nq = sheet.cast((0, 7, 2.66), FRONT)
    bag.text("Chrome", "SLABSIDE", wall(q - nq * 0.02, nq), 0.25, 0.078, 1.3, 0.007)
    for x in (-0.8, 0.8):
        for z in (1.76, 2.78):
            q, nq = sheet.cast((x, 7, z), FRONT)
            bag.screw("ZincAlloy", q, nq, 0.04, 0.028, turn=0.4 + x)
    return bag, [sheet]


def engine_bay():
    """Behind the panel: radiator with its tanks, hoses, twin horns, washer bottle, wiring."""
    bag = Bag()
    y = 3.98
    # tub
    bag.box("BlackPlastic", (0, 3.86, 2.26), (1.9, 0.06, 1.26), 0.0)
    for x in (-0.97, 0.97):
        bag.box("BlackPlastic", (x, 4.14, 2.26), (0.05, 0.6, 1.26), 0.0)
    bag.box("BlackPlastic", (0, 4.12, 1.64), (1.9, 0.6, 0.05), 0.0)
    bag.box("BlackPlastic", (0, 4.12, 2.91), (1.9, 0.6, 0.05), 0.0)
    # radiator
    bag.box("InteriorDark", (0, y, 2.26), (1.36, 0.14, 0.84), 0.0)
    for i in range(11):
        bag.box("BrushedSteel", (0, y + 0.075, lerp(1.88, 2.64, i / 10)), (1.32, 0.02, 0.02), 0.0)
    for z in (1.78, 2.74):
        bag.box("Copper", (0, y + 0.02, z), (1.42, 0.24, 0.16), 0.04)
    bag.lathe("ZincAlloy", [(0.42, -0.02), (0.45, -0.02), (0.46, 0.17), (0.43, 0.17)], (FAN.x, y + 0.1, FAN.z), (0, 1, 0), 28, loop=True)
    for k in range(3):
        a = math.tau * k / 3 + 0.5
        bag.tube("ZincAlloy", [(FAN.x + 0.05 * math.cos(a), y + 0.1, FAN.z + 0.05 * math.sin(a)), (FAN.x + 0.44 * math.cos(a), y + 0.1, FAN.z + 0.44 * math.sin(a))], 0.018, 6)
    # hoses down the sides, horns, bottle, loom
    for sx in (-1, 1):
        bag.tube("BlackPlastic", [(sx * 0.66, y + 0.1, 2.72), (sx * 0.82, y + 0.14, 2.6), (sx * 0.82, y + 0.14, 1.9), (sx * 0.66, y + 0.1, 1.8)], 0.055, 10, corner=0.1)
        for z in (2.1, 2.45):
            bag.lathe("ZincAlloy", [(0.056, -0.02), (0.068, -0.02), (0.068, 0.02), (0.056, 0.02)], (sx * 0.82, y + 0.14, z), sides=12, loop=True)
    for x in (-0.6, 0.6):
        bag.lathe("ColorPlastic#c4241c", [(0.0, 0.0), (0.09, 0.0), (0.1, 0.03), (0.1, 0.07), (0.07, 0.1), (0, 0.1)], (x, y + 0.18, 1.98), (0, 1, 0), 16)
        bag.lathe("Chrome", [(0.045, 0.1), (0.04, 0.115), (0, 0.115)], (x, y + 0.18, 1.98), (0, 1, 0), 12)
    bag.tube(YELLOW, [(-0.85, y + 0.2, 2.82), (-0.3, y + 0.2, 2.84), (0.3, y + 0.2, 2.82), (0.85, y + 0.2, 2.84)], 0.02, 6, corner=0.1)
    return bag


def headlamps(skin):
    """Round lamps in armoured boxes with three guard bars and a small turn light beside each."""
    right = Bag()
    c = Vector((L.HEADLIGHTS[1].x, L.HEADLIGHTS[1].y - 0.06, L.HEADLIGHTS[1].z))
    hit, _ = skin.cast((c.x, 7, c.z), FRONT)
    m = wall(c, (0, 1, 0))
    depth = c.y - hit.y + 0.2
    # box: a frame with a round hole, built as a ring from square to circle
    square = [p.to_2d() for p in K.resample([Vector((x, y, 0)) for x, y in K.rrect(0.62, 0.62, 0.1, 4)], 0.07, True)]
    order = sorted(square, key=lambda p: math.atan2(p[1], p[0]))
    circle = [(math.cos(math.atan2(p[1], p[0])), math.sin(math.atan2(p[1], p[0]))) for p in order]

    def ring(pts, s, z):
        return [m @ Vector((x * s, y * s, z)) for x, y in pts]

    rings = [ring(order, 1.0, -depth), ring(order, 1.0, -0.03), ring(order, 0.95, 0.0), ring(circle, 0.262, 0.0), ring(circle, 0.245, -0.02), ring(circle, 0.245, -0.12), ring(circle, 0.12, -0.17)]
    right.loft("BlackPlastic", rings)
    G.lamp_bowl(right, m @ Matrix.Translation((0, 0, -0.015)), 0.24, 0.1, 28)
    for z in (-0.13, 0.0, 0.13):
        half = math.sqrt(0.27**2 - z * z)
        right.tube("Gunmetal", [m @ Vector((x, z, y)) for x, y in ((-half - 0.02, -0.01), (-half + 0.02, 0.055), (half - 0.02, 0.055), (half + 0.02, -0.01))], 0.017, 6, corner=0.03, k=2)
    for x in (-0.26, 0.26):
        for z in (-0.26, 0.26):
            right.bolt("ZincAlloy", m @ Vector((x, z, -0.005)), (0, 1, 0), 0.026, 0.024, washer=False)
    # turn light on the corner of the cab
    p, q = skin.cast((1.58, 7, 2.52), FRONT)
    right.prism("BlackPlastic", K.rrect(0.16, 0.24, 0.04), wall(p, q) @ Matrix.Translation((0, 0, -0.03)), 0.06, 0.012)
    right.prism("SignalLens", K.rrect(0.11, 0.19, 0.03), wall(p, q), 0.055, 0.016)
    return Bag().both(right)


def mirrors(skin):
    """Square mirrors on a C-shaped arm that reaches round the shutter."""
    right = Bag()
    head = Vector((1.76, 4.2, 3.62))
    G.mirror_head(right, head, 0.23, 0.62, "BlackPlastic")
    top, n = skin.cast((3, 4.02, 4.16), (-1, 0, 0))
    low, _ = skin.cast((3, 4.02, 3.08), (-1, 0, 0))
    ahead = Vector((0, 0.03, 0))
    right.tube("BlackPlastic", [top - n * 0.03, head + ahead + Vector((0.02, 0, 0.5)), head + ahead + Vector((0.02, 0, -0.5)), low - n * 0.03], 0.026, 8, corner=0.07)
    for p in (top, low):
        right.box("ZincAlloy", (0, 0, 0.01), (0.12, 0.14, 0.04), 0.01, m=wall(p, n))
    for z in (-0.2, 0.2):
        right.box("ZincAlloy", (head.x + 0.01, head.y + 0.055, head.z + z), (0.09, 0.06, 0.06), 0.01)
    # wide-angle glass on top
    right.lathe("BlackPlastic", [(0, -0.05), (0.06, -0.045), (0.1, -0.01), (0.105, 0.015), (0.09, 0.02)], head + Vector((0, -0.02, 0.44)), (0, -1, 0), 18)
    right.lathe("Chrome", [(0.09, 0.0), (0.09, 0.014), (0.045, 0.032), (0, 0.036)], head + Vector((0, -0.02, 0.44)), (0, -1, 0), 18)
    return Bag().both(right)


def bumper():
    """Part_FrontBumper: a black channel beam round the nose, warning plates, a skid plate and tow hooks."""
    bag = Bag()
    zc, h = 1.2, 0.24
    line = [(-1.7, 4.0), (-1.7, 4.38), (-1.42, 4.6), (0, 4.67), (1.42, 4.6), (1.7, 4.38), (1.7, 4.0)]
    path = [Vector((p[0], p[1], zc)) for p in K.fillet(line, [0, 0.26, 0.26, 0.8, 0.26, 0.26, 0], 4, closed=False)]
    prof = [(-h, -0.14), (-h, 0.03), (-h + 0.05, 0.08), (-0.12, 0.08), (-0.09, 0.055), (0.09, 0.055), (0.12, 0.08), (h - 0.05, 0.08), (h, 0.03), (h, -0.14), (h - 0.05, -0.14), (h - 0.05, 0.0), (-h + 0.05, 0.0), (-h + 0.05, -0.14)]
    rings, outs = [], []
    for p, t in zip(path, K.tangents(path)):
        out = Vector((t.y, -t.x, 0))
        out = out if out.dot(p - Vector((0, 3.0, zc))) > 0 else -out
        outs.append(out)
        rings.append([p + Vector((0, 0, u)) + out * v for u, v in prof])
    bag.loft("BlackPlastic", rings)
    skin = S.Skin([[p + Vector((0, 0, u)) + o * 0.055 for u in (-0.2, 0, 0.2)] for p, o in zip(path, outs)], closed=False, inside=(0, 3, zc))
    # warning stripes lie in the groove of the beam, left and right of the mount
    right = Bag()
    G.hazard(right, skin, 0.36, 1.52, zc, 0.17, FRONT, YELLOW, 0.2)
    # fog lamps hang under the ends, tow hooks beside the mount
    right.box("BlackPlastic", (1.36, 4.36, 0.86), (0.4, 0.3, 0.3), 0.05)
    C.round_lamp(right, (1.36, 4.51, 0.86), (0, 1, 0), 0.12, "HeadlightLens")
    hook = [(0.62, 4.5, 0.92), (0.62, 4.69, 0.92), (0.62, 4.75, 0.99), (0.62, 4.71, 1.06), (0.62, 4.65, 1.05)]
    right.tube("ColorPlastic#c4241c", hook, 0.045, 8, corner=0.05, k=3, round_ends=True)
    right.box("Gunmetal", (0.62, 4.59, 0.92), (0.2, 0.06, 0.16), 0.02)
    for x in (0.3, 1.5):
        for z in (-0.17, 0.17):
            p, n = skin.cast((x, 8, zc + z), FRONT)
            right.bolt("ZincAlloy", p + n * 0.02, n, 0.036, 0.032)
    bag.both(right)
    # skid plate: bent steel with lightening holes, back under the axle
    rows = [(4.62, 0.98), (4.6, 0.78), (4.42, 0.56), (4.05, 0.5)]
    sheet = [[(x, y, z) for x in (-0.94, -0.5, 0, 0.5, 0.94)] for y, z in rows]
    plate = S.Skin(sheet, closed=False, inside=(0, 3.5, 1.4))
    bag.absorb(plate.shell("skid", 0.05, "ZincAlloy"))
    for x in (-0.6, -0.2, 0.2, 0.6):
        p, n = plate.cast((x, 8, 0.72), FRONT)
        bag.lathe("BlackPlastic", [(0.0, -0.01), (0.075, -0.01), (0.075, 0.008), (0.0, 0.008)], p, n, 14)
        bag.lathe("ZincAlloy", [(0.075, -0.01), (0.095, -0.01), (0.09, 0.014), (0.075, 0.014)], p, n, 14, loop=True)
    # number plate above the mount
    p, n = skin.cast((0, 8, zc + 0.02), FRONT)
    bag.prism("ColorPlastic#e9e4d2", K.rrect(0.5, 0.16, 0.03), wall(p, n), 0.03, 0.006)
    bag.text("BlackPlastic", "SLAB 64", wall(p + n * 0.028, n), 0.13, 0.02)
    return bag


def bumper_mounts():
    """Frame horns and the crossmember that stay when the bumper is gone."""
    right = Bag()
    right.box("BlackPlastic", (0.6, 4.22, 1.36), (0.22, 0.5, 0.36), 0.03)
    right.box("ZincAlloy", (0.6, 4.49, 1.24), (0.3, 0.05, 0.32), 0.015)
    for z in (1.14, 1.34):
        for x in (0.52, 0.68):
            right.bolt("ZincAlloy", (x, 4.51, z), (0, 1, 0), 0.03, 0.03, washer=False)
    bag = Bag().both(right)
    bag.box("BlackPlastic", (0, 4.24, 1.36), (1.2, 0.3, 0.2), 0.03)
    return bag
