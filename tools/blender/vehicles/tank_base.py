# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The underside every tank toy has: a flat base plate with ribs, raised letters, two rivets and a peg hole."""

import math

from tank_bits import letters
from tank_geo import cylinder, lathe, matrix, pipe, rrect
from tank_node import LARGE, SMALL, TINY
from tank_surf import Plateau, Rib, panel, plane


def base_plate(body, half, front, rear, z, name, line, note):
    """Closes the bottom at height `z` between `rear` and `front`, `half` wide on both sides. `name` is the
    shell, `line` and `note` the small print."""
    reach, middle = (front - rear) / 2, (front + rear) / 2
    floor = plane((0, middle, z), (-1, 0, 0), (0, 1, 0))  # looks down
    feats = [Rib(rrect(half - 0.145, reach - 0.16, 0.16, 5), 0.04, 0.025, closed=True, step=3)]
    feats += [Rib([(-half * 0.69, y * reach), (half * 0.69, y * reach)], 0.05, 0.03, step=3) for y in (-0.82, -0.40, 0.40, 0.82)]
    sign = [(x, y - 0.61 * reach) for x, y in rrect(half * 0.66, reach * 0.126, 0.1, 3)]
    feats.append(Plateau(sign, 0.03, 0.05, step=3))
    windows = [[(x + sx * half * 0.56, y + 0.61 * reach) for x, y in rrect(0.09, reach * 0.12, 0.09, 4)] for sx in (-1, 1)]
    body.sheet(panel(floor, rrect(half, reach, 0.22, 5), 0.05, 0.02, holes=windows, feats=feats, slot="ZincAlloy"), keep=LARGE)

    def lying(y, deeper=0.0):
        return matrix((0, middle + y * reach, z - deeper), (0, 180, 0))

    size = half * 0.245
    body.add("ZincAlloy", letters("RUG BURN", size * 0.8, 0.022, 0.0, fine=2), lying(0.147), TINY)
    body.add("ZincAlloy", letters("1:64", size, 0.022, 0.0, fine=3), lying(0.007), TINY)
    body.add("ZincAlloy", letters(name, size, 0.022, 0.0, fine=3), lying(-0.147), TINY)
    body.add("ZincAlloy", letters(line, size * 0.46, 0.018, 0.0), lying(-0.58, 0.03), TINY)
    body.add("ZincAlloy", letters(note, size * 0.34, 0.018, 0.0), lying(-0.665, 0.03), TINY)
    # The two rivets that hold body and base together.
    head = [(0.17, -0.03), (0.17, 0.02), (0.14, 0.055), (0.07, 0.065), (0.05, 0.035), (0, 0.03)]
    for y in (-0.287, 0.287):
        body.add("ZincAlloy", lathe(head, 28, angle=50), matrix((0, middle + y * reach, z), (180, 0, 0)), SMALL)
    peg = middle + 0.61 * reach
    body.add("InteriorDark", cylinder(0.13, 0.04, 24), (0, peg, z - 0.005), TINY)
    body.add("ZincAlloy", pipe(0.19, 0.13, 0.06, 28, 0.012), (0, peg, z - 0.015), SMALL)


def around(count, radius, start=0.0):
    """Evenly spaced points on a circle."""
    return [(radius * math.cos(start + math.tau * k / count), radius * math.sin(start + math.tau * k / count)) for k in range(count)]
