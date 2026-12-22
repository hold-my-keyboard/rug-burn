# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Bulwark's turret (node Turret): two armoured cheeks around the gun, with battlements and a round tower.

The outside is an armour polygon given by its planes, so that every plate is flat and the welds run straight.
A slot 1.1 x mount_scale wide runs in from the front and is open at the top. The turret turns all the way round;
nothing may stick out further than SWING, or it would hit the missile rack on the engine deck.
"""

import math

import numpy as np

import bulwark_form as f
import driver
from bulwark_form import Plate, seam
from tank_base import around
from tank_bits import bolt
from tank_geo import (
    box, circle, cylinder, dome, facing, fillet, hull, lathe, loft, matrix, pipe, prism, rod, solid, sweep, torus, unit,
)
from tank_node import LARGE, MEDIUM, SMALL, TINY, Node
from tank_loops import ccw
from tank_surf import Curve, Print, Rib, Surf, panel, plane

SWING = 1.86
SLOT, SLOT_BACK, CORNER = 0.55 * f.SCALE, -0.80 * f.SCALE, 0.48
TOP = 1.02  # upper side of the cheeks above the mount
# Direction (degrees from the front, clockwise), distance from the axis at the mount's height, and lean of the
# armour planes on the right half.
FRONT, BOW, SIDE, CORNER_PLATE, BACK = (0, 1.10, 20), (52, 1.70, 20), (97, 1.62, 13), (140, 1.80, 12), (180, 1.52, 6)
TOWER = (-1.30, -0.40)
TOWER_R = 0.33


def _plane(face):
    angle, distance, lean = face
    a, b = math.radians(angle), math.tan(math.radians(lean))
    return math.sin(a), math.cos(a), b, distance


def corner(one, two, z):
    """Where two armour planes meet at a height, relative to the mount."""
    (a, b, c, d), (e, g, h, i) = _plane(one), _plane(two)
    d, i = d - c * z, i - h * z
    det = a * g - b * e
    return np.array(((d * g - b * i) / det, (a * i - d * e) / det, z))


def on_plane(face, x, z):
    """The point of an armour plane at a given x and height."""
    a, b, c, d = _plane(face)
    return np.array((x, (d - c * z - a * x) / b, z))


def low(face):
    """Height of the lower edge: the back is cut away so that it swings clear over the hatch."""
    return {0: -0.03, 52: 0.03, 97: 0.10, 140: 0.10, 180: 0.10}[face[0]]


def slot_plan():
    front = on_plane(FRONT, SLOT, 0.0)[1] - 0.02
    return Curve(fillet([(SLOT, front), (SLOT, SLOT_BACK), (-SLOT, SLOT_BACK), (-SLOT, front)], [0, CORNER, CORNER, 0], 10))


PLAN = slot_plan()
HIDDEN = 0.022  # the roof ends inside the thickness of the liner
# The plan runs from the right front around the back, so the slot lies on its right hand.
PLAN_SIDE = -1


def armour(node):
    """The outer plates of the right half, mirrored, and the back."""
    m = f.MOUNT
    faces = [FRONT, BOW, SIDE, CORNER_PLATE, BACK]
    corners = [(on_plane(FRONT, SLOT, low(FRONT)), on_plane(FRONT, SLOT, TOP))]
    for one, two in zip(faces, faces[1:]):
        corners.append((corner(one, two, max(low(one), low(two)) if one is not FRONT else -0.02), corner(one, two, TOP)))
    start = len(node.items)
    plates = {}
    for face, (a, b), (c, d) in zip(faces[:-1], corners, corners[1:]):
        plate = Plate([p + m for p in (a, c, d, b)], inside=m + (0, 0, 0.4), along=(math.cos(math.radians(face[0])), -math.sin(math.radians(face[0])), 0))
        plates[face[0]] = plate
        node.sheet(plate.sheet(0.11, inner="ZincAlloy"))
    normals = {face[0]: _normal(face) for face in faces}
    for k, (one, two) in enumerate(zip(faces, faces[1:])):
        a, b = corners[k + 1]
        seam(node, a + m, b + m, (normals[one[0]], normals[two[0]]), 0.036, 20 + k)
    for k in range(4):
        seam(node, corners[k][1] + m, corners[k + 1][1] + m, (normals[faces[k][0]], (0, 0, 1)), 0.040, 30 + k)
    node.mirror(start)
    a, b = corners[-1]
    back = Plate([p + m for p in (a, f.left(a), f.left(b), b)], inside=m + (0, 0, 0.4))
    node.sheet(back.sheet(0.11, inner="ZincAlloy"))
    seam(node, b + m, np.array(f.left(b)) + m, (normals[180], (0, 0, 1)), 0.040, 40)
    plates[180] = back
    return plates, corners


def _normal(face):
    a, b, c, _ = _plane(face)
    return unit(np.array((a, b, c))[None])[0]


def crown(node, corners):
    """The roof of the cheeks, a horseshoe around the slot, and the merlons along its edge."""
    m = f.MOUNT
    rim = [c[1][:2] for c in corners]
    outer = rim + [(-x, y) for x, y in rim[::-1]]
    front = rim[0][1] - 0.008
    along = np.linspace(0, PLAN.length, 60)
    t = PLAN.tangent(along)
    behind = PLAN.at(along) + np.stack((-t[:, 1], t[:, 0]), axis=1) * -HIDDEN * PLAN_SIDE
    slot = [tuple(p) for p in behind if p[1] < front - 0.05]
    slot = [(SLOT + HIDDEN, front)] + slot + [(-SLOT - HIDDEN, front)]
    surface = plane(m + (0, 0, TOP), (1, 0, 0), (0, 1, 0))
    outer = [(rim[1][0] - 0.004, front)] + [(x * 0.994, y * 0.994) for x, y in outer[2:-2]] + [(0.004 - rim[1][0], front)]
    shape = ccw(outer + slot[::-1])
    node.sheet(panel(surface, shape, 0.10, 0.03, edge=0.6, inner="ZincAlloy"))
    # Merlons: on the right all along, on the left where the tower leaves room.
    teeth = []
    for side in (1, -1):
        for a, b, count in ((rim[1], rim[2], 1), (rim[2], rim[3], 3), (rim[3], rim[4], 1)):
            a, b = np.array(a), np.array(b)
            along = (b - a) / np.linalg.norm(b - a)
            out = np.array((-along[1], along[0]))
            out = out if out @ (a + b) > 0 else -out
            for k in range(count):
                p = a + (b - a) * (k + 0.5) / count - out * 0.085
                p = p * (side, 1)
                if side < 0 and math.dist(p, TOWER) < TOWER_R + 0.24:
                    continue
                o = out * (side, 1)
                teeth.append(facing((p[0] + m[0], p[1] + m[1], m[2] + TOP), (0, 0, 1), up=(o[0], o[1], 0)))
    node.many("BodyPaint", f.merlon(0.29, 0.15, 0.12, 0.025), teeth, MEDIUM)
    for k in (-1, 0, 1):
        node.add("BodyPaint", f.merlon(0.29, 0.13, 0.10, 0.02), matrix((k * 0.52, m[1] + rim[4][1] + 0.065, m[2] + TOP), (0, 0, 180)), MEDIUM)


def slot(node):
    """Liner, floor, and the ring every weapon stands on."""
    m = f.MOUNT

    def wall(s, z):
        p = PLAN.at(s)
        return np.stack((p[:, 0] + m[0], p[:, 1] + m[1], z + m[2]), axis=1)

    length = PLAN.length
    ribs = [Rib([(s, 0.12), (s, TOP - 0.10)], 0.035, 0.022, step=3) for s in np.linspace(0.40, length - 0.40, 9)]
    outline = [(0.02, -0.04), (0.30, TOP + 0.015), (length - 0.30, TOP + 0.015), (length - 0.02, -0.04)]
    grid = (np.linspace(0.1, length - 0.1, 30), np.linspace(0.1, 0.9, 3))
    node.sheet(panel(Surf(wall), outline, 0.05, 0.015, feats=ribs, slot="ZincAlloy", grid=grid, edge=0.12))
    edge = [(p[0] + m[0], p[1] + m[1], m[2] + TOP + 0.01) for p in PLAN.at(np.linspace(0.32, length - 0.32, 50))]
    node.add("Gunmetal", rod(edge, 0.036, 7, round_ends=True), keep=SMALL)
    # The underside slopes from the armour in to the bearing, the floor closes it on top.
    plan = [corner(FRONT, BOW, 0.0)[:2], corner(BOW, SIDE, 0.05)[:2], corner(SIDE, CORNER_PLATE, 0.10)[:2], corner(CORNER_PLATE, BACK, 0.10)[:2]]
    levels = [-0.055, 0.02, 0.10, 0.10]
    outer = [(p[0], p[1], z) for p, z in zip(plan, levels)] + [(-p[0], p[1], z) for p, z in list(zip(plan, levels))[::-1]]
    outer = [np.array(p) for p in _densify(outer, 6)]
    rings = [[(p[0] * inset, p[1] * inset, p[2] + lift) for p in outer] for inset, lift in ((0.985, 0.0), (0.93, 0.012))]
    inner = [(1.20 * p[0] / math.hypot(p[0], p[1]), 1.20 * p[1] / math.hypot(p[0], p[1])) for p in outer]
    low_ring = [(x, y, -0.085) for x, y in inner]
    high_ring = [(x * 0.96, y * 0.96, -0.065) for x, y in inner]
    node.add("BodyPaint", loft([low_ring, rings[0], rings[1], high_ring], loop=True, angle=30), tuple(m), MEDIUM)
    front = on_plane(FRONT, 0.0, -0.02)[1]
    base = plane(m + (0, 0, -0.02), (1, 0, 0), (0, 1, 0))
    tray = fillet([(SLOT + 0.03, front), (SLOT + 0.03, SLOT_BACK - 0.03), (-SLOT - 0.03, SLOT_BACK - 0.03), (-SLOT - 0.03, front)], [0, CORNER, CORNER, 0], 6, closed=True)
    grip = [Rib([(-0.72, y), (0.72, y)], 0.03, 0.014, step=3, shares=(1.0,)) for y in (0.90, 0.98)]
    node.sheet(panel(base, tray, 0.055, 0.02, feats=grip, edge=0.6, slot="ZincAlloy"))
    ring = 0.5 * f.SCALE
    node.add("Gunmetal", lathe([(ring * 0.72, -0.03), (ring + 0.06, -0.03), (ring + 0.06, -0.012), (ring + 0.04, 0.0), (ring * 0.74, 0.0), (ring * 0.72, -0.012)], 56, loop=True), tuple(m), MEDIUM)
    node.many("ZincAlloy", bolt(0.040, 0.026, False), [matrix((m[0] + x, m[1] + y, m[2] - 0.001)) for x, y in around(12, ring - 0.10)], TINY)


def _densify(loop, count):
    out = []
    for a, b in zip(loop, loop[1:] + loop[:1]):
        a, b = np.array(a), np.array(b)
        out += [a + (b - a) * k / count for k in range(count)]
    return out


def tower(node):
    """The commander's cupola: a round castle tower on the left cheek."""
    m = matrix((f.MOUNT[0] + TOWER[0], f.MOUNT[1] + TOWER[1], f.MOUNT[2]))
    r, wide = TOWER_R, TOWER_R + 0.065
    wall = [(0, 0.05), (r - 0.12, 0.05), (r - 0.04, 0.09), (r, 0.17), (r, 1.07), (0, 1.07)]
    node.add("BodyPaint", lathe(wall, 40, angle=30), m)
    # The parapet is of the same pale stone as the gate.
    stone = [(0, 1.04), (r - 0.01, 1.04), (r + 0.012, 1.05), (r + 0.012, 1.075), (wide, 1.13), (wide, 1.19), (wide - 0.015, 1.205), (wide - 0.085, 1.205), (wide - 0.095, 1.19), (wide - 0.095, 1.12), (0, 1.12)]
    node.add("TrimPaint", lathe(stone, 40, angle=30), m)
    tooth = hull([(x, y, z) for x in (-0.062, 0.062) for y, z in ((-0.045, -0.03), (0.042, -0.03), (0.038, 0.125), (-0.040, 0.125))], 0.014, 1)
    places = [m @ facing((x, y, 1.20), (0, 0, 1), up=(x, y, 0)) for x, y in around(9, wide - 0.045, math.radians(10))]
    node.many("TrimPaint", tooth, places, SMALL)
    # Vision blocks all around, below the parapet.
    for k, (x, y) in enumerate(around(7, r - 0.008, math.radians(70))):
        at = m @ facing((x, y, 0.93), (x, y, 0), up=(0, 0, 1))
        if (at @ matrix((0, 0, 0.05))).translation.x > -0.93:
            continue
        node.add("ZincAlloy", box(0.17, 0.115, 0.07, 0.016, 1), at, SMALL)
        node.add("WindowTint", box(0.115, 0.058, 0.02, 0.004, 1), at @ matrix((0, 0, 0.033)), SMALL)
        del k
    node.add("InteriorDark", cylinder(wide - 0.10, 0.02, 32), m @ matrix((0, 0, 1.125)), MEDIUM)
    commander(node, m)


def commander(node, m):
    """The man in the tower, pointing where the gun points. He is what a player sees from behind all day, so his
    helmet is brass: a white one would vanish between the white battlements. His other arm hangs down in the
    tower, and what is below the tower's floor is left out."""
    cloth, floor = "ColorPlastic#5b5a3c", 1.20
    hands = [(-0.15, 0.0, 0.55), (0.125, 0.545, 1.455)]
    parts = driver.figure(hip=(0.0, -0.035, 0.70), hands=hands, grip=(0.35, -0.5, 0.8), size=0.68, lean=-4, turn=-9, nod=2, helmet="Brass", stripe="TrimPaint", suit=cloth, belts=False)
    for slot, points, faces in parts:
        if max(p[2] for p in points) > floor:
            node.add(slot, solid(points, faces, 35), m, {"Brass": LARGE, cloth: MEDIUM}.get(slot, SMALL))


def launchers(node):
    """Three smoke pots on each side."""
    m = f.MOUNT
    for side in (-1, 1):
        plate_n = _normal(BOW) * (side, 1, 1)
        a, b = corner(FRONT, BOW, 0.62), corner(BOW, SIDE, 0.62)
        middle = (a + b) / 2 * (side, 1, 1) + m
        base = facing(middle, plate_n)
        node.add("ZincAlloy", box(0.52, 0.16, 0.05, 0.015, 1), base @ matrix((0, 0, 0.015)), SMALL)
        for k in (-1, 0, 1):
            foot = base @ matrix((k * 0.168, 0, 0.03))
            aim = foot @ matrix((0, 0, 0), (-38, k * 9, 0))
            node.add("Gunmetal", pipe(0.074, 0.058, 0.27, 16, 0.010, floor=0.04), aim @ matrix((0, 0.0, 0.10)), SMALL)
            node.add("TrimPaint", dome(0.054, 0.033, 14, 2, 0.02), aim @ matrix((0, 0, 0.20)), SMALL)
            node.add("ZincAlloy", torus(0.077, 0.014, 16, 5), aim @ matrix((0, 0, 0.05)), TINY)


def spiral(turns=3.2, inner=0.022, pitch=0.030, thick=0.019, steps=16):
    """Section of a rolled sheet."""
    a = np.linspace(0, math.tau * turns, int(turns * steps))
    r = inner + pitch * a / math.tau
    outside = np.stack(((r + thick) * np.cos(a), (r + thick) * np.sin(a)), axis=1)
    inside = np.stack((r * np.cos(a), r * np.sin(a)), axis=1)
    return np.concatenate((outside, inside[::-1]))


def baggage(node, plates):
    """A rolled tarpaulin on the back, spare links and armour blocks on the sides."""
    m = f.MOUNT
    roll = prism(spiral(), -0.70, 0.70, r=0.0)
    y = on_plane(BACK, 0.0, 0.50)[1]
    at = matrix((0, m[1] + y - 0.135, m[2] + 0.50), (90, 0, 90))
    node.add("Canvas#5d5a3a", roll, at)
    band = [(0.0, y + 0.02, 0.36), (0.0, y - 0.262, 0.36), (0.0, y - 0.262, 0.64), (0.0, y + 0.02, 0.64)]
    band = fillet(band, 0.11, 4)
    strap = sweep(band, [(-0.009, -0.03), (0.009, -0.03), (0.009, 0.03), (-0.009, 0.03)], up=(1, 0, 0), angle=50)
    node.many("InteriorDark", strap, [matrix((x, m[1], m[2])) for x in (-0.42, 0.42)], SMALL)
    node.many("Brass", box(0.075, 0.018, 0.055, 0.006, 1), [matrix((x, m[1] + y - 0.272, m[2] + 0.50)) for x in (-0.42, 0.42)], TINY)
    for x in (-0.78, 0.78):
        rail = fillet([(x, y + 0.03, 0.30), (x, y - 0.20, 0.30), (x, y - 0.20, 0.42)], 0.06, 3)
        node.add("Gunmetal", rod([np.array(p) + m for p in rail], 0.02, 6), keep=TINY)
    # Right side: two spare links. Left side, in front of the tower: a block.
    side = plates[97]
    for u in (-0.20, 0.44):
        f.shoe(node, side.matrix(u, -0.10, 0.0), width=0.60, pitch=0.30)
    f.emblem(node, facing(_on(plates[140]), _normal(CORNER_PLATE)), 0.75)
    f.emblem(node, facing(_on(plates[140]) * (-1, 1, 1), _normal(CORNER_PLATE) * (-1, 1, 1)), 0.75)


def _on(plate):
    return plate.middle


def build():
    node = Node("Turret", at=tuple(f.MOUNT))
    plates, corners = armour(node)
    crown(node, corners)
    slot(node)
    tower(node)
    launchers(node)
    baggage(node, plates)
    reach = max(float(np.hypot(p.v[:, 0] - f.MOUNT[0], p.v[:, 1] - f.MOUNT[1]).max()) for _, p, _ in node.items)
    print(f"turret swings within {reach:.2f}")
    if reach > SWING + 0.02:
        print(f"  WARNING: more than {SWING}")
    return node


__all__ = ["Print", "circle", "cylinder", "build"]
