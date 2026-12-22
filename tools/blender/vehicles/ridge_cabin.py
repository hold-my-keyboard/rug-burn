# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Ridgeback: the cab. The doors are cut low, so floor, seats and dashboard are seen all the time."""

import numpy as np

import ridge_shape as r
import sculpt as sd
from crawler_fittings import harness, seat, seated_driver, steering_wheel
from crawler_kit import Kit

FLOOR = 1.95
SEAT = 1.92     # height the seats stand on: low enough for a helmet under the roof
SEAT_X = 0.52
# Light enough to be seen through tinted glass; black walls would turn the cab into a hole.
LINING, HIDE = "#7f7a6e", "#b07a45"
# A thin folded sheet crumples when it gets fewer triangles than this on the last level.
TUB_SHARES = (1.0, 0.4, 0.2, 0.12)


def glass():
    def panes(x, y, z):
        return np.maximum(np.abs(r.cab(x, y, z) + 0.034) - 0.013, r.windows(x, y, z, 0.025))

    def seals(x, y, z):
        ring = np.abs(r.windows(x, y, z)) - 0.02
        view = np.abs(np.maximum(sd.poly(y, z, r.DOOR_VIEW, 0.1), 0.8 - np.abs(x))) - 0.016
        ring = np.minimum(ring, np.maximum(view, 2.95 - z))
        return sd.both(ring, np.abs(r.cab(x, y, z) + 0.012) - 0.023, 0.008)

    lo, hi = (-1.4, -1.9, 2.75), (1.4, 1.4, 3.85)
    return [sd.carve(panes, lo, hi, "WindowTint", triangles=700, h=0.0135, label="glass"),
            sd.carve(seals, lo, hi, "BlackPlastic", triangles=1200, h=0.0135, label="window seals")]


def tub():
    """Ribbed floor, tunnel, toe board, firewall and the bulkhead behind the seats, one moulding."""

    def f(x, y, z):
        ax = np.abs(x)
        wall = 0.022
        ribs = 0.014 * sd.ramp(-0.35, 0.35, np.cos(x * 6.283 / 0.16))
        tunnel = sd.rod(x, y, z, (0.08, -1.2, 1.88), (0.02, 1.4, 2.16), 0.27, 0.33)
        pan = np.maximum(np.abs(z - FLOOR - ribs) - wall, -tunnel)
        pan = sd.join(pan, np.maximum(np.abs(tunnel) - wall, FLOOR - 0.02 - z), 0.05)
        toe = np.maximum(np.abs((y - 1.0) * 0.8 - (z - 2.2) * 0.6) - wall, np.maximum(np.maximum(1.94 - z, z - 2.33), -tunnel))
        pan = sd.join(pan, toe, 0.04)
        fire = np.maximum(np.maximum(np.abs(y - 1.1) - wall, 2.26 - z), np.maximum(z - 2.86, -tunnel))
        pan = sd.join(pan, fire, 0.05)
        back = np.maximum(np.abs(y + 1.58) - wall, np.maximum(z - 2.95, 1.93 - z))
        shelf = np.maximum(np.abs(z - 2.93) - wall, np.maximum(y + 1.56, -1.8 - y))
        pan = sd.join(pan, sd.join(back, shelf, 0.04), 0.05)
        box = sd.box(ax, y, z, (SEAT_X, -0.2, SEAT + 0.08), (0.5, 0.62, 0.24), 0.05)
        pan = sd.join(pan, box, 0.04)
        # The rear wheel wells: the moulding steps in around them and closes the cab.
        a = r.arches(y, z)
        pan = np.maximum(pan, -np.maximum(a - 0.02, 0.7 - ax))
        well = np.maximum(np.abs(a - 0.034) - 0.018, np.maximum(0.684 - ax, np.maximum(y, -1.78 - y)))
        cheek = np.maximum(np.abs(ax - 0.7) - 0.018, np.maximum(a - 0.05, np.maximum(np.maximum(y, -1.6 - y), 1.92 - z)))
        pan = sd.join(pan, sd.join(well, cheek, 0.03), 0.0)
        # Nothing behind the bulkhead: there the rear axle comes up.
        pan = np.maximum(pan, -np.maximum(np.maximum(y + 1.605, z - 2.8), ax - 0.69))
        inside = np.minimum(r.lower(x, y, z, r.WALL * 0.6), np.maximum(r.cab(x, y, z, r.WALL * 0.6), 2.75 - z))
        return np.maximum(np.maximum(pan, inside), np.abs(y + 0.2) - 1.62)

    return sd.carve(f, (-1.4, -1.85, 1.8), (1.4, 1.35, 3.1), "ColorPlastic", LINING, triangles=1450, h=0.018, sym=False, label="cabin tub",
                    shares=TUB_SHARES)


def fittings():
    k = Kit()
    # Upright dashboard with a grab bar, instrument pod, screen, switches and two dials.
    k.loft([[(x, 1.16, 2.92), (x, 0.96, 2.94), (x, 0.88, 2.88), (x, 0.9, 2.62), (x, 1.1, 2.52)] for x in (-1.08, -0.4, 0.4, 1.08)], "BlackPlastic")
    k.box((-0.5, 0.92, 2.95), (0.5, 0.18, 0.12), "BlackPlastic", bevel=0.035)
    for x, q in ((-0.62, 0.06), (-0.4, 0.06)):
        k.lathe([(q, 0), (q, 0.03), (q * 0.82, 0.03), (q * 0.8, 0.01), (0, 0.01)], "Chrome", (x, 0.875, 2.84), "-Y", sides=16)
        k.box((x, 0.856, 2.85), (0.012, 0.006, q), "ColorPlastic", "#ff5a1e", bevel=0, turn=(0, 35, 0))
    k.box((0.02, 0.88, 2.82), (0.34, 0.04, 0.2), "BlackPlastic", bevel=0.015)
    k.box((0.02, 0.857, 2.82), (0.29, 0.01, 0.15), "ColorPlastic", "#7fc4e8", bevel=0.003)
    for i in range(5):
        k.box((-0.1 + 0.06 * i, 0.872, 2.68), (0.04, 0.03, 0.035), "ColorPlastic", ("#d8232c", "#f2c21a", "#3fa34d", "#f2efe8", "#f2efe8")[i],
              bevel=0.006)
    k.tube([(0.38, 0.9, 2.84), (0.38, 0.8, 2.84), (0.86, 0.8, 2.84), (0.86, 0.9, 2.84)], 0.022, "TrimPaint", radius=0.05, sides=8)
    hub, tilt = (-SEAT_X, 0.5, 2.98), 53
    steering_wheel(k, hub, tilt)
    k.rod(hub, (-SEAT_X, 0.98, 2.64), 0.03, "BlackPlastic", sides=8)
    seated_driver(k, -SEAT_X, SEAT, hub, tilt, feet=[(-0.66, 0.56, FLOOR + 0.03), (-0.4, 0.56, FLOOR + 0.03)], turn=-6.0,
                  suit="ColorPlastic#5f6f3a", glove="ColorPlastic#d8702a")
    # Three levers on the tunnel: gears, range, lockers.
    for x, y, top, knob in ((0.02, 0.42, 2.72, "#f2efe8"), (0.16, 0.3, 2.6, "#d8232c"), (0.16, 0.44, 2.6, "#f2c21a")):
        k.tube([(x, y, 2.3), (x, y - 0.03, top - 0.12), (x, y - 0.08, top)], 0.016, "Chrome", sides=8, radius=0.08)
        k.ball((x, y - 0.08, top + 0.02), 0.042, "ColorPlastic", knob, sides=10)
    # Sill under the doors.
    k.box((1.15, 0.2, 1.905), (0.12, 1.5, 0.05), "BlackPlastic", bevel=0.012, sym=True)
    for i in range(3):
        k.box((-0.68 + i * 0.16, 0.78, 2.16), (0.09, 0.02, 0.14), "BrushedSteel", bevel=0.006, turn=(-35, 0, 0))
    harness(k, SEAT_X, SEAT, "#1f8fe8")
    # Kit behind the seats: duffel bag, ammo can, extinguisher.
    k.rod((-0.66, -1.24, 2.14), (-0.02, -1.24, 2.14), 0.17, "ColorPlastic", "#5a6b3c", sides=14, edge=0.05)
    for x in (-0.52, -0.16):
        k.lathe([(0.165, -0.03), (0.182, -0.03), (0.182, 0.03), (0.165, 0.03)], "BlackPlastic", (x, -1.24, 2.14), "X", sides=14, cap=False)
    k.box((0.44, -1.24, 2.12), (0.34, 0.5, 0.3), "ColorPlastic", "#7a8450", bevel=0.03)
    k.box((0.44, -1.24, 2.285), (0.36, 0.52, 0.05), "ColorPlastic", "#6b7446", bevel=0.015)
    k.tube([(0.44, -1.38, 2.31), (0.44, -1.36, 2.37), (0.44, -1.12, 2.37), (0.44, -1.1, 2.31)], 0.014, "Gunmetal", radius=0.03, sides=6)
    k.rod((0.24, -0.78, 2.14), (0.24, -0.78, 2.48), 0.07, "ColorPlastic", "#d8232c", sides=16, edge=0.03)
    k.rod((0.24, -0.78, 2.48), (0.24, -0.78, 2.56), 0.03, "BlackPlastic", sides=10)
    return k


def build():
    one = seat(HIDE, SEAT)
    out = [*glass(), tub(), fittings()]
    for x in (-SEAT_X, SEAT_X):
        m = np.eye(4)
        m[0, 3] = x
        out.append(one.moved(m))
    return out
