# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Bulwark's hull (node Body): welded armour plates over a narrow tub, with a castle gate in the glacis."""

import math

import numpy as np

import bulwark_form as f
from bulwark_form import BEAK, BROW, CHEEK, CHIN, CROWN, DECK, HEEL, HIP, SOLE, THROAT, WAIST, Plate, left, seam
from tank_base import around, base_plate
from tank_bits import bolt, coil, eye_end, lamp, letters, marker, rope, shackle, waving
from tank_geo import (
    TAU, box, cylinder, dome, facing, fillet, hull, lathe, matrix, prism, rod, rrect, sweep, torus,
)
from tank_node import LARGE, MEDIUM, SMALL, TINY, Node
from tank_loops import ccw, move_loop
from tank_surf import Print, Rib, Surf, natural_spline, panel

GLACIS = Plate([BROW, CHEEK, THROAT, BEAK, left(BEAK), left(THROAT), left(CHEEK), left(BROW)])
ROOF = Plate([BROW, CROWN, left(CROWN), left(BROW)])
FLANK = Plate([BROW, CHEEK, HIP, CROWN], along=(0, 1, 0))
STERN = Plate([CROWN, HIP, WAIST, HEEL, left(HEEL), left(WAIST), left(HIP), left(CROWN)])

# Openings in the deck: half width, front and rear edge.
TOPSIDE = (1.32, 2.22, 1.10)
HOOD = (1.32, -1.94, -3.52)
RING = 1.26  # radius of the hole below the turret
LAMP = (1.30, 3.97, 1.71)  # middle of the headlight's rim


def glacis_y(y):
    """A point in the middle of the glacis, as its v coordinate."""
    slope = (DECK - BEAK[2]) / (BEAK[1] - BROW[1])
    return GLACIS.uv((0, y, DECK - (y - BROW[1]) * slope))[1]


def opening(spec, grow=0.0, r=0.10):
    """Outline of a deck opening in the coordinates of the roof plate."""
    half, front, rear = spec
    middle = (front + rear) / 2 - ROOF.middle[1]
    return [(x, y + middle) for x, y in rrect(half + grow, (front - rear) / 2 + grow, max(r + grow * 0.7, 0.03), 5)]


# ---------------------------------------------------------------------------------------------
# The gate in the glacis


def arch(half, foot, spring, grow=0.0):
    """A round arch in glacis coordinates: v grows down the slope, `foot` is its lower edge."""
    h = half + grow
    top = [(h * math.cos(a), spring - h * math.sin(a)) for a in np.linspace(math.pi, 0, 25)]
    return ccw([(-h, foot + grow)] + top + [(h, foot + grow)])


def gate(body):
    """The driver's window: an arch of stone blocks in cast steel with a portcullis behind it."""
    foot, spring, half = glacis_y(3.36), glacis_y(2.98), 0.34
    centre = np.array((0.0, spring))
    joints = []
    for a in np.linspace(math.pi, 0, 8):
        d = np.array((math.cos(a), -math.sin(a)))
        joints.append(Rib([centre + d * (half + 0.055), centre + d * (half + 0.135)], 0.014, -0.02, step=1, shares=(1.0,)))
    for v in np.linspace(spring + 0.13, foot - 0.02, 3):
        for side in (-1, 1):
            joints.append(Rib([(side * (half + 0.055), v), (side * (half + 0.135), v)], 0.014, -0.02, step=1, shares=(1.0,)))
    body.sheet(panel(GLACIS.surf, arch(half, foot, spring, 0.19), 0.20, 0.03, holes=[arch(half, foot, spring)], feats=joints, edge=0.2, slot="ZincAlloy", lift=0.10))
    back = move_loop(arch(half, foot, spring), -0.05)
    body.sheet(panel(GLACIS.surf, back, 0.04, 0.01, slot="InteriorDark", lift=-0.09), keep=MEDIUM)
    # Bars with spikes at their lower ends, crossed by three flat ones.
    for k in range(-2, 3):
        u = k * 0.13
        top = spring - math.sqrt(half * half - u * u) - 0.08
        a, b = (np.array(GLACIS.surf.at([(u, v)])[0]) + GLACIS.n * 0.015 for v in (top, foot - 0.06))
        tip = np.array(GLACIS.surf.at([(u, foot + 0.02)])[0]) + GLACIS.n * 0.015
        body.add("Gunmetal", rod([a, b, tip], 0.027, 6, scale=[1, 1, 0.12]), keep=SMALL)
    for v in (spring - 0.14, spring + 0.06, foot - 0.13):
        reach = half if v > spring else math.sqrt(half * half - (spring - v) ** 2)
        body.add("Gunmetal", box(2 * reach + 0.02, 0.045, 0.03, 0.008, 1), GLACIS.matrix(0, v, 0.035), SMALL)
        body.many("Gunmetal", dome(0.022, 0.014, 7, 2, 0.01), [GLACIS.matrix(k * 0.13, v, 0.05) for k in range(-2, 3) if abs(k * 0.13) < reach - 0.02], TINY)


# ---------------------------------------------------------------------------------------------
# Plates


def shell(body):
    foot, spring = glacis_y(3.36), glacis_y(2.98)
    body.sheet(GLACIS.sheet(holes=[arch(0.36, foot, spring)], inner="ZincAlloy"))
    nose = Plate([BEAK, CHIN, left(CHIN), left(BEAK)])
    body.sheet(nose.sheet(inner="ZincAlloy"))
    hole = [(x, y + f.MOUNT[1] - ROOF.middle[1]) for x, y in around(56, RING)]
    body.sheet(ROOF.sheet(holes=[hole, opening(TOPSIDE), opening(HOOD)], inner="ZincAlloy"))
    body.sheet(STERN.sheet(inner="ZincAlloy"))
    tail = Plate([HEEL, SOLE, left(SOLE), left(HEEL)])
    body.sheet(tail.sheet(inner="ZincAlloy"))

    start = len(body.items)
    body.sheet(FLANK.sheet(inner="ZincAlloy"))
    tub = Plate([CHIN, BEAK, THROAT, WAIST, HEEL, SOLE], along=(0, 1, 0))
    body.sheet(tub.sheet(feats=[Rib([(y, -0.35), (y, 0.30)], 0.05, 0.03, step=3) for y in (-2.05, -0.7, 0.65, 2.0)], inner="ZincAlloy"))
    body.add("ZincAlloy", box(f.WIDE - f.TUB + 0.08, CHEEK[1] - HIP[1] - 0.06, 0.05, 0.012, 1), ((f.WIDE + f.TUB) / 2 - 0.05, (CHEEK[1] + HIP[1]) / 2, f.FLOOR - 0.035), MEDIUM)
    seam(body, BROW, CHEEK, (GLACIS.n, FLANK.n), seed=2)
    seam(body, BROW, CROWN, (ROOF.n, FLANK.n), seed=3, pitch=0.11)
    seam(body, CROWN, HIP, (STERN.n, FLANK.n), seed=4)
    body.mirror(start)
    seam(body, left(BROW), BROW, (ROOF.n, GLACIS.n), seed=5)
    seam(body, left(CROWN), CROWN, (ROOF.n, STERN.n), seed=6)
    seam(body, left(BEAK), BEAK, (GLACIS.n, nose.n), seed=7)

    # What the bumpers are bolted to, seen when they are gone.
    for plate, z in ((nose, 0.98), (tail, 0.92)):
        v = plate.uv((0, plate.middle[1], z))[1]
        for x in (-1.02, 1.02):
            at = plate.matrix(x, v)
            body.add("ZincAlloy", prism(rrect(0.24, 0.19, 0.05, 2), -0.02, 0.045, r=0.014, seg=1), at, SMALL)
            body.many("Gunmetal", bolt(0.036, 0.03), [at @ matrix((dx, dy, 0.045)) for dx in (-0.175, 0.175) for dy in (-0.12, 0.12)], TINY)
        body.add("ZincAlloy", torus(0.10, 0.034, 20, 7), plate.matrix(0, v) @ matrix((0, 0, 0.045), (90, 0, 0)), SMALL)
        body.add("ZincAlloy", prism(rrect(0.20, 0.085, 0.05, 2), -0.02, 0.035, r=0.012, seg=1), plate.matrix(0, v), SMALL)

    # Armour blocks in two courses beside the gate, laid like stones.
    for side in (-1, 1):
        for row, (y, starts) in enumerate(((2.67, (0.70, 1.16)), (2.95, (0.80, 1.26)), (3.23, (0.765, 1.225, 1.685)))):
            v = glacis_y(y)
            for k, x in enumerate(starts):
                f.brick(body, GLACIS.matrix(side * x, v), 0.43, 0.285)
    # Spare links below the gate, between the lamps.
    for k in (-1, 0, 1):
        f.shoe(body, GLACIS.matrix(k * 0.64, glacis_y(3.78)), width=0.60, pitch=0.34)


def deck(body):
    """The bearing of the turret and what stands on the deck around it."""
    ring = [(0, DECK - 0.10), (1.34, DECK - 0.10), (1.34, DECK + 0.04), (1.31, DECK + 0.065), (1.12, DECK + 0.065), (1.10, DECK + 0.04), (1.10, DECK - 0.03), (0, DECK - 0.03)]
    body.add("ZincAlloy", lathe(ring, 56), (0, f.MOUNT[1], 0))
    body.many("Gunmetal", bolt(0.036, 0.026, False), [matrix((x, y + f.MOUNT[1], DECK + 0.062)) for x, y in around(24, 1.27)], TINY)
    for x, y in ((1.43, 2.30), (1.43, 1.0), (1.43, -3.62)):
        for side in (-1, 1):
            f.lifting_eye(body, matrix((side * x, y, DECK), (0, 0, 90)), 0.07)
    # The bracket of the antenna.
    arm = hull([(x, y, z) for y in (-3.62, -3.42) for x, z in ((1.76, 2.00), (1.76, 1.86), (2.02, 2.00), (2.02, 1.965))], 0.014, 1)
    body.add("ZincAlloy", arm, keep=SMALL)
    # Splash guards that lead rain and glue away from the ring.
    for side in (-1, 1):
        rail = fillet([(side * 1.42, 0.92, DECK + 0.03), (side * 0.9, 0.99, DECK + 0.03), (0, 1.0, DECK + 0.03)], 0.2, 3)
        body.add("BodyPaint", rod(rail, 0.03, 6), keep=TINY)


def headlights(body):
    """A lamp on each lower corner of the glacis, behind bent bars."""
    for side in (-1, 1):
        x, y, z = LAMP[0] * side, LAMP[1], LAMP[2]
        lamp(body, facing((x, y, z), (0, 1, 0)), 0.21, 0.30, sides=28)
        body.add("Gunmetal", rod([(x, y - 0.13, z - 0.40), (x, y - 0.16, z - 0.12)], 0.055, 10), keep=SMALL)
        for dx in (-0.14, 0.14):
            hoop = [(x + dx, y - 0.44, z - 0.10), (x + dx, y - 0.36, z + 0.28), (x + dx, y + 0.09, z + 0.26), (x + dx, y + 0.09, z - 0.36)]
            body.add("Gunmetal", rod(fillet(hoop, 0.12, 4), 0.024, 7), keep=SMALL)
        body.add("Gunmetal", rod([(x - 0.14, y + 0.03, z + 0.265), (x + 0.14, y + 0.03, z + 0.265)], 0.02, 6), keep=TINY)


def stern(body):
    """The rear plate: name, lights, tow hooks and a real matchstick as ditching beam."""
    def on(x, z):
        u, v = STERN.uv((x, CROWN[1] - (DECK - z) * 0.25, z))
        return STERN.matrix(u, v)

    body.add("Brass", letters("BULWARK", 0.33, 0.045, 0.008, 1.05, 3), on(0, 2.02), SMALL)
    for side in (-1, 1):
        marker(body, on(side * 1.42, 1.17), 0.095, 0.06)
        body.add("ZincAlloy", box(0.22, 0.30, 0.09, 0.02, 1), on(side * 0.98, 1.20) @ matrix((0, 0, 0.03)), SMALL)
        body.add("BrushedSteel", shackle(on(side * 0.98, 1.10) @ matrix((0, 0.03, 0.115)), 0.17, 0.036), keep=SMALL)

    # The match in its four brackets.
    y, z = CROWN[1] - (DECK - 1.62) * 0.25 - 0.145, 1.62
    stick = box(3.02, 0.20, 0.20, 0.018, 1).along((1, 0, 0))
    body.add("PineRaw", stick, matrix((-0.12, y, z), (14, 0, 0)))
    head = lathe([(0.10, -0.07), (0.15, -0.03), (0.17, 0.08), (0.165, 0.18), (0.14, 0.28), (0.085, 0.36), (0, 0.39)], 20, angle=70)
    body.add("ColorPlastic#a8231c", head, matrix((1.36, y, z), (0, 90, 0)))
    band = fillet([(0.0, 0.10, -0.17), (0.0, -0.125, -0.17), (0.0, -0.125, 0.125), (0.0, 0.10, 0.125)], 0.03, 2)
    strap = sweep(band, [(-0.012, -0.05), (0.012, -0.05), (0.012, 0.05), (-0.012, 0.05)], up=(1, 0, 0), angle=30)
    body.many("ZincAlloy", strap, [matrix((x, y, z)) for x in (-1.25, -0.42, 0.42, 1.05)], SMALL)


def cable(body):
    """The tow cable along the left side: from a hook at the front to one at the back, a little slack."""
    def on(y, z, lift=0.055):
        x = -(f.TOP + (DECK - z) * (f.WIDE - f.TOP) / (DECK - f.FLOOR))
        return np.array((x, y, z)) + FLANK.n * (-1, 1, 1) * lift

    # Clamped at three places, it hangs through a little in between.
    ends = [2.45, 1.6, -0.2, -2.0, -3.05]
    points = []
    for a, b in zip(ends, ends[1:]):
        for t in (0.0, 0.25, 0.5, 0.75):
            points.append(on(a + (b - a) * t, 2.03 - 0.035 * abs(b - a) * 4 * t * (1 - t)))
    line = natural_spline(points + [on(ends[-1], 2.03)], 5)
    body.add("BrushedSteel", rope(line, 0.05, 3, 0.48), keep=SMALL)
    for end, step in ((0, 1), (-1, -2)):
        ahead = line[end] - line[end + step]
        ahead = ahead / np.linalg.norm(ahead)
        n = FLANK.n * (-1, 1, 1)
        m = np.eye(4)
        m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = np.cross(ahead, n), ahead, n, line[end]
        from mathutils import Matrix

        body.add("BrushedSteel", eye_end(Matrix(m), 0.085, 0.03), keep=SMALL)
        hook = Matrix(m) @ matrix((0, 0.185, -0.06))
        body.add("Gunmetal", cylinder(0.05, 0.16, 12, 0.012, 1), hook @ matrix((0, 0, 0.05)), SMALL)
    for y in (1.6, -0.2, -2.0):
        m = np.eye(4)
        n = FLANK.n * (-1, 1, 1)
        m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = (0, 1, 0), np.cross(n, (0, 1, 0)), n, on(y, 2.03, 0.0)
        f.clamp(body, [Matrix(m) @ matrix((0, 0, 0), (0, 0, 90))], 0.052)


def antenna():
    """An antenna with a swallow-tailed banner at the rear right, node Antenna_0. The game lets it wobble. It
    stands outside of the missile rack, whose lids swing open above it, and far from the tow cable."""
    foot = np.array((1.92, -3.52, 2.02))
    node = Node("Antenna_0", at=tuple(foot))
    node.add("Gunmetal", lathe([(0.10, -0.05), (0.10, 0.03), (0.07, 0.06), (0.05, 0.06), (0.045, 0.15), (0.022, 0.17)], 16), tuple(foot), MEDIUM)
    node.add("BrushedSteel", coil(0.038, 0.014, 0.18, 5, sides=4, per_turn=8), tuple(foot + (0, 0, 0.14)), TINY)
    top = foot + (0, 0, 1.44)
    node.add("BrushedSteel", rod([tuple(foot + (0, 0, 0.10)), tuple(top)], 0.02, 6, scale=[1.0, 0.7]))
    node.add("Brass", dome(0.036, 0.035, 10, 2, 0.02), tuple(top), SMALL)

    def cloth(u, v):
        return waving(foot, u, 0.06 * np.sin(u * 7.0) * np.minimum(u * 3, 1.0), top[2] - 0.27 + v)

    shape = [(0.0, -0.20), (0.72, -0.20), (0.56, 0.0), (0.72, 0.20), (0.0, 0.20)]
    sign = Print([(x + 0.25, y) for x, y in ccw(f.tower(1.05))], "BodyPaint")
    node.sheet(panel(Surf(cloth), shape, 0.03, 0.01, prints=[sign], grid=0.1, slot="TrimPaint"))
    for z in (-0.17, 0.17):
        node.add("BrushedSteel", torus(0.026, 0.009, 10, 4), tuple(top + (0, 0, -0.27 + z)), TINY)
    return node


def build():
    body = Node("Body", at=(0, 0, 0))
    shell(body)
    gate(body)
    deck(body)
    headlights(body)
    stern(body)
    cable(body)
    f.GEAR.fittings(body)
    base_plate(body, f.TUB - 0.06, CHIN[1] - 0.05, SOLE[1] + 0.05, f.BELLY - 0.02, "BULWARK", "No. 6  SIEGE TANK", "HOLDS THE DOORSTEP")
    return body


__all__ = ["HOOD", "LARGE", "ROOF", "TAU", "TOPSIDE", "antenna", "build", "opening", "prism"]
