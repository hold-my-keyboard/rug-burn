# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""A nail from the gatling. World size, origin in the middle, flies along +Y.

tools/game model weapons/shot_nail --preview
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import wrig  # noqa: E402
import wview  # noqa: E402


def nail(m):
    m.lathe("ZincAlloy", [(0.0, -0.45), (0.115, -0.45), (0.12, -0.415), (0.045, -0.385), (0.045, 0.32), (0.034, 0.36), (0.004, 0.47)],
            axis="Y", sides=14, round=0.006, steps=1)
    # Grip rings below the head, as on any wire nail.
    for k in range(4):
        y = -0.32 + 0.05 * k
        m.lathe("BrushedSteel", [(0.044, y), (0.053, y + 0.014), (0.044, y + 0.028)], axis="Y", sides=14)


wrig.start()
wrig.node("Nail", nail)
wrig.report("shot_nail")
wrig.export("shot_nail")
wview.pictures("shot_nail")
