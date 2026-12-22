# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Slabside: the cab. A flat-faced shell over the front axle with doors that follow the wheel arch, deep
windows behind steel shutters, and an armoured roof that can come off."""

import math

import bigrig_gear as G
import bigrig_kit as K
import bigrig_skin as S
import sb_layout as L
from bigrig_kit import Bag, frame, lerp, wall
from mathutils import Matrix, Vector

RIGHT = (-1, 0, 0)    # looking at the right side, into the truck
FRONT = (0, -1, 0)    # looking at the face
WALL = 0.1            # thickness of the armour
DOOR_Y = (1.5, 3.9)
STEP_Y = (1.38, 2.02)


def cab_skin():
    zs = [L.CAB_Z0, 1.42, 1.55, 1.75, 2.1, 2.5, 2.8, 2.93, 2.95, 2.97, 2.99, 3.01, 3.1, 3.3, 3.55, 3.8, 4.05, 4.25, L.GUTTER_Z]
    return S.Skin([L.cab_slice(z) for z in zs], inside=(0, 2.9, 3))


def side_window():
    return K.fillet([(2, 3.78, 3.14), (2, 3.6, 4.08), (2, 1.74, 4.08), (2, 1.74, 3.14)], [0.06, 0.09, 0.09, 0.07], 4)


def screen(s):
    return K.fillet([(s * 0.07, 5, L.SCREEN_Z0), (s * 1.38, 5, L.SCREEN_Z0), (s * 1.34, 5, L.SCREEN_Z1), (s * 0.07, 5, L.SCREEN_Z1)], [0.05, 0.1, 0.11, 0.05], 4)


def face_panel(grow=0.0):
    hw, z0, z1 = L.PANEL
    return K.fillet([(-hw - grow, 5, z0 - grow), (hw + grow, 5, z0 - grow), (hw + grow, 5, z1 + grow), (-hw - grow, 5, z1 + grow)], 0.12 + grow, 5)


def shell():
    """The cab below the gutter with every opening cut. Returns (bag, skin)."""
    skin = cab_skin()
    cuts, seams = Bag(), Bag()
    for sx in (-1, 1):
        d = (-sx, 0, 0)

        def flip(pts, sx=sx):
            return [(p[0] * sx, p[1], p[2]) for p in pts]

        pts, _ = skin.trace(flip(side_window()), d, 0.12, True)
        S.add_hole(cuts, pts, d)
        pts, _ = skin.trace(screen(sx), FRONT, 0.12, True)
        S.add_hole(cuts, pts, FRONT, 0.12, 0.25)
        # wheel arch, open at the bottom
        rim = [(sx * 1.3, y, z) for y, z in L.arch(L.FRONT_Y, L.ARCH_Z, L.ARCH_R, 0, 180)]
        rim = [(sx * 1.3, L.FRONT_Y + L.ARCH_R, 0.9)] + rim + [(sx * 1.3, L.FRONT_Y - L.ARCH_R, 0.9)]
        cuts.loft("BlackPlastic", [rim, [(sx * 2.2, y, z) for _, y, z in rim]])
        # room for the bowl of the headlamp behind the sheet
        lamp = L.HEADLIGHTS[1]
        cuts.lathe("BlackPlastic", [(0.27, -0.6), (0.27, 0.3)], (sx * lamp.x, lamp.y, lamp.z), (0, 1, 0), 24)
        # foot hole for the step
        a, b = STEP_Y
        hole = K.fillet([(sx * 2, a, 1.46), (sx * 2, b, 1.46), (sx * 2, b, 1.72), (sx * 2, a, 1.72)], 0.05, 3)
        pts, _ = skin.trace(hole, d, 0.0, True)
        S.add_hole(cuts, pts, d)
        # shut line of the door: down the back, along the arch, up the front
        low = 1.8
        start = 180 - math.degrees(math.asin((low - L.ARCH_Z) / (L.ARCH_R + 0.1)))
        round_wheel = [(2, y, z) for y, z in L.arch(L.FRONT_Y, L.ARCH_Z, L.ARCH_R + 0.1, start, 34, 14)]
        door = [(2, DOOR_Y[1] - 0.17, 4.2), (2, DOOR_Y[0], 4.2), (2, DOOR_Y[0], low)] + round_wheel + [(2, DOOR_Y[1], 2.0), (2, DOOR_Y[1], 3.05)]
        radii = [0.12, 0.08, 0.08, 0.05] + [0] * (len(round_wheel) - 2) + [0.03, 0.2, 0.4]
        pts, nn = skin.trace(flip(K.fillet(door, radii, 4)), d, 0.12, True)
        S.add_groove(seams, pts, nn, width=0.034, depth=0.05)
    pts, _ = skin.trace(face_panel(), FRONT, 0.12, True)
    S.add_hole(cuts, pts, FRONT, 0.12, 0.25)
    pts, _ = skin.trace(K.fillet([(-0.7, 0, 3.3), (0.7, 0, 3.3), (0.7, 0, 3.8), (-0.7, 0, 3.8)], 0.08, 4), (0, 1, 0), 0.12, True)
    S.add_hole(cuts, pts, (0, 1, 0))
    metal = S.boolean(S.boolean(skin.shell("cab", WALL, "BodyPaint", G.LINING), cuts), seams)
    return Bag().absorb(S.relax(metal)), skin


def windows(skin):
    """Glass deep in its frames, rubber round it, wipers."""
    bag, right = Bag(), Bag()
    pts, nn = skin.trace(side_window(), RIGHT, 0.09, True)
    S.glass(right, skin, K.resample(pts, 0.14, True), RIGHT, depth=0.07)
    right.sweep("BlackPlastic", S.GASKET, pts, nn, closed=True)
    bar, bn = skin.trace([(2, 3.22, z) for z in (3.14, 3.4, 3.7, 4.08)], RIGHT)
    right.sweep("BlackPlastic", S.strip(0.05, 0.015, 0.08), bar, bn)
    pts, nn = skin.trace(screen(1), FRONT, 0.09, True)
    S.glass(right, skin, K.resample(pts, 0.14, True), FRONT, depth=0.08)
    right.sweep("BlackPlastic", S.GASKET, pts, nn, closed=True)
    # wiper: arm with a spring box, blade
    a, n = skin.cast((0.78, 6, L.SCREEN_Z0 - 0.09), FRONT)
    b, nb = skin.cast((0.42, 6, 3.52), FRONT)
    right.lathe("Gunmetal", [(0.045, -0.03), (0.045, 0.03), (0.025, 0.05)], a, n, 12)
    right.tube("BlackPlastic", [a + n * 0.035, a.lerp(b, 0.5) + n * 0.04, b - nb * 0.02], 0.014, 6)
    lo, _ = skin.cast((0.28, 6, 3.28), FRONT)
    hi, _ = skin.cast((0.56, 6, 3.78), FRONT)
    right.tube("BlackPlastic", [lo - nb * 0.05, b - nb * 0.045, hi - nb * 0.05], 0.02, 6)
    bag.both(right)
    post, pn = skin.trace([(0, 5, z) for z in (L.SCREEN_Z0 - 0.02, 3.4, 3.8, L.SCREEN_Z1 + 0.02)], FRONT)
    bag.sweep("BodyPaint", S.strip(0.11, 0.03, 0.03), post, pn)
    back = (0, 1, 0)
    pts, nn = skin.trace(K.fillet([(-0.7, 0, 3.3), (0.7, 0, 3.3), (0.7, 0, 3.8), (-0.7, 0, 3.8)], 0.08, 4), back, 0.09, True)
    S.glass(bag, skin, K.resample(pts, 0.14, True), back, depth=0.06)
    bag.sweep("BlackPlastic", S.GASKET, pts, nn, closed=True)
    for x in (-0.42, -0.14, 0.14, 0.42):
        bag.cyl("BlackPlastic", (x, L.CAB_Y0 - 0.012, 3.24), (x, L.CAB_Y0 - 0.012, 3.86), 0.022, sides=8, bevel=0.0)
    return bag


def shutters(skin):
    """Steel shutters: a hinged plate with a view slit over each windscreen, slats over the door windows."""
    right = Bag()
    # the plate hangs on three hinges above the glass and is propped open by a rod at each side
    rows = []
    hinge_z, tilt, reach = L.SCREEN_Z1 + 0.09, math.radians(44), 0.49
    for i in range(9):
        p, n = skin.cast((lerp(0.09, 1.36, i / 8), 6, hinge_z), FRONT)
        out = Vector((n.x * 0.35, n.y, 0)).normalized()
        along = out * math.cos(tilt) + Vector((0, 0, -math.sin(tilt)))
        rows.append([p + out * 0.045 + along * reach * t for t in (0, 0.25, 0.5, 0.75, 1.0)])
    plate = S.Skin(rows, closed=False, inside=(0.7, 3.4, 3.2))
    cut = Bag()
    slit = [plate.near(rows[1][2])[:2], plate.near(rows[7][2])[:2]]
    mid, normal = plate.near(rows[4][2])[:2]
    cut.box("InteriorDark", (0, 0, 0), ((slit[1][0] - slit[0][0]).length, 0.1, 0.4), 0.0, m=frame(mid, normal, slit[1][0] - slit[0][0]))
    metal = S.boolean(plate.shell("shutter", 0.05, "TrimPaint", "BlackPlastic"), cut)
    right.absorb(S.relax(metal))
    edge = [rows[0][k] for k in (0, 2, 4)] + [r[4] for r in rows[1:-1]] + [rows[8][k] for k in (4, 2, 0)]
    hits = [plate.near(p.lerp(mid, 0.075))[:2] for p in edge]
    S.rivet_line(right, "ZincAlloy", [h[0] for h in hits], [h[1] for h in hits], 0.16, r=0.032, h=0.026)
    for i in (1, 4, 7):
        a, b = rows[i][0], rows[i][1]
        side = (rows[i + 1][0] - rows[i - 1][0]).normalized()
        right.cyl("ZincAlloy", a - side * 0.09, a + side * 0.09, 0.034, sides=10, bevel=0.006)
        up = (a - b).normalized()
        right.box("ZincAlloy", (0, 0, 0), (0.13, 0.13, 0.03), 0.006, m=frame(a - up * 0.06 + plate.near(a)[1] * 0.01, plate.near(a)[1], side))
    for i, x in ((0, 0.13), (8, 1.4)):
        foot, n = skin.cast((x, 6, 3.62), FRONT)
        tip = rows[i][3]
        right.tube("ZincAlloy", [foot + n * 0.01, foot + n * 0.05, tip - Vector((0, 0, 0.03))], 0.017, 6)
        right.ball("ZincAlloy", foot + n * 0.03, 0.035, 8, 6)
    # slats before the door window, on two carriers
    for y in (1.72, 3.1):
        pts, nn = skin.trace([(2, y, z) for z in (3.06, 3.4, 3.8, 4.16)], RIGHT)
        right.sweep("BlackPlastic", [(-0.035, -0.02), (0.035, -0.02), (0.035, 0.075), (-0.035, 0.075)], pts, nn)
        for q in (0, -1):
            right.bolt("ZincAlloy", pts[q] + nn[q] * 0.07, nn[q], 0.028, 0.026, washer=False)
    for k in range(4):
        z = 3.22 + 0.225 * k
        rows = []
        for y in (1.66, 2.4, 3.16):
            p, n = skin.cast((3, y, z), RIGHT)
            up, out = Vector((0, 0, 1)), n
            a = math.radians(38)
            d, t = up * math.sin(a) + out * -math.cos(a) * 0.55, (out * math.sin(a) + up * math.cos(a) * 0.55).normalized()
            c = p + n * 0.105
            section = [(-0.095, -0.02), (0.095, -0.02), (0.107, -0.008), (0.107, 0.008), (0.095, 0.02), (-0.095, 0.02), (-0.107, 0.008), (-0.107, -0.008)]
            rows.append([c + d * a + t * b for a, b in section])
            if y != 2.4:
                at = Vector((0, 0.06 if y < 2 else -0.06, 0)) + c + t * 0.018
                right.bolt("ZincAlloy", at, t, 0.026, 0.024, washer=False)
        right.loft("TrimPaint", rows)
    return Bag().both(right)


def trims(skin):
    """Handles, hinges, rails, rivets, arch lips, steps, stripe."""
    right = Bag()
    # rubber lip round the wheel arch
    lip = [(2, y, z) for y, z in L.arch(L.FRONT_Y, L.ARCH_Z, L.ARCH_R + 0.02, 14, 166, 22)]
    pts, nn = skin.trace(lip, RIGHT)
    right.sweep("BlackPlastic", [(-0.06, -0.03), (0.055, -0.03), (0.06, 0.03), (0.02, 0.1), (-0.05, 0.11), (-0.075, 0.08)], pts, nn)
    for i, t in K.evenly(pts, 0.3, ends=False):
        p, n = pts[i].lerp(pts[i + 1], t), nn[i].lerp(nn[i + 1], t)
        out = Vector((0, p.y - L.FRONT_Y, p.z - L.ARCH_Z)).normalized()
        right.rivet("ZincAlloy", p + out * 0.035 + n * 0.04, n + out * 0.6, 0.032, 0.024)
    # black tunnel over the wheel, its inner wall next to the engine
    path = [(1.25, y, z) for y, z in L.arch(L.FRONT_Y, L.ARCH_Z, L.ARCH_R + 0.03, -12, 192, 16)]
    normals = [(0, y - L.FRONT_Y, z - L.ARCH_Z) for _, y, z in path]
    right.sweep("BlackPlastic", [(-0.43, -0.0), (0.43, -0.0), (0.43, 0.04), (-0.43, 0.04)], path, normals)
    inner = [(y, z) for y, z in L.arch(L.FRONT_Y, L.ARCH_Z, L.ARCH_R + 0.05, -14, 194, 16)]
    right.prism("BlackPlastic", inner, Matrix(((0, 0, 1, 0.78), (1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 0, 1))), 0.05, 0.0)
    # step in its hole
    a, b = STEP_Y
    right.box("BlackPlastic", (1.42, (a + b) / 2, 1.59), (0.42, b - a + 0.04, 0.36), 0.0)
    right.box("ZincAlloy", (1.69, (a + b) / 2, 1.475), (0.2, b - a - 0.04, 0.05), 0.012)
    right.tread("ZincAlloy", Matrix.Translation((1.69, (a + b) / 2, 1.499)), 0.17, b - a - 0.08, 0.1, 0.014)
    # door furniture
    G.door_handle(right, *skin.cast((3, 1.78, 2.72), RIGHT))
    p, n = skin.cast((3, 1.72, 2.57), RIGHT)
    right.lathe("Chrome", [(0.034, -0.02), (0.034, 0.012), (0.026, 0.02)], p, n, 12)
    for z in (2.35, 2.78):
        G.hinge(right, *skin.cast((3, DOOR_Y[1], z), RIGHT), 0.18)
    x, n = skin.cast((3, 1.38, 2.0), RIGHT)
    top, _ = skin.cast((3, 1.38, 3.5), RIGHT)
    G.grab_rail(right, x, top, n, 0.024)
    # armour plate riveted over the lower door, with a dent-free middle
    G.patch(right, skin, [(2, 2.02, 2.24), (2, 3.62, 2.24), (2, 3.62, 2.62), (2, 2.02, 2.62)], RIGHT, "BodyPaint", 0.05, 0.05)
    # stripe in the accent colour under the belt, interrupted by the door gap
    for y0, y1 in ((1.31, 1.47), (1.53, 3.87), (3.93, 4.14)):
        pts, nn = skin.trace([(2, lerp(y0, y1, i / 8), 2.87) for i in range(9)], RIGHT)
        right.sweep("TrimPaint", [(-0.055, -0.02), (0.055, -0.02), (0.05, 0.016), (-0.05, 0.016)], pts, nn)
    # rivets round the edges of cab side and face
    for line, d, step in (
        ([(2, 1.36, z) for z in (3.68, 4.0, 4.3)], RIGHT, 0.17),
        ([(2, y, 4.31) for y in (1.45, 2.6, 3.95)], RIGHT, 0.17),
        ([(x, 5, 4.3) for x in (0.08, 0.6, 1.1)], FRONT, 0.17),
        ([(x, 5, 2.925) for x in (0.09, 0.8, 1.42)], FRONT, 0.17),
        ([(0.965, 5, z) for z in (2.36, 2.5, 2.8)], FRONT, 0.15),
        ([(x, 5, 1.585) for x in (0.09, 0.5, 0.9)], FRONT, 0.17),
    ):
        pts, nn = skin.trace(line, d)
        S.rivet_line(right, "BodyPaint", pts, nn, step, r=0.03, h=0.024)
    bag = Bag().both(right)
    # rain gutter: hides the seam of the removable roof
    ring = [Vector(p) for p in L.cab_slice(L.GUTTER_Z - 0.012)]
    normals = [Vector((n.x, n.y, 0)).normalized() for n in (skin.near(p)[1] for p in ring)]
    bag.sweep("BodyPaint", [(-0.03, -0.04), (0.035, -0.04), (0.04, 0.03), (0.028, 0.045), (0.0, 0.02), (-0.03, 0.016)], ring, normals, closed=True)
    return bag


# ---------------------------------------------------------------------------------------------
# Roof


def roof_skin():
    zs = [L.GUTTER_Z + 0.03]
    rings = [L.cab_slice(zs[0])]
    top, r = L.ROOF_Z - 0.04, 0.17
    for i in range(1, 7):
        a = math.pi / 2 * i / 6
        rings.append(L.cab_slice(top - r + r * math.sin(a), r * (1 - math.cos(a))))
    edge, cy = rings[-1], (L.CAB_Y0 + L.CAB_Y1) / 2
    for s in (0.85, 0.65, 0.4, 0.15):
        rings.append([(x * s, cy + (y - cy) * s, z + 0.04 * (1 - s * s)) for x, y, z in edge])
    return S.Skin(rings, cap=True, inside=(0, 2.9, 3.6))


def roof_part():
    """Part_Topside: armoured roof with a lamp bar, marker lights, vents and a hatch round the gun's collar."""
    skin = roof_skin()
    down = (0, 0, -1)
    p = L.PRIMARY
    hole = [(p.x + 0.9 * math.cos(a), p.y + 0.9 * math.sin(a), 6) for a in [math.tau * i / 40 for i in range(40)]]
    pts, _ = skin.trace(hole, down)
    cuts = Bag()
    S.add_hole(cuts, pts, down)
    bag = Bag().absorb(S.relax(S.boolean(skin.shell("roof", 0.07, "BodyPaint", G.LINING), cuts)))
    pts, nn = skin.trace(hole, down)
    bag.sweep("BlackPlastic", [(-0.03, -0.05), (0.03, -0.05), (0.03, 0.012), (0.0, 0.03), (-0.03, 0.012)], pts, nn, closed=True)
    G.dome_light(bag, skin, 0.0, 3.72, 0.07, 0.9)
    right = Bag()
    # lamp bar: four covered lamps on a tube that reaches over the front edge of the roof, marker lights at
    # the corners. On top of the roof the lamps would be hit by barrels that point down past the nose
    y, z = 4.42, L.ROOF_Z - 0.05
    bar = [(1.18, 4.06, z - 0.05), (1.18, 4.14, z + 0.045), (1.18, y, z), (-1.18, y, z), (-1.18, 4.14, z + 0.045), (-1.18, 4.06, z - 0.05)]
    bag.tube("BlackPlastic", bar, 0.034, 10, corner=0.06)
    for x in (0.3, 0.82):
        G.blackout_lamp(right, (x, y + 0.03, z), 0.115)
    at, n = skin.cast((1.38, 3.9, 6), down)
    G.marker(right, at, Vector((n.x * 0.4, 0.2, 1)), 0.05)
    # air scoops and rivets
    for y0 in (3.25, 2.25):
        at, n = skin.cast((1.28, y0, 6), down)
        right.prism("BodyPaint", K.rrect(0.32, 0.62, 0.06), frame(at - n * 0.03, n), 0.1, 0.03)
        for k in range(5):
            right.box("InteriorDark", (0, -0.2 + 0.1 * k, 0.072), (0.22, 0.04, 0.012), 0.0, m=frame(at, n))
    for a, b in (((1.61, 1.5), (1.61, 3.9)),):
        pts, nn = skin.trace([(2.5, lerp(a[1], b[1], i / 6), L.GUTTER_Z + 0.09) for i in range(7)], RIGHT)
        S.rivet_line(right, "BodyPaint", pts, nn, 0.2, r=0.03, h=0.024)
    at, n = skin.cast((1.25, 1.52, 6), down)
    G.lifting_eye(right, at, n)
    bag.both(right)
    # crew hatch behind the gun
    at, n = skin.cast((0, 1.55, 6), down)
    bag.prism("TrimPaint", K.rrect(1.1, 0.4, 0.08), frame(at - n * 0.02, n), 0.075, 0.02)
    for x in (-0.38, 0.38):
        bag.tube("ZincAlloy", [at + Vector((x, -0.1, 0.04)), at + Vector((x, -0.1, 0.11)), at + Vector((x, 0.1, 0.11)), at + Vector((x, 0.1, 0.04))], 0.017, 6, corner=0.03)
    return bag, [skin]


def interior():
    """Seen through the glass and, without its roof, from above."""
    bag = Bag()
    z = L.FLOOR_Z
    bag.box("InteriorDark", (0, 2.55, z - 0.02), (3.2, 2.5, 0.1), 0.02)
    G.seat(bag, (-0.86, 2.68, z + 0.02))
    G.seat(bag, (0.86, 2.68, z + 0.02))
    # engine cover between the seats, with a map on it
    bag.box("InteriorDark", (0, 2.86, z + 0.25), (0.62, 1.9, 0.5), 0.12)
    bag.box("ColorPlastic#e9e4d2", (0.02, 3.3, z + 0.505), (0.4, 0.5, 0.015), 0.0, rot=(0, 0, 12))
    # dashboard across the whole width
    dash = [(3.84, 2.94), (3.76, 2.72), (3.68, 2.76), (3.72, 3.02), (3.95, 3.09), (4.3, 3.09), (4.3, 2.94)]
    m = Matrix(((0, 0, 1, -1.38), (1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 0, 1)))
    bag.prism("InteriorDark", dash, m, 2.76, 0.02)
    face = Vector((0, -1, 0.25)).normalized()
    for x, r in ((-1.12, 0.06), (-0.95, 0.075), (-0.77, 0.075), (-0.6, 0.06)):
        bag.lathe("Chrome", [(r, -0.01), (r, 0.018), (r - 0.012, 0.018)], (x, 3.705, 2.91), face, 14)
        bag.lathe("ColorPlastic#e9e4d2", [(r - 0.014, 0.0), (r - 0.014, 0.024)], (x, 3.705, 2.91), face, 14)
    G.driver_at_work(bag, (-0.86, 2.68, z + 0.02), (-0.86, 3.27, 3.12), 0.3, 26, turn=6)
    bag.tube("ZincAlloy", [(0.36, 3.5, z + 0.3), (0.36, 3.5, 2.8)], 0.02, 8)
    bag.ball("ColorPlastic#c4241c", (0.36, 3.5, 2.84), 0.055, 12, 8)
    # crates and a fire extinguisher along the back wall
    bag.box("ColorPlastic#5d6b3a", (0.55, 1.6, z + 0.26), (0.9, 0.42, 0.46), 0.03)
    bag.box("ColorPlastic#5d6b3a", (0.45, 1.6, z + 0.66), (0.7, 0.36, 0.32), 0.03)
    bag.lathe("ColorPlastic#c4241c", [(0.0, 0.0), (0.09, 0.0), (0.1, 0.03), (0.1, 0.4), (0.05, 0.48), (0.04, 0.55), (0, 0.55)], (-0.45, 1.5, z + 0.03), sides=14)
    return bag
