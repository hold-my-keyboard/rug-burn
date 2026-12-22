# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""What the running gear of a tank hangs on: swing arms, bump stops, the final drive, the idler crank and the
stubs of the return rollers. The wheels and belts themselves come from the game (`asset_gen::wheels`)."""

import math

import numpy as np

from tank_bits import belt_outline, bolt, slab
from tank_geo import box, cylinder, lathe, matrix, rod
from tank_node import MEDIUM, SMALL, TINY, Node


class Gear:
    """Measures of one tank. `x` is the outer face of its side plate, `reach` the distance of an arm's pivot
    ahead of its wheel, `height` the height of the pivots, `size` scales all fittings."""

    def __init__(self, spec, x, reach, height, rollers, roller_z, size=1.0):
        self.spec, self.x, self.reach, self.height = spec, x, reach, height
        self.rollers, self.roller_z, self.size = rollers, roller_z, size

    def fittings(self, body):
        """Everything that is bolted to the side plates, on both sides."""
        start = len(body.items)
        x, k = self.x, self.size
        for y in sorted(w["pos"].y for w in self.spec["wheels"] if w["pos"].x > 0):
            body.add("ZincAlloy", cylinder(0.17 * k, 0.06, 14, 0.012, 1), matrix((x, y + self.reach, self.height), (0, 90, 0)), SMALL)
            # A rubber stop above every arm.
            at = y + self.reach * 0.48
            top = self.height + 0.30 * k
            body.add("ZincAlloy", box(0.12, 0.17 * k, 0.05), (x + 0.045, at, top), SMALL)
            body.add("TireRubber", lathe([(0.055 * k, 0.03), (0.06 * k, 0.0), (0.045 * k, -0.07), (0.0, -0.085)], 8), (x + 0.06, at, top - 0.03), SMALL)
        hub_y, hub_z = self.spec["hub"]
        drive = matrix((x, -hub_y, hub_z), (0, 90, 0))
        body.add("ZincAlloy", lathe([(r * k, h) for r, h in ((0.33, -0.02), (0.33, 0.03), (0.30, 0.055), (0.20, 0.065), (0.17, 0.10), (0, 0.10))], 26), drive, MEDIUM)
        around = np.linspace(0, math.tau, 8, endpoint=False)
        body.many("Gunmetal", bolt(0.034 * k, 0.028, False), [drive @ matrix((0.255 * k * math.cos(a), 0.255 * k * math.sin(a), 0.055 * k)) for a in around], TINY)
        # The idler sits on a crank with a tensioning screw.
        crank = slab(belt_outline([(hub_y - 0.10, hub_z + 0.36, 0.10), (hub_y, hub_z, 0.15)]), x - 0.02, x + 0.09, 0.012, 1)
        body.add("ZincAlloy", crank, keep=SMALL)
        body.add("Gunmetal", cylinder(0.09, 0.17, 18, 0.01, 1), matrix((x + 0.06, hub_y, hub_z), (0, 90, 0)), SMALL)
        body.add("Gunmetal", rod([(x + 0.04, hub_y - 0.75, hub_z + 0.44), (x + 0.08, hub_y - 0.10, hub_z + 0.36)], 0.026, 8), keep=TINY)
        for y in self.rollers:
            body.add("ZincAlloy", cylinder(0.10 * k, 0.06, 12), matrix((x, y, self.roller_z), (0, 90, 0)), SMALL)
            body.add("Gunmetal", cylinder(0.045 * k, 0.20, 8), matrix((x + 0.08, y, self.roller_z), (0, 90, 0)), SMALL)
        body.mirror(start)

    def arms(self):
        """Trailing arms, nodes Arm_0 and so on in the order of the wheel table, turning around their pivots."""
        out = []
        x, k = self.x + 0.04, self.size
        for index, wheel in enumerate(self.spec["wheels"]):
            side = 1 if wheel["pos"].x > 0 else -1
            y, z = wheel["pos"].y, wheel["pos"].z
            pivot = (y + self.reach, self.height)
            node = Node(f"Arm_{index}", at=(side * x, *pivot))
            node.add("ZincAlloy", slab(belt_outline([(y, z, 0.115 * k), (*pivot, 0.13 * k)], 5), x - 0.025, x + 0.045, 0.018, 1))
            node.add("Gunmetal", cylinder(0.075 * k, 0.10, 12, 0.01, 1), matrix((x + 0.01, *pivot), (0, 90, 0)), SMALL)
            node.add("Gunmetal", cylinder(0.06 * k, 0.36, 12, 0.01, 1), matrix((x + 0.19, y, z), (0, 90, 0)), SMALL)
            if side < 0:
                node.items = [(slot, piece.mirrored(), keep) for slot, piece, keep in node.items]
            out.append(node)
        return out
