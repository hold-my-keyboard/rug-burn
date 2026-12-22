# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""What Thimble hides under its lids: the clockwork below Part_Hood and the driver's seat below Part_Topside.

It shows through the window in the hood and the sight slits, and in full once a lid has been shot off.
"""

import math

import numpy as np

from tank_bits import bolt, coil, gear, rivet, screw
from tank_geo import TAU, box, cylinder, dome, facing, fillet, join, lathe, matrix, prism, rod, rrect, sweep, torus
from tank_node import MEDIUM, SMALL, TINY, Node
from tank_surf import Plateau, Rib, panel, plane
from thimble_hull import KEY_Z

FRONT_PLATE, REAR_PLATE = -1.98, -2.80  # the two plates that carry the gear shafts


def plate(node, y, outline, holes, slot="BrushedSteel"):
    """An upright plate across the tank."""
    wall = plane((0, y, 0), (-1, 0, 0), (0, 0, 1))
    node.sheet(panel(wall, outline, 0.05, 0.015, holes, slot=slot), keep=MEDIUM)


def clockwork(body):
    """Mainspring, gear train and fly governor between two steel plates."""
    body.add("ZincAlloy", box(2.6, 1.22, 0.04, 0.01, 1), (0, -2.36, 0.80), MEDIUM)
    for x in (-1.28, 1.28):
        body.add("ZincAlloy", box(0.04, 1.22, 1.1, 0.01, 1), (x, -2.36, 1.34), MEDIUM)
    body.add("ZincAlloy", box(2.6, 0.04, 1.14, 0.01, 1), (0, -1.78, 1.36), MEDIUM)

    outline = [(x, z + 1.32) for x, z in rrect(1.05, 0.47, 0.16, 4)]
    windows = [[(x + sx * 0.72, z + 1.52) for x, z in rrect(0.16, 0.13, 0.05, 3)] for sx in (-1, 1)]
    plate(body, FRONT_PLATE, outline, windows)
    lower = [(x, z + 1.20) for x, z in rrect(1.05, 0.35, 0.16, 4)]
    plate(body, REAR_PLATE, lower, [])
    for x, z in ((-0.93, 0.98), (0.93, 0.98), (-0.93, 1.42), (0.93, 1.42)):
        body.add("Brass", lathe([(0.045, 0), (0.065, 0.04), (0.045, 0.10), (0.04, 0.38), (0.045, 0.66), (0.065, 0.72), (0.045, 0.76)], 14), facing((x, FRONT_PLATE - 0.03, z), (0, -1, 0)), SMALL)
        body.add("Gunmetal", screw(0.055, 0.03), facing((x, FRONT_PLATE + 0.0, z), (0, 1, 0), spin=40 * x), TINY)

    # The mainspring in its open drum, on the shaft of the key.
    drum = facing((0, -2.30, KEY_Z), (0, -1, 0))
    body.add("Brass", lathe([(0.0, -0.02), (0.44, -0.02), (0.45, 0.0), (0.45, 0.22), (0.425, 0.22), (0.415, 0.0), (0.0, 0.0)], 40), drum, SMALL)
    turns, spiral = 6.5, []
    for k in range(int(turns * 16) + 1):
        a = TAU * k / 16
        spiral.append((lambda r: (r * math.cos(a), r * math.sin(a), 0.11))(0.09 + 0.31 * (k / (turns * 16)) ** 0.8))
    body.add("BrushedSteel", sweep(spiral, [(-0.008, -0.085), (0.008, -0.085), (0.008, 0.085), (-0.008, 0.085)], up=(0, 0, 1), angle=30), drum, TINY)
    body.add("Gunmetal", cylinder(0.05, 0.9, 14, 0.01, 1), matrix((0, -2.38, KEY_Z), (90, 0, 0)), SMALL)

    # The fly: a small fan that keeps the speed steady, and the worm that drives it.
    body.add("BrushedSteel", rod([(0.62, -1.96, 1.66), (0.62, -2.70, 1.66)], 0.026, 8), keep=TINY)
    body.add("Brass", join([torus(0.052, 0.016, 10, 4).at(0, 0, 0.036 * k) for k in range(6)]), facing((0.62, -2.08, 1.66), (0, -1, 0)), TINY)
    # A felt pad with oil, held by a leaf spring: every clockwork has one.
    body.add("BrushedSteel", box(0.42, 0.10, 0.02, 0.006, 1), matrix((-0.66, -2.36, 1.55), (0, 18, 0)), TINY)
    body.add("ColorPlastic#7a5a35", box(0.12, 0.12, 0.07, 0.02, 1), matrix((-0.50, -2.36, 1.47), (0, 18, 0)), TINY)

    # Two rails across the opening. The missile rack stands on them when the hood is gone.
    for x in (-0.46, 0.46):
        body.add("ZincAlloy", box(0.10, 1.10, 0.05, 0.014, 1), (x, -2.37, 1.945), MEDIUM)
        body.many("Gunmetal", bolt(0.036, 0.026, False), [matrix((x, y, 1.968)) for y in (-2.80, -1.96)], TINY)


def gears():
    """Three wheels that turn for as long as the tank lives (nodes Spin_Z_*). They mesh in the rest position."""
    out = []
    for name, x, z, y, teeth, outer, root, spokes, slot in (
        ("Spin_Z_GearMain", 0.0, KEY_Z, -2.16, 32, 0.40, 0.355, 5, "Brass"),
        ("Spin_Z_GearSmall", -0.53, 1.40, -2.16, 14, 0.175, 0.13, 0, "BrushedSteel"),
        ("Spin_Z_Fly", 0.62, 1.66, -2.52, 0, 0.0, 0.0, 0, "Brass"),
    ):
        node = Node(name, at=(x, y, z))
        m = facing((x, y, z), (0, -1, 0))
        if teeth:
            node.add(slot, gear(teeth, outer, root, 0.075, 0.05, spokes, 0.10), m)
            if name.endswith("Small"):
                node.add("Brass", gear(24, 0.30, 0.262, 0.05, 0.05, 4, 0.08), m @ matrix((0, 0, 0.30)))
                node.add("Gunmetal", cylinder(0.05, 0.62, 12, 0.008, 1), m @ matrix((0, 0, 0.14)))
        else:
            for k in range(2):
                node.add(slot, box(0.40, 0.11, 0.02, 0.006, 1), m @ matrix((0, 0, 0), (0, 0, 90 * k)) @ matrix((0, 0, 0), (25, 0, 0)))
            node.add("Gunmetal", cylinder(0.05, 0.12, 12, 0.008, 1), m)
        out.append(node)
    return out


def seat(body):
    """The driver's place: a pressed seat, two levers with knobs, pedals and a dashboard with dials."""
    body.add("ZincAlloy", box(2.5, 1.62, 0.04, 0.01, 1), (0, 2.02, 0.92), MEDIUM)
    for x in (-1.24, 1.24):
        body.add("ZincAlloy", box(0.04, 1.62, 1.0, 0.01, 1), (x, 2.02, 1.42), MEDIUM)
    body.add("ZincAlloy", box(2.5, 0.04, 1.04, 0.01, 1), (0, 1.22, 1.44), MEDIUM)

    # Seat: cushion and back in one bent, padded shape.
    side = fillet([(1.98, 1.20), (1.42, 1.13), (1.30, 1.74)], [0, 0.18, 0], 6)
    cushion = sweep([(0, y, z) for y, z in side], rrect(0.055, 0.35, 0.05, 3), up=(1, 0, 0), angle=50)
    body.add("ColorPlastic#8a3a1e", cushion, keep=SMALL)
    for k in range(-2, 3):
        body.add("ColorPlastic#8a3a1e", sweep([(k * 0.13, y + 0.030, z + 0.045) for y, z in side], rrect(0.03, 0.052, 0.028, 1), up=(1, 0, 0), angle=60), keep=TINY)
    body.add("ZincAlloy", coil(0.12, 0.02, 0.22, 3, sides=5, per_turn=10), (0, 1.70, 0.93), TINY)
    for x in (-0.52, 0.52):
        body.add("BrushedSteel", rod([(x, 2.18, 0.93), (x, 2.12, 1.35), (x * 0.92, 2.02, 1.56)], 0.028, 8), keep=TINY)
        body.add("ColorPlastic#c22a1d", dome(0.07, 0.07, 14, 4, 0.05), facing((x * 0.92, 2.02, 1.57), (-x * 0.1, -0.35, 0.9)), SMALL)
        body.add("InteriorDark", prism(rrect(0.05, 0.16, 0.05, 3), -0.02, 0.03, r=0.01), (x, 2.17, 0.94), TINY)
        body.add("Gunmetal", box(0.16, 0.22, 0.03, 0.01, 1), matrix((x * 0.42, 2.52, 1.05), (38, 0, 0)), TINY)

    # Dashboard with two dials and a row of switches, right under the sight slits.
    board = plane((0, 2.60, 1.52), (1, 0, 0), (0, -0.42, 0.9))
    node_outline = rrect(0.86, 0.17, 0.07, 4)
    dials = [Plateau([(x + 0.13 * math.cos(a), 0.13 * math.sin(a)) for a in np.linspace(0, TAU, 24, endpoint=False)], -0.02, 0.02, step=0.1) for x in (-0.34, 0.34)]
    frame = Rib(rrect(0.79, 0.115, 0.05, 3), 0.02, 0.012, closed=True)
    body.sheet(panel(board, node_outline, 0.05, 0.015, feats=dials + [frame], slot="ZincAlloy"), keep=SMALL)
    for x in (-0.34, 0.34):
        m = board.matrix(x, 0.0, -0.012)
        body.add("TrimPaint", cylinder(0.108, 0.012, 28), m, TINY)
        body.add("Brass", torus(0.118, 0.016, 28, 6), m @ matrix((0, 0, 0.012)), TINY)
        turn = 50 if x < 0 else -35
        body.add("InteriorDark", box(0.012, 0.085, 0.008), m @ matrix((0, 0, 0.011), (0, 0, turn)) @ matrix((0, 0.03, 0)), TINY)
        for k in range(7):
            body.add("InteriorDark", box(0.007, 0.022, 0.006), m @ matrix((0, 0, 0.007), (0, 0, -120 + 40 * k)) @ matrix((0, 0.086, 0)), TINY)
    for x in (-0.10, 0.0, 0.10):
        body.add("Chrome", rod([(x, 0, 0), (x, 0.02, 0.05)], 0.012, 6, round_ends=True), board.matrix(0, 0.0, 0.0), TINY)
    body.many("ZincAlloy", rivet(0.02, 0.012, 8), [board.matrix(x, z, 0.0) for x in (-0.74, 0.74) for z in (-0.08, 0.08)], TINY)
    # A tin flask and a folded map: somebody lives here.
    body.add("ColorPlastic#3f6b4a", lathe([(0, 0), (0.085, 0), (0.095, 0.02), (0.095, 0.26), (0.05, 0.31), (0.05, 0.33)], 20), (0.98, 1.55, 0.94), TINY)
    body.add("Chrome", lathe([(0.05, 0.31), (0.062, 0.32), (0.062, 0.40), (0.05, 0.42), (0, 0.42)], 18), (0.98, 1.55, 0.94), TINY)
    body.add("PaperSheet", box(0.34, 0.24, 0.025, 0.006, 1), matrix((-0.92, 1.62, 0.955), (0, 0, 24)), TINY)
