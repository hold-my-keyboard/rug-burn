# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Big Gulch: what is behind the windows. Floor, firewall, seats, dashboard, wheel, cage, glass."""

import numpy as np

import gulch_shape as g
import sculpt as sd
from crawler_fittings import harness, seat, seated_driver, steering_wheel
from crawler_kit import Kit

SEAT = 2.34     # height the seats stand on: the helmet is in the middle of the windows
SEAT_X = 0.52
# Light enough to be seen through tinted glass; black walls would turn the cab into a hole.
LINING, LEATHER = "#8d8675", "#96592f"
# A thin folded sheet crumples when it gets fewer triangles than this on the last level.
TUB_SHARES = (1.0, 0.4, 0.2, 0.12)

def glass():
    """Panes that follow the curve of the cab, and the rubber seals around every opening."""

    def panes(x, y, z):
        f = np.abs(g.cab(x, y, z) + 0.036) - 0.013
        f = np.maximum(f, g.windows(x, y, z, 0.025))
        door = np.maximum(sd.poly(y, z, g.DOOR_WINDOW, 0.07) - 0.05, 0.7 - np.abs(x))
        # The door glass is wound down, only its upper edge shows.
        return np.maximum(f, -np.maximum(door, 3.42 + 0.06 * (y + 0.7) - z))

    def seals(x, y, z):
        ring = np.abs(g.windows(x, y, z)) - 0.02
        return sd.both(ring, np.abs(g.cab(x, y, z) + 0.012) - 0.024, 0.01)

    lo, hi = (-1.4, -1.3, 3.2), (1.4, 1.6, 4.2)
    return [sd.carve(panes, lo, hi, "WindowTint", triangles=900, h=0.0125, label="glass"),
            sd.carve(seals, lo, hi, "BlackPlastic", triangles=1300, h=0.0125, label="window seals")]


def tub():
    """Floor pan with gearbox tunnel, toe board, firewall and back panel in one moulding."""

    def f(x, y, z):
        ax = np.abs(x)
        wall = 0.022
        floor = np.abs(z - 2.235 - 0.02 * sd.ramp(0.0, 0.02, np.abs(ax - 0.62) - 0.4)) - wall
        tunnel = sd.rod(x, y, z, (0, -0.4, 1.98), (0, 1.5, 2.6), 0.27, 0.36)
        pan = np.maximum(floor, -tunnel)
        hump = np.maximum(np.abs(tunnel) - wall, 2.215 - z)
        pan = sd.join(pan, hump, 0.05)
        toe = np.abs((y - 1.1) * 0.8 + (z - 2.5) * -0.6 + 0.0) - wall
        toe = np.maximum(np.maximum(toe, 2.22 - z), np.maximum(-tunnel, z - 2.62))
        pan = sd.join(pan, toe, 0.04)
        wallf = np.maximum(np.maximum(np.abs(y - 1.2) - wall, 2.55 - z), z - 3.47)
        pan = sd.join(pan, np.maximum(wallf, -tunnel), 0.05)
        back = np.maximum(np.maximum(np.abs(y + 0.92) - wall, z - 3.42), 2.22 - z)
        ribs = np.maximum(np.maximum(np.abs(np.abs(ax - 0.5) - 0.2) - 0.025, np.abs(y + 0.95) - 0.02), np.abs(z - 2.8) - 0.42)
        pan = sd.join(pan, sd.join(back, ribs, 0.02), 0.05)
        inside = np.minimum(g.lower(x, y, z, g.WALL * 0.6), np.maximum(g.cab(x, y, z, g.WALL * 0.6), 3.1 - z))
        return np.maximum(np.maximum(pan, inside), np.abs(y - 0.13) - 1.1)

    return sd.carve(f, (-1.5, -1.05, 2.1), (1.5, 1.35, 3.6), "ColorPlastic", LINING, triangles=1400, h=0.018, label="cabin tub",
                    shares=TUB_SHARES)


def fittings():
    k = Kit()
    # Dashboard: padded bar, instrument hood, three dials, switches, glove box line.
    k.loft([[(x, 1.16, 3.42), (x, 0.96, 3.45), (x, 0.9, 3.38), (x, 0.92, 3.2), (x, 1.16, 3.12)] for x in (-1.1, -0.4, 0.4, 1.1)],
           "BlackPlastic")
    k.box((-0.5, 0.93, 3.44), (0.56, 0.2, 0.1), "BlackPlastic", bevel=0.03)
    for i, r in ((-0.68, 0.055), (-0.5, 0.07), (-0.32, 0.055)):
        k.lathe([(r, 0), (r, 0.03), (r * 0.82, 0.03), (r * 0.8, 0.01), (0, 0.01)], "Chrome", (i, 0.9, 3.33), "-Y", sides=16)
        k.box((i, 0.88, 3.34), (0.012, 0.006, r * 1.1), "ColorPlastic", "#ff5a1e", bevel=0, turn=(0, 40, 0))
    for i in range(4):
        k.rod((0.0 + i * 0.09, 0.91, 3.3), (0.0 + i * 0.09, 0.86, 3.32), 0.016, "Chrome", sides=8)
    # Steering wheel on the left, column, gear lever with a ball knob, pedals.
    hub, tilt = (-SEAT_X, 0.46, 3.33), 55
    steering_wheel(k, hub, tilt)
    k.rod(hub, (-SEAT_X, 1.0, 2.98), 0.03, "BlackPlastic", sides=8)
    seated_driver(k, -SEAT_X, SEAT, hub, tilt, turn=6.0, suit="ColorPlastic#27466f", glove="ColorPlastic#b98146")
    k.tube([(0.02, 0.45, 2.5), (0.02, 0.4, 2.85), (0.0, 0.3, 3.05)], 0.018, "Chrome", sides=8, radius=0.1)
    k.ball((0.0, 0.3, 3.08), 0.05, "ColorPlastic", "#f2efe8", sides=12)
    for i in range(3):
        k.box((-0.68 + i * 0.16, 0.86, 2.52), (0.09, 0.02, 0.14), "BrushedSteel", bevel=0.006, turn=(-35, 0, 0))
    # Belts on the empty seat, a fire extinguisher and a roll cage in the accent colour.
    harness(k, SEAT_X, SEAT, "#c8232c")
    k.rod((0.24, -0.72, 2.3), (0.24, -0.72, 2.66), 0.075, "ColorPlastic", "#d8232c", sides=16, edge=0.03)
    k.rod((0.24, -0.72, 2.66), (0.24, -0.72, 2.74), 0.03, "BlackPlastic", sides=10)
    cage = "TrimPaint"
    k.tube([(1.08, -0.76, 2.26), (1.08, -0.78, 3.3), (0.92, -0.76, 4.06), (-0.92, -0.76, 4.06), (-1.08, -0.78, 3.3),
            (-1.08, -0.76, 2.26)], 0.042, cage, radius=0.16, sides=10)
    k.tube([(0.9, -0.76, 4.05), (0.88, 0.74, 4.05), (1.03, 1.12, 3.5), (1.05, 1.14, 2.3)], 0.038, cage, radius=0.16, sides=10, sym=True)
    k.rod((-0.88, 0.72, 4.04), (0.88, 0.72, 4.04), 0.034, cage, sides=10)
    k.rod((-1.06, -0.78, 3.0), (1.06, -0.78, 3.0), 0.034, cage, sides=10)
    k.rod((-1.04, -0.77, 2.4), (0.9, -0.77, 3.98), 0.03, cage, sides=8)
    return k


def build():
    one = seat(LEATHER, SEAT)
    out = [*glass(), tub(), fittings()]
    for x in (-SEAT_X, SEAT_X):
        m = np.eye(4)
        m[0, 3] = x
        out.append(one.moved(m))
    return out
