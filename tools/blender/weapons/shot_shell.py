# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The high-explosive shell in flight. World size, origin in the middle, flies along +Y.

tools/game model weapons/shot_shell --preview
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import wparts  # noqa: E402
import wrig  # noqa: E402
import wview  # noqa: E402
from wlib import BACK, sector  # noqa: E402

R, BACK_END, SHOULDER = 0.27, -0.62, 0.0


def body(m):
    with m.at(rot=(-90, 0, 0)):  # built standing up, laid along the flight path
        r = R
        m.lathe("BrushedSteel", [(r * 0.62, BACK_END + 0.02), (r * 0.80, BACK_END), (r * 0.88, BACK_END + 0.05), (r * 0.98, -0.33),
                                 (r * 0.98, SHOULDER + 0.01)], sides=32, round=0.012, steps=1)
        # Copper band that bites into the barrel, with its grooves.
        m.gear("Copper", 30, r * 1.02, r * 1.065, 0.105, at=(0, 0, -0.41), axis="Z", fill=0.72, bevel=0.008)
        wparts.shell_nose(m, (wparts.SHELL_RED, "Brass"), r * 0.985, SHOULDER, sides=32)
        # Tracer in the base: the part the shooter sees.
        m.lathe("HotMetal", [(r * 0.5, 0.0), (r * 0.5, 0.02), (r * 0.3, 0.045)], at=(0, 0, BACK_END + 0.012), axis="-Z", sides=24)
        m.lathe("Brass", [(r * 0.5, BACK_END + 0.03), (r * 0.5, BACK_END - 0.02), (r * 0.64, BACK_END - 0.02), (r * 0.64, BACK_END + 0.03),
                          (r * 0.5, BACK_END + 0.03)], sides=24)
    # Black and cream quarters show that it spins.
    for half, y in ((0, -0.245), (1, -0.125)):
        for k in range(4):
            slot = "ColorPlastic#f3ead2" if (k + half) % 2 else "BlackPlastic"
            m.prism(slot, sector(R * 0.9, R * 1.012 + 1.2 * m.error, 90 * k + 45, 90 * k + 135, 8 if m.level < 2 else 3), 0.12,
                    at=(0, y, 0), rot=BACK)


wrig.start()
spin = wrig.empty("Spin_Z_Shell", (0, 0, 0))
wrig.node("Shell", body, spin)
wrig.report("shot_shell")
wrig.export("shot_shell")
wview.pictures("shot_shell")
