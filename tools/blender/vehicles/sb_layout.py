# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Slabside: the numbers every module of the model agrees on (Blender axes: +Y forward, +Z up, cm).

Wheels, mounts and lights come from the shell table through the contract; the rest are the proportions
chosen so that the body sits on those numbers.
"""

import math

import toylib as tk
from bigrig_kit import curve, lerp, shoulder, smooth

C = tk.contract("slabside")

# Wheels: [0], [1] the steered front pair under the cab, [2..5] the two driven rear axles.
WHEELS = C["wheels"]
FRONT_Y = WHEELS[0]["pos"].y
REAR_Y = (WHEELS[2]["pos"].y, WHEELS[4]["pos"].y)
WHEEL_R = WHEELS[0]["radius"]
TRAVEL = WHEELS[0]["travel"]
SQUEEZED_Z = WHEEL_R + TRAVEL      # height of a wheel's centre with the springs flat

PRIMARY, MOUNT_SCALE = C["primary_mount"], C["mount_scale"]
FRONT_MOUNT, REAR_MOUNT, RACK_MOUNT = C["front_mount"], C["rear_mount"], C["rack_mount"]
HEADLIGHTS, TAILLIGHTS, EXHAUSTS = C["headlights"], C["taillights"], C["exhausts"]

# Frame
RAIL_X = 0.6
RAIL_Z0, RAIL_Z1 = 1.34, 1.66
FRAME_Y0, FRAME_Y1 = -4.46, 4.2

# Cab
CAB_Y0, CAB_Y1 = 1.25, 4.5
CAB_Z0 = 1.35
BELT_Z = 2.97
GUTTER_Z = 4.38          # above this line everything belongs to the roof, which can come off
ROOF_Z = 4.64
SCREEN_Z0, SCREEN_Z1 = 3.12, 4.12
FLOOR_Z = 2.12
ARCH_Z, ARCH_R = 1.1, 0.93
PANEL = (0.88, 1.68, 2.84)   # access panel in the face: half width, bottom, top

# Cargo box
BOX_Y0, BOX_Y1 = -4.5, 0.72
BOX_Z0, BOX_Z1 = 1.6, 4.2
BOX_HW = 1.63
BOX_ARCH_R = 0.85
# The pit in the roof where a missile rack stands: y from, to, half width, floor
PIT = (-2.56, 0.16, 1.28, RACK_MOUNT.z)
DOOR = (-1.34, 0.98, 1.84, 3.94)     # roller door: x from, to, z from, to


def cab_half_width(z):
    """Straight below the belt, a small step at the belt, then leaning in towards the roof."""
    return 1.72 - 0.03 * (1 - smooth((z - CAB_Z0) / 0.3)) - 0.035 * smooth((z - BELT_Z + 0.03) / 0.06) - 0.055 * smooth((z - 3.0) / 1.5)


def cab_front(z):
    return CAB_Y1 - 0.03 * smooth((z - BELT_Z + 0.03) / 0.06) - 0.13 * smooth((z - 3.0) / 1.6)


def cab_slice(z, shrink=0.0):
    """One horizontal slice, counter-clockwise from the middle of the rear wall."""
    hw, y1, y0 = cab_half_width(z) - shrink, cab_front(z) - shrink, CAB_Y0 + shrink
    rf, rb = max(0.34 - shrink, 0.03), max(0.12 - shrink, 0.02)
    front = shoulder(hw, y1, rf, 0.09, 7, 6)
    pts = [((hw - rb) * i / 2, y0) for i in range(2)]
    pts += [(hw - rb + rb * math.sin(a), y0 + rb - rb * math.cos(a)) for a in [math.pi / 2 * i / 4 for i in range(5)]]
    pts += [(hw, lerp(y0 + rb, front[0][1], i / 6)) for i in range(1, 6)]
    pts += front
    left = [(-x, y) for x, y in reversed(pts[1:-1])]
    return [(x, y, z) for x, y in pts + left]


def box_slice(z, shrink=0.0):
    """One slice of the cargo box. The walls bulge a little, so that they catch the light like pressed tin."""
    r = 0.1
    t = (z - BOX_Z0) / (BOX_Z1 - BOX_Z0)
    over = max(0.0, z - (BOX_Z1 - r))
    pull = shrink + r - math.sqrt(max(r * r - over * over, 0.0))
    up = 0.022 * math.sin(math.pi * min(max(t, 0), 1))
    hw, y0, y1 = BOX_HW + up - pull, BOX_Y0 + pull, BOX_Y1 - pull
    pts = []
    n = 8
    for i in range(n + 1):
        pts.append((hw + 0.02 * math.sin(math.pi * i / n), lerp(y0 + r, y1 - r, i / n)))
    pts += [(hw - r + r * math.cos(a), y1 - r + r * math.sin(a)) for a in [math.pi / 2 * i / 4 for i in range(1, 4)]]
    pts += [(hw - r, y1), (0.0, y1)]
    rear = [(0.0, y0), (hw - r, y0)] + [(hw - r + r * math.sin(a), y0 + r - r * math.cos(a)) for a in [math.pi / 2 * i / 4 for i in range(1, 4)]]
    half = rear + pts
    left = [(-x, y) for x, y in reversed(half[1:-1])]
    return [(x, y, z) for x, y in half + left]


def arch(y, z, r, a0, a1, n=20):
    """Points on a wheel arch, as (y, z)."""
    return [(y + r * math.cos(a), z + r * math.sin(a)) for a in [math.radians(lerp(a0, a1, i / n)) for i in range(n + 1)]]
