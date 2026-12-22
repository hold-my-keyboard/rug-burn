# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Longhaul: cab and sleeper. One smooth skin with doors, windows and lockers, the roof that can come off,
and what hangs outside: visor, lights, horns, mirrors, air cleaners."""

import math

import bigrig_gear as G
import bigrig_kit as K
import bigrig_skin as S
import lh_layout as L
from bigrig_kit import Bag, frame, lerp, wall
from mathutils import Matrix, Vector

RIGHT = (-1, 0, 0)  # looking at the right side of the truck, into it
DOOR_Y = (-0.2, 0.96)
DOOR_Z = (2.33, 3.95)
LOCKER_Y = (-1.4, -0.57)
PORT = (-1.07, 3.56, 0.235)  # y, z, radius of the porthole
PILLAR = 0.055


def cab_skin():
    zs = [L.CAB_Z0, 1.96, 2.08, 2.26, 2.5, 2.8, 3.0, 3.15, 3.27, 3.36, 3.46, 3.56, 3.68, 3.8, 3.9, L.GUTTER_Z]
    return S.Skin([L.cab_slice(z) for z in zs], inside=(0, -0.3, 3))


def door_window():
    return K.fillet([(2, 0.87, 3.27), (2, 0.765, 3.9), (2, -0.12, 3.9), (2, -0.12, 3.27)], [0.05, 0.07, 0.09, 0.09], 5)


def screen(side):
    s = side
    outline = [(s * PILLAR, 3, 3.34), (s * 1.12, 3, 3.3), (s * 1.07, 3, 3.9), (s * PILLAR, 3, 3.93)]
    return K.fillet(outline, [0.04, 0.12, 0.13, 0.04], 5)


def rear_window(side):
    """The back is divided like the windscreen: from behind one looks past the driver to the road."""
    s = side
    outline = [(s * PILLAR, -4, 3.35), (s * 0.99, -4, 3.35), (s * 0.96, -4, 3.82), (s * PILLAR, -4, 3.84)]
    return K.fillet(outline, [0.04, 0.12, 0.13, 0.04], 5)


def shell():
    """The cab below the gutter, with everything cut into it. Returns (bag, skins)."""
    skin = cab_skin()
    cuts = Bag()
    seams = Bag()
    for sx in (-1, 1):
        d = (-sx, 0, 0)

        def flip(pts, sx=sx):
            return [(p[0] * sx, p[1], p[2]) for p in pts]

        pts, nn = skin.trace(flip(door_window()), d, 0.1, True)
        S.add_hole(cuts, pts, d)
        ring = [(2, PORT[0] + PORT[2] * math.cos(a), PORT[1] + PORT[2] * math.sin(a)) for a in [math.tau * i / 28 for i in range(28)]]
        pts, nn = skin.trace(flip(ring), d)
        S.add_hole(cuts, pts, d)
        pts, nn = skin.trace(screen(sx), (0, -1, 0), 0.1, True)
        S.add_hole(cuts, pts, (0, -1, 0), 0.12, 0.3)
        pts, nn = skin.trace(rear_window(sx), (0, 1, 0), 0.1, True)
        S.add_hole(cuts, pts, (0, 1, 0))
        # shut lines: door and locker
        door = K.fillet([(2, DOOR_Y[1], DOOR_Z[0]), (2, DOOR_Y[1] - 0.02, 3.3), (2, DOOR_Y[1] - 0.15, DOOR_Z[1]), (2, DOOR_Y[0], DOOR_Z[1]), (2, DOOR_Y[0], DOOR_Z[0])], [0.12, 0.3, 0.08, 0.08, 0.12], 5)
        pts, nn = skin.trace(flip(door), d, 0.12, True)
        S.add_groove(seams, pts, nn)
        a, b = LOCKER_Y
        pts, nn = skin.trace(flip(K.fillet([(2, a, 2.34), (2, b, 2.34), (2, b, 2.96), (2, a, 2.96)], 0.09, 5)), d, 0.12, True)
        S.add_groove(seams, pts, nn)
        # the joint between cab and sleeper: wide and deep, filled with a rubber bellows later
        pts, nn = skin.trace(flip([(2, L.JOINT_Y, z) for z in [lerp(L.CAB_Z0 + 0.01, L.GUTTER_Z - 0.01, i / 12) for i in range(13)]]), d)
        S.add_groove(seams, *S.beyond(pts, nn), closed=False, width=0.05, depth=0.05, lip=0.02)
    metal = skin.shell("cab", 0.075, "BodyPaint", G.LINING)
    metal = S.relax(S.boolean(S.boolean(metal, cuts), seams))
    return Bag().absorb(metal), skin


def windows(skin):
    """Glass, rubber and chrome around every opening."""
    bag, right = Bag(), Bag()
    pts, nn = skin.trace(door_window(), RIGHT, 0.09, True)
    S.glass(right, skin, K.resample(pts, 0.12, True), RIGHT, crown=0.012)
    right.sweep("BlackPlastic", S.GASKET, pts, nn, closed=True)
    # quarter light: a chrome bar divides the door window
    bar, bn = skin.trace([(2, 0.6, z) for z in (3.27, 3.45, 3.65, 3.9)], RIGHT)
    right.sweep("Chrome", S.strip(0.035, 0.02, 0.05), bar, bn)
    # porthole: chrome ring with eight screws
    y, z, r = PORT
    ring = [(2, y + r * math.cos(a), z + r * math.sin(a)) for a in [math.tau * i / 28 for i in range(28)]]
    pts, nn = skin.trace(ring, RIGHT)
    S.glass(right, skin, pts, RIGHT, depth=0.03, crown=0.03)
    prof = [(-0.05, -0.03), (0.075, -0.03), (0.075, 0.016), (0.05, 0.045), (0.0, 0.05), (-0.035, 0.035), (-0.05, 0.01)]
    right.sweep("Chrome", prof, pts, nn, closed=True)
    for i in range(8):
        a = math.tau * (i + 0.5) / 8
        p, n = skin.cast((3, y + (r + 0.045) * math.cos(a), z + (r + 0.045) * math.sin(a)), RIGHT)
        right.rivet("ZincAlloy", p + n * 0.04, n, 0.016, 0.012, 6)
    # rain lip over the porthole
    lip = [(2, y + (r + 0.11) * math.cos(a), z + (r + 0.11) * math.sin(a)) for a in [math.radians(25 + 130 * i / 12) for i in range(13)]]
    pts, nn = skin.trace(lip, RIGHT)
    right.sweep("BodyPaint", [(-0.012, -0.02), (0.012, -0.02), (0.02, 0.07), (0.004, 0.075)], pts, nn, taper_ends=3)

    front = (0, -1, 0)
    pts, nn = skin.trace(screen(1), front, 0.09, True)
    S.glass(right, skin, K.resample(pts, 0.12, True), front, crown=0.015)
    right.sweep("BlackPlastic", S.GASKET, pts, nn, closed=True)
    pts, nn = skin.trace(rear_window(1), (0, 1, 0), 0.09, True)
    S.glass(right, skin, K.resample(pts, 0.12, True), (0, 1, 0), crown=0.01)
    right.sweep("BlackPlastic", S.GASKET, pts, nn, closed=True)
    # two rails keep the load off the rear glass
    foot = Vector((1.05, L.CAB_Y0 - 0.03, 0))
    for z in (3.49, 3.68):
        right.tube("Chrome", [foot + Vector((0, 0.05, z)), foot + Vector((0, -0.05, z)), Vector((0, foot.y - 0.05, z))], 0.017, 8, corner=0.05)
        right.lathe("Chrome", [(0.034, 0.0), (0.034, 0.04), (0.024, 0.05)], foot + Vector((0, 0.04, z)), (0, -1, 0), 10)
    bag.both(right)
    # centre posts
    post, pn = skin.trace([(0, 3, z) for z in (3.3, 3.45, 3.6, 3.75, 3.95)], front)
    bag.sweep("Chrome", S.strip(0.05, 0.035, 0.03), post, pn)
    post, pn = skin.trace([(0, -4, z) for z in (3.31, 3.88)], (0, 1, 0))
    bag.sweep("Chrome", S.strip(0.05, 0.05, 0.03), post, pn)
    return bag


def trims(skin):
    """Chrome lines, rocker panel in the accent colour, handles, hinges, rivets."""
    right = Bag()

    def line(y0, y1, z, steps=14):
        return skin.trace([(2, lerp(y0, y1, i / steps), z) for i in range(steps + 1)], RIGHT)

    for y0, y1 in ((0.915, -0.2), (-0.42, -1.46)):
        pts, nn = line(y0, y1, L.BELT_Z)
        right.sweep("Chrome", S.strip(0.075, 0.04), pts, nn, taper_ends=2)
    # rocker: accent colour under a chrome bead, all the way round to the cowl
    path = [(p[0], p[1]) for p in L.cab_slice(2.0) if p[0] >= 0 and p[1] < 0.92 and not (p[0] < 0.01 and p[1] > 0)]
    for z, slot, prof in (
        (2.075, "TrimPaint", [(-0.165, -0.02), (0.165, -0.02), (0.158, 0.02), (-0.158, 0.02)]),
        (2.255, "Chrome", [(-0.022, -0.02), (0.022, -0.02), (0.012, 0.03), (-0.012, 0.03)]),
    ):
        hits = [skin.near((x, y, z)) for x, y in path]
        right.sweep(slot, prof, [h[0] for h in hits], [h[1] for h in hits])
    # joint bellows
    pts, nn = skin.trace([(2, L.JOINT_Y, z) for z in [lerp(L.CAB_Z0 + 0.02, L.GUTTER_Z - 0.02, i / 10) for i in range(11)]], RIGHT)
    pts = [p - n * 0.035 for p, n in zip(pts, nn)]
    right.sweep("TireRubber", [(-0.03, -0.02), (0.03, -0.02), (0.03, 0.0), (0.012, 0.022), (-0.012, 0.022), (-0.03, 0.0)], pts, nn)
    # door handle, lock, hinges
    G.door_handle(right, *skin.cast((3, -0.03, 2.93), RIGHT))
    p, n = skin.cast((3, -0.09, 2.78), RIGHT)
    right.lathe("Chrome", [(0.034, -0.02), (0.034, 0.012), (0.026, 0.02)], p, n, 12)
    for z in (2.55, 3.02):
        G.hinge(right, *skin.cast((3, DOOR_Y[1], z), RIGHT), 0.17)
    for y in (-1.18, -0.79):
        G.hinge(right, *skin.cast((3, y, 2.96), RIGHT), 0.15, across=True)
    for y in (-1.24, -0.73):
        G.tee_latch(right, *skin.cast((3, y, 2.42), RIGHT))
    # rivet rows that hold the sleeper's side sheet
    for y in (-0.455, -1.5):
        pts, nn = skin.trace([(2, y, z) for z in (2.36, 2.8, 3.05)], RIGHT)
        S.rivet_line(right, "BodyPaint", pts, nn, 0.15, r=0.026, h=0.02)
        pts, nn = skin.trace([(2, y, z) for z in (3.18, 3.5, 3.92)], RIGHT)
        S.rivet_line(right, "BodyPaint", pts, nn, 0.15, r=0.026, h=0.02)
    pts, nn = line(-0.52, -1.44, 3.93)
    S.rivet_line(right, "BodyPaint", pts, nn, 0.15, r=0.026, h=0.02)
    # grab rails: beside the door and at the sleeper's corner
    for y, z0, z1 in ((1.03, 2.45, 3.2), (-0.56, 2.45, 3.0)):
        a, n = skin.cast((3, y, z0), RIGHT)
        b, _ = skin.cast((3, y, z1), RIGHT)
        if y < 0:
            continue
        G.grab_rail(right, a, b, n)
    # rear wall: rivets round the edge, rails
    back = (0, 1, 0)
    for x in (1.12,):
        pts, nn = skin.trace([(x, -4, z) for z in (2.36, 3.0, 3.92)], back)
        S.rivet_line(right, "BodyPaint", pts, nn, 0.155, r=0.026, h=0.02)
    pts, nn = skin.trace([(x, -4, 3.92) for x in (0.0, 0.5, 1.0)], back)
    S.rivet_line(right, "BodyPaint", pts, nn, 0.155, r=0.026, h=0.02)
    a, n = skin.cast((0.92, -4, 2.5), back)
    b, _ = skin.cast((0.92, -4, 3.17), back)
    G.grab_rail(right, a, b, n)
    return Bag().both(right)


def gutter(skin):
    """The rain gutter all round the cab and the rubber seal behind it: they close the seam of the roof."""
    ring = L.cab_slice(L.GUTTER_Z - 0.012)
    pts = [Vector(p) for p in ring]
    nn = [Vector((n.x, n.y, 0)).normalized() for n in (skin.near(p)[1] for p in pts)]
    bag = Bag()
    bag.sweep("BodyPaint", [(-0.03, -0.03), (0.03, -0.03), (0.036, 0.03), (0.026, 0.045), (0.0, 0.02), (-0.03, 0.016)], pts, nn, closed=True)
    bag.sweep("BlackPlastic", [(-0.06, -0.058), (0.06, -0.058), (0.06, -0.03), (-0.06, -0.03)], pts, nn, closed=True)
    return bag


def cowl():
    """The rear end of the hood that stays on the cab, closed by the firewall."""
    ys = [0.8, 1.0, 1.15, 1.215, 1.23, 1.235]
    pulls = [0, 0, 0, 0, 0.012, 0.03]
    skin = S.Skin([[(x, y, z) for x, z in L.hood_section(y, -p, z0=1.9)] for y, p in zip(ys, pulls)], closed=False, inside=(0, 1, 2.2))
    bag = Bag().absorb(S.relax(skin.shell("cowl", 0.06, "BodyPaint", "BlackPlastic")))
    wall_outline = [(x, z) for x, z in L.hood_section(1.2, -0.05, z0=1.88)]
    m = Matrix(((1, 0, 0, 0), (0, 0, 1, 1.19), (0, 1, 0, 0), (0, 0, 0, 1)))
    bag.prism("BlackPlastic", wall_outline, m, 0.06, 0.0)
    firewall(bag, 1.25)
    # floor pan under the cab and aprons beside the engine: no daylight between body and frame
    bag.box("BlackPlastic", (0, -0.28, 1.8), (2.3, 2.9, 0.3), 0.04)
    for sx in (-1, 1):
        bag.box("BlackPlastic", (sx * 0.95, 1.82, 1.74), (0.05, 1.32, 0.46), 0.01)
    # vents in front of the windscreen
    for sx in (-1, 1):
        for i in range(5):
            p, n = skin.cast((sx * (0.24 + 0.09 * i), 1.08, 5), (0, 0, -1))
            bag.box("BlackPlastic", (0, 0, 0), (0.045, 0.11, 0.02), 0.006, m=frame(p, n, (1, 0, 0)))
    return bag, skin


def firewall(bag, y):
    """What hangs on the bulkhead behind the engine: brake booster, heater box, wiring, builder's plate."""
    front = (0, 1, 0)
    bag.lathe("ZincAlloy", [(0.0, 0.0), (0.2, 0.0), (0.21, 0.05), (0.19, 0.1), (0.1, 0.13), (0.08, 0.14), (0.08, 0.3), (0, 0.31)], (-0.68, y, 2.62), front, 24)
    bag.box("BlackPlastic", (0.62, y + 0.06, 2.72), (0.5, 0.14, 0.34), 0.03)
    for k in range(4):
        bag.box("InteriorDark", (0.62, y + 0.132, 2.62 + 0.065 * k), (0.36, 0.012, 0.028), 0.0)
    bag.box("ZincAlloy", (0.0, y + 0.012, 2.86), (0.34, 0.03, 0.2), 0.008)
    for x in (-0.14, 0.14):
        bag.rivet("Chrome", (x, y + 0.026, 2.86), front, 0.016, 0.012)
    for z, color in ((2.44, "ColorPlastic#c4241c"), (2.4, "ColorPlastic#e8a51c"), (2.36, "ColorPlastic#1f5cc0")):
        bag.tube(color, [(-0.95, y + 0.02, z), (-0.3, y + 0.03, z), (0.3, y + 0.03, z + 0.03), (0.95, y + 0.02, z)], 0.017, 6, corner=0.1)


def wipers(skin):
    right = Bag()
    front = (0, -1, 0)
    a, n = skin.cast((0.62, 3, 3.27), front)
    right.lathe("Chrome", [(0.035, -0.03), (0.035, 0.03), (0.02, 0.045)], a, n, 12)
    b, nb = skin.cast((0.24, 3, 3.6), front)
    c = b + nb * 0.045
    right.tube("Chrome", [a + n * 0.035, a.lerp(b, 0.5) + n * 0.055, c], 0.011, 6)
    lo, _ = skin.cast((0.17, 3, 3.38), front)
    hi, _ = skin.cast((0.33, 3, 3.84), front)
    right.tube("BlackPlastic", [lo + nb * 0.03, b + nb * 0.034, hi + nb * 0.03], 0.016, 6)
    return Bag().both(right)


# ---------------------------------------------------------------------------------------------
# Roof


def roof_skin():
    zs = [L.GUTTER_Z + 0.03]
    rings = [L.cab_slice(zs[0])]
    top, r = L.ROOF_Z - 0.05, 0.2
    for i in range(1, 9):
        a = math.pi / 2 * i / 8
        z = top - r + r * math.sin(a)
        rings.append(L.cab_slice(z, r * (1 - math.cos(a))))
    # then a slight dome to the middle
    edge = rings[-1]
    cy = (L.CAB_Y0 + L.CAB_Y1) / 2 - 0.1
    for s in (0.86, 0.7, 0.5, 0.3, 0.12):
        rings.append([(x * s, cy + (y - cy) * s, z + 0.05 * (1 - s * s)) for x, y, z in edge])
    return S.Skin(rings, cap=True, inside=(0, -0.3, 3))


def roof_part():
    """Part_Topside: the roof with visor, marker lights and horns. The gun's collar stands through it."""
    skin = roof_skin()
    cuts = Bag()
    p = L.PRIMARY
    down = (0, 0, -1)
    hole = [(p.x + 0.9 * math.cos(a), p.y + 0.9 * math.sin(a), 5) for a in [math.tau * i / 40 for i in range(40)]]
    pts, _ = skin.trace(hole, down)
    S.add_hole(cuts, pts, down)
    seams = Bag()
    # the joint between cab and sleeper goes on over the roof, from the gutter to the collar
    for sx in (-1, 1):
        hits = [skin.cast((sx * 0.8, L.JOINT_Y, 5), down)]
        for i in range(15):
            a = math.pi / 2 * i / 14
            d = Vector((sx * math.sin(a), 0, math.cos(a)))
            hits.append(skin.cast(Vector((sx * 1.1, L.JOINT_Y, L.GUTTER_Z + 0.032)) + d * 2, -d))
        hits = [h for h in hits if h]
        S.add_groove(seams, *S.beyond([h[0] for h in hits], [h[1] for h in hits], 0.05), closed=False, width=0.04, depth=0.04, lip=0.02)
    bag = Bag().absorb(S.relax(S.boolean(S.boolean(skin.shell("roof", 0.06, "BodyPaint", G.LINING), cuts), seams)))
    pts, nn = skin.trace(hole, down)
    bag.sweep("BlackPlastic", [(-0.03, -0.05), (0.03, -0.05), (0.03, 0.012), (0.0, 0.03), (-0.03, 0.012)], pts, nn, closed=True)

    G.dome_light(bag, skin, 0.0, 0.52, 0.06)
    visor(bag, skin)
    right = Bag()
    # marker lights on the brow
    for x in (0.0, 0.42, 0.84):
        at, n = skin.cast((x, 0.72 - 0.05 * x * x, 5), down)
        G.marker(bag if x == 0 else right, at, Vector((n.x * 0.3, 0.4, 1)))
    G.horn(right, (1.13, -0.27, 4.18), 0.9, 0.125)
    # rivets along the edge
    for y0, y1 in ((0.45, -0.28), (-0.46, -1.45)):
        pts, nn = skin.trace([(3, lerp(y0, y1, i / 8), 4.09) for i in range(9)], RIGHT)
        S.rivet_line(right, "BodyPaint", pts, nn, 0.16, r=0.026, h=0.02)
    # hatch and lifting eyes at the rear
    for y in (-1.5,):
        at, n = skin.cast((0.8, y, 5), down)
        G.lifting_eye(right, at, n)
    # five red lamps over the rear edge: the first thing a follower sees
    for x in (0.0, 0.26, 0.96):
        at, n = skin.cast((x, -5, 4.12), (0, 1, 0))
        side = bag if x == 0 else right
        side.prism("Chrome", K.rrect(0.19, 0.085, 0.035, 2), wall(at - n * 0.02, n), 0.042, 0.01)
        side.prism("TaillightLens", K.rrect(0.14, 0.045, 0.02, 2), wall(at, n), 0.04, 0.012)
    bag.both(right)
    at, n = skin.cast((0, -1.42, 5), down)
    bag.prism("BodyPaint", K.rrect(0.8, 0.42, 0.08), frame(at - n * 0.02, n), 0.075, 0.02)
    bag.prism("BlackPlastic", K.rrect(0.88, 0.5, 0.1), frame(at - n * 0.03, n), 0.045, 0.01)
    for x in (-0.3, 0.3):
        bag.tube("Chrome", [at + Vector((x, -0.09, 0.04)), at + Vector((x, -0.09, 0.1)), at + Vector((x, 0.09, 0.1)), at + Vector((x, 0.09, 0.04))], 0.014, 6, corner=0.03)
    return bag, [skin]


def visor(bag, skin):
    """Drop visor in the accent colour over the windscreen, on two struts."""
    front = (0, -1, 0)
    count = 20
    rows = []
    for i in range(count + 1):
        x = lerp(-1.3, 1.3, i / count)
        at, n = skin.cast((x * 0.985, 4, L.GUTTER_Z + 0.075), front)
        s = 1 - 0.45 * max(0.0, abs(x) / 1.3 - 0.6) ** 2 * 6
        out = Vector((n.x * 0.5, n.y, 0)).normalized()
        reach = 0.34 * max(s, 0.5)
        rows.append([at - out * 0.02 + Vector((0, 0, 0.02)), at + out * reach * 0.35 + Vector((0, 0, 0.0)), at + out * reach * 0.72 + Vector((0, 0, -0.055)), at + out * reach + Vector((0, 0, -0.15))])
    sheet = S.Skin(rows, closed=False, inside=(0, 0.4, 3.4))
    bag.absorb(sheet.shell("visor", 0.035, "TrimPaint", "BlackPlastic"))
    edge = [r[-1] for r in rows]
    bag.tube("Chrome", edge, 0.024, 8)
    for x in (-0.42, 0.0, 0.42):
        i = round((x + 1.3) / 2.6 * count)
        r = rows[i]
        bag.sweep("TrimPaint", S.strip(0.05, 0.03), r, [Vector((0, 0.35, 1)).normalized()] * 4)


# ---------------------------------------------------------------------------------------------
# Outside equipment


MIRROR_HEAD = Vector((1.695, 1.06, 3.56))
WHIPS = [Vector((sx * MIRROR_HEAD.x, MIRROR_HEAD.y + 0.045, MIRROR_HEAD.z + 0.39)) for sx in (-1, 1)]


def mirrors(skin):
    """West-coast mirrors on a braced arm, with a small wide-angle glass below."""
    right = Bag()
    head = MIRROR_HEAD
    G.mirror_head(right, head, 0.25, 0.6)
    top, n = skin.cast((3, 0.86, 3.86), RIGHT)
    low, _ = skin.cast((3, 0.99, 3.2), RIGHT)
    mid, _ = skin.cast((3, 0.99, 3.0), RIGHT)
    up, down = head + Vector((0, 0.045, 0.33)), head + Vector((0, 0.045, -0.42))
    right.tube("Chrome", [top - n * 0.03, up + Vector((0, 0, 0.03)), down], 0.021, 8, corner=0.06)
    right.tube("Chrome", [low - n * 0.03, down + Vector((0, 0, 0.12))], 0.018, 8)
    right.tube("Chrome", [mid - n * 0.03, down + Vector((0, 0, 0.02))], 0.018, 8)
    for p in (top, low, mid):
        right.lathe("Chrome", [(0.045, -0.02), (0.045, 0.014), (0.032, 0.026)], p, n, 12)
    at = down + Vector((0, -0.03, 0.01))
    right.lathe("Chrome", [(0, -0.05), (0.05, -0.045), (0.095, -0.01), (0.1, 0.012), (0.085, 0.018)], at, (0, -1, 0), 20)
    right.lathe("Chrome", [(0.086, 0.0), (0.086, 0.012), (0.04, 0.03), (0, 0.034)], at, (0, -1, 0), 20)
    return Bag().both(right)


def air_cleaners():
    """Tall canisters beside the cowl with a rain cap and straps, and a pipe into the engine room."""
    right = Bag()
    x, y, r = 1.47, 1.46, 0.225
    prof = [(0.0, 2.44), (0.1, 2.44), (0.12, 2.5), (r - 0.05, 2.53), (r, 2.58), (r, 3.32), (r - 0.03, 3.36), (0.13, 3.4), (0.13, 3.46)]
    right.lathe("Chrome", prof, (x, y, 0), sides=32)
    # louvred intake and mushroom cap
    right.lathe("BlackPlastic", [(0.125, 3.44), (0.125, 3.56)], (x, y, 0), sides=20)
    for i in range(12):
        a = math.tau * i / 12
        right.box("Chrome", (0.132, 0, 3.5), (0.02, 0.022, 0.1), 0.0, m=Matrix.Translation((x, y, 0)) @ Matrix.Rotation(a, 4, "Z"))
    right.lathe("Chrome", [(0.0, 3.55), (0.2, 3.55), (0.215, 3.565), (0.2, 3.6), (0.12, 3.645), (0.0, 3.66)], (x, y, 0), sides=28)
    for z in (2.74, 3.16):
        right.lathe("BlackPlastic", [(r + 0.012, z - 0.035), (r + 0.012, z + 0.035)], (x, y, 0), sides=32)
        right.box("BlackPlastic", (x - 0.2, y - 0.24, z), (0.2, 0.3, 0.07), 0.015)
        right.box("ZincAlloy", (x + 0.1, y + r + 0.0, z), (0.05, 0.06, 0.09), 0.01)
        right.bolt("ZincAlloy", (x + 0.1, y + r + 0.03, z), (0, 1, 0), 0.018, 0.016, washer=False)
    right.tube("Chrome", [(x, y, 2.5), (x, y, 2.27), (x - 0.5, y, 2.27)], 0.095, 14, corner=0.13, k=5)
    for q in ((x - 0.17, y, 2.27),):
        right.cyl("ZincAlloy", (q[0], q[1], q[2]), (q[0] - 0.05, q[1], q[2]), 0.108, sides=16, bevel=0.01)
    return Bag().both(right)


def gun_mount():
    """The gun's ring stands on four posts on the cab floor, so it stays when the roof is shot off."""
    bag = Bag()
    G.gun_collar(bag, L.PRIMARY, "BodyPaint", 1.2, 0.62, 2.0)
    return bag


def interior():
    """Seen through the glass, and from above when the roof is gone: seats, wheel, dash and a made bed."""
    bag = Bag()
    floor = [(x, y) for x, y, _ in L.cab_slice(2.0, 0.05)]
    bag.prism("InteriorDark", floor, Matrix.Translation((0, 0, L.CAB_Z0 + 0.01)), 0.09, 0.0)
    G.seat(bag, (-0.64, 0.02, 2.0))
    G.seat(bag, (0.64, 0.02, 2.0))
    # dash with two binnacles
    dash = [(0.95, 2.62), (0.62, 2.72), (0.56, 2.92), (0.62, 3.12), (0.8, 3.19), (1.12, 3.2), (1.12, 2.62)]
    m = Matrix(((0, 0, 1, -1.3), (1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
    bag.prism("InteriorDark", dash, m, 2.6, 0.03)
    face = Vector((0, -1, 0.22)).normalized()
    for i, x in enumerate((-0.93, -0.75, -0.57, -0.39)):
        r = 0.075 if i in (1, 2) else 0.055
        bag.lathe("Chrome", [(r, -0.01), (r, 0.018), (r - 0.012, 0.018)], (x, 0.575, 3.0), face, 14)
        bag.lathe("ColorPlastic#e9e4d2", [(r - 0.014, 0.0), (r - 0.014, 0.024)], (x, 0.575, 3.0), face, 14)
    G.driver_at_work(bag, (-0.64, 0.02, 2.0), (-0.64, 0.5, 3.06), 0.27, 38, turn=-8)
    bag.tube("Chrome", [(0, 0.45, 2.0), (0, 0.42, 2.5), (0, 0.3, 2.78)], 0.018, 8, corner=0.1)
    bag.ball("ColorPlastic#e9e4d2", (0, 0.3, 2.81), 0.05, 12, 8)
    bag.box("InteriorDark", (0, 0.3, 2.1), (0.5, 1.5, 0.35), 0.08)
    # the bunk
    bag.box("InteriorDark", (0, -1.15, 2.35), (2.6, 1.1, 0.7), 0.04)
    bag.box("BedSheet", (0, -1.15, 2.76), (2.5, 1.02, 0.16), 0.05)
    bag.box("Quilt", (0.32, -1.13, 2.83), (1.86, 1.08, 0.12), 0.05)
    bag.box("BedSheet", (-0.92, -1.15, 2.9), (0.5, 0.72, 0.18), 0.08)
    return bag
