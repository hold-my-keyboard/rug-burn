# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Ridgeback: the outer form of the rock crawler as distance fields. Everything else is measured from here.

Upright, flat-sided, with crisp but rounded edges: a short cab with half doors, flat fenders that sit lower than the
hood, and an open deck at the back. All fields are even in x; y is forward, z is up.
"""

import numpy as np

import sculpt as sd

FRONT_Y, REAR_Y, HUB_Z = 2.30, -2.25, 1.20
ROCKER, BELT = 1.82, 2.82
HOOD, FENDER = 2.96, 2.80
HOOD_WALL = 0.972      # half width of the raised hood
ROOF = 3.80
WALL = 0.06
NOSE, TAIL = 3.10, -3.12
CAB_BACK = -1.72
HOOD_HALF, HOOD_BACK, HOOD_LIP = 0.99, 1.4, 2.70   # the lid takes the whole raised part and the front edge
MOUNT = (0.0, -0.25, 4.2)
# The ring stands this much higher than on a bare roof: guns turn above the load of the rack, down to 14 degrees.
MOUNT_RISER = 0.28

_plan = sd.curve([(-3.2, -0.045), (-2.6, -0.01), (-1.0, 0.0), (1.2, 0.0), (2.2, -0.02), (3.1, -0.10)])
_cab_x = sd.curve([(2.6, 1.225), (2.95, 1.215), (3.4, 1.165), (3.85, 1.10)])


def side(x, y, z):
    """Flat flank with a shallow stamped channel at door handle height."""
    bow = 0.02 * ((z - 2.35) / 0.55) ** 2
    channel = 0.026 * sd.ramp(2.40, 2.43, z) * (1 - sd.ramp(2.60, 2.63, z)) * sd.ramp(-1.25, -1.15, y) * (1 - sd.ramp(1.2, 1.3, y))
    return np.abs(x) - (1.255 + _plan(y) - bow - channel)


def top(x, y, z):
    """Hood with a raised centre standing on flat fenders; an even rim around cab and deck."""
    ax = np.abs(x)
    ridge = 0.05 * (1 - sd.ramp(0.52, 0.58, ax)) * (1 - sd.ramp(2.7, 2.95, y))
    fall = 0.09 * np.clip((y - 1.3) / 1.8, 0, 1) ** 2
    hood = sd.both((z - (HOOD + ridge - fall - 0.02 * ax)) * 0.97, ax - HOOD_WALL, 0.05)
    front = sd.join(z - (FENDER - 0.4 * fall), hood, 0.02)
    rear = z - (BELT + 0.05 * sd.ramp(-1.6, -1.9, y))
    t = sd.ramp(1.18, 1.3, y)
    return rear * (1 - t) + front * t


def nose(x, y, z):
    """Flat upright face, slightly pointed; the fenders beside it end a little further back."""
    face = y - (NOSE - 0.05 * x * x - 0.06 * np.clip((2.45 - z) / 0.5, 0, 1.5))
    return sd.join(sd.both(face, np.abs(x) - 1.075, 0.05), face + 0.1, 0.02)


def tail(x, y, z):
    return TAIL + 0.02 * x * x - y


def lower(x, y, z, off=0.0):
    s, t = side(x, y, z) + off, top(x, y, z) + off
    f = sd.both(s, t, max(0.085 - off, 0.02))
    f = sd.both(f, nose(x, y, z) + off, max(0.085 - off, 0.02))
    return sd.both(f, tail(x, y, z) + off, max(0.085 - off, 0.02))


def screen_plane(x, y, z):
    return (y - (1.29 - (z - 2.85) * 0.27 - 0.035 * x * x)) * 0.965


def cab(x, y, z, off=0.0):
    ax = np.abs(x)
    flank = (ax - _cab_x(z)) * 0.985 + off
    roof = z - (ROOF - 0.03 * x * x + 0.022 * (1 - sd.ramp(0.8, 0.84, ax)) * sd.ramp(0.62, 0.66, ax)) + off
    f = sd.both(flank, roof, max(0.12 - off, 0.03))
    back = CAB_BACK + 0.02 * x * x + 0.05 * (z - 2.8) - y + off
    f = sd.both(f, back, max(0.12 - off, 0.03))
    return sd.both(f, screen_plane(x, y, z) + off, max(0.08 - off, 0.03))


def solid(x, y, z, off=0.0):
    return sd.join(lower(x, y, z, off), cab(x, y, z, off), 0.035 + off * 0.5)


ARCH_F = [(0.98, 1.4), (1.40, 2.68), (3.0, 2.68), (3.7, 1.9), (3.7, 1.4)]
ARCH_R = [(-0.93, 1.4), (-1.36, 2.68), (-2.95, 2.68), (-3.7, 1.8), (-3.7, 1.4)]


def arches(y, z):
    """Outline of the two trapezoid wheel openings, in side view."""
    return np.minimum(sd.poly(y, z, ARCH_F, 0.17), sd.poly(y, z, ARCH_R, 0.17))


DOOR = [(-0.50, 1.93), (0.86, 1.93), (0.97, 2.06), (0.97, 2.9), (-0.50, 2.9)]
DOOR_VIEW = [(-0.50, 2.84), (1.01, 2.84), (0.83, 3.62), (-0.46, 3.62)]
QUARTER = [(-1.52, 2.98), (-0.74, 2.98), (-0.74, 3.58), (-1.48, 3.58)]
SCREEN = [(-1.02, 2.98), (1.02, 2.98), (0.95, 3.62), (-0.95, 3.62)]
BACK_VIEW = [(-0.82, 2.98), (0.82, 2.98), (0.78, 3.58), (-0.78, 3.58)]


def windows(x, y, z, grow=0.0):
    """Glazed openings: windscreen, quarter windows, back window."""
    f = np.maximum(sd.poly(y, z, QUARTER, 0.1), 0.8 - np.abs(x))
    f = np.minimum(f, np.maximum(sd.poly(x, z, SCREEN, 0.09), 0.7 - y))
    return np.minimum(f, np.maximum(sd.poly(x, z, BACK_VIEW, 0.1), y + 1.4)) - grow
