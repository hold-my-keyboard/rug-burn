# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The saw blade in flight: rolls upright along +Y. World size, origin at the hub.

tools/game model weapons/shot_saw --preview
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import wlib  # noqa: E402
import wparts  # noqa: E402
import wrig  # noqa: E402
import wview  # noqa: E402

RADIUS, TEETH = 1.1, 18  # core_sim's SAW_RADIUS


def blade(m):
    wparts.saw_blade(m, RADIUS, 0.12, axis="-X", teeth=TEETH, hole=True)
    with m.at(axis="-X"):
        # Hard-metal tips: they catch the light one after the other while the blade rolls.
        for k in range(TEETH):
            a = 360 * k / TEETH
            with m.at(rot=(0, 0, a)):
                m.prism("Brass", [(RADIUS * 0.925, -0.014), (RADIUS * 1.004, -0.006), (RADIUS * 0.99, 0.045), (RADIUS * 0.92, 0.035)],
                        0.148)
        for side in (1, -1):
            m.ring_of(lambda p, s=side: m.rivet("Brass", p, "Z" if s > 0 else "-Z", 0.034, 0.024), (0, 0, side * 0.066), "Z", 0.40, 3, 54)
        m.lathe("Brass", [(0.128, -0.075), (0.19, -0.075), (0.19, 0.075), (0.128, 0.075), (0.128, -0.075)], sides=24, round=0.01, steps=1)


wrig.start()
spin = wrig.empty("Spin_X_Blade", (0, 0, 0))
wrig.node("Blade", blade, spin)
wrig.report("shot_saw")
wrig.export("shot_saw")
wview.pictures("shot_saw")
