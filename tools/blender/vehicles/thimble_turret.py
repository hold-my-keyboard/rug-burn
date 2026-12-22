# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Thimble's turret (node Turret): a sewing thimble turned upside down over the gun.

A dimpled dome with a rolled rim and a printed border. A slot runs through it from the front to the back wall,
wide enough for every main weapon (1.1 x mount_scale), so that the gun looks out between two cheeks.
"""

import math

import numpy as np

import thimble_form as f
from tank_bits import bolt, handle, rivet, tabs
from tank_geo import TAU, facing, fillet, lathe, matrix, rod
from tank_node import MEDIUM, SMALL, TINY, Node
from tank_loops import inside, move_loop
from tank_surf import Curve, Dimple, Print, Surf, panel
from thimble_hull import emblem

FOOT = 0.06  # the dome sheet starts this far up the wall, inside the rolled rim
DIMPLE_STEP = 0.235
DIMPLE_R = 0.076
CORNER = 0.42  # radius of the back corners of the slot


def slot_plan():
    """The walls of the slot seen from above, from the right front edge around the back to the left one."""
    front = math.sqrt(f.DOME_R**2 - f.SLOT**2) - 0.01
    line = fillet([(f.SLOT, front), (f.SLOT, f.SLOT_BACK), (-f.SLOT, f.SLOT_BACK), (-f.SLOT, front)], [0, CORNER, CORNER, 0], 14)
    return Curve(line)


PLAN = slot_plan()


def dome_outline():
    """The dome sheet without the slot, in dome coordinates, and its edge along the slot."""
    edge = []
    # Up the front edge of the right cheek ...
    for v in np.linspace(FOOT, f.dome_v(f.SLOT + 0.10), 14):
        r = float(f.DOME_LINE.at(np.array([v]))[0, 0])
        y = math.sqrt(max(r * r - f.SLOT**2, 0.0))
        edge.append((math.atan2(f.SLOT, -y) * f.DOME_R, v))
    top = math.sqrt((f.SLOT + 0.10) ** 2 - f.SLOT**2)
    # ... over the cheek, along the back wall, and down the other side.
    start = PLAN.find(1, top - 0.04, near=0.2)
    for s in np.linspace(start, PLAN.length / 2, 46):
        x, y = PLAN.at(np.array([s]))[0]
        edge.append(f.dome_uv(x, y))
    right = edge
    left = [(-u, v) for u, v in reversed(right[:-1])]
    full = right + left
    foot = [(u, FOOT) for u in np.linspace(full[-1][0], full[0][0], 60)][1:-1]
    return full + foot, full


def border(outline):
    """The printed border: a band whose upper edge is a row of arches, like on a real thimble."""
    reach = max(u for u, _ in outline) + 0.1
    count = 22
    step = 2 * reach / count
    low, high = 0.135, 0.30
    upper = []
    for k in range(count):
        for t in np.linspace(0, 1, 7)[:-1]:
            upper.append((-reach + (k + t) * step, high + 0.085 * math.sin(math.pi * t) ** 0.7))
    upper.append((reach, high))
    band = [(-reach, low), (reach, low)] + upper[::-1]
    line = [(u, v + 0.045) for u, v in upper] + [(u, v + 0.068) for u, v in upper[::-1]]
    return [Print(band, "TrimPaint", step=0.3), Print(line, "TrimPaint", step=0.3)]


def dimples(outline):
    """Rows of dents above the border, wherever a whole one fits."""
    room = move_loop(np.array(outline), DIMPLE_R + 0.055)
    spots = []
    v, row = 0.56, 0
    while v < f.DOME_LINE.length - 0.60:
        r = float(f.DOME_LINE.at(np.array([v]))[0, 0])
        count = max(6, round(TAU * r / DIMPLE_STEP))
        for k in range(count):
            a = (k + 0.5 * (row % 2)) / count * TAU - math.pi
            spots.append((a * f.DOME_R, v))
        v += DIMPLE_STEP * 0.87
        row += 1
    spots = np.array(spots)
    spots = spots[inside(spots, room)]
    # The badge at the back needs a smooth place.
    badge = np.array((0.0, BADGE_V))
    spots = spots[np.linalg.norm((spots - badge) * (0.92, 1.0), axis=1) > 0.34]
    return [Dimple(p, DIMPLE_R, 0.034, sides=12, scale=f.DOME.scale(*p), shares=(0.62, 1.0)) for p in spots]


BADGE_V = 0.70


def build():
    m = f.MOUNT
    node = Node("Turret", at=tuple(m))
    outline, edge = dome_outline()
    us = np.arange(-4.4, 4.41, 0.16)
    vs = np.concatenate((np.linspace(FOOT, 0.55, 5), np.linspace(0.65, f.DOME_LINE.length - 0.3, 10)))
    node.sheet(panel(f.DOME, outline, 0.07, 0.03, feats=dimples(outline), prints=border(outline), grid=(us, vs), edge=0.10, inner="ZincAlloy"))

    # Rolled rim, open at the front where the gun looks out.
    wide = math.asin((f.SLOT + 0.05) / f.DOME_R)
    rim = [(f.DOME_R * math.sin(a), f.DOME_R * math.cos(a), 0.055) for a in np.linspace(wide, TAU - wide, 64)]
    node.add("BodyPaint", rod([tuple(np.array(p) + m) for p in rim], 0.062, 9, round_ends=True))
    # A bead along the edge of the slot hides the joint of dome and liner.
    node.add("TrimPaint", rod(f.DOME.at(np.array(edge[:-1:2] + edge[-1:])), 0.046, 8, round_ends=True), keep=MEDIUM)

    # The walls of the slot: bare tin.
    def wall(s, z):
        p = PLAN.at(s)
        return np.stack((p[:, 0] + m[0], p[:, 1] + m[1], z + m[2]), axis=1)

    top = []
    for s in np.linspace(0.02, PLAN.length - 0.02, 70):
        x, y = PLAN.at(np.array([s]))[0]
        top.append((s, f.dome_height(min(math.hypot(x, y) + 0.07, f.DOME_R - 0.012)) - 0.02))
    line = [(top[0][0], 0.0)] + top + [(top[-1][0], 0.0)]
    grid = (np.linspace(0.05, PLAN.length - 0.05, 40), np.linspace(0.1, 0.9, 3))
    node.sheet(panel(Surf(wall), line, 0.05, 0.015, slot="ZincAlloy", grid=grid, edge=0.12))
    places = [(s, 0.14) for s in np.linspace(0.18, PLAN.length - 0.18, 15)]
    node.many("ZincAlloy", rivet(0.034, 0.022), [_inward(wall, s, z) for s, z in places], TINY)

    # Floor and the ring every weapon stands on.
    node.add("ZincAlloy", lathe([(0, -0.055), (f.DOME_R - 0.03, -0.055), (f.DOME_R - 0.03, -0.02), (0, -0.02)], 56), tuple(m))
    ring = 0.5 * f.SCALE
    node.add("Gunmetal", lathe([(ring * 0.72, -0.03), (ring + 0.05, -0.03), (ring + 0.05, -0.012), (ring + 0.035, 0.0), (ring * 0.74, 0.0), (ring * 0.72, -0.012)], 56, loop=True), tuple(m), MEDIUM)
    node.many("ZincAlloy", bolt(0.036, 0.024, False), [matrix((m[0] + (ring - 0.09) * math.cos(a), m[1] + (ring - 0.09) * math.sin(a), m[2])) for a in np.linspace(0, TAU, 8, endpoint=False)], TINY)

    # The badge looks at whoever drives behind.
    emblem(node, f.DOME.matrix(0, BADGE_V, 0.0), 1.45)
    for side in (-1, 1):
        a = side * math.radians(82)
        node.add("Chrome", handle(0.42, 0.10, 0.027), f.DOME.matrix(a * f.DOME_R, 0.66, 0.0), SMALL)
    places = [f.DOME.matrix(a * f.DOME_R, 0.07, 0.0, spin=0) for a in np.radians((-140, -100, -60, -20, 20, 60, 100, 140)) if abs(a) < math.radians(143)]
    tabs(node, places, 0.13, 0.13)
    return node


def _inward(surface, s, z):
    """On the slot wall, looking into the slot."""
    e = 1e-3
    a, b = surface(np.array([s - e, s + e]), np.array([z, z]))
    along = b - a
    normal = np.cross(along, (0, 0, 1.0))
    p = surface(np.array([s]), np.array([z]))[0]
    middle = np.array((f.MOUNT[0], f.MOUNT[1], p[2]))
    if normal @ (middle - p) < 0:
        normal = -normal
    return facing(p, normal)
