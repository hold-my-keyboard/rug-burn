# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Longhaul: the numbers every module of the model agrees on (Blender axes: +Y forward, +Z up, cm).

Wheels, mounts and lights come from the shell table through the contract; the rest are the proportions
chosen so that the body sits on those numbers. Curves are functions of the position along the truck.
"""

import math

import toylib as tk
from bigrig_kit import curve, lerp, shoulder, smooth

C = tk.contract("longhaul")

# Wheels: [0], [1] the steered front pair, [2..5] the two driven rear axles.
WHEELS = C["wheels"]
FRONT_Y = WHEELS[0]["pos"].y
REAR_Y = (WHEELS[2]["pos"].y, WHEELS[4]["pos"].y)
WHEEL_R = WHEELS[0]["radius"]
FRONT_X, REAR_X = WHEELS[1]["pos"].x, WHEELS[3]["pos"].x
TRAVEL = WHEELS[0]["travel"]

PRIMARY, MOUNT_SCALE = C["primary_mount"], C["mount_scale"]
FRONT_MOUNT, REAR_MOUNT, RACK_MOUNT = C["front_mount"], C["rear_mount"], C["rack_mount"]
HEADLIGHTS, TAILLIGHTS, EXHAUSTS = C["headlights"], C["taillights"], C["exhausts"]

# Frame: two channel rails. Their lower edge clears the axles at full compression.
RAIL_X = 0.6
RAIL_Z0, RAIL_Z1 = 1.34, 1.68
FRAME_Y0, FRAME_Y1 = -5.14, 5.12

# Nose
HOOD_Y0, HOOD_Y1 = 1.26, 4.84
HOOD_Z0 = 1.9
GRILLE_Z0, GRILLE_TOP = 1.46, 3.16
BUMPER_Y = 5.42
LAMP_X = 1.24

# Cab and sleeper share one skin; a deep joint marks where one ends and the other begins.
CAB_Y0, CAB_Y1 = -1.8, 1.22
CAB_HW = 1.45
CAB_Z0 = 1.9
JOINT_Y = -0.36
GUTTER_Z = 4.0           # above this line everything belongs to the roof, which can come off
ROOF_Z = 4.27
BELT_Z = 3.1             # chrome line along the whole truck
ROCKER_Z = 2.26          # below this the cab wears the accent colour
SCREEN_Z0, SCREEN_Z1 = 3.35, 3.93

# Behind the cab
DECK_Z = 1.86            # catwalk between the rails
PLATE_Z = RACK_MOUNT.z   # top of the fifth wheel, where the rack stands


def hood_half_width(y):
    return curve([(HOOD_Y0, 1.2), (2.2, 1.14), (3.4, 1.0), (HOOD_Y1, 0.86)], y)


def hood_top(y):
    """Height of the hood's middle line."""
    return curve([(HOOD_Y0, 3.25), (2.4, 3.215), (3.8, 3.13), (HOOD_Y1, 3.04)], y)


def hood_belt(y):
    """Height of the crease between the top and the side panels: runs on from the cab's belt line."""
    return curve([(HOOD_Y0, BELT_Z - 0.12), (3.0, 2.92), (HOOD_Y1, 2.79)], y)


def hood_section(y, grow=0.0, z0=HOOD_Z0, k=7):
    """Cross-section of the hood from the lower right edge over the top to the lower left one."""
    hw, top = hood_half_width(y) + grow, hood_top(y) + grow
    r = lerp(0.42, 0.36, (y - HOOD_Y0) / (HOOD_Y1 - HOOD_Y0))
    arch = shoulder(hw, top, r, 0.055, k)
    side = arch[0][1]
    pts = [(hw + 0.03 * (1 - t), lerp(z0, side, t)) for t in (0, 0.2, 0.4, 0.6, 0.8)] + arch
    return pts + [(-x, z) for x, z in reversed(pts[:-1])]


# ---------------------------------------------------------------------------------------------
# The front fender: a cross-section that travels along this line, seen from the side.

FENDER_LINE = [
    (5.07, 1.32), (5.075, 1.52), (5.04, 1.72), (4.95, 1.92), (4.81, 2.08), (4.62, 2.2), (4.38, 2.285), (4.1, 2.325),
    (3.82, 2.32), (3.56, 2.265), (3.32, 2.16), (3.12, 2.0), (2.97, 1.8), (2.83, 1.6), (2.65, 1.44), (2.42, 1.345),
    (2.15, 1.31), (1.84, 1.3),
]


def fender_outer(share):
    """Outer edge along the fender line (0 = at the bumper, 1 = running board)."""
    return curve([(0, 1.69), (0.25, 1.785), (0.45, 1.815), (0.75, 1.805), (1, 1.79)], share)


def fender_section(share):
    """(sideways, inwards) points of the fender's cross-section from the hood side to the rolled lip."""
    x0, x1 = 0.88, fender_outer(share)
    drop = curve([(0, 0.25), (0.3, 0.29), (0.6, 0.28), (0.8, 0.2), (1, 0.13)], share)
    deep = curve([(0, 0.2), (0.35, 0.26), (0.7, 0.16), (0.85, 0.05), (1, 0.02)], share)
    mid = lerp(x0, x1, 0.52)
    pts = []
    for i in range(7):
        t = i / 6
        pts.append((lerp(x0, mid, t), -deep * (1 - math.sin(t * math.pi / 2)) ** 1.15))
    for i in range(1, 9):
        a = math.pi / 2 * i / 8
        pts.append((mid + (x1 - mid) * math.sin(a) ** 0.92, -drop * (1 - math.cos(a)) ** 1.25))
    pts.append((x1, -drop - 0.05))
    return pts


# ---------------------------------------------------------------------------------------------
# Cab and sleeper: horizontal slices.


def cab_half_width(z):
    return CAB_HW - 0.05 * (1 - smooth((z - CAB_Z0) / 0.5)) - 0.05 * smooth((z - 3.2) / 0.9)


def cab_front(z):
    """Where the middle of the cab's front is at height z: upright, then the leaning windscreen."""
    lean = curve([(CAB_Z0, 0), (3.2, 0), (SCREEN_Z0 + 0.1, -0.035), (GUTTER_Z, -0.23), (ROOF_Z, -0.3)], z)
    return CAB_Y1 + lean


def cab_slice(z, shrink=0.0):
    """One slice, counter-clockwise from the middle of the rear wall. `shrink` pulls it in all round."""
    hw, y1, y0 = cab_half_width(z) - shrink, cab_front(z) - shrink, CAB_Y0 + shrink
    rf, rb = max(0.34 - shrink, 0.03), max(0.3 - shrink, 0.03)
    k = 8
    front = shoulder(hw, y1, rf, 0.12, k)
    pts = [((hw - rb) * i / 3, y0) for i in range(3)]
    pts += [(hw - rb + rb * math.sin(a), y0 + rb - rb * math.cos(a)) for a in [math.pi / 2 * i / k for i in range(k + 1)]]
    pts += [(hw, lerp(y0 + rb, front[0][1], i / 10)) for i in range(1, 10)]
    pts += front
    left = [(-x, y) for x, y in reversed(pts[1:-1])]
    return [(x, y, z) for x, y in pts + left]
