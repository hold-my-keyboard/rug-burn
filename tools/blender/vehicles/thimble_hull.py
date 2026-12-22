# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Thimble's hull (node Body): the tin skin with its face, the side plates and the toy underbody.

The nose, the deck and the tail are three pressed sheets that overlap like on an old tin toy and are held by
rivets and bent tabs. The deck is a frame: its openings are closed by the loose parts Part_Topside and
Part_Hood, and what lies below them is in `thimble_works`.
"""

import math

import numpy as np

import thimble_form as f
from tank_bits import INK, belt_outline, bolt, lamp, letters, marker, rivet, screw, slab, tabs
from tank_geo import box, cylinder, facing, fillet, lathe, matrix, pipe, prism, rod, rrect, torus
from tank_node import LARGE, MEDIUM, SMALL, TINY, Node
from tank_loops import ccw, move_loop
from tank_surf import Plateau, Print, Rib, panel, plane

EDGE = f.U_EDGE - 0.012
DECK_LIFT = 0.05  # the deck lies on top of the nose and tail sheets
LID_LIFT = 0.10  # the loose lids lie on top of the deck
EYE = dict(x=0.99, y=3.45, z=1.60, r=0.40)

# Openings in the deck: half width, front and rear edge.
TOPSIDE = (0.98, 2.62, 1.40)
HOOD = (1.04, -1.93, -2.84)
# The key turns below the missile rack (2.14) and above the bumper.
KEY_Z = 1.44
KEY_R = 0.66
# The springs of both bumpers are plugged in here, below nose and tail: |x|, |y|, z.
SOCKET = (0.86, 3.10, 0.625)


def opening(spec, grow=0.0, r=0.16):
    """Outline of a deck opening in hull coordinates."""
    half, front, rear = spec
    v0, v1 = f.deck_v(front) - grow, f.deck_v(rear) + grow
    middle, reach = (v0 + v1) / 2, (v1 - v0) / 2
    return [(x, y + middle) for x, y in rrect(half + grow, reach, r + grow * 0.6, 5)]


def on_face(points):
    """(x, z) points on the front of the tank in hull coordinates."""
    return [(x, f.face_v(z)) for x, z in points]


# ---------------------------------------------------------------------------------------------
# The face


def smile_z(x):
    return 1.02 + 0.235 * (x / 0.75) ** 2


def smile_band(half):
    """The lip: a crescent around the smile, pointed at the corners of the mouth."""
    upper, lower = [], []
    for x in np.linspace(-0.93, 0.93, 25):
        slope = math.atan(2 * 0.235 * x / 0.75**2)
        reach = half * (1 - abs(x / 0.955) ** 5)
        nx, nz = -math.sin(slope), math.cos(slope)
        z = smile_z(x)
        upper.append((x + nx * reach, z + nz * reach))
        lower.append((x - nx * reach, z - nz * reach))
    return on_face(lower + upper[::-1])


def smile_slots():
    """Seven stamped slits that follow the smile."""
    out = []
    for k in range(-3, 4):
        x = k * 0.225
        slope = math.atan(2 * 0.235 * x / 0.75**2)
        c, s = math.cos(slope), math.sin(slope)
        half = 0.115 - 0.006 * k * k
        shape = rrect(0.05, half, 0.05, 4)
        out.append(on_face([(x + a * c - b * s, smile_z(x) + a * s + b * c) for a, b in shape]))
    return out


def eye_socket(side):
    """The opening a headlamp sits in. Its bowl is shallow where the face stands upright, below, so there the
    hole reaches almost to the rim; above, where the face runs away to the back, the cup is narrower."""
    ring = []
    for a in np.linspace(0, math.tau, 32, endpoint=False):
        r = 0.27 + 0.09 * (1 - math.sin(a)) / 2
        ring.append((side * EYE["x"] + r * math.cos(a), EYE["z"] + r * math.sin(a)))
    return on_face(ring)


def nose(body):
    v0, v1 = 0.12, f.deck_v(2.76)
    outline = [(u, v + (v0 + v1) / 2) for u, v in rrect(EDGE, (v1 - v0) / 2, 0.05, 2)]
    lip = smile_band(0.185)
    badge = [(0.235 * math.cos(a), f.face_v(1.50) + 0.235 * math.sin(a)) for a in np.linspace(0, math.tau, 28, endpoint=False)]
    feats = [Rib(lip, 0.05, 0.034, closed=True, step=0.12), Plateau(badge, 0.035, 0.05, step=0.1)]
    lines = [(-1.25, f.face_v(0.86)), (1.25, f.face_v(0.86))]
    feats.append(Rib(lines, 0.045, 0.028))
    body.sheet(panel(
        f.HULL, outline, f.SHEET, 0.025, holes=smile_slots() + [eye_socket(-1), eye_socket(1)], feats=feats,
        prints=[Print(move_loop(ccw(lip), 0.05), "TrimPaint")],
        grid=0.11, inner="ZincAlloy",
    ))
    # A bright wire around the mouth keeps the smile readable on every paint job. It ends in the lamps.
    outline = f.HULL.at(np.array(lip))
    for half in np.array_split(np.arange(len(lip)), 2):
        line = np.array([lip[k] for k in half])
        spots = np.stack((line[:, 0], outline[half][:, 2]), axis=1)
        free = np.hypot(np.abs(spots[:, 0]) - EYE["x"], spots[:, 1] - EYE["z"]) > EYE["r"] * 0.985
        body.add("Chrome", rod(f.HULL.line(line[free], 0.09, 0.036), 0.024, 7), keep=SMALL)
    # Under the deck edge: one row of rivets across, and up both cheeks.
    v = f.deck_v(2.70)
    body.many("ZincAlloy", rivet(0.042, 0.026), f.HULL.path([(-1.5, v), (1.5, v)], 0.25, lift=DECK_LIFT))

    for side in (-1, 1):
        eye = facing((side * EYE["x"], EYE["y"], EYE["z"]), (side * 0.05, 1.0, 0.03))
        lamp(body, eye, EYE["r"], 0.62, visor="TrimPaint")
        for a in (35, 90, 145):
            c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
            body.add("ZincAlloy", rivet(0.032, 0.02), eye @ facing((EYE["r"] * 1.1 * c, EYE["r"] * 1.1 * s, -0.09), (c, s, 0)), TINY)

    emblem(body, f.HULL.matrix(0, f.face_v(1.50), lift=0.03, spin=0.0))


def emblem(node, m, size=1.0, back="TrimPaint", front="Brass"):
    """Thimble's badge: a sewing thimble over two crossed needles, on a round plate."""
    s = size
    node.add(back, cylinder(0.175 * s, 0.03 * s, 32, 0.008), m @ matrix((0, 0, 0.01 * s)), SMALL)
    node.add("Chrome", torus(0.178 * s, 0.022 * s, 36, 8), m @ matrix((0, 0, 0.018 * s)), SMALL)
    cup = [(-0.062, -0.07), (0.062, -0.07), (0.05, 0.05), (0.027, 0.08), (-0.027, 0.08), (-0.05, 0.05)]
    node.add(front, prism([(x * s, y * s) for x, y in fillet(cup, 0.02, 2, closed=True)], 0.01, 0.062 * s, r=0.012 * s, seg=2), m, SMALL)
    node.add(front, rod([(-0.074 * s, -0.068 * s, 0.046 * s), (0.074 * s, -0.068 * s, 0.046 * s)], 0.017 * s, 8, round_ends=True), m, SMALL)
    for x, y in ((0, 0.0), (-0.030, 0.0), (0.030, 0.0), (-0.015, 0.028), (0.015, 0.028), (-0.015, -0.028), (0.015, -0.028)):
        node.add("InteriorDark", cylinder(0.0085 * s, 0.01 * s, 6), m @ matrix((x * s, y * s, 0.061 * s)), TINY)
    for side in (-1, 1):
        eye, point = (side * 0.108 * s, 0.092 * s, 0.034 * s), (-side * 0.108 * s, -0.092 * s, 0.034 * s)
        node.add("Chrome", rod([eye, point], 0.0095 * s, 6, scale=[1.5, 0.5], round_ends=True), m, TINY)


# ---------------------------------------------------------------------------------------------
# Deck and tail


def deck(body):
    v0, v1 = f.deck_v(2.82), f.tail_v(1.80)
    outline = [(u, v + (v0 + v1) / 2) for u, v in rrect(EDGE, (v1 - v0) / 2, 0.07, 3)]
    centre = f.deck_v(f.MOUNT[1])
    ring = [(1.12 * math.cos(a), centre + 1.12 * math.sin(a)) for a in np.linspace(0, math.tau, 56, endpoint=False)]
    holes = [ring, opening(TOPSIDE), opening(HOOD)]
    across = (-1.72, 1.24)
    feats = [Rib([(-1.32, f.deck_v(1.9)), (-1.32, f.deck_v(-2.3))], 0.045, 0.026), Rib([(1.32, f.deck_v(1.9)), (1.32, f.deck_v(-2.3))], 0.045, 0.026)]
    us = np.concatenate((np.linspace(-EDGE, -1.0, 9), np.linspace(-0.75, 0.75, 7), np.linspace(1.0, EDGE, 9)))
    vs = np.concatenate((np.linspace(v0, f.deck_v(1.9), 9), np.linspace(f.deck_v(1.6), f.deck_v(-2.55), 14), np.linspace(f.deck_v(-2.7), v1, 12)))
    body.sheet(panel(f.HULL, outline, f.SHEET, 0.028, holes, feats, grid=(us, vs), edge=0.12, inner="ZincAlloy", lift=DECK_LIFT))
    for y in across:
        for side in (-1, 1):
            body.many("ZincAlloy", rivet(0.04, 0.026), f.HULL.path([(side * 1.08, f.deck_v(y)), (side * 1.2, f.deck_v(y))], 0.12, lift=DECK_LIFT), TINY)
    # The collar the turret turns in. It closes the hole in the deck.
    collar = [(0, 1.93), (1.20, 1.93), (1.20, 2.085), (1.175, 2.105), (1.0, 2.105), (0.98, 2.085), (0.98, 2.03), (0, 2.03)]
    body.add("ZincAlloy", lathe(collar, 48), (f.MOUNT[0], f.MOUNT[1], 0))
    ticks = [matrix((f.MOUNT[0] + 1.19 * math.cos(a), f.MOUNT[1] + 1.19 * math.sin(a), 2.0), (0, 90, math.degrees(a))) for a in np.linspace(0, math.tau, 32, endpoint=False)]
    body.many("ZincAlloy", rivet(0.026, 0.02, 8), ticks, TINY)


def tail(body):
    v0, v1 = f.tail_v(1.90), f.TOP_LINE.length - 0.1
    outline = [(u, v + (v0 + v1) / 2) for u, v in rrect(EDGE, (v1 - v0) / 2, 0.05, 2)]
    key = f.tail_v(KEY_Z)

    def ring(r, n=44):
        return [(r * math.cos(a), key + r * math.sin(a)) for a in np.linspace(0, math.tau, n, endpoint=False)]

    feats = [Plateau(ring(0.80), -0.044, 0.09, step=0.14)]
    prints = [Print(ring(0.60), INK, holes=[ring(0.565)])]
    # The arrow that says which way to wind: three quarters of a turn with a head.
    r0, r1 = 0.40, 0.475
    a = np.linspace(math.radians(205), math.radians(-20), 20)
    arc = [(r1 * math.cos(t), key - r1 * math.sin(t)) for t in a] + [(r0 * math.cos(t), key - r0 * math.sin(t)) for t in a[::-1]]
    prints.append(Print(arc, INK))
    tip, mid = math.radians(-52), (r0 + r1) / 2
    head = [((mid + d) * math.cos(t), key - (mid + d) * math.sin(t)) for d, t in ((0.105, a[-1] + 0.02), (0.0, tip), (-0.105, a[-1] + 0.02))]
    prints.append(Print(head, INK))
    body.sheet(panel(f.HULL, outline, f.SHEET, 0.025, holes=[ring(0.13, 20)], feats=feats, prints=prints, grid=0.13, inner="ZincAlloy"))

    y = float(f.HULL.at([(0, key)])[0, 1])
    boss = [(0.13, 0.12), (0.25, 0.12), (0.25, -0.02), (0.235, -0.045), (0.16, -0.06), (0.13, -0.045)]
    body.add("Chrome", lathe([(r, z) for r, z in boss], 32, loop=True), facing((0, y - 0.0, KEY_Z), (0, 1, 0)), MEDIUM)
    body.many("ZincAlloy", screw(0.042, 0.022), [facing((0.33 * c, y + 0.05, KEY_Z + 0.33 * s), (0, -1, 0), spin=20 * c + 50 * s) for c, s in ((0.7, 0.7), (-0.7, 0.7), (0.7, -0.7), (-0.7, -0.7))], TINY)

    v = f.tail_v(1.845)
    tabs(body, f.HULL.path([(-1.15, v), (1.15, v)], 0.46, lift=DECK_LIFT + 0.002))
    for x, z, start in ((-1.24, 1.56, 0), (1.24, 1.56, 0)):
        exhaust(body, x, y, z)
    for side in (-1, 1):
        marker(body, facing((side * 1.2, y + 0.005, 1.16), (0, -1, 0)), 0.115, 0.075)


def exhaust(body, x, y, z):
    """A short pipe with a flared end and a real bore."""
    tip = facing((x, y + 0.03, z), (0, -1, 0.12))
    body.add("ZincAlloy", cylinder(0.165, 0.05, 28, 0.015), tip, SMALL)
    pipe_line = [(0.0, 0.0), (0.095, 0.0), (0.095, 0.24), (0.125, 0.34), (0.125, 0.365), (0.108, 0.37), (0.078, 0.25), (0.078, 0.1), (0, 0.1)]
    body.add("Chrome", lathe(pipe_line, 28, angle=35), tip, MEDIUM)
    body.add("InteriorDark", cylinder(0.077, 0.02, 20), tip @ matrix((0, 0, 0.12)), TINY)


# ---------------------------------------------------------------------------------------------
# Sides and underbody


def sides(body):
    """Flat side plates behind the running gear, with everything the wheels hang on."""
    start = len(body.items)
    x = 1.40
    outline = fillet([(-2.99, 0.70), (3.22, 0.70), (3.35, 0.95), (3.24, 1.5), (2.75, 1.78), (-2.86, 1.78), (-2.98, 1.6)], [0.1, 0.12, 0.2, 0.3, 0.3, 0.12, 0.12], 4, closed=True)
    wall = plane((x, 0, 0), (0, 1, 0), (0, 0, 1))
    ribs = [Rib([(y, 1.0), (y, 1.5)], 0.045, 0.025, step=3) for y in (-2.45, -1.0, 1.0, 2.45)]
    body.sheet(panel(wall, outline, 0.06, 0.02, feats=ribs, slot="BodyPaint", inner="ZincAlloy"))
    body.many("ZincAlloy", rivet(0.038, 0.024), wall.path([(-2.7, 1.62), (2.7, 1.62)], 0.36), TINY)

    wheel_y = sorted(w["pos"].y for w in f.SPEC["wheels"] if w["pos"].x > 0)
    for y in wheel_y:
        body.add("ZincAlloy", cylinder(0.17, 0.05, 18, 0.012, 1), matrix((x + 0.01, y + ARM_REACH, ARM_Z), (0, 90, 0)), SMALL)
        # A rubber stop above every arm.
        body.add("ZincAlloy", box(0.10, 0.17, 0.05, 0.012, 1), (x + 0.045, y + 0.2, 1.15), SMALL)
        body.add("TireRubber", lathe([(0.055, 0.03), (0.06, 0.0), (0.045, -0.07), (0.0, -0.085)], 10), (x + 0.06, y + 0.2, 1.12), SMALL)
    hub_y, hub_z = f.SPEC["hub"]
    drive = matrix((x, -hub_y, hub_z), (0, 90, 0))
    body.add("ZincAlloy", lathe([(0.33, -0.02), (0.33, 0.03), (0.30, 0.055), (0.20, 0.065), (0.17, 0.10), (0, 0.10)], 36), drive, MEDIUM)
    body.many("Gunmetal", bolt(0.034, 0.028, False), [drive @ matrix((0.255 * math.cos(a), 0.255 * math.sin(a), 0.055)) for a in np.linspace(0, math.tau, 8, endpoint=False)], TINY)
    # The idler sits on a crank with a tensioning screw.
    crank = slab(belt_outline([(hub_y - 0.10, hub_z + 0.36, 0.10), (hub_y, hub_z, 0.15)]), x + 0.03, x + 0.115, 0.012, 1)
    body.add("ZincAlloy", crank, keep=SMALL)
    body.add("Gunmetal", cylinder(0.09, 0.17, 18, 0.01, 1), matrix((x + 0.08, hub_y, hub_z), (0, 90, 0)), SMALL)
    body.add("Gunmetal", rod([(x + 0.05, hub_y - 0.75, hub_z + 0.44), (x + 0.10, hub_y - 0.10, hub_z + 0.36)], 0.026, 8), keep=TINY)
    for y in (-1.95, 0.0, 1.95):
        body.add("ZincAlloy", cylinder(0.10, 0.06, 14, 0.012, 1), matrix((x + 0.02, y, 1.24), (0, 90, 0)), SMALL)
        body.add("Gunmetal", cylinder(0.045, 0.20, 10), matrix((x + 0.10, y, 1.24), (0, 90, 0)), SMALL)
    body.mirror(start)


ARM_REACH, ARM_Z = 0.42, 0.84  # pivot of a swing arm, ahead of and above the wheel centre


def arms():
    """Ten trailing arms, nodes Arm_0 to Arm_9 in the order of the wheel table."""
    out = []
    for index, wheel in enumerate(f.SPEC["wheels"]):
        side = 1 if wheel["pos"].x > 0 else -1
        y, z = wheel["pos"].y, wheel["pos"].z
        node = Node(f"Arm_{index}", at=(side * 1.46, y + ARM_REACH, ARM_Z))
        lever = slab(belt_outline([(y, z, 0.115), (y + ARM_REACH, ARM_Z, 0.13)], 6), 1.435, 1.505, 0.018, 1)
        node.add("ZincAlloy", lever)
        node.add("Gunmetal", cylinder(0.075, 0.10, 12, 0.01, 1), matrix((1.47, y + ARM_REACH, ARM_Z), (0, 90, 0)), SMALL)
        node.add("Gunmetal", cylinder(0.06, 0.36, 12, 0.01, 1), matrix((1.65, y, z), (0, 90, 0)), SMALL)
        if side < 0:
            node.items = [(slot, piece.mirrored(), keep) for slot, piece, keep in node.items]
        out.append(node)
    return out


def underbody(body):
    """The flat base plate of a toy: two rivets, moulded lines, the name of the maker."""
    outline = rrect(1.385, 2.86, 0.22, 5)
    floor = plane((0, 0, 0.66), (-1, 0, 0), (0, 1, 0))  # looks down
    frame = rrect(1.24, 2.70, 0.16, 5)
    feats = [Rib(frame, 0.04, 0.025, closed=True, step=3)]
    feats += [Rib([(-0.95, y), (0.95, y)], 0.05, 0.03, step=3) for y in (-2.35, -1.15, 1.15, 2.35)]
    feats.append(Plateau([(x, y - 1.75) for x, y in rrect(0.92, 0.36, 0.1, 3)], 0.03, 0.05, step=3))
    windows = [[(x + sx * 0.78, y + 1.75) for x, y in rrect(0.09, 0.34, 0.09, 4)] for sx in (-1, 1)]
    body.sheet(panel(floor, outline, 0.05, 0.02, holes=windows, feats=feats, slot="ZincAlloy"), keep=LARGE)

    def lying(y, turn=0.0):
        return matrix((0, y, 0.66), (0, 180, 0)) @ matrix((0, 0, 0), (0, 0, turn))

    body.add("ZincAlloy", letters("RUG BURN", 0.27, 0.022, 0.0, fine=3), lying(0.42), TINY)
    body.add("ZincAlloy", letters("1:64", 0.34, 0.022, 0.0, fine=3), lying(0.02), TINY)
    body.add("ZincAlloy", letters("THIMBLE", 0.34, 0.022, 0.0, fine=3), lying(-0.42), TINY)
    body.add("ZincAlloy", letters("No. 5  WIND-UP TANK", 0.155, 0.018, 0.0, fine=2), matrix((0, -1.66, 0.63), (0, 180, 0)), TINY)
    body.add("ZincAlloy", letters("KEEP OFF CARPET", 0.115, 0.018, 0.0, fine=2), matrix((0, -1.90, 0.63), (0, 180, 0)), TINY)
    for y in (-0.82, 0.82):
        body.add("ZincAlloy", lathe([(0.17, -0.03), (0.17, 0.02), (0.14, 0.055), (0.07, 0.065), (0.05, 0.035), (0, 0.03)], 28, angle=50), matrix((0, y, 0.66), (180, 0, 0)), SMALL)
    # The peg hole of the display stand, and tabs from the side plates around the rim.
    body.add("InteriorDark", cylinder(0.13, 0.04, 24), (0, 1.75, 0.655), TINY)
    body.add("ZincAlloy", pipe(0.19, 0.13, 0.06, 28, 0.012), (0, 1.75, 0.645), SMALL)
    places = [matrix((side * 1.36, y, 0.66), (180, 0, 90 * side)) for side in (-1, 1) for y in (-2.3, -0.9, 0.5, 1.9)]
    tabs(body, places)
    x, y, z = SOCKET
    for sx in (-1, 1):
        for sy in (-1, 1):
            body.add("ZincAlloy", box(0.34, 0.24, 0.11, 0.022, 2), (sx * x, sy * (y - 0.03), z + 0.005), MEDIUM)
            mouth = facing((sx * x, sy * (y + 0.09), z), (0, sy, 0))
            body.add("InteriorDark", prism(rrect(0.125, 0.028, 0.012, 1), -0.01, 0.004), mouth, TINY)
            body.many("Gunmetal", bolt(0.032, 0.026, False), [matrix((sx * x + dx, sy * (y - 0.05), z - 0.05), (180, 0, 0)) for dx in (-0.09, 0.09)], TINY)


def build():
    body = Node("Body", at=(0, 0, 0))
    nose(body)
    deck(body)
    tail(body)
    sides(body)
    underbody(body)
    return body
