# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The lines of Nightshift: a low wedge with round shoulders, a glassy cabin and a short, high tail.

Only formulas. Change a number here and panels, glass and trim follow. y forward, z up, x to the side.
"""

import numpy as np

import toylib as tk
from muscle_surface import Block, Line, Rows, Weld, ramp, rows, step

C = tk.contract("nightshift")
FRONT, REAR = C["wheels"][1]["pos"], C["wheels"][3]["pos"]
ARCH_FRONT = (FRONT.y, FRONT.z + 0.015, 0.625)
ARCH_REAR = (REAR.y, REAR.z + 0.015, 0.650)

SHEET = 0.06

# A stripped cabin in bare grey paint: light enough to be seen through tinted windows.
BARE = ("ColorPlastic", "#a4abb3")
GREY = ("ColorPlastic", "#6b737c")

# Seen from the side. The fenders stand higher than the hood, as on a car that was built around its tyres.
shoulder = Line(
    [(-3.5, 1.33), (-2.8, 1.40), (-2.0, 1.435), (-1.1, 1.375), (0.3, 1.335), (1.3, 1.345), (2.1, 1.365), (2.9, 1.20), (3.5, 1.02)],
    [0.5, 0.6, 0.6, 0.8, 0.6, 0.6, 0.6],
)
middle = Line(
    [(-3.5, 1.35), (-2.7, 1.375), (-1.7, 1.385), (0.8, 1.385), (1.5, 1.355), (2.4, 1.245), (3.0, 1.135), (3.5, 1.02)],
    [0.5, 0.8, 0.8, 0.5, 0.7, 0.5],
)
sill = Line([(-3.5, 0.50), (-2.9, 0.43), (-2.0, 0.41), (2.0, 0.40), (3.5, 0.40)], 0.5)
crease = Line([(-3.5, 1.02), (-1.0, 0.98), (1.5, 0.92), (3.5, 0.84)], 1.0)
# Seen from above.
waist = Line(
    [(-3.5, 1.30), (-2.9, 1.40), (-2.0, 1.43), (-0.9, 1.375), (0.3, 1.355), (1.3, 1.385), (2.2, 1.415), (3.0, 1.36), (3.5, 1.23)],
    [0.5, 0.6, 0.7, 0.8, 0.7, 0.6, 0.6, 0.5],
)


def side(y, z):
    zc = crease(y)
    up, down = ramp(z - zc, 0.13), ramp(zc - z, 0.13)
    return waist(y) - 0.10 * up - 0.34 * up * up - 0.02 * down - 0.16 * down * down


def top(x, y):
    zs, zm = shoulder(y), middle(y)
    q = np.clip(np.abs(x) / side(y, zs), 0.0, 1.3)
    # The hood sinks between the fenders and rises again in the middle.
    valley = 0.022 * step(y - 1.7, 0.4) * 4 * q**2 * (1 - np.minimum(q, 1.0) ** 2)
    return zm + (zs - zm) * q**2.4 - valley


def nose(x, z):
    return 3.40 - 0.16 * (x / 1.3) ** 2 - 0.06 * (x / 1.3) ** 4 - 0.50 * ramp(z - 0.90, 0.2)


def tail(x, z):
    return -3.36 + 0.09 * (x / 1.3) ** 2 + 0.05 * (x / 1.3) ** 4 + 0.10 * ramp(0.90 - z, 0.25)


body = Block(
    side, top, lambda x, y: sill(y), nose, tail,
    {
        "side": lambda x, y, z: 0.17 + 0.05 * step(y - 2.9, 0.4) + 0.02 * step(-2.9 - y, 0.4),
        "top": 0.15, "bottom": 0.09, "nose": lambda x, y, z: 0.24, "tail": 0.17,
    },
    power=2.4,
)

# ---------------------------------------------------------------------------------------------
# The cabin

BELT = 1.375
cabin_width = Line([(-2.5, 0.96), (-1.6, 1.10), (-0.4, 1.155), (0.8, 1.13), (1.6, 1.04)], 0.7)
roof = Line([(-2.6, 1.205), (-1.10, 1.775), (-0.35, 1.832), (0.45, 1.795), (1.3, 1.62)], [0.5, 0.55, 0.45])


def cabin_side(y, z):
    up = z - BELT
    return cabin_width(y) - 0.36 * up - 0.30 * ramp(up, 0.1) ** 2


def cabin_top(x, y):
    # The crown flattens towards the tail, so that the roof still stands above the deck where it ends.
    q = x / 0.92
    return roof(y) - (0.050 * q**2 + 0.030 * q**4) * (-0.1 + 1.1 * step(y + 1.45, 0.5))


def windshield(x, z):
    return 1.46 - 1.95 * (z - BELT) - 0.45 * ramp(z - BELT, 0.1) ** 2 - 0.20 * x**2 - 0.07 * x**4


def rear_edge(x, z):
    return -2.02 + 0.25 * (z - BELT) + 0.06 * x**2


cabin = Block(
    cabin_side, cabin_top, lambda x, y: 0.0 * x + 1.05, windshield, rear_edge,
    {"side": 0.12, "top": 0.10, "bottom": 0.05, "nose": 0.12, "tail": 0.05},
    power=2.4,
)

form = Weld(body, cabin, 0.07)

EDGE = [0.04, 0.085, 0.14]
GRID = Rows(
    cabin_x=rows(1.12, 0.13, (), [0.03, 0.07, 0.12]),
    wing_x=rows(0.30, 0.08, [0.03, 0.07], [0.04, 0.085, 0.13]),
    nose_y=rows(2.0, 0.14, [0.03, 0.07], [0.04, 0.09, 0.15, 0.22]),
    cabin_y=rows(3.1, 0.14, [0.03, 0.07], [0.03, 0.08, 0.14]),
    tail_y=rows(1.35, 0.13, [0.04, 0.09, 0.16], [0.03, 0.07]),
    side_z=rows(0.92, 0.09, [0.03, 0.065, 0.105], EDGE),
    cabin_z=rows(0.42, 0.08, [0.03, 0.07], [0.03, 0.07, 0.11]),
)
COARSE = Rows(
    cabin_x=rows(1.12, 0.3, (), [0.06]),
    wing_x=rows(0.30, 0.2, (), [0.07]),
    nose_y=rows(2.0, 0.3, (), [0.08]),
    cabin_y=rows(3.1, 0.32, (), [0.08]),
    tail_y=rows(1.35, 0.3, [0.08], ()),
    side_z=rows(0.92, 0.2, [0.06], [0.07]),
    cabin_z=rows(0.42, 0.2, (), [0.06]),
)
