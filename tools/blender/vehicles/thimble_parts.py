# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Thimble's loose parts: fenders, the two deck lids and the bumpers. And the big key.

Every part is a finished pressing of its own: thickness, a rolled rim, tabs or brackets, a clean back side.
"""

import math

import numpy as np

import thimble_form as f
from tank_bits import bolt, coil, handle, hinge, rivet, screw, star, tabs, waving
from tank_geo import TAU, box, circle, cylinder, dome, facing, fillet, lathe, loft, matrix, prism, rod, rrect, sweep, torus
from tank_node import LARGE, MEDIUM, SMALL, TINY, Node
from tank_loops import ccw, refine
from tank_surf import Plateau, Print, Rib, Surf, panel, pinline, plane
from thimble_hull import HOOD, KEY_R, KEY_Z, LID_LIFT, SOCKET, TOPSIDE, opening

# ---------------------------------------------------------------------------------------------
# Fenders


TIP = 3.545  # |y| where the lower edge meets the front lip
WHEEL_STEP = 1.1


def skirt_low(y):
    """Height of the skirt's edge at `y`: an arch over every road wheel, swept up to both tips."""
    wave = 1.035 + 0.05 * math.cos(TAU * y / WHEEL_STEP)
    t = min(max((abs(y) - 2.2) / 0.85, 0.0), 1.0)
    return wave if t == 0 else 1.085 + 0.205 * t * t * (3 - 2 * t)


def skirt_line(reach, lift, count):
    """A line `lift` above the edge, from the front to the rear, in fender coordinates."""
    return f.fender_uv([(y, skirt_low(y) + lift) for y in np.linspace(reach, -reach, count)])


def fender_outline():
    lower = skirt_line(TIP, 0.0, 76)
    v0, v1 = lower[0][1], lower[-1][1]
    path = lower + [(0.02, v1), (0.02, v0)]
    return [tuple(p) for p in fillet(path, [0.05] + [0] * (len(lower) - 2) + [0.05, 0.06, 0.06], 3, closed=True)]


def skirt_band(reach, low, width):
    """A printed line that follows the edge and runs out in a point at both ends."""
    ys = np.linspace(reach, -reach, 80)
    share = np.minimum((reach - np.abs(ys)) / 0.9, 1.0)
    share = share * (2 - share)
    under = f.fender_uv([(y, skirt_low(y) + low + width * 0.5 * (1 - k)) for y, k in zip(ys, share)])
    upper = f.fender_uv([(y, skirt_low(y) + low + width * 0.5 * (1 + k)) for y, k in zip(ys[1:-1], share[1:-1])])
    return Print(under + upper[::-1], "TrimPaint", step=0.15)


def fender(name, side):
    node = Node(name)
    top0, top1 = f.fender_v(2.55), f.fender_v(-2.55)
    feats = []
    for y in (2.35, 2.15, 1.95, -1.95, -2.15, -2.35):
        feats.append(Rib([(0.36, f.fender_v(y)), (0.86, f.fender_v(y))], 0.045, 0.026))
    feats.append(Rib([(0.23, top0), (0.23, top1)], 0.04, 0.022, step=0.3))
    us = np.concatenate(([0.02, 0.09, 0.16, 0.24], np.linspace(0.34, 0.82, 6), np.linspace(0.90, 1.38, 10), [1.48, 1.6, 1.74]))
    bend = np.linspace(1.4, 2.6, 17)
    vs = np.concatenate((bend, np.linspace(2.9, f.FENDER_LINE.length - 2.9, 13), f.FENDER_LINE.length - bend[::-1]))
    node.sheet(panel(
        f.FENDER, fender_outline(), f.SHEET, 0.026, feats=feats, prints=[skirt_band(3.36, 0.075, 0.085)],
        grid=(us, vs), edge=0.11, inner="ZincAlloy",
    ))
    # The rolled hem along the outer edge gives the sheet its stiffness, and the eye a clean line.
    hem = skirt_line(TIP - 0.012, 0.012, 70)
    lip = [np.linspace(0.10, end[0], 9)[:-1] for end in (hem[0], hem[-1])]
    hem = [(u, hem[0][1]) for u in lip[0]] + hem + [(u, hem[-1][1]) for u in lip[1][::-1]]
    node.add("BodyPaint", rod(f.FENDER.at(np.array(hem)), 0.038, 6, round_ends=True))
    tabs(node, f.FENDER.path([(0.115, f.fender_v(2.6)), (0.115, f.fender_v(-2.6))], 0.87, spin=90), 0.12, 0.13)
    node.many("ZincAlloy", rivet(0.038, 0.024), f.FENDER.path([(0.60, f.fender_v(1.6)), (0.60, f.fender_v(-1.6))], 0.8), TINY)
    # Brackets below, that carry the fender on the hull.
    for y in (-2.2, 0.0, 2.2):
        node.add("ZincAlloy", box(0.60, 0.16, 0.04, 0.012, 1), matrix((1.74, y, 1.655)), SMALL)
        node.add("ZincAlloy", bolt(0.04, 0.03), matrix((1.62, y, 1.64), (180, 0, 0)), TINY)
    if side < 0:
        node.items = [(slot, piece.mirrored(), keep) for slot, piece, keep in node.items]
    return node


# ---------------------------------------------------------------------------------------------
# Deck lids


# Hatch and gear window lie this deep in the lids: barrels sweep close over the deck when they point down.
DISH = 0.034


def lid(name, spec, feats=(), prints=(), holes=()):
    """A lid that covers a deck opening and overlaps it by a finger's width."""
    node = Node(name)
    outline = opening(spec, grow=0.085, r=0.20)
    middle = [(x, y) for x, y in opening(spec, grow=-0.03, r=0.14)]
    rib = Rib(middle, 0.042, 0.026, closed=True)
    node.sheet(panel(
        f.HULL, outline, 0.05, 0.022, holes, [rib] + list(feats), [pinline(outline, 0.052, 0.018)] + list(prints),
        grid=0.15, inner="ZincAlloy", lift=LID_LIFT,
    ))
    # A frame below the lid that drops into the opening.
    inner = np.array(opening(spec, grow=-0.035, r=0.12))
    node.add("ZincAlloy", rod(f.HULL.line(np.concatenate((inner, inner[:1])), 0.12, 0.03)[:-1], 0.032, 6, closed=True), keep=SMALL)
    node.many("ZincAlloy", screw(0.045, 0.024), [f.HULL.matrix(sx * (spec[0] - 0.09), f.deck_v(y), LID_LIFT, spin=35 * sx + 60 * k)
                                                for k, y in enumerate((spec[1] - 0.10, spec[2] + 0.10)) for sx in (-1, 1)], TINY)
    return node


def topside():
    """The front lid with the driver's hatch and two sight slits that look like raised eyebrows."""
    centre = f.deck_v(1.92)
    slits = []
    holes = []
    for side in (-1, 1):
        shape = [(side * 0.47 + x, f.deck_v(2.47) + y + 0.10 * (x * side) ** 2) for x, y in rrect(0.25, 0.034, 0.03, 3)]
        holes.append(shape)
        slits.append(Rib([(side * 0.47 + x, f.deck_v(2.47) + y) for x, y in rrect(0.31, 0.085, 0.07, 3)], 0.032, 0.022, closed=True, step=0.12))
    seat = Plateau([(0.53 * math.cos(a), centre + 0.53 * math.sin(a)) for a in np.linspace(0, TAU, 36, endpoint=False)], -DISH, 0.05, step=0.12)
    node = lid("Part_Topside", TOPSIDE, feats=slits + [seat], holes=holes)
    hatch(node, f.HULL.matrix(0, centre, LID_LIFT - DISH - 0.002), 0.45)
    return node


def hatch(node, m, r):
    """A round lid with a crown, a hinge at the back, a handle and a printed star."""
    def crown(u, v):
        d = (u * u + v * v) / (r * r)
        return np.stack((u, v, 0.05 + 0.04 * (1 - d)), axis=1)

    disc = circle(r, 44)
    rays = star(5, 0.6 * r, 0.27 * r, -90)
    node.sheet(panel(Surf(crown), disc, 0.05, 0.022, feats=[Rib(circle(r * 0.8, 40), 0.03, 0.02, closed=True, step=0.12)],
                     prints=[Print(rays, "TrimPaint", step=0.1)], grid=0.13), m, MEDIUM)
    node.add("ZincAlloy", hinge(0.30, 0.036, 0.13), m @ matrix((0, r + 0.03, 0.03)), SMALL)
    node.add("Chrome", handle(0.26, 0.060, 0.022), m @ matrix((0, -r * 0.72, 0.065)), SMALL)


def hood():
    """The cover of the clockwork: louvres on both sides, and a round window to watch the gears."""
    centre = f.deck_v((HOOD[1] + HOOD[2]) / 2)
    window = [(0.27 * math.cos(a), centre + 0.27 * math.sin(a)) for a in np.linspace(0, TAU, 32, endpoint=False)]
    ring = Plateau([(0.40 * math.cos(a), centre + 0.40 * math.sin(a)) for a in np.linspace(0, TAU, 36, endpoint=False)], -DISH, 0.05, step=0.12)
    node = lid("Part_Hood", HOOD, feats=[ring], holes=[window])
    for side in (-1, 1):
        for k in range(5):
            louvre(node, f.HULL.matrix(side * 0.68, centre - 0.30 + k * 0.15, LID_LIFT), 0.36)
    m = f.HULL.matrix(0, centre, LID_LIFT - DISH - 0.002)
    node.add("Brass", torus(0.275, 0.034, 40, 10, squash=0.8), m, SMALL)
    # A guard of three wires, so that no finger gets into the gears.
    for x in (-0.13, 0.0, 0.13):
        half = math.sqrt(0.275**2 - x * x)
        node.add("Brass", rod([(x, -half, 0.0), (x, -half * 0.5, 0.012), (x, half * 0.5, 0.012), (x, half, 0.0)], 0.015, 6), m, TINY)
    return node


def louvre(node, m, width):
    """A slit with a raised hood over it, open towards the tail."""
    half = width / 2
    shell = []
    for x, s in ((-half, 0.0), (-half * 0.93, 0.7), (-half * 0.8, 1.0), (half * 0.8, 1.0), (half * 0.93, 0.7), (half, 0.0)):
        top = 0.055 * s
        shell.append([(x, -0.062, -0.012), (x, 0.045 * s, -0.012), (x, 0.045 * s, max(top - 0.018, -0.002)), (x, 0.05 * s, max(top, 0.0)),
                      (x, 0.02 * s, max(top * 1.05, 0.001)), (x, -0.03, max(top * 0.55, 0.0)), (x, -0.062, 0.0)])
    node.add("BodyPaint", loft(shell, angle=50), m, SMALL)
    node.add("InteriorDark", box(width * 0.82, 0.012, 0.034, 0.004, 1), m @ matrix((0, 0.0465, 0.016)), SMALL)


# ---------------------------------------------------------------------------------------------
# Bumpers


def bar_section(h, d):
    """A pressed bumper bar as (outward, up): flat back, bulging front, half height `h`."""
    return [(-d * 0.6, h), (-d * 0.6, -h), (-d * 0.1, -h), (d * 0.55, -h * 0.8), (d * 0.9, -h * 0.35), (d * 0.9, h * 0.35), (d * 0.55, h * 0.8), (-d * 0.1, h)]


def bumper(name, sign, z):
    """A fat rounded bar across the tank with its ends turned back, on two sprung brackets."""
    node = Node(name)
    front = 3.53
    path = refine(np.array(fillet([(-1.41, front - 0.30, z), (-1.16, front, z), (1.16, front, z), (1.41, front - 0.30, z)], [0, 0.34, 0.34, 0], 8)), 0.24)
    if sign < 0:
        path = path[::-1] * (1, -1, 1)
    ends = np.minimum(np.linspace(0, 1, len(path)), np.linspace(1, 0, len(path)))
    scale = [0.55 + 0.45 * math.sqrt(min(e / 0.05, 1.0)) for e in ends]
    bar = sweep(path, _rounded(bar_section(0.145, 0.105)), scale=scale, up=(0, 0, 1), angle=50)
    node.add("BodyPaint", bar)
    line = sweep(path[2:-2] + (0, sign * 0.090, 0), [(-0.02, -0.032), (0.012, -0.028), (0.012, 0.028), (-0.02, 0.032)], up=(0, 0, 1), angle=30)
    node.add("TrimPaint", line, keep=SMALL)
    for x in (-SOCKET[0], SOCKET[0]):
        y0, y1 = sign * SOCKET[1], sign * (front - 0.03)
        spring = fillet([(x, y0, SOCKET[2]), (x, y0 + (y1 - y0) * 0.35, SOCKET[2]), (x, y0 + (y1 - y0) * 0.65, z), (x, y1, z)], 0.1, 3)
        node.add("ZincAlloy", sweep(spring, [(-0.11, -0.02), (0.11, -0.02), (0.11, 0.02), (-0.11, 0.02)], up=(0, 0, 1), angle=30), keep=SMALL)
        node.add("Chrome", dome(0.075, 0.05, 18, 3), facing((x, sign * (front + 0.088), z), (0, sign, 0)), SMALL)
        node.add("ZincAlloy", torus(0.08, 0.016, 20, 6), facing((x, sign * (front + 0.09), z), (0, sign, 0)), TINY)
    # The plate that ram, sprayer or hitch are bolted to.
    pad = facing((0, sign * (front + 0.10), z), (0, sign, 0))
    node.add("ZincAlloy", prism(rrect(0.40, 0.155, 0.07, 4), -0.12, 0.04, r=0.016), pad, MEDIUM)
    node.many("Gunmetal", bolt(0.045, 0.034), [pad @ matrix((x, y, 0.04)) for x in (-0.31, 0.31) for y in (-0.085, 0.085)], TINY)
    node.add("InteriorDark", cylinder(0.065, 0.02, 18), pad @ matrix((0, 0, 0.035)), TINY)
    node.add("ZincAlloy", torus(0.082, 0.02, 22, 6), pad @ matrix((0, 0, 0.04)), TINY)
    return node


def _rounded(section):
    return ccw(fillet(section, 0.03, 2, closed=True))


# ---------------------------------------------------------------------------------------------
# The key


def key():
    """The wind-up key, node Spin_Z_Key. Two loops like a bow, thick as a coin, on a brass shaft."""
    tail_y = -3.07
    node = Node("Spin_Z_Key", at=(0, tail_y, KEY_Z))
    m = facing((0, tail_y, KEY_Z), (0, -1, 0))  # local Z out of the tail, X across
    node.add("Brass", lathe([(0.105, -0.35), (0.105, 0.10), (0.125, 0.115), (0.125, 0.16), (0.095, 0.185), (0.095, 0.30), (0, 0.32)], 24), m, MEDIUM)
    # The bow, drawn in local x and z: outline of two lobes that meet at the shaft.
    outline = []
    for a in np.linspace(0, TAU, 60, endpoint=False):
        c, s = math.cos(a), math.sin(a)
        r = max(0.115 + (KEY_R - 0.115) * abs(c) ** 1.05, 0.17 / max(abs(s), 0.7))
        outline.append((r * c, 0.86 * r * s * (1.0 if s > 0 else 0.92)))
    holes = []
    for side in (-1, 1):
        ring = []
        for a in np.linspace(0, TAU, 24, endpoint=False):
            c, s = math.cos(a), math.sin(a)
            ring.append((side * 0.43 + 0.125 * c, 0.105 * s * (1 + 0.25 * side * c)))
        holes.append(ring)
    lift = 0.325
    upright = m @ matrix((0, 0.0, lift), (90, 0, 0))
    bow = panel(plane((0, 0, 0.05), (1, 0, 0), (0, 1, 0)), outline, 0.10, 0.045, holes, slot="Brass", steps=3)
    node.sheet(bow, upright)
    for face in (0, 180):
        side_m = upright @ matrix((0, 0, 0), (0, face, 0))
        node.add("Brass", cylinder(0.12, 0.03, 24, 0.012), side_m @ matrix((0, 0, 0.057)), SMALL)
    return node


def antenna():
    """A whip antenna with a pennant on the rear left corner, node Antenna_0. The game lets it wobble."""
    foot = np.array((-1.30, -2.88, 2.02))
    node = Node("Antenna_0", at=tuple(foot))
    node.add("Gunmetal", lathe([(0.085, -0.05), (0.085, 0.02), (0.06, 0.045), (0.045, 0.045), (0.04, 0.12), (0.02, 0.14)], 16), tuple(foot), MEDIUM)
    node.add("BrushedSteel", coil(0.034, 0.013, 0.16, 5, sides=4, per_turn=8), tuple(foot + (0, 0, 0.12)), TINY)
    top = foot + (0, 0, 1.22)
    node.add("BrushedSteel", rod([tuple(foot + (0, 0, 0.10)), tuple(top)], 0.017, 6, scale=[1.0, 0.7]))
    node.add("Brass", dome(0.032, 0.03, 10, 2, 0.02), tuple(top), SMALL)

    def cloth(u, v):
        """A tin pennant, bent in a frozen wave."""
        return waving(foot, u, 0.05 * np.sin(u * 9.0) * np.minimum(u * 3, 1.0), top[2] - 0.22 + v)

    shape = [(0.0, -0.15), (0.58, -0.02), (0.58, 0.02), (0.0, 0.15)]
    stripe = Print([(0.10, -0.2), (0.17, -0.2), (0.17, 0.2), (0.10, 0.2)], "BodyPaint")
    node.sheet(panel(Surf(cloth, flip=True), shape, 0.03, 0.01, prints=[stripe], grid=0.09, slot="TrimPaint"), keep=LARGE)
    for z in (-0.13, 0.13):
        node.add("BrushedSteel", torus(0.022, 0.008, 10, 4), tuple(top + (0, 0, -0.22 + z)), TINY)
    return node
