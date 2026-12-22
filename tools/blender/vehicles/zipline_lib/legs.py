# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Moving suspension of the Zipline: moulded arms, oil dampers, camber links, drive shafts, anti-roll bars."""

import numpy as np

import buggy_kit as bk
from buggy_kit import curves as C
from buggy_kit import hardware as H
from buggy_kit import suspension as S

from . import dims as D

ALLOY = ("BrushedSteel", D.ANODISED)
# Right side: inner pivots on the chassis and joints at the wheel. y is written relative to the axle.
ARM = (0.255, 0.0, 0.665), (0.955, 0.0, 0.535)
FRONT_SHOCK = (0.50, 1.285, 1.43), (0.755, 1.475, 0.665)
REAR_SHOCK = (0.50, -1.475, 1.43), (0.765, -1.500, 0.665)
FRONT_LINK = (0.36, 1.47, 1.00), (0.955, 1.60, 0.835)
REAR_LINK = (0.34, -1.47, 0.99), (0.955, -1.66, 0.845)
TIE = (0.155, 1.31, 0.815), (0.965, 1.44, 0.70)
SHAFT = (0.225, 0.0, 0.72), (0.955, 0.0, 0.655)


def _at(point, y):
    return (point[0], point[1] + y, point[2])


def arm(m, y, tilt):
    """A moulded lower arm: a flat truss between two hinge pins. `tilt` moves the outer end along the car."""
    d = bk.detail()
    a, b = np.array(_at(ARM[0], y)), np.array(_at(ARM[1], y))
    way = C.unit(b - a)
    reach = float(np.linalg.norm(b - a))
    base = np.eye(4)
    base[:3, 0], base[:3, 1], base[:3, 2], base[:3, 3] = way, (0, 1, 0), np.cross(way, (0, 1, 0)), a
    outline = C.rounded([(-0.045, -0.265), (0.05, -0.265), (reach - 0.10, tilt - 0.155), (reach + 0.03, tilt - 0.115), (reach + 0.03, tilt + 0.115), (reach - 0.10, tilt + 0.155), (0.05, 0.265), (-0.045, 0.265)],
                        [0.03, 0.08, 0.06, 0.025, 0.025, 0.06, 0.08, 0.03])
    holes = []
    if d.level < 2:
        def ribbed(points):
            return C.rounded(points, 0.028)

        holes = [ribbed([(0.075, -0.205), (0.27, -0.165), (0.075, -0.03)]), ribbed([(0.075, 0.03), (0.27, 0.165), (0.075, 0.205)]),
                 ribbed([(0.13, 0.0), (0.33, -0.135), (0.33, 0.135)]), ribbed([(0.385, -0.13), (0.54, -0.105 + tilt), (0.385, 0.03)])]
    m.plate(outline, 0.065, base, "BlackPlastic", holes=holes, edge=0.013)
    if d.level < 2:
        # Hinge pins with their clips.
        m.rod(a - (0, 0.285, 0), a + (0, 0.285, 0), 0.021, "BrushedSteel")
        m.rod(b + (0, tilt - 0.145, 0), b + (0, tilt + 0.145, 0), 0.0195, "BrushedSteel")
        m.box((0.16, 0.022, 0.05), tuple(a + way * 0.32 + (0, 0, 0.04)), "BlackPlastic", round=0, turn=(0, 10, 0))


def shock_ears(m, foot):
    if not bk.detail().trinkets:
        return
    x, y, z = foot
    for s in (-1, 1):
        m.plate(C.rounded([(-0.06, -0.075), (0.06, -0.075), (0.036, 0.036), (-0.036, 0.036)], [0, 0, 0.035, 0.035]), 0.024, bk.place((x, y + s * 0.056, z), rx=90), "BlackPlastic", edge=0.006)
        H.socket_screw(m, (x, y + s * 0.066, z), (0, s, 0), 0.05)


def front_arm(m):
    arm(m, D.GEAR_FRONT, 0.0)
    shock_ears(m, FRONT_SHOCK[1])


def rear_arm(m):
    arm(m, D.GEAR_REAR, 0.0)
    shock_ears(m, REAR_SHOCK[1])


def hub(m, y, z):
    """The carrier at the wheel: a waisted block with bearing seat, arms for the links and a rubber boot."""
    d = bk.detail()
    outline = C.rounded([(-0.115, -0.135), (0.115, -0.135), (0.075, 0.0), (0.10, 0.13), (0.045, 0.225), (-0.045, 0.225), (-0.10, 0.13), (-0.075, 0.0)],
                        [0.03, 0.03, 0.07, 0.04, 0.03, 0.03, 0.04, 0.07])
    m.plate(outline, 0.075, bk.side_plane(0.955) @ bk.place((y, z, 0)), "BlackPlastic", edge=0.014)
    m.lathe([(0.085, 0.0), (0.105, 0.01), (0.105, 0.05), (0.085, 0.06)], (0.935, y, z), (1, 0, 0), *ALLOY)
    if d.trinkets:
        for k in range(4):
            a = np.pi / 4 + k * np.pi / 2
            H.socket_screw(m, (0.99, y + 0.083 * np.cos(a), z + 0.083 * np.sin(a)), (1, 0, 0), 0.03)
    S.boot(m, (0.985, y, z), (1.10, y, z), 0.088, 0.055, 3)


def front_hub(m):
    x, y, z = D.FRONT_WHEEL
    hub(m, y, z)
    if bk.detail().trinkets:
        m.tube([(0.955, y - 0.05, z + 0.05), (0.965, 1.50, 0.70), TIE[1]], 0.028, "BlackPlastic", bend=0.04)


def rear_hub(m):
    x, y, z = D.REAR_WHEEL
    hub(m, y, z)


def damper(m, ends, reservoir=None):
    """An oil damper with a knurled anodised cap, a lime spring and a rubber bellows on the rod."""
    H.coil_over(m, *ends, ("ColorPlastic", D.SPRING), body=0.05, coil=0.080, wire=0.0165, turns=8.5, slot="Gunmetal", seat=ALLOY)
    d = bk.detail()
    top, bottom = np.array(ends[0]), np.array(ends[1])
    way = C.unit(bottom - top)
    if d.level < 2:
        m.plate(H.knurl(0.068, 16, 0.006) if d.level == 0 else C.circle(0.066, 10), 0.05, bk.axis_matrix(top + way * 0.075, way), *ALLOY, edge=0.006)


def links(car):
    front, rear = D.GEAR_FRONT, D.GEAR_REAR
    S.corner(car, "Arm_F%s", front_arm, _at(ARM[0], front), _at(ARM[1], front), strut=True)
    S.corner(car, "Arm_R%s", rear_arm, _at(ARM[0], rear), _at(ARM[1], rear), strut=True)
    S.corner(car, "Hub_F%s", front_hub, D.FRONT_WHEEL)
    S.corner(car, "Hub_R%s", rear_hub, D.REAR_WHEEL)
    S.corner(car, "Shock_F%s", lambda m: damper(m, FRONT_SHOCK), *FRONT_SHOCK, strut=True)
    S.corner(car, "Shock_R%s", lambda m: damper(m, REAR_SHOCK), *REAR_SHOCK, strut=True)
    S.corner(car, "Link_F%s_Upper", lambda m: S.turnbuckle(m, *FRONT_LINK, radius=0.0195, slot="BrushedSteel"), *FRONT_LINK, strut=True)
    S.corner(car, "Link_R%s_Upper", lambda m: S.turnbuckle(m, *REAR_LINK, radius=0.0195), *REAR_LINK, strut=True)
    S.corner(car, "Link_F%s_Tie", lambda m: S.turnbuckle(m, *TIE, radius=0.0195, axis_a=(0, 0, 1)), *TIE, strut=True)
    S.corner(car, "Shaft_F%s", lambda m: S.half_shaft(m, _at(SHAFT[0], front), _at(SHAFT[1], front), 0.028, 0.062), _at(SHAFT[0], front), _at(SHAFT[1], front), strut=True)
    S.corner(car, "Shaft_R%s", lambda m: S.half_shaft(m, _at(SHAFT[0], rear), _at(SHAFT[1], rear), 0.028, 0.062), _at(SHAFT[0], rear), _at(SHAFT[1], rear), strut=True)
    for name, y, ahead in (("Shock_F%s_Roll", front, 1), ("Shock_R%s_Roll", rear, -1)):
        S.corner(car, name, lambda m, y=y, ahead=ahead: roll_link(m, *roll_ends(y, ahead)), *roll_ends(y, ahead), strut=True)


def roll_ends(axle, ahead):
    """The short link between the end of an anti-roll bar and the arm."""
    y = axle + ahead * 0.20
    return (0.50, y + ahead * 0.02, 0.83), (0.52, y, 0.665)


def roll_link(m, top, bottom):
    m.rod(top, bottom, 0.0165, "BrushedSteel")
    m.ball(top, 0.034, "BlackPlastic")
    m.ball(bottom, 0.034, "BlackPlastic")


def roll_bars(m):
    """Spring steel wires across both ends of the car. Part of the body."""
    for axle, ahead in ((D.GEAR_FRONT, 1), (D.GEAR_REAR, -1)):
        end = np.array(roll_ends(axle, ahead)[0])
        side = axle + ahead * 0.355
        path = [end, (0.42, side, 0.80), (-0.42, side, 0.80), end * (-1, 1, 1)]
        m.tube(path, 0.0165, "BrushedSteel", bend=0.07)
        for s in (-1, 1):
            m.box((0.07, 0.06, 0.06), (s * 0.19, side, 0.80), "BlackPlastic", round=0.012)
            m.tube([(s * 0.19, side, 0.78), (s * 0.17, axle + ahead * 0.22, 0.76)], 0.022, "BlackPlastic")
