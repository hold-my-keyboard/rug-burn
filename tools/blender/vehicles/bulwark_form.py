# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Bulwark's form: the corners of its armour, and the shapes that repeat all over it.

A fortress on tracks. Flat plates with weld beads in the seams, merlons along the edges of turret and bumper, a
round tower for a cupola, and a portcullis in the glacis as the driver's window.
"""

import math

import numpy as np

import toylib as tk
from tank_bits import weld
from tank_geo import box, cylinder, facing, fillet, hull, matrix, prism, rod, rrect, torus, unit
from tank_gear import Gear
from tank_node import SMALL, TINY
from tank_loops import ccw, move_loop
from tank_surf import panel, plane

SPEC = tk.contract("bulwark")
SPEC["hub"] = (3.72, 1.05)
MOUNT = np.array(SPEC["primary_mount"])
SCALE = SPEC["mount_scale"]

# Heights and half widths of the hull.
DECK, FLOOR, BELLY = 2.30, 1.72, 0.70  # flat top, fender level, underside
TUB, WIDE, TOP = 1.62, 2.02, 1.56  # between the tracks, at the fenders, at the deck
PLATE = 0.13  # thickness of the armour

# Corners on the right half, named from front to rear.
BROW = (TOP, 2.42, DECK)  # glacis meets deck
CHEEK = (WIDE, 3.375, FLOOR)  # glacis meets fender
THROAT = (TUB, 3.375, FLOOR)
BEAK = (TUB, 4.10, 1.28)
CHIN = (TUB, 3.62, BELLY)
CROWN = (TOP, -3.70, DECK)  # deck meets rear plate
HIP = (WIDE, -3.845, FLOOR)
WAIST = (TUB, -3.845, FLOOR)
HEEL = (TUB, -4.0125, 1.05)
SOLE = (TUB, -3.82, BELLY)

GEAR = Gear(SPEC, TUB + 0.01, 0.52, 0.92, (-2.4, 0.0, 2.4), 1.30, 1.12)


def left(p):
    return (-p[0], p[1], p[2])


class Plate:
    """A flat armour plate between corners in space. `inside` is any point behind it. Its own coordinates run
    along `along` (u) and across it (v), from the middle."""

    def __init__(self, corners, inside=(0, 0, 1.4), along=(1, 0, 0)):
        p = np.asarray(corners, dtype=float)
        self.corners = p
        self.middle = p.mean(axis=0)
        ahead = np.roll(p, -1, axis=0)
        n = unit(np.cross(p - self.middle, ahead - self.middle).sum(axis=0)[None])[0]
        self.n = n if n @ (self.middle - np.asarray(inside)) > 0 else -n
        u = np.asarray(along, dtype=float)
        self.u = unit((u - self.n * (u @ self.n))[None])[0]
        self.v = np.cross(self.n, self.u)
        self.surf = plane(self.middle, self.u, self.v)
        self.outline = [self.uv(q) for q in p]

    def uv(self, point):
        d = np.asarray(point, dtype=float) - self.middle
        return float(d @ self.u), float(d @ self.v)

    def matrix(self, u, v, lift=0.0, spin=0.0):
        return self.surf.matrix(u, v, lift, spin)

    def sheet(self, thick=PLATE, r=0.035, gap=0.012, corner=0.0, **more):
        """The plate itself, a hair smaller than its outline, so that a groove for the weld stays open."""
        loop = move_loop(ccw(self.outline), gap)
        if corner:
            loop = fillet(loop, corner, 3, closed=True)
        return panel(self.surf, loop, thick, r, edge=0.7, **more)


def seam(node, a, b, normals, radius=0.042, seed=1, trim=0.05, pitch=0.105):
    """A weld bead along the edge from `a` to `b`, sunk into the groove between two plates."""
    a, b = np.asarray(a, dtype=float), np.asarray(b, dtype=float)
    along = unit((b - a)[None])[0]
    out = unit(np.sum(normals, axis=0)[None])[0]
    a, b = a + along * trim - out * 0.022, b - along * trim - out * 0.022
    node.add("BodyPaint", weld([a, b], radius, seed, pitch=pitch, up=out, flat=True), keep=SMALL)


def merlon(width, height, depth, lean=0.0):
    """One tooth of a battlement, standing on z = 0, wide along X. `lean` tilts its outer face (+Y) inwards."""
    w, d = width / 2, depth / 2
    low = [(x, y, -0.04) for x in (-w, w) for y in (-d, d)]
    high = [(x * 0.94, y, height) for x in (-w, w) for y in (-d, d - lean)]
    return hull(low + high, 0.022, 2)


def brick(node, m, sx, sy, sz=0.13, bolts=2):
    """A bolt-on armour block on a plate, `sx` by `sy`, with its fastenings."""
    node.add("BodyPaint", box(sx, sy, sz, 0.024, 1), m @ matrix((0, 0, sz / 2 - 0.02)))
    if bolts:
        places = [m @ matrix((x, 0, sz - 0.025)) for x in ((-sx * 0.36, sx * 0.36) if bolts == 2 else (0,))]
        node.many("Gunmetal", _head(), places, TINY)


def _head():
    from tank_bits import bolt

    return bolt(0.036, 0.03, False)


def shoe(node, m, width=0.86, pitch=0.30):
    """A spare track link lying on a plate: a cast shoe with bars, a guide horn and pin ends. Width along X."""
    body = prism(rrect(width / 2, pitch * 0.42, 0.04, 2), -0.01, 0.05, r=0.014, seg=1)
    node.add("Gunmetal", body, m, SMALL)
    for y in (-pitch * 0.22, pitch * 0.22):
        node.add("Gunmetal", box(width * 0.94, 0.045, 0.045, 0.012, 1), m @ matrix((0, y, 0.062)), TINY)
    node.add("Gunmetal", hull([(x, y, z) for x, y, z in ((-0.10, -0.06, 0.03), (0.10, -0.06, 0.03), (-0.10, 0.06, 0.03), (0.10, 0.06, 0.03), (-0.05, 0.0, 0.17), (0.05, 0.0, 0.17))], 0.012, 1), m, TINY)
    for x in (-width * 0.28, width * 0.28):
        node.add("InteriorDark", box(0.13, 0.055, 0.02, 0.0), m @ matrix((x, 0, 0.044)), TINY)
    for side in (-1, 1):
        node.add("BrushedSteel", cylinder(0.024, width + 0.05, 8, 0.006, 1), m @ matrix((0, side * pitch * 0.44, 0.018), (0, 90, 0)), TINY)


def tower(s=1.0):
    """Outline of the emblem's tower: a wall with three merlons and a gate below."""
    pts = [(-0.085, -0.10), (0.085, -0.10), (0.085, 0.02), (0.115, 0.04), (0.115, 0.12), (0.065, 0.12), (0.065, 0.075), (0.027, 0.075),
           (0.027, 0.12), (-0.027, 0.12), (-0.027, 0.075), (-0.065, 0.075), (-0.065, 0.12), (-0.115, 0.12), (-0.115, 0.04), (-0.085, 0.02)]
    return [(x * s, y * s) for x, y in pts]


def emblem(node, m, s=1.0):
    """Bulwark's badge: a tower on a shield, cast and bolted on."""
    shield = [(-0.19, 0.21), (0.19, 0.21), (0.19, -0.02), (0.13, -0.16), (0.0, -0.25), (-0.13, -0.16), (-0.19, -0.02)]

    def shape(grow):
        corners = [(x * s * grow, (y - 0.01) * s * grow + 0.01 * s) for x, y in shield]
        return ccw(fillet(corners, [r * s for r in (0.03, 0.03, 0.12, 0.1, 0.03, 0.1, 0.12)], 3, closed=True))

    node.add("Brass", prism(shape(1.0), -0.015, 0.035 * s, r=0.014 * s, seg=2), m, SMALL)
    node.add("TrimPaint", prism(shape(0.84), 0.02 * s, 0.043 * s, r=0.004 * s, seg=1), m, SMALL)
    node.add("Brass", prism(ccw(tower(s)), 0.03 * s, 0.072 * s, r=0.008 * s, seg=1), m, SMALL)
    gate = [(-0.028, -0.10), (0.028, -0.10), (0.028, -0.045), (0.0, -0.018), (-0.028, -0.045)]
    node.add("InteriorDark", prism(ccw([(x * s, y * s) for x, y in gate]), 0.06 * s, 0.075 * s), m, TINY)


def lifting_eye(node, m, size=0.09):
    """A ring to hang the tank on a crane."""
    node.add("ZincAlloy", torus(size, size * 0.28, 18, 7), m @ matrix((0, 0, size * 0.95), (90, 0, 0)), SMALL)
    node.add("ZincAlloy", cylinder(size * 0.75, 0.05, 14, 0.012, 1), m @ matrix((0, 0, 0.015)), SMALL)


def grab(node, m, width=0.3, height=0.08, slot="Gunmetal"):
    """A handrail with flat feet."""
    from tank_bits import handle

    node.add(slot, handle(width, height, 0.024, 7), m, SMALL)


def clamp(node, points, radius=0.055, slot="ZincAlloy"):
    """Straps that hold a tool down. `points` are placings on the ground below the tool."""
    band = fillet([(-0.10, 0, 0.0), (-0.062, 0, 0.0), (-0.062, 0, radius * 1.9), (0.062, 0, radius * 1.9), (0.062, 0, 0.0), (0.10, 0, 0.0)], 0.04, 2)
    from tank_geo import sweep

    strap = sweep(band, [(-0.011, -0.035), (0.011, -0.035), (0.011, 0.035), (-0.011, 0.035)], up=(0, 1, 0), angle=30)
    node.many(slot, strap, points, TINY)


def ring_of(count, radius, start=0.0):
    return [(radius * math.cos(a + start), radius * math.sin(a + start)) for a in np.linspace(0, math.tau, count, endpoint=False)]


__all__ = [
    "BEAK", "BELLY", "BROW", "CHEEK", "CHIN", "CROWN", "DECK", "FLOOR", "GEAR", "HEEL", "HIP", "MOUNT", "PLATE", "Plate", "SCALE", "SOLE",
    "SPEC", "THROAT", "TOP", "TUB", "WAIST", "WIDE", "brick", "clamp", "emblem", "facing", "grab", "left", "lifting_eye", "merlon",
    "ring_of", "rod", "seam", "shoe", "tower",
]
