# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Suspension and steering of the Dustmite: long wishbones in front, trailing arms behind, coil-overs all around."""

import numpy as np

import buggy_kit as bk
from buggy_kit import curves as C
from buggy_kit import hardware as H
from buggy_kit import suspension as S

from . import dims as D

# Right side. Pivots on the frame, ball joints at the upright.
LOW_PIVOT, LOW_BALL = (0.46, 1.55, 0.74), (0.96, 1.55, 0.50)
TOP_PIVOT, TOP_BALL = (0.50, 1.55, 1.02), (0.955, 1.55, 0.80)
FRONT_SHOCK = (0.47, 1.52, 1.535), (0.765, 1.55, 0.68)
TIE = (0.42, 1.36, 0.86), (1.0, 1.40, 0.66)
TRAIL_PIVOT = (0.585, -0.72, 0.80)
REAR_SHOCK = (0.60, -1.14, 1.70), (0.80, -1.27, 0.84)
SHAFT = (0.21, -1.45, 0.81), (0.80, -1.45, 0.66)
LATERAL = (0.32, -1.70, 0.79), (0.76, -1.56, 0.66)


def front_arm(m):
    S.wishbone(m, (0.46, 1.82, 0.74), (0.46, 1.28, 0.74), LOW_BALL, 0.036, bar=0.38, plate=0.5)
    S.ball_joint(m, LOW_BALL, (0, 0, 1), 0.058)
    # Ears for the shock, on the cross bar.
    x, y, z = FRONT_SHOCK[1]
    if bk.detail().trinkets:
        for s in (-1, 1):
            m.plate(C.rounded([(-0.07, -0.09), (0.07, -0.09), (0.045, 0.045), (-0.045, 0.045)], [0, 0, 0.044, 0.044]), 0.026,
                    bk.place((x, y + s * 0.066, z), rx=90), "BrushedSteel", edge=0.007)
            H.bolt(m, (x, y + s * 0.079, z), (0, s, 0), 0.055)


def front_upper(m):
    S.wishbone(m, (0.50, 1.81, 1.02), (0.50, 1.29, 1.02), TOP_BALL, 0.03, bar=0)
    S.ball_joint(m, TOP_BALL, (0, 0, -1), 0.05)


def front_hub(m):
    """The upright between the two ball joints, with a stub in a rubber boot that disappears into the wheel."""
    x, y, z = D.FRONT_WHEEL
    outline = C.rounded([(-0.055, -0.13), (0.055, -0.13), (0.13, 0.02), (0.05, 0.2), (-0.05, 0.2), (-0.13, 0.02)], [0.03, 0.03, 0.09, 0.03, 0.03, 0.09])
    turn = np.eye(4)
    turn[:3, 0], turn[:3, 1], turn[:3, 2], turn[:3, 3] = (0, 1, 0), (0, 0, 1), (1, 0, 0), (0.965, y, z)
    m.plate(outline, 0.07, turn, "ZincAlloy", edge=0.018)
    m.lathe([(0.10, 0.0), (0.125, 0.012), (0.125, 0.05), (0.105, 0.065)], (0.955, y, z), (1, 0, 0), "ZincAlloy")
    S.boot(m, (1.015, y, z), (1.12, y, z), 0.10, 0.06, 3)
    # Steering arm to the tie rod.
    if bk.detail().trinkets:
        m.tube([(0.965, y - 0.05, z + 0.02), (0.98, 1.44, 0.63), TIE[1]], 0.03, "ZincAlloy", bend=0.05)


def front_shock(m):
    H.coil_over(m, *FRONT_SHOCK, ("ColorPlastic", D.SPRING), body=0.052, coil=0.086, wire=0.0185, turns=7, reservoir=(0.2, -1, 0))


def tie_rod(m):
    S.turnbuckle(m, *TIE, axis_a=(0, 0, 1), axis_b=(0, 0, 1))


def rear_arm(m):
    """A trailing arm of two tubes and a plate, with the hub carrier at its end."""
    d = bk.detail()
    wheel = np.array(D.REAR_WHEEL)
    pivot = np.array(TRAIL_PIVOT)
    H.rod_end(m, pivot, (1, 0, 0), (0.12, -1, -0.12), 0.066)
    fork = pivot + C.unit((0.12, -1, -0.12)) * 0.13
    m.tube([fork, (0.80, -1.10, 0.76), (0.81, -1.34, 0.70)], 0.04, "BrushedSteel", bend=0.25, ends=(None, None))
    m.tube([fork, (0.64, -1.08, 0.70), (0.76, -1.36, 0.60)], 0.04, "BrushedSteel", bend=0.25, ends=(None, None))
    if d.trinkets:
        # Boxed top plate that carries the shock.
        outline = C.rounded([(0.625, -0.90), (0.70, -0.92), (0.84, -1.12), (0.86, -1.36), (0.74, -1.38), (0.66, -1.10)], [0.03, 0.03, 0.1, 0.03, 0.03, 0.1])
        holes = [C.circle(0.045, 16, (0.725, -1.09)), C.circle(0.028, 14, (0.70, -0.99))] if d.level == 0 else []
        tilt = np.eye(4)
        tilt[2, 1], tilt[2, 3] = 0.19, 0.955
        m.plate(outline, 0.028, tilt, "BrushedSteel", holes=holes, edge=0.007)
        x, y, z = REAR_SHOCK[1]
        for s in (-1, 1):
            m.plate(C.rounded([(-0.075, -0.13), (0.075, -0.13), (0.045, 0.045), (-0.045, 0.045)], [0, 0, 0.044, 0.044]), 0.026,
                    bk.place((x, y + s * 0.066, z), rx=90), "BrushedSteel", edge=0.007)
            H.bolt(m, (x, y + s * 0.079, z), (0, s, 0), 0.055)
    # Hub carrier: a stout ring with cooling ribs around the drive flange.
    m.lathe([(0.075, 0.0), (0.12, 0.0), (0.155, 0.025), (0.155, 0.10), (0.135, 0.115), (0.075, 0.115)], (0.775, wheel[1], wheel[2]), (1, 0, 0), "ZincAlloy", closed=True)
    m.lathe([(0.08, 0.02), (0.08, 0.14), (0.05, 0.16), (0.05, 0.30)], (0.775, wheel[1], wheel[2]), (1, 0, 0), "Gunmetal")
    for k in range(6):
        a = C.TAU * (k + 0.5) / 6
        H.bolt(m, (0.89, wheel[1] + 0.112 * np.cos(a), wheel[2] + 0.112 * np.sin(a)), (1, 0, 0), 0.032, washer=False)
        if d.trinkets:
            m.box((0.07, 0.022, 0.05), (0.825, wheel[1] + 0.155 * np.cos(a), wheel[2] + 0.155 * np.sin(a)), "ZincAlloy", round=0.008, turn=(np.degrees(a) - 90, 0, 0))
    m.rod((0.70, -1.56, 0.66), (0.80, -1.56, 0.66), 0.035, "ZincAlloy")


def rear_shock(m):
    H.coil_over(m, *REAR_SHOCK, ("ColorPlastic", D.SPRING), body=0.055, coil=0.09, wire=0.0205, turns=6.5, reservoir=(-0.4, 1, 0.1))


def shaft(m):
    S.half_shaft(m, *SHAFT)


def lateral(m):
    S.turnbuckle(m, *LATERAL, radius=0.026, end=0.05, axis_a=(0, 1, 0), axis_b=(0, 1, 0))


def steering(m):
    """Rack across the nose, its boots and the column. Part of the body."""
    x, y, z = TIE[0]
    m.rod((-0.24, y, z), (0.24, y, z), 0.045, "ZincAlloy", edge=0.01)
    m.box((0.12, 0.13, 0.13), (0, y, z), "ZincAlloy", round=0.03)
    for s in (-1, 1):
        S.boot(m, (s * 0.24, y, z), (s * 0.375, y, z), 0.05, 0.028, 4)
        m.rod((s * 0.375, y, z), (s * 0.40, y, z), 0.02, "BrushedSteel")
        if bk.detail().trinkets:
            m.lathe([(0.046, -0.015), (0.058, -0.015), (0.058, 0.015), (0.046, 0.015)], (s * 0.17, y, z), (1, 0, 0), "BlackPlastic", closed=True)
            m.box((0.05, 0.04, 0.12), (s * 0.17, y, z - 0.07), "TrimPaint", round=0.01)


def add(car):
    S.corner(car, "Arm_F%s", front_arm, LOW_PIVOT, LOW_BALL, strut=True)
    S.corner(car, "Link_F%s_Upper", front_upper, TOP_PIVOT, TOP_BALL, strut=True)
    S.corner(car, "Link_F%s_Tie", tie_rod, *TIE, strut=True)
    S.corner(car, "Hub_F%s", front_hub, D.FRONT_WHEEL)
    S.corner(car, "Shock_F%s", front_shock, *FRONT_SHOCK, strut=True)
    S.corner(car, "Arm_R%s", rear_arm, TRAIL_PIVOT, D.REAR_WHEEL, strut=True)
    S.corner(car, "Shaft_R%s", shaft, *SHAFT, strut=True)
    S.corner(car, "Link_R%s_Lateral", lateral, *LATERAL, strut=True)
    S.corner(car, "Shock_R%s", rear_shock, *REAR_SHOCK, strut=True)
