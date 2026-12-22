# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Big Gulch: the outer form of the pickup as distance fields. Everything else is measured from here.

All fields are even in x. Lengths run along y (nose at +y), heights along z, in centimetres.
"""

import numpy as np

import sculpt as sd

WHEEL_Y, HUB_Z = 2.35, 1.35
ROCKER = 2.15          # lower edge of the doors
RAIL = 3.25            # top of the bed sides and the belt line of the cab
WALL = 0.065           # thickness of all pressed panels
ARCH = (1.55, 1.42)    # height of the centre and radius of the wheel openings
NOSE, TAIL = 3.43, -3.42
CAB_BACK, BED_FRONT = -1.0, -1.24
FLOOR = 2.80           # load bed
HOOD_HALF, HOOD_BACK, HOOD_FRONT = 0.93, 1.46, 3.24
SIDE_REAR = -3.17      # where the loose rear fender ends and the corner post begins
MOUNT = (0.0, 0.25, 4.28)

_width_z = sd.curve([(2.05, 1.235), (2.3, 1.315), (2.7, 1.365), (3.0, 1.362), (3.35, 1.32)])
_width_y = sd.curve([(-3.5, -0.055), (-2.6, -0.012), (-1.0, 0.0), (1.2, 0.0), (2.3, -0.012), (3.0, -0.055), (3.5, -0.16)])
_hood_y = sd.curve([(1.2, 3.5), (2.1, 3.53), (2.8, 3.49), (3.2, 3.42), (3.5, 3.33)])
_hood_x = sd.curve([(0.0, 0.0), (0.45, 0.012), (0.8, 0.075), (1.0, 0.14), (1.3, 0.24)])
_cab_x = sd.curve([(3.1, 1.245), (3.45, 1.215), (3.95, 1.09), (4.25, 0.985)])


def side(x, y, z):
    """Distance to the flank: slightly barrelled, tucked in at the ends, with a stamped shoulder line."""
    crease = 0.03 * sd.ramp(3.045, 3.095, z)
    return (np.abs(x) - (_width_z(z) + _width_y(y) - crease)) * 0.97


def top(x, y, z):
    """Hood and fender tops ahead of the cab, a flat rail behind it."""
    ax = np.abs(x)
    dome = 0.055 * (1 - sd.ramp(0.36, 0.5, ax + 0.05 * (y - 1.4))) * (1 - sd.ramp(2.9, 3.35, y))
    hood = _hood_y(y) - _hood_x(ax) + dome
    return (z - (RAIL + (hood - RAIL) * sd.ramp(1.0, 1.4, y))) * 0.97


def nose(x, y, z):
    """The face: bowed in plan, leaning back below the headlights."""
    t = np.clip((3.0 - z) / 0.85, 0.0, 1.4)
    lean = 0.12 * t * np.sqrt(t)
    return y - (NOSE - 0.095 * (x / 1.25) ** 2 - lean)


def tail(x, y, z):
    return (TAIL + 0.03 * (x / 1.25) ** 2) - y


def lower(x, y, z, off=0.0):
    """The solid below the belt line, `off` further in."""
    s, t = side(x, y, z) + off, top(x, y, z) + off
    f = sd.both(s, t, max(0.13 - off, 0.03))
    f = sd.both(f, nose(x, y, z) + off, max(0.17 - off, 0.03))
    return sd.both(f, tail(x, y, z) + off, max(0.09 - off, 0.02))


def cab(x, y, z, off=0.0):
    """The greenhouse, `off` further in."""
    ax = np.abs(x)
    flank = (ax - _cab_x(z)) * 0.96 + off
    screen = (y - (1.40 - (z - 3.48) * 0.62 - 0.1 * x * x)) * 0.85 + off
    back = (CAB_BACK + (z - 3.25) * 0.13 + 0.05 * x * x - y) * 0.99 + off
    roof = z - (4.205 - 0.055 * x * x - 0.035 * (y + 0.05) ** 2) + off
    f = sd.both(flank, roof, max(0.17 - off, 0.05))
    ends = sd.both(screen, back)
    return sd.both(f, ends, max(0.13 - off, 0.04))


def solid(x, y, z, off=0.0):
    """Body and cab as one volume."""
    return sd.join(lower(x, y, z, off), cab(x, y, z, off), 0.06 + off * 0.5)


def arches(x, y, z, grow=0.0):
    """The two wheel openings as cylinders that stop short of the frame."""
    ay = np.abs(y) - WHEEL_Y
    return np.sqrt(ay * ay + (z - ARCH[0]) ** 2) - ARCH[1] - grow


# Window outlines. Side: (y, z). Front and back: (x, z).
DOOR_WINDOW = [(-0.72, 3.37), (0.72, 3.37), (0.72, 3.94), (-0.68, 3.94)]
VENT_WINDOW = [(0.8, 3.37), (1.14, 3.37), (0.8, 3.92)]
SCREEN = [(-1.0, 3.6), (1.0, 3.6), (0.88, 4.0), (-0.88, 4.0)]
BACK_WINDOW = [(-0.72, 3.48), (0.72, 3.48), (0.66, 3.95), (-0.66, 3.95)]


def windows(x, y, z, grow=0.0):
    """All openings of the cab as one field (true size at grow = 0)."""
    f = sd.poly(y, z, DOOR_WINDOW, 0.07)
    f = np.minimum(f, sd.poly(y, z, VENT_WINDOW, 0.04))
    f = np.maximum(f, 0.7 - np.abs(x))
    front = np.maximum(sd.poly(x, z, SCREEN, 0.09), 0.55 - y)
    back = np.maximum(sd.poly(x, z, BACK_WINDOW, 0.09), y + 0.6)
    return np.minimum(f, np.minimum(front, back)) - grow


# The door: front and rear shut lines and the sill, as a polyline in (y, z).
DOOR_LINE = [(1.02, 3.34), (0.99, 3.1), (0.9, 2.55), (0.86, 2.26), (-0.72, 2.26), (-0.84, 2.4), (-0.84, 3.34)]
