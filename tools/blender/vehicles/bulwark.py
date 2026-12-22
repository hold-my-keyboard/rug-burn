# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Bulwark: a heavy siege tank (Mini-Tank class), a castle on tracks.

Sloped armour plates with welds in their seams, a portcullis as the driver's window, battlements on turret,
bumper and skirts, a round tower for the commander, and a real matchstick as ditching beam.
`tools/game model vehicles/bulwark --preview` builds assets/models/vehicles/bulwark.glb. See `tank_studio` for the
preview options.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import toylib as tk  # noqa: E402

tk.start()

import bulwark_form as form  # noqa: E402
import bulwark_hull as hull  # noqa: E402
import bulwark_parts as parts  # noqa: E402
import bulwark_turret as turret  # noqa: E402
import bulwark_works as works  # noqa: E402
import tank_node  # noqa: E402
import tank_studio  # noqa: E402

CLOSE_UPS = {
    "gate": ((-2.2, 9.0, 4.2), (0, 3.2, 1.6), 75),
    "deck": ((-3.0, 5.4, 6.4), (0, 1.3, 2.3), 60),
    "tower": ((-5.4, 1.4, 5.4), (-1.0, -0.6, 3.1), 75),
    "launcher": ((4.6, 5.2, 4.6), (1.2, 0.6, 2.9), 90),
    "slot": ((-1.9, 6.4, 6.2), (0, -0.4, 2.9), 75),
    "engine": ((2.6, -8.0, 6.4), (0, -2.8, 2.2), 75),
    "stern": ((1.4, -9.6, 3.0), (0, -3.8, 1.5), 75),
    "flank": ((8.4, 4.4, 3.4), (2.2, 0.4, 1.5), 60),
    "tools": ((6.6, 1.6, 5.2), (2.2, 0.9, 1.8), 75),
    "chests": ((-6.8, 0.8, 5.0), (-2.2, 0.2, 1.8), 75),
    "corner": ((3.6, -9.0, 5.6), (1.7, -3.0, 2.1), 70),
    "gap": ((0.0, -14.0, 8.0), (-1.95, -1.6, 2.0), 190),
    "belly": ((-2.6, 4.0, -7.5), (0, 0, 0.7), 60),
    "topless": ((-1.8, 6.4, 6.4), (0, 1.7, 1.8), 75),
    "hoodless": ((1.8, -6.6, 6.6), (0, -2.75, 1.8), 75),
}


def main():
    body = hull.build()
    works.engine(body)
    works.cockpit(body)
    nodes = [
        body,
        turret.build(),
        parts.fender("Part_SideRight", 1),
        parts.fender("Part_SideLeft", -1),
        parts.topside(),
        parts.hood(),
        parts.front_bumper(),
        parts.rear_bumper(),
        parts.exhaust("Exhaust_0", -1),
        parts.exhaust("Exhaust_1", 1),
        hull.antenna(),
        *works.fans(),
        *form.GEAR.arms(),
    ]
    width, height, length = form.SPEC["size"]
    # The commander's head is all that looks out of the size box. Any gun stands higher than he does.
    tank_node.check(nodes, (width, height + 0.2, length))
    tank_node.finish(nodes, "vehicles/bulwark")
    if tk.wants_preview():
        tank_studio.shoot("bulwark", form.SPEC, CLOSE_UPS)


main()
