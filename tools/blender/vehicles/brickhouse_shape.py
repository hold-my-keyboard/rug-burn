# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The lines of Brickhouse: long hood, short deck, hips over the rear wheels, a roof that runs into the deck.

Only formulas. Change a number here and body, doors, glass and trim follow. y forward, z up, x to the side.
"""

import numpy as np

import toylib as tk
from muscle_surface import Block, Line, Rows, Weld, ramp, rows, step

C = tk.contract("brickhouse")
FRONT, REAR = C["wheels"][1]["pos"], C["wheels"][3]["pos"]
# Wheel arches: centre (y, z) and radius. The gap is what a die-cast needs to look planted but not stuck.
ARCH_FRONT = (FRONT.y, FRONT.z + 0.01, 0.665)
ARCH_REAR = (REAR.y, REAR.z + 0.01, 0.725)

SHEET = 0.06  # thickness of the casting

# Colours of the cabin. All rather pale, because that is what is seen through tinted windows.
HEADLINER = ("ColorPlastic", "#b9a988")
VINYL = ("ColorPlastic", "#d8c6a0")
SADDLE = ("ColorPlastic", "#93653d")
BROWN = ("ColorPlastic", "#5b3b26")

# Seen from the side.
shoulder = Line(
    [(-3.6, 1.44), (-2.9, 1.505), (-2.0, 1.53), (-1.0, 1.445), (0.2, 1.405), (2.2, 1.405), (3.1, 1.345), (3.6, 1.275)],
    [0.5, 0.7, 0.6, 0.6, 0.8, 0.5],
)
middle = Line(
    [(-3.6, 1.41), (-2.6, 1.425), (-1.6, 1.46), (0.6, 1.47), (1.2, 1.455), (2.4, 1.405), (3.2, 1.335), (3.6, 1.285)],
    [0.6, 0.6, 0.5, 0.5, 0.8, 0.5],
)
sill = Line([(-3.6, 0.62), (-3.05, 0.49), (-2.0, 0.455), (2.4, 0.455), (3.1, 0.48), (3.6, 0.58)], 0.4)
crease = Line([(-3.6, 1.14), (-2.1, 1.11), (0.0, 1.00), (2.2, 1.00), (3.6, 0.97)], 0.8)
# Seen from above.
waist = Line(
    [(-3.6, 1.43), (-3.0, 1.505), (-2.1, 1.54), (-1.0, 1.465), (0.0, 1.42), (1.2, 1.455), (2.25, 1.51), (3.1, 1.485), (3.6, 1.42)],
    [0.5, 0.5, 0.7, 0.7, 0.7, 0.6, 0.6, 0.5],
)
bulge_width = Line([(1.0, 0.60), (3.3, 0.40)])
BULGE_FRONT = 2.99  # y where the power bulge runs out


def flare(y, z):
    """The sheet swells towards each wheel arch."""
    out = 0.0
    for (ay, az, r), high in ((ARCH_FRONT, 0.026), (ARCH_REAR, 0.02)):
        d = np.maximum(np.sqrt((y - ay) ** 2 + (z - az) ** 2) - r, 0.0)
        out = out + high / (1.0 + (d / 0.30) ** 2) ** 2
    return out


def side(y, z):
    zc = crease(y)
    up, down = ramp(z - zc, 0.11), ramp(zc - z, 0.11)
    return waist(y) - 0.10 * up - 0.28 * up * up - 0.03 * down - 0.24 * down * down + flare(y, z)


def top(x, y):
    zs, zm = shoulder(y), middle(y)
    q = np.clip(np.abs(x) / side(y, zs), 0.0, 1.3)
    valley = 0.028 * step(y - 1.6, 0.4) * 4 * q**2 * (1 - np.minimum(q, 1.0) ** 2)
    return zm + (zs - zm) * q**3 - valley


def hood_top(x, y):
    """The hood alone carries the power bulge. It grows from the nose towards the windshield."""
    grow = 0.03 + 0.07 * step(2.3 - y, 0.9)
    return top(x, y) + grow * step(bulge_width(y) - np.abs(x), 0.075) * step(BULGE_FRONT - y, 0.19)


def nose(x, z):
    low = ramp(1.12 - z, 0.25)
    return 3.50 - 0.085 * (x / 1.4) ** 2 - 0.12 * low


def tail(x, z):
    low = ramp(1.10 - z, 0.25)
    return -3.50 + 0.07 * (x / 1.4) ** 2 + 0.14 * low


body = Block(
    side, top, lambda x, y: sill(y), nose, tail,
    {
        "side": lambda x, y, z: 0.10 + 0.08 * step(y - 3.1, 0.4) + 0.04 * step(-3.1 - y, 0.4),
        "top": 0.10, "bottom": 0.10, "nose": 0.30, "tail": 0.16,
    },
)

# ---------------------------------------------------------------------------------------------
# The cabin

BELT = 1.44
cabin_width = Line([(-2.8, 0.92), (-1.7, 1.10), (-0.4, 1.165), (0.7, 1.14), (1.3, 1.08)], 0.7)
roof = Line([(-2.9, 1.29), (-1.22, 1.885), (-0.35, 1.940), (0.42, 1.895), (1.2, 1.72)], [0.6, 0.5, 0.35])


def cabin_side(y, z):
    up = z - BELT
    return cabin_width(y) - 0.30 * up - 0.24 * ramp(up, 0.1) ** 2


def cabin_top(x, y):
    # Crowned over the seats, hollow towards the deck: the roof ends in two sails beside the rear window.
    q = x / 0.95
    crown = -0.25 + 1.25 * step(y + 1.60, 0.45)
    return roof(y) - (0.045 * q**2 + 0.025 * q**4) * crown


def windshield(x, z):
    return 1.05 - 1.42 * (z - BELT) - 0.15 * x**2 - 0.05 * x**4


def rear_edge(x, z):
    return -2.32 + 0.25 * (z - BELT) + 0.03 * x**2


cabin = Block(
    cabin_side, cabin_top, lambda x, y: 0.0 * x + 1.10, windshield, rear_edge,
    {"side": 0.10, "top": 0.09, "bottom": 0.05, "nose": 0.10, "tail": 0.06},
)

form = Weld(body, cabin, 0.06)
hood = Block(
    side, hood_top, lambda x, y: sill(y), nose, tail,
    {"side": 0.10, "top": 0.10, "bottom": 0.10, "nose": 0.30, "tail": 0.16},
)

# Where the grid lines of the skin run. Rows are packed where the sheets bend into each other.
EDGE = [0.03, 0.065, 0.105]
GRID = Rows(
    cabin_x=rows(1.14, 0.16, (), [0.025, 0.06, 0.1]),
    wing_x=rows(0.32, 0.09, [0.025, 0.06], EDGE),
    nose_y=rows(2.6, 0.17, [0.03, 0.07], [0.03, 0.08, 0.15, 0.23, 0.32]),
    cabin_y=rows(3.2, 0.18, [0.03, 0.07], [0.03, 0.08, 0.14]),
    tail_y=rows(1.15, 0.14, [0.03, 0.08, 0.15], [0.03, 0.07]),
    side_z=rows(0.95, 0.09, EDGE, EDGE),
    cabin_z=rows(0.45, 0.08, [0.03, 0.065], [0.03, 0.065, 0.1]),
)
# The inner side of the casting.
COARSE = Rows(
    cabin_x=rows(1.14, 0.3, (), [0.05]),
    wing_x=rows(0.32, 0.2, (), [0.05]),
    nose_y=rows(2.6, 0.32, (), [0.08, 0.2]),
    cabin_y=rows(3.2, 0.32, (), [0.08]),
    tail_y=rows(1.15, 0.3, [0.08], ()),
    side_z=rows(0.95, 0.2, [0.06], [0.06]),
    cabin_z=rows(0.45, 0.2, (), [0.05]),
)
