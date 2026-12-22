# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Cockpit parts that both buggies use: a small racing wheel and round instruments."""

import numpy as np

from . import curves as C
from .mesher import axis_matrix, detail, front_plane, place

# The radius the wheel was drawn at; every other size is scaled from it.
DRAWN = 0.158


def steering_wheel(m, centre, tilt, radius, button, collar):
    """A thin rim on three drilled spokes with a horn button and a quick release collar. `tilt` points from the hub
    to the driver, `button` and `collar` are colours."""
    d = detail()
    k = radius / DRAWN
    centre, tilt = np.asarray(centre, dtype=float), np.asarray(tilt, dtype=float)
    m.ring(centre, tilt, radius, max(0.021 * k, 0.0175), "BlackPlastic")
    base = axis_matrix(centre - tilt * 0.022 * k, tilt, up=(0, 0, 1))
    for spoke in range(3):
        turn = base @ place(rz=np.degrees(np.pi / 2 + C.TAU * spoke / 3 + np.pi))
        holes = [C.circle(0.012 * k, 10, (x * k, 0)) for x in (0.06, 0.09, 0.118)] if d.level == 0 else []
        outline = np.array([(0.01, -0.024), (0.155, -0.017), (0.155, 0.017), (0.01, 0.024)]) * k
        m.plate(outline, 0.022, turn, "BrushedSteel", holes=holes, edge=0.004)
    m.lathe([(0.042 * k, -0.04 * k), (0.046 * k, 0.01 * k), (0.036 * k, 0.022 * k), (0.026 * k, 0.022 * k)], centre - tilt * 0.02 * k, tilt, "Gunmetal")
    m.lathe([(0.025 * k, 0), (0.025 * k, 0.012 * k), (0.015 * k, 0.02 * k), (0, 0.021 * k)], centre, tilt, "ColorPlastic", button)
    m.lathe([(0.036 * k, 0), (0.04 * k, 0.006 * k), (0.04 * k, 0.022 * k), (0.036 * k, 0.028 * k)], centre - tilt * 0.09 * k, tilt, "ColorPlastic", collar)


def gauge(m, at, r, turn, dial, needle):
    """An instrument on a panel that faces backwards: chrome ring, pale dial, ticks and a needle turned by `turn`."""
    at = np.asarray(at, dtype=float)
    x, _, z = at
    m.lathe([(r * 0.86, 0.0), (r, 0.0), (r, 0.02), (r * 0.93, 0.03), (r * 0.86, 0.02)], at, (0, -1, 0), "Chrome", closed=True)
    m.lathe([(r * 0.88, 0), (r * 0.88, 0.008)], at, (0, -1, 0), "ColorPlastic", dial)
    if detail().level > 0:
        return
    hand = front_plane(at[1] - 0.012) @ place((x, z, 0), rz=turn)
    m.plate([(-0.007, -0.012), (0.007, -0.012), (0.002, r * 0.7), (-0.002, r * 0.7)], 0.006, hand, "ColorPlastic", needle, edge=0)
    m.lathe([(0.012, 0), (0.01, 0.012), (0, 0.013)], at - (0, 0.008, 0), (0, -1, 0), "BlackPlastic")
    for k in range(9):
        a = np.radians(-40 + 260 * k / 8)
        tick = front_plane(at[1] - 0.0085) @ place((x + np.cos(a) * r * 0.72, z + np.sin(a) * r * 0.72, 0), rz=np.degrees(a))
        m.plate(C.rect(r * 0.16, 0.006), 0.004, tick, "BlackPlastic", edge=0)
