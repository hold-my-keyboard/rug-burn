# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Thimble: a chubby wind-up tin tank (Mini-Tank class).

Pressed, riveted and printed tin, a turret shaped like a sewing thimble, two big lamps for eyes, a smile of sight
slits, and a clockwork with a key that turns while it drives. `tools/game model vehicles/thimble --preview` builds
assets/models/vehicles/thimble.glb. See `tank_studio` for the preview options.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import toylib as tk  # noqa: E402

tk.start()

import tank_node  # noqa: E402
import tank_studio  # noqa: E402
import thimble_form as form  # noqa: E402
import thimble_hull as hull  # noqa: E402
import thimble_parts as parts  # noqa: E402
import thimble_turret as turret  # noqa: E402
import thimble_works as works  # noqa: E402

CLOSE_UPS = {
    "face": ((-1.6, 8.6, 2.2), (0, 3.3, 1.35), 75),
    "eye": ((-2.6, 6.2, 2.4), (-0.7, 3.4, 1.5), 85),
    "deck": ((-2.8, 5.0, 5.6), (0, 1.2, 2.0), 60),
    "key": ((2.6, -7.6, 3.6), (0, -3.0, 1.5), 75),
    "tailgate": ((0.4, -8.2, 2.2), (0, -3.2, 1.4), 80),
    "flank": ((6.4, 3.4, 2.4), (1.6, 0.2, 1.2), 60),
    "tip": ((3.9, 6.4, 1.9), (2.1, 3.5, 1.3), 110),
    "belly": ((-2.2, 3.4, -6.5), (0, 0, 0.7), 60),
    "hoodless": ((1.6, -5.2, 5.4), (0, -2.35, 1.6), 75),
    "topless": ((-1.6, 5.4, 5.4), (0, 1.9, 1.6), 75),
    "dome": ((-3.2, -4.2, 5.2), (0, -0.4, 2.6), 70),
    "slot": ((-1.6, 5.2, 4.6), (0, -0.3, 2.6), 80),
}


def main():
    body = hull.build()
    works.clockwork(body)
    works.seat(body)
    nodes = [
        body,
        turret.build(),
        parts.fender("Part_SideRight", 1),
        parts.fender("Part_SideLeft", -1),
        parts.topside(),
        parts.hood(),
        parts.bumper("Part_FrontBumper", 1, 0.66),
        parts.bumper("Part_RearBumper", -1, 0.61),
        parts.key(),
        parts.antenna(),
        *works.gears(),
        *hull.arms(),
    ]
    tank_node.check(nodes, form.SPEC["size"])
    tank_node.finish(nodes, "vehicles/thimble")
    if tk.wants_preview():
        tank_studio.shoot("thimble", form.SPEC, CLOSE_UPS)


main()
