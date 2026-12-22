# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Thimble's form: the curves and surfaces that every sheet of the tin tank follows.

A chubby loaf of a hull between two pontoon fenders, and a turret shaped like a sewing thimble. Coordinates
on the hull are (u, v): u across from the middle, v along the top line from the chin over the deck to the
tail. On a fender u runs across, on the turret around.
"""

import math

import numpy as np

import toylib as tk
from tank_geo import fillet
from tank_surf import Curve, Surf

SPEC = tk.contract("thimble")
SPEC["hub"] = (3.02, 0.98)
MOUNT = np.array(SPEC["primary_mount"])
SCALE = SPEC["mount_scale"]

# ---------------------------------------------------------------------------------------------
# Hull

HALF_W = 1.47  # the tracks start at 1.50
SHEET = 0.06  # thickness of the tin
DECK_Z = 2.02
TAIL_Y = -3.06

# Side view, from the chin over the nose, the deck and down the tail.
TOP_LINE = Curve(
    fillet(
        [(2.45, 0.68), (3.44, 0.68), (3.36, 1.99), (0.4, DECK_Z + 0.02), (TAIL_Y, 1.99), (TAIL_Y - 0.03, 0.68), (-2.45, 0.68)],
        [0, 0.34, 0.86, 9.0, 0.30, 0.26, 0], steps=40,
    ),
    soft=0.07,
)
ROLL = 0.30  # radius of the shoulder between deck and side
SIDE_DROP = 0.42  # how far the skin turns down over the side
_ACROSS = Curve(
    fillet([(-HALF_W, -SIDE_DROP), (-HALF_W, 0), (HALF_W, 0), (HALF_W, -SIDE_DROP)], [0, ROLL, ROLL, 0], steps=40), soft=0.04
)
U_EDGE = _ACROSS.length / 2


def _crown(v):
    """How much the sheet bulges in the middle: a full face, a nearly flat deck."""
    y, z = TOP_LINE.at(v).T
    face = np.clip((y - 2.2) / 1.0, 0, 1)
    return 0.035 + 0.085 * face * face * (3 - 2 * face)


def _hull(u, v):
    across = _ACROSS.at(u + U_EDGE)
    line, along = TOP_LINE.at(v), TOP_LINE.tangent(v)
    out = np.stack((along[:, 1], -along[:, 0]), axis=1)
    depth = across[:, 1] - _crown(v) * (across[:, 0] / HALF_W) ** 2
    p = line + out * depth[:, None]
    return np.stack((across[:, 0], p[:, 0], p[:, 1]), axis=1)


HULL = Surf(_hull, flip=True)


def deck_v(y):
    """v of the deck at `y`."""
    return TOP_LINE.find(0, y, near=0.3 if y > 0 else 0.7)


def face_v(z):
    """v of the face at height `z`."""
    return TOP_LINE.find(1, z, near=0.18)


def tail_v(z):
    return TOP_LINE.find(1, z, near=0.86)


# ---------------------------------------------------------------------------------------------
# Fenders

FENDER_IN, FENDER_OUT = 1.487, 2.35
FENDER_END = 3.62
FENDER_TOP = 1.78
FENDER_LINE = Curve(
    fillet(
        # The line goes on far below the tips: a corner is only rounded over half of its shorter side.
        [(FENDER_END, -0.2), (FENDER_END, FENDER_TOP - 0.04), (0, FENDER_TOP + 0.05), (-FENDER_END, FENDER_TOP - 0.04), (-FENDER_END, -0.2)],
        [0, 0.78, 30.0, 0.78, 0], steps=60,
    ),
    soft=0.07,
)
SKIRT = 0.86  # the most it can hang down
_FENDER_ACROSS = Curve(
    fillet([(FENDER_IN, -0.2), (FENDER_IN, 0.0), (FENDER_OUT, 0.035), (FENDER_OUT, -SKIRT)], [0, 0.13, 0.38, 0], steps=40), soft=0.035
)
FENDER_U = _FENDER_ACROSS.length


def _fender(u, v):
    across = _FENDER_ACROSS.at(u)
    line, along = FENDER_LINE.at(v), FENDER_LINE.tangent(v)
    out = np.stack((along[:, 1], -along[:, 0]), axis=1)
    p = line + out * across[:, 1:]
    return np.stack((across[:, 0], p[:, 0], p[:, 1]), axis=1)


FENDER = Surf(_fender, flip=True)


def fender_u(x=None, depth=None):
    """u on the fender at a distance from the middle of the tank, or at a depth down the skirt."""
    if x is not None:
        return _FENDER_ACROSS.find(0, x, near=0.3)
    return _FENDER_ACROSS.find(1, -depth, near=0.8)


def fender_v(y):
    return FENDER_LINE.find(0, y, near=0.5 - y / 9.0)


_SIDE = FENDER_LINE.at(np.linspace(0, FENDER_LINE.length, 3000))


def fender_uv(points):
    """Skirt coordinates of points (y, z) drawn on the side view of the tank."""
    out = []
    for p in np.asarray(points, dtype=float):
        d = np.linalg.norm(_SIDE - p, axis=1)
        k = int(d.argmin())
        depth = min(max(float(d[k]), 0.0), SKIRT)
        out.append((_FENDER_ACROSS.find(1, -depth, near=0.8), k / 2999 * FENDER_LINE.length))
    return out


# ---------------------------------------------------------------------------------------------
# Turret: a sewing thimble. Heights from the mount.

DOME_R = 1.45
DOME_TOP = 1.10
DOME_LINE = Curve(fillet([(DOME_R, 0.02), (1.37, 0.92), (0.92, DOME_TOP), (0.0, DOME_TOP + 0.03)], [0, 0.40, 0.9, 0], steps=60), soft=0.05)
SLOT = 0.55 * SCALE  # half width of the opening for the gun
SLOT_BACK = -0.80 * SCALE  # its back wall, as announced to the weapons


def _dome(u, v):
    """u runs around (0 is the back, growing to the right), in centimetres at the foot of the dome."""
    r, z = DOME_LINE.at(v).T
    a = u / DOME_R
    return np.stack((r * np.sin(a) + MOUNT[0], -r * np.cos(a) + MOUNT[1], z + MOUNT[2]), axis=1)


DOME = Surf(_dome)


def dome_v(radius):
    """v on the dome where it is `radius` wide."""
    return DOME_LINE.find(0, radius, near=0.7)


def dome_height(radius):
    return float(DOME_LINE.at(np.array([dome_v(radius)]))[0, 1])


def dome_uv(x, y):
    """Dome coordinates of a point seen from above, relative to the mount."""
    r = min(math.hypot(x, y), DOME_R - 1e-3)
    return math.atan2(x, -y) * DOME_R, dome_v(r)
