# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Bulwark's loose parts: fenders with spaced skirts, the two deck lids, the bumpers and the exhaust boxes."""

import math

import numpy as np
from mathutils import Vector

import bulwark_form as f
from bulwark_hull import HOOD, ROOF, TOPSIDE, opening
from tank_bits import INK, bolt, hinge
from tank_geo import (
    box, circle, cylinder, dome, facing, fillet, hull, lathe, matrix, pipe, prism, rod, rrect, sweep, torus,
)
from tank_node import FAR, LARGE, MEDIUM, SMALL, TINY, Node
from tank_loops import ccw, move_loop
from tank_surf import Curve, Plateau, Print, Rib, Surf, panel, pinline, plane

# ---------------------------------------------------------------------------------------------
# Fenders

EDGE = 2.62  # outer edge of the fender
SKIRT_X = 2.665  # outer face of the skirts
POST = (2.46, 4.02, 1.75)  # foot of the marker post on the front corner
LINE = Curve(fillet([(4.37, 0.7), (4.37, 1.765), (-4.37, 1.765), (-4.37, 0.7)], [0, 0.36, 0.36, 0], steps=24), soft=0.03)
FENDER = Surf(lambda u, v: np.column_stack((u, LINE.at(v))), flip=True)


def fender_sheet():
    """The mudguards reach in to the tub, between them the fender ends at the foot of the armour."""
    def v(y, z=None):
        return LINE.find(1, z, near=0.05 if y > 0 else 0.95) if z else LINE.find(0, y, near=0.5 - y / 10)

    front, rear = v(4, 1.36), v(-4, 1.36)
    corners = [(1.67, front), (EDGE, front), (EDGE, rear), (1.67, rear), (1.67, v(-3.88)), (2.045, v(-3.88)), (2.045, v(3.41)), (1.67, v(3.41))]
    return fillet(corners, [0.05, 0.12, 0.12, 0.05, 0.03, 0.03, 0.03, 0.03], 4, closed=True), v


def fender(name, side):
    node = Node(name)
    outline, v = fender_sheet()
    ribs = [Rib([(1.84, v(y)), (2.46, v(y))], 0.05, 0.034) for y in (3.58, 3.73, 3.88, -4.03, -3.88, -3.73)]
    bend = np.linspace(v(4, 1.36), v(3.95), 9)
    vs = np.concatenate((bend, np.linspace(v(3.5), v(-3.5), 14), LINE.length - bend[::-1]))
    node.sheet(panel(FENDER, outline, 0.065, 0.026, feats=ribs, grid=([1.68, 2.0, 2.3, 2.6], vs), edge=0.2, inner="ZincAlloy"))
    hem = [(EDGE - 0.005, x) for x in np.concatenate((bend, np.linspace(v(3.5), v(-3.5), 5), LINE.length - bend[::-1]))]
    node.add("BodyPaint", rod(FENDER.at(np.array(hem)) - (0, 0, 0.0), 0.036, 7, round_ends=True))
    flange(node)
    skirts(node)
    for y in (2.9, 0.9, -1.1, -3.1):
        node.add("ZincAlloy", hull([(2.04, y - 0.05, 1.70), (2.04, y + 0.05, 1.70), (2.04, y - 0.05, 1.60), (2.04, y + 0.05, 1.60), (2.5, y - 0.05, 1.70), (2.5, y + 0.05, 1.70)], 0.012, 1), keep=SMALL)
    (tools if side > 0 else stowage)(node)
    if side < 0:
        node.items = [(slot, piece.mirrored(), keep) for slot, piece, keep in node.items]
    return node


def flange(node):
    """The angle bar that bolts the fender to the foot of the armour, around the front corner too."""
    bar = [(-0.13, 0.0), (-0.13, 0.03), (-0.02, 0.03), (0.055, 0.135), (0.085, 0.115), (0.02, 0.0)]
    side = sweep([(2.03, -3.83, 1.762), (2.03, 3.40, 1.762)], bar, angle=30)
    node.add("BodyPaint", side, keep=LARGE)  # without it there is a black gap along the whole hull
    node.add("BodyPaint", box(0.42, 0.10, 0.03, 0.008, 1), (1.86, 3.42, 1.777), SMALL)
    places = [matrix((2.10, y, 1.79)) for y in np.linspace(-3.65, 3.25, 11)]
    node.many("Gunmetal", bolt(0.034, 0.026, False), places, TINY)
    # A post shows the driver where his tank ends. Stout and short: a thin rod is narrower than a pixel from the chase
    # camera and leaves a trail in motion.
    x, y, z = POST
    node.add("BrushedSteel", rod([(x, y, z), (x, y, z + 0.40)], 0.038, 8, scale=[1.0, 0.8]), keep=SMALL)
    node.add("ZincAlloy", lathe([(0.075, -0.02), (0.075, 0.03), (0.05, 0.055), (0, 0.055)], 12), (x, y, z + 0.015), TINY)
    node.add("TrimPaint", lathe([(0, -0.07), (0.05, -0.05), (0.07, 0.0), (0.05, 0.05), (0, 0.07)], 12, angle=70), (x, y, z + 0.44), SMALL)
    flap = plane((2.12, -4.315, 1.10), (1, 0, 0), (0, 0, 1))
    shape = [(-0.42, 0.30), (-0.42, -0.24), (-0.36, -0.30), (0.36, -0.30), (0.42, -0.24), (0.42, 0.30)]
    node.sheet(panel(flap, shape, 0.05, 0.015, feats=[Rib([(-0.36, z), (0.36, z)], 0.03, 0.016, step=3) for z in (-0.2, -0.1, 0.0)], slot="TireRubber"), keep=MEDIUM)
    node.add("ZincAlloy", box(0.84, 0.03, 0.09, 0.01, 1), (2.12, -4.325, 1.32), SMALL)


def skirts(node):
    """Five plates that hang free of the tracks. Their lower edge is a battlement upside down."""
    face = plane((SKIRT_X, 0, 0), (0, 1, 0), (0, 0, 1))
    length, pitch = 1.41, 1.435
    for k in range(5):
        y = (2 - k) * pitch
        a, b, low, high = y - length / 2, y + length / 2, 0.98, 1.665
        cut_a, cut_b = (0.42 if k == 4 else 0.10), (0.42 if k == 0 else 0.10)
        shape = [(a, high), (a, low + cut_a), (a + cut_a, low), (y - 0.24, low), (y - 0.20, low + 0.13), (y + 0.20, low + 0.13), (y + 0.24, low), (b - cut_b, low), (b, low + cut_b), (b, high)]
        shape = fillet(shape, 0.03, 2, closed=True)
        node.sheet(panel(face, shape, 0.075, 0.03, edge=0.35, grid=0.33, inner="ZincAlloy"))
        for d in (-0.42, 0.42):
            node.add("ZincAlloy", box(0.05, 0.15, 0.28, 0.014, 1), (SKIRT_X - 0.075 - 0.02, y + d, 1.575), SMALL)
            node.add("ZincAlloy", box(0.12, 0.13, 0.04, 0.012, 1), (2.53, y + d, 1.685), TINY)
            node.many("Gunmetal", bolt(0.042, 0.03), [facing((SKIRT_X, y + d, z), (1, 0, 0), spin=20) for z in (1.58, 1.46)], TINY)


def chest(node, y0, y1, height=0.36):
    """A stowage box with a lid, two latches and a lip that keeps the rain out."""
    x0, x1, z = 2.10, 2.56, 1.765
    middle, length = (y0 + y1) / 2, y1 - y0
    node.add("BodyPaint", box(x1 - x0, length, height, 0.03, 2), ((x0 + x1) / 2, middle, z + height / 2 - 0.02))
    node.add("BodyPaint", box(x1 - x0 + 0.05, length + 0.05, 0.06, 0.022, 2), ((x0 + x1) / 2, middle, z + height))
    for y in (y0 + length * 0.22, y1 - length * 0.22):
        node.add("ZincAlloy", box(0.022, 0.07, 0.15, 0.007, 1), (x1 + 0.012, y, z + height - 0.05), TINY)
        node.add("ZincAlloy", torus(0.026, 0.009, 10, 5), facing((x1 + 0.03, y, z + height - 0.12), (1, 0, 0.3)), TINY)
        node.add("ZincAlloy", box(0.05, 0.10, 0.022, 0.006, 1), (x0 + 0.01, y, z + height + 0.033), TINY)
    node.add("BodyPaint", box(0.018, length * 0.36, height * 0.42, 0.008, 1), (x1 + 0.004, middle, z + height * 0.42), TINY)


def can(node, x, y, z):
    """A jerry can with its cross pressed into both faces."""
    m = matrix((x, y, z))
    shape = fillet([(-0.17, 0.0), (0.17, 0.0), (0.17, 0.40), (0.08, 0.46), (-0.17, 0.46)], 0.035, 2, closed=True)
    cross = [Rib([(-0.10, 0.09), (0.10, 0.36)], 0.018, 0.012, step=1), Rib([(0.10, 0.09), (-0.10, 0.36)], 0.018, 0.012, step=1)]
    for sign in (-1, 1):
        face = plane((x, y + sign * 0.07, z), (-sign, 0, 0), (0, 0, 1))
        node.sheet(panel(face, [(p * -sign, q) for p, q in shape], 0.075, 0.022, feats=cross, slot="TrimPaint"), keep=SMALL)
    node.add("Gunmetal", rod([(-0.11, 0, 0.45), (-0.10, 0, 0.51), (0.02, 0, 0.51), (0.04, 0, 0.45)], 0.017, 6), m, TINY)
    node.add("Gunmetal", cylinder(0.035, 0.07, 10, 0.008, 1), m @ matrix((0.125, 0, 0.455), (0, 40, 0)), TINY)


def stowage(node):
    """Left fender: two chests and three cans (mirrored afterwards)."""
    chest(node, 1.35, 2.95)
    chest(node, -3.05, -1.75, 0.32)
    for k in range(3):
        can(node, 2.33, 0.05 - 0.19 * k, 1.765)
    for z, wall in ((1.81, 1.95), (2.03, 1.76)):
        node.add("ZincAlloy", rod(fillet([(wall, 0.19, z), (2.56, 0.19, z), (2.56, -0.47, z), (wall, -0.47, z)], 0.05, 2), 0.018, 6), keep=TINY)


def tools(node):
    """Right fender: shovel, pickaxe and crowbar in their clamps, and a chest."""
    z = 1.765
    chest(node, -3.05, -1.55)
    # Shovel.
    wood = "PineRaw"
    node.add(wood, rod([(2.20, 2.75, z + 0.075), (2.20, 1.25, z + 0.075)], 0.036, 9, round_ends=True).along((0, 1, 0)), keep=SMALL)

    def blade(u, v):
        return np.stack((2.20 + u, 1.25 - v, z + 0.055 + 0.10 * (u / 0.15) ** 2 * 0.35 + 0.03 * v), axis=1)

    shape = fillet([(-0.05, -0.06), (0.05, -0.06), (0.15, 0.08), (0.15, 0.36), (0.0, 0.50), (-0.15, 0.36), (-0.15, 0.08)], [0, 0, 0.05, 0.12, 0.05, 0.12, 0.05], 3, closed=True)
    node.sheet(panel(Surf(blade, flip=True), shape, 0.03, 0.012, feats=[Rib([(0, -0.02), (0, 0.26)], 0.03, 0.02)], grid=0.08, slot="BrushedSteel"), keep=SMALL)
    node.add(wood, rod([(2.12, 2.75, z + 0.075), (2.28, 2.75, z + 0.075)], 0.03, 8, round_ends=True).along((1, 0, 0)), keep=TINY)
    # Pickaxe.
    node.add(wood, rod([(2.40, 2.62, z + 0.08), (2.40, 1.05, z + 0.08)], 0.04, 9, round_ends=True).along((0, 1, 0)), keep=SMALL)
    head = [(2.40 + x, 2.42 + 0.22 * (x / 0.42) ** 2 * -1, z + 0.10) for x in np.linspace(-0.27, 0.20, 9)]
    node.add("Gunmetal", rod(head, 0.045, 7, scale=[0.35, 0.7, 0.9, 1.0, 1.2, 1.2, 1.0, 0.8, 0.4]), keep=SMALL)
    node.many("ZincAlloy", _strap(), [matrix((x, y, z)) for x, y in ((2.20, 2.35), (2.20, 1.55), (2.40, 1.95), (2.40, 1.25))], TINY)
    # Crowbar along the edge.
    bar = natural = [(2.53, 0.85, z + 0.05), (2.53, -0.95, z + 0.05), (2.53, -1.10, z + 0.09), (2.50, -1.18, z + 0.16)]
    node.add("Gunmetal", rod(fillet(natural, 0.06, 2), 0.028, 6), keep=SMALL)
    node.many("ZincAlloy", _strap(0.04), [matrix((2.53, y, z)) for y in (0.5, -0.55)], TINY)
    del bar
    # A sledge hammer lies beside it.
    node.add(wood, rod([(2.24, 0.75, z + 0.07), (2.24, -0.85, z + 0.07)], 0.036, 9, round_ends=True).along((0, 1, 0)), keep=SMALL)
    node.add("BrushedSteel", prism(rrect(0.085, 0.085, 0.025, 2), -0.17, 0.17, r=0.02, seg=1), matrix((2.24, -0.72, z + 0.09), (0, 90, 0)), SMALL)
    node.many("ZincAlloy", _strap(), [matrix((2.24, y, z)) for y in (0.42, -0.35)], TINY)


def _strap(radius=0.05):
    band = fillet([(-0.10, 0, 0.005), (-radius - 0.012, 0, 0.005), (-radius - 0.012, 0, radius * 2 + 0.03), (radius + 0.012, 0, radius * 2 + 0.03), (radius + 0.012, 0, 0.005), (0.10, 0, 0.005)], 0.03, 2)
    return sweep(band, [(-0.035, -0.010), (0.035, -0.010), (0.035, 0.010), (-0.035, 0.010)], angle=30)


# ---------------------------------------------------------------------------------------------
# Deck lids

LIFT = 0.075


def lid(name, spec, feats=(), prints=(), holes=()):
    """A cover that overlaps its opening, bolted down all around."""
    node = Node(name)
    outline = opening(spec, 0.075)
    node.sheet(panel(ROOF.surf, outline, 0.07, 0.03, holes, list(feats), [pinline(outline, 0.055, 0.02)] + list(prints), grid=0.4, edge=0.5, inner="ZincAlloy", lift=LIFT))
    inner = opening(spec, -0.03)
    frame = [ROOF.surf.at([p])[0] - (0, 0, 0.02) for p in inner]
    node.add("ZincAlloy", rod(frame, 0.035, 6, closed=True), keep=SMALL)
    half, front, rear = spec
    ys = np.linspace(front - 0.12, rear + 0.12, 4)
    places = [matrix((side * (half - 0.03), y, DECK_TOP), (0, 0, 25 * k)) for side in (-1, 1) for k, y in enumerate(ys)]
    node.many("Gunmetal", bolt(0.042, 0.032), places, TINY)
    return node


DECK_TOP = f.DECK + LIFT


def on_roof(points):
    """(x, y) points on the deck in the coordinates of the roof plate."""
    return [(x, y - ROOF.middle[1]) for x, y in points]


def topside():
    """The driver's roof: hatch, three periscopes that look forward, a ventilator. Everything in the middle is
    low, because barrels sweep close over it when they point down."""
    hatch_at = (0.0, 1.56)
    seat = [(x + hatch_at[0], y + hatch_at[1]) for x, y in rrect(0.54, 0.36, 0.2, 5)]
    node = lid("Part_Topside", TOPSIDE, feats=[Plateau(on_roof(seat), -0.05, 0.05)])
    top = DECK_TOP + 0.022
    lid_plane = plane((*hatch_at, top), (1, 0, 0), (0, 1, 0))
    door = rrect(0.47, 0.30, 0.16, 5)
    ridge = Rib(rrect(0.36, 0.19, 0.10, 4), 0.04, 0.024, closed=True, step=1)
    cross = Print(ccw(f.tower(1.35)), "TrimPaint")
    node.sheet(panel(lid_plane, door, 0.09, 0.035, feats=[ridge], prints=[cross], grid=0.3, inner="ZincAlloy"), keep=MEDIUM)
    for x in (-0.26, 0.26):
        node.add("ZincAlloy", hinge(0.16, 0.036, 0.13), matrix((x, hatch_at[1] - 0.31, top - 0.012)), SMALL)
    f.grab(node, matrix((0, hatch_at[1] + 0.235, top)), 0.22, 0.055, "Chrome")
    for x, turn in ((-0.42, 18), (0.0, 0), (0.42, -18)):
        periscope(node, matrix((x, 2.03 - abs(x) * 0.18, DECK_TOP), (0, 0, turn)))
    vent = matrix((0.92, 1.42, DECK_TOP))
    node.add("BodyPaint", lathe([(0.20, -0.02), (0.20, 0.03), (0.13, 0.045), (0.13, 0.085)], 24), vent, SMALL)
    node.add("BodyPaint", lathe([(0.12, 0.075), (0.225, 0.075), (0.235, 0.095), (0.215, 0.13), (0.12, 0.17), (0, 0.18)], 28, angle=50), vent, SMALL)
    f.grab(node, matrix((-0.98, 1.45, DECK_TOP), (0, 0, 90)), 0.42, 0.10)
    return node


def periscope(node, m):
    """An armoured hood with a slanted window that looks along +Y."""
    block = [(x, y, z) for x in (-0.13, 0.13) for y, z in ((-0.11, -0.02), (0.10, -0.02), (0.086, 0.07), (0.0, 0.09), (-0.09, 0.05))]
    node.add("BodyPaint", hull(block, 0.02, 1), m, SMALL)
    node.add("WindowTint", box(0.19, 0.02, 0.05, 0.005, 1), m @ matrix((0, 0.094, 0.036), (9, 0, 0)), SMALL)
    node.add("Gunmetal", box(0.25, 0.05, 0.018, 0.006, 1), m @ matrix((0, 0.118, 0.073), (-12, 0, 0)), TINY)


def hood():
    """The engine deck: two armoured grilles, and between them the caps for fuel and oil."""
    middle, reach = (HOOD[1] + HOOD[2]) / 2, (HOOD[1] - HOOD[2]) / 2
    holes, frames = [], []
    for side in (-1, 1):
        holes.append(on_roof([(x + side * 0.74, y + middle) for x, y in rrect(0.43, reach - 0.13, 0.08, 5)]))
        frames.append(Rib(on_roof([(x + side * 0.74, y + middle) for x, y in rrect(0.505, reach - 0.055, 0.13, 5)]), 0.035, 0.022, closed=True, step=1))
    node = lid("Part_Hood", HOOD, feats=frames, holes=holes)
    length = 2 * (reach - 0.13)
    # Dark steel, not paint, or racing stripes would turn the grilles into plain plates. The slats lie in the line
    # of sight of the chase camera, which looks between them at the fans.
    count = 10
    for side in (-1, 1):
        slats = [matrix((side * 0.74, middle - length / 2 + (k + 0.5) * length / count, DECK_TOP - 0.03), (-24, 0, 0)) for k in range(count)]
        node.many("Gunmetal", box(0.90, 0.115, 0.020, 0.008, 1), slats, MEDIUM)
        node.add("Gunmetal", box(0.03, length, 0.03, 0.008, 1), (side * 0.74, middle, DECK_TOP - 0.085), TINY)
        node.add("BlackPlastic", box(0.90, length + 0.04, 0.03), (side * 0.74, middle, DECK_TOP - 0.05), FAR)
    for y, r in ((0.45, 0.105), (0.12, 0.075)):
        cap = matrix((0, middle + y, DECK_TOP))
        node.add("ZincAlloy", lathe([(r * 1.35, -0.01), (r * 1.35, 0.018), (r * 1.1, 0.03), (0, 0.03)], 22), cap, SMALL)
        node.add("Brass", lathe([(r, 0.01), (r, 0.035), (r * 0.9, 0.045), (0, 0.045)], 16), cap, SMALL)
        node.add("Brass", box(r * 1.7, 0.028, 0.02, 0.007, 1), cap @ matrix((0, 0, 0.05), (0, 0, 30)), TINY)
    # A sunk handle: the missile rack stands right above.
    node.add("ZincAlloy", prism(rrect(0.10, 0.21, 0.05, 3), -0.01, 0.016, r=0.006, seg=1), matrix((0, middle - 0.40, DECK_TOP)), TINY)
    node.add("InteriorDark", prism(rrect(0.07, 0.18, 0.04, 3), 0.0, 0.020), matrix((0, middle - 0.40, DECK_TOP)), TINY)
    node.add("Chrome", rod([(0, middle - 0.57, DECK_TOP + 0.028), (0, middle - 0.23, DECK_TOP + 0.028)], 0.018, 7), keep=TINY)
    return node


# ---------------------------------------------------------------------------------------------
# Bumpers


FRONT_MOUNT, REAR_MOUNT = f.SPEC["front_mount"], f.SPEC["rear_mount"]


# The bumper bolts sit in the gaps between the chevrons.
BETWEEN = (0.865, 1.165)


def chevrons(reach, low, high, pitch=0.30, slant=0.16):
    """Slanted stripes that point at the middle, dark, so that they stay readable on white racing stripes."""
    out = []
    for side in (-1, 1):
        x = 0.56
        while x + slant + pitch / 2 < reach:
            bar = [(side * (x + slant), low), (side * (x + slant + pitch / 2), low), (side * (x + pitch / 2), high), (side * x, high)]
            out.append(Print(ccw(bar), INK, step=1))
            x += pitch
    return out


def pad(node, y, low, high, sign, half=0.50):
    """The plate that plough, dispensers or hitch are bolted to. Its front is the mount plane."""
    z, tall = (low + high) / 2, (high - low) / 2
    m = facing((0, y, z), (0, sign, 0))
    node.add("ZincAlloy", prism(rrect(half, tall, 0.07, 3), -0.10, 0.0, r=0.016), m, MEDIUM)
    node.many("Gunmetal", bolt(0.05, 0.036), [m @ matrix((x, v, 0.0)) for x in (-half + 0.09, half - 0.09) for v in (-tall + 0.09, tall - 0.09)], TINY)
    node.add("ZincAlloy", rod([m @ Vector((x, v, 0.0)) for x, v in rrect(half - 0.19, tall - 0.045, 0.05, 2)], 0.014, 6, closed=True), keep=TINY)
    if sign > 0:
        f.emblem(node, m @ matrix((0, 0, -0.03)), 0.92)
    else:
        node.add("InteriorDark", cylinder(0.085, 0.02, 18), m @ matrix((0, 0, -0.006)), TINY)
        node.add("ZincAlloy", torus(0.105, 0.026, 24, 6), m, TINY)


def front_bumper():
    """A piece of castle wall in front of the nose, five merlons high and proud."""
    node = Node("Part_FrontBumper")
    y, low, wall, top = 4.32, 0.76, 1.13, 1.30
    tooth = 0.38
    gap = (3.20 - 5 * tooth) / 4
    outline = [(1.60, low)]
    for k in range(5):
        a = 1.60 - k * (tooth + gap)
        outline += [(a, wall), (a - 0.02, top), (a - tooth + 0.02, top), (a - tooth, wall)]
    # The outer teeth stand flush with the ends of the wall.
    outline = [p for k, p in enumerate(outline) if k not in (1, len(outline) - 1)] + [(-1.60, low)]
    radii = [0.12] + [0.045, 0.045] + [0.03, 0.03, 0.045, 0.045] * 4 + [0.12]
    shape = fillet(outline, radii, 2, closed=True)
    face = plane((0, y, 0), (-1, 0, 0), (0, 0, 1))
    node.sheet(panel(face, shape, 0.17, 0.028, prints=chevrons(1.5, 0.85, 1.05), grid=0.4, edge=0.4, inner="ZincAlloy", steps=3))
    for x in (-1.02, 1.02):
        node.add("ZincAlloy", box(0.16, 0.62, 0.20, 0.03, 2), matrix((x, y - 0.45, 0.98), (0, 0, 0)), SMALL)
        node.add("ZincAlloy", box(0.34, 0.05, 0.30, 0.016, 1), (x, y - 0.185, 0.98), SMALL)
        node.many("ZincAlloy", bolt(0.045, 0.034), [facing((math.copysign(b, x), y, 0.95), (0, 1, 0)) for b in BETWEEN], TINY)
    pad(node, FRONT_MOUNT[1], 0.84, 1.36, 1)
    return node


def rear_bumper():
    """A plain beam with a tow hitch."""
    node = Node("Part_RearBumper")
    y, z = 4.32, 0.95
    shape = rrect(1.58, 0.15, 0.07, 3)
    face = plane((0, -y, z), (1, 0, 0), (0, 0, 1))
    node.sheet(panel(face, shape, 0.18, 0.045, prints=chevrons(1.5, -0.075, 0.075), grid=0.4, edge=0.4, inner="ZincAlloy", steps=3))
    for x in (-1.02, 1.02):
        node.add("ZincAlloy", box(0.16, 0.46, 0.18, 0.03, 2), (x, -y + 0.34, z), SMALL)
        node.many("ZincAlloy", bolt(0.045, 0.034), [facing((math.copysign(b, x), -y, z), (0, -1, 0)) for b in BETWEEN], TINY)
    pad(node, REAR_MOUNT[1], 0.80, 1.50, -1, 0.44)
    return node


# ---------------------------------------------------------------------------------------------
# Exhausts


def exhaust(name, side):
    """An armoured box over the silencer, with a pipe that looks up and back. The game lets it shake."""
    x, y, z = side * 1.36, -3.98, 2.02
    node = Node(name, at=(x, y + 0.12, z))
    low = [(sx * 0.27, py, pz) for sx in (-1, 1) for py, pz in ((0.28, -0.26), (-0.16, -0.26), (-0.26, -0.12), (-0.22, 0.13), (0.10, 0.24), (0.24, 0.24))]
    m = matrix((x, y, z))
    node.add("BodyPaint", hull(low, 0.035, 2), m)
    for k in range(4):
        node.add("InteriorDark", box(0.34, 0.02, 0.028, 0.0), m @ matrix((0, -0.252 + 0.012 * k, -0.11 + 0.062 * k), (-9, 0, 0)), TINY)
        node.add("BodyPaint", box(0.38, 0.05, 0.022, 0.008, 1), m @ matrix((0, -0.27 + 0.012 * k, -0.083 + 0.062 * k), (-30, 0, 0)), TINY)
    out = m @ facing((0, -0.02, 0.16), (0, -0.55, 0.84))
    node.add("Gunmetal", pipe(0.115, 0.088, 0.30, 22, 0.012, floor=-0.02), out @ matrix((0, 0, 0.12)), MEDIUM)
    node.add("HotMetal", pipe(0.092, 0.080, 0.10, 20, 0.004), out @ matrix((0, 0, 0.215)), SMALL)
    node.add("InteriorDark", cylinder(0.085, 0.02, 18), out @ matrix((0, 0, 0.115)), TINY)
    node.add("ZincAlloy", torus(0.125, 0.022, 22, 6), out @ matrix((0, 0, 0.05)), TINY)
    for sx in (-0.2, 0.2):
        node.add("Gunmetal", bolt(0.036, 0.03, False), m @ matrix((sx, 0.17, 0.238)), TINY)
    return node


__all__ = ["circle", "dome", "exhaust", "fender", "front_bumper", "hood", "move_loop", "rear_bumper", "topside"]
