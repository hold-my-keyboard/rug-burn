# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""What shows when Bulwark's deck lids are gone: the engine between its two fans, and the driver's place with a
seat, levers, dials, a crate of cannon balls and shells in their rack."""

import math

import numpy as np

import bulwark_form as f
from bulwark_hull import HOOD
from tank_base import around
from tank_bits import letters
from tank_geo import (
    box, copies, cylinder, dome, facing, fillet, hull, lathe, matrix, pipe, prism, rod, rrect, torus,
)
from tank_node import MEDIUM, SMALL, TINY, Node
from tank_surf import Rib, panel, plane

FAN_X, FAN_R, FAN_Z = 0.74, 0.40, 2.06
MIDDLE = (HOOD[1] + HOOD[2]) / 2


def engine(body):
    """Six cylinders in a row under the filler caps, a radiator with a fan on each side."""
    y0, y1 = HOOD[2] + 0.14, HOOD[1] - 0.12
    length, y = y1 - y0, (y0 + y1) / 2
    # Block with ribs, a finned lid with the name, six plugs with yellow leads.
    body.add("ZincAlloy", box(0.46, length, 0.62, 0.05, 1), (0, y, 1.45), MEDIUM)
    body.add("Gunmetal", box(0.36, length - 0.1, 0.30, 0.05, 1), (0, y, 1.05), MEDIUM)
    body.many("ZincAlloy", box(0.52, 0.045, 0.40, 0.012, 1), [matrix((0, y0 + 0.10 + k * (length - 0.2) / 6, 1.45)) for k in range(7)], TINY)
    top = fillet([(-0.19, 1.74), (-0.19, 1.90), (-0.10, 1.975), (0.10, 1.975), (0.19, 1.90), (0.19, 1.74)], [0, 0.06, 0.05, 0.05, 0.06, 0], 3)
    turn = matrix((0, y, 0), (90, 0, 0))
    body.add("TrimPaint", prism([(x, z) for x, z in top][::-1], -length / 2 + 0.04, length / 2 - 0.04, r=0.03, seg=2), turn, SMALL)
    body.add("Chrome", letters("SIEGE SIX", 0.19, 0.02, 0.0, 1.05, 3), matrix((0, y, 1.972), (0, 0, 90)), TINY)
    distributor = np.array((0.30, y1 - 0.16, 1.72))
    body.add("BlackPlastic", lathe([(0.085, -0.1), (0.085, 0.04), (0.06, 0.09), (0, 0.10)], 16), tuple(distributor), SMALL)
    for k in range(6):
        at = np.array((0.215, y0 + 0.17 + k * (length - 0.34) / 5, 1.84))
        body.add("Chrome", cylinder(0.026, 0.09, 8), facing(at, (1, 0, 0.5)), TINY)
        lead = fillet([at + (0.03, 0, 0.02), at + (0.13, 0, 0.09), distributor + (0.02, -0.05 * (5 - k) * 0.3, 0.17), distributor + (0, 0, 0.08)], 0.06, 2)
        body.add("ColorPlastic#e0a81c", rod(lead, 0.016, 5), keep=TINY)
        port = np.array((-0.20, at[1], 1.62))
        body.add("Gunmetal", rod(fillet([port, port + (-0.11, 0, 0), port + (-0.11, -0.10, -0.14)], 0.06, 2), 0.045, 7), keep=TINY)
    # Exhaust pipes run back and out to the boxes on the stern.
    for side in (-1, 1):
        pipe_line = [(side * 0.33, y1 - 0.2, 1.46), (side * 0.33, y0 + 0.15, 1.46), (side * 1.36, y0 + 0.02, 1.60), (side * 1.36, -3.85, 1.92)]
        body.add("Copper", rod(fillet(pipe_line, 0.22, 3), 0.075, 9), keep=SMALL)
    for side in (-1, 1):
        cowl = plane((side * FAN_X, MIDDLE, FAN_Z), (1, 0, 0), (0, 1, 0))
        ring = [tuple(p) for p in around(26, FAN_R + 0.02)]
        body.sheet(panel(cowl, rrect(0.45, 0.70, 0.08, 2), 0.04, 0.012, holes=[ring], feats=[Rib(rrect(0.425, 0.67, 0.06, 2), 0.018, 0.012, closed=True, step=3, shares=(1.0,))], slot="ZincAlloy"), keep=SMALL)
        body.add("ZincAlloy", pipe(FAN_R + 0.045, FAN_R + 0.015, 0.16, 26, 0.008), (side * FAN_X, MIDDLE, FAN_Z - 0.06), SMALL)
        body.add("InteriorDark", box(0.86, 1.34, 0.10, 0.0), (side * FAN_X, MIDDLE, 1.70), SMALL)
        fins = [matrix((side * FAN_X, MIDDLE - 0.62 + k * 0.095, 1.77)) for k in range(14)]
        body.many("Copper", box(0.84, 0.022, 0.09, 0.0), fins, TINY)
        body.add("ZincAlloy", box(0.10, 1.40, 0.30, 0.03, 1), (side * (FAN_X + 0.47), MIDDLE, 1.74), SMALL)
        body.many("Gunmetal", box(0.045, FAN_R * 2 + 0.06, 0.03, 0.0), [matrix((side * FAN_X, MIDDLE, FAN_Z - 0.13), (0, 0, a)) for a in (45, -45)], TINY)


def fans():
    """Nodes Spin_Y_FanLeft and Spin_Y_FanRight. They blow through the grilles of the hood."""
    out = []
    for name, side in (("Spin_Y_FanLeft", -1), ("Spin_Y_FanRight", 1)):
        at = (side * FAN_X, MIDDLE, FAN_Z - 0.05)
        node = Node(name, at=at)
        node.add("Brass", lathe([(0.10, -0.05), (0.10, 0.03), (0.07, 0.055), (0, 0.06)], 14), at)
        blade = hull([(x, w * s, w * 0.42 * s + t) for x, w in ((0.06, 0.05), (FAN_R - 0.03, 0.125)) for s in (-1, 1) for t in (-0.013, 0.013)], 0.0)
        node.many("TrimPaint", blade, [matrix(at, (0, 0, 60 * k)) for k in range(6)], 3)
        out.append(node)
    return out


# ---------------------------------------------------------------------------------------------
# The driver's place


def cockpit(body):
    floor_z = 1.26
    front, rear = 3.05, 1.02
    floor = plane((0, (front + rear) / 2, floor_z), (1, 0, 0), (0, 1, 0))
    ribs = [Rib([(-1.2, v), (1.2, v)], 0.05, 0.025, step=3) for v in (-0.72, -0.36, 0.0, 0.36, 0.72)]
    body.sheet(panel(floor, rrect(1.46, (front - rear) / 2, 0.05, 1), 0.04, 0.012, feats=ribs, slot="ZincAlloy"), keep=SMALL)
    body.add("InteriorDark", box(2.96, 0.05, 1.10, 0.0), (0, rear, 1.62), MEDIUM)
    body.many("InteriorDark", box(0.03, 1.30, 0.92, 0.0), [matrix((x, 1.70, 1.70)) for x in (-1.46, 1.46)], MEDIUM)

    # Seat of leather on a post.
    seat = (0, 1.50)
    body.add("Gunmetal", cylinder(0.09, 0.30, 12), (*seat, floor_z + 0.15), TINY)
    leather = "ColorPlastic#6b3a1e"
    body.add(leather, box(0.56, 0.50, 0.15, 0.065, 3), matrix((*seat, floor_z + 0.36), (4, 0, 0)), SMALL)
    body.add(leather, box(0.54, 0.14, 0.52, 0.06, 3), matrix((seat[0], seat[1] - 0.27, floor_z + 0.67), (10, 0, 0)), SMALL)
    body.many("Brass", dome(0.022, 0.012, 7, 2, 0.01), [matrix((x, seat[1] - 0.185 - 0.17 * (z - 0.67), floor_z + z), (-80, 0, 0)) for x in (-0.13, 0.13) for z in (0.58, 0.76)], TINY)

    # Two levers steer the tracks.
    for x in (-0.30, 0.30):
        foot = np.array((x, 2.12, floor_z))
        body.add("Gunmetal", box(0.13, 0.30, 0.07, 0.02, 1), tuple(foot + (0, 0, 0.03)), TINY)
        body.add("Chrome", rod([foot, foot + (0, -0.06, 0.30), foot + (0, -0.16, 0.62)], 0.024, 8), keep=SMALL)
        body.add("ColorPlastic#b3261d", dome(0.06, 0.06, 14, 3, 0.05), tuple(foot + (0, -0.17, 0.66)), SMALL)
    # Dashboard below the gate.
    board = facing((0, 2.52, 1.72), (0, -0.80, 0.60))
    body.add("InteriorDark", box(1.10, 0.44, 0.06, 0.02, 1), board, SMALL)
    for x, r in ((-0.34, 0.13), (0.0, 0.16), (0.34, 0.13)):
        body.add("PaperSheet", cylinder(r, 0.02, 20), board @ matrix((x, 0, 0.034)), SMALL)
        body.add("Chrome", torus(r, 0.018, 20, 6), board @ matrix((x, 0, 0.04)), TINY)
        body.add("ColorPlastic#b3261d", hull([(-0.012, -0.03, 0.04), (0.012, -0.03, 0.04), (0, r * 0.8, 0.04), (-0.012, -0.03, 0.052), (0.012, -0.03, 0.052), (0, r * 0.8, 0.052)]), board @ matrix((x, 0, 0.004), (0, 0, 60 - 180 * x)), TINY)

    # Left: a crate of cannon balls, stacked as in every castle. Right: shells for the gun.
    crate = np.array((-0.98, 1.62, floor_z))
    wood = "PineRaw"
    for x in (-0.33, 0.33):
        body.add(wood, box(0.045, 0.98, 0.22, 0.012, 1).along((0, 1, 0)), tuple(crate + (x, 0, 0.13)), SMALL)
    for y in (-0.47, 0.47):
        body.add(wood, box(0.62, 0.045, 0.22, 0.012, 1).along((1, 0, 0)), tuple(crate + (0, y, 0.13)), SMALL)
    ball = _ball(0.145)
    low = [(x, y, 0.17) for x in (-0.15, 0.15) for y in (-0.30, 0.0, 0.30)]
    high = [(0.0, y, 0.38) for y in (-0.15, 0.15)]
    body.add("Gunmetal", copies(ball, [matrix(tuple(crate + p)) for p in low + high]), keep=SMALL)
    rack = np.array((1.06, 1.62, floor_z))
    shell = [(0.10, 0.0), (0.10, 0.44), (0.085, 0.50)]
    tip = [(0.083, 0.48), (0.083, 0.56), (0.062, 0.68), (0.03, 0.77), (0, 0.79)]
    places = [matrix(tuple(rack + (x, y, 0.04)), (0, 3, 0)) for x in (-0.12, 0.13) for y in (-0.375, -0.125, 0.125, 0.375)]
    body.many("Brass", lathe(shell, 12), places, SMALL)
    body.many("Copper", lathe(tip, 12, angle=60), places, SMALL)
    for z in (0.10, 0.38):
        rail = fillet([(-0.26, -0.52, z), (0.28, -0.52, z), (0.28, 0.52, z), (-0.26, 0.52, z)], 0.06, 2, closed=True)
        body.add("Gunmetal", rod([rack + p for p in rail], 0.022, 6, closed=True), keep=TINY)


def _ball(r):
    a = np.linspace(-math.pi / 2, math.pi / 2, 6)
    return lathe([(r * math.cos(t) if 0 < k < 5 else 0.0, r * math.sin(t)) for k, t in enumerate(a)], 11, angle=60)


__all__ = ["cockpit", "engine", "f", "fans"]
