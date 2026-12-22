# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Wing, bumpers, antenna and the rocket motor: the parts that make the Zipline slightly mad."""

import numpy as np

import buggy_kit as bk
from buggy_kit import curves as C
from buggy_kit import hardware as H

from . import dims as D
from . import shell

ALLOY = ("BrushedSteel", D.ANODISED)
STAY_X = 0.70  # the two swan necks that carry the wing
SPAN = 0.955

# The wing's section (y, z), upper side from front to back, then the lower side back to front. It hangs this far back
# because the lids of a missile rack swing up to y -2.05 and x 0.84 when they open.
SECTION = [(-2.080, 1.950), (-2.096, 1.973), (-2.14, 1.985), (-2.25, 1.987), (-2.375, 1.990), (-2.483, 2.003), (-2.573, 2.028), (-2.650, 2.066), (-2.686, 2.092),
           (-2.698, 2.078), (-2.663, 2.040), (-2.582, 1.996), (-2.483, 1.968), (-2.375, 1.953), (-2.25, 1.943), (-2.14, 1.936), (-2.094, 1.938)]
WING_SCREWS = (-2.255, -2.500)


def stays(m):
    """Swan necks from the rear tower to the wing, braced to the gearbox. They stay when the wing is lost."""
    d = bk.detail()
    outline = C.rounded([(-1.32, 1.27), (-1.32, 1.47), (-1.46, 1.55), (-1.88, 1.765), (-2.14, 1.925), (-2.57, 1.925), (-2.57, 1.86), (-2.28, 1.80), (-2.04, 1.655), (-1.58, 1.385), (-1.45, 1.27)],
                        [0.03, 0.05, 0.1, 0.3, 0.1, 0.02, 0.03, 0.15, 0.3, 0.15, 0.03])
    holes = []
    if d.level < 2:
        holes = [C.rounded([(-1.47, 1.475), (-1.57, 1.455), (-1.80, 1.590), (-1.74, 1.635)], 0.022), C.rounded([(-1.86, 1.690), (-1.93, 1.665), (-2.15, 1.800), (-2.10, 1.845)], 0.022)]
    for s in (-1, 1):
        m.plate(outline[::-1], 0.034, bk.side_plane(s * STAY_X), "Gunmetal", holes=[h[::-1] for h in holes], edge=0.009)
        m.rod((s * 0.52, D.REAR_TOWER_Y, 1.40), (s * (STAY_X + 0.01), D.REAR_TOWER_Y, 1.40), 0.036, *ALLOY)
        m.rod((s * STAY_X, D.REAR_TOWER_Y - 0.06, 1.31), (s * 0.44, D.REAR_TOWER_Y - 0.01, 1.22), 0.024, *ALLOY)
        H.bolt(m, (s * (STAY_X + 0.017), D.REAR_TOWER_Y, 1.40), (s, 0, 0), 0.055)
        m.rod((s * 0.17, -1.76, 0.90), (s * (STAY_X - 0.015), -2.20, 1.825), 0.0195, "BrushedSteel")
        if d.trinkets:
            H.rod_end(m, (s * (STAY_X - 0.035), -2.20, 1.825), (1, 0, 0), (-s * 0.50, 0.44, -0.92), 0.034)
            H.rod_end(m, (s * 0.17, -1.76, 0.90), (0, 1, 0), (s * 0.50, -0.44, 0.92), 0.034)
            for y in WING_SCREWS:
                H.bolt(m, (s * STAY_X, y, 1.925), (0, 0, 1), 0.045, washer=False)


def wing(m):
    """Part_Topside: main plane with a kicked-up trailing edge, two fences and end plates."""
    d = bk.detail()
    section = np.array(SECTION)
    if d.level == 2:
        section = section[[0, 2, 5, 8, 9, 12, 15]]
    elif d.level == 3:
        section = section[[0, 4, 8, 12]]
    stations = [-SPAN, -0.62, -0.30, 0.0, 0.30, 0.62, SPAN] if d.level < 2 else [-SPAN, SPAN]
    m.loft([[(x, y, z) for y, z in section] for x in stations], "BodyPaint", angle=50)
    for s in (-1, 1):
        plate = C.rounded([(-1.99, 1.885), (-2.01, 2.03), (-2.14, 2.085), (-2.465, 2.095), (-2.68, 2.165), (-2.75, 2.15), (-2.76, 1.90), (-2.645, 1.79), (-2.19, 1.805)],
                          [0.05, 0.06, 0.15, 0.2, 0.05, 0.04, 0.08, 0.08, 0.15])
        holes = [C.rounded([(-2.70, 1.90), (-2.585, 1.845), (-2.53, 1.88), (-2.66, 1.965)], 0.018)] if d.level < 2 else []
        m.plate(plate[::-1], 0.034, bk.side_plane(s * SPAN), "TrimPaint", holes=[h[::-1] for h in holes], edge=0.01)
        if d.level < 2:
            fence = C.rounded([(-2.12, 1.97), (-2.23, 2.045), (-2.545, 2.075), (-2.645, 2.105), (-2.617, 2.0)], [0, 0.06, 0.1, 0.02, 0])
            m.plate(fence[::-1], 0.031, bk.side_plane(s * 0.40), "BodyPaint", edge=0.008)
        # Big buttons spread the load of the two screws of each stay.
        for y in WING_SCREWS:
            z = float(np.interp(-y, [-p[0] for p in SECTION[:9]], [p[1] for p in SECTION[:9]]))
            if d.trinkets:
                m.lathe([(0.066, -0.006), (0.066, 0.008), (0.052, 0.016)], (s * STAY_X, y, z), (0, 0.05 if y == WING_SCREWS[0] else 0.16, 1), *ALLOY)
                H.socket_screw(m, (s * STAY_X, y, z + 0.016), (0, 0.05 if y == WING_SCREWS[0] else 0.16, 1), 0.05)
        if d.trinkets:
            for y, z in ((-2.195, 1.96), (-2.59, 2.012)):
                H.socket_screw(m, (s * (SPAN + 0.017), y, z), (s, 0, 0), 0.04)


def foam_bumper(m):
    """Part_FrontBumper: a block of black foam behind a skid plate, held by a brace with two screws."""
    d = bk.detail()
    curve = [(-0.62, 2.31), (-0.635, 2.40), (-0.52, 2.475), (-0.26, 2.515), (0.0, 2.525), (0.26, 2.515), (0.52, 2.475), (0.635, 2.40), (0.62, 2.31), (0.30, 2.335), (-0.30, 2.335)]
    outline = C.rounded(curve, [0.04, 0.06, 0.2, 0.3, 0.5, 0.3, 0.2, 0.06, 0.04, 0.1, 0.1])
    m.plate(outline[::-1] if C.area(outline) < 0 else outline, 0.19, bk.place((0, 0, 0.680)), "TireRubber", edge=0.045)
    skid = C.rounded([(-0.58, 2.44), (-0.30, 2.50), (0.30, 2.50), (0.58, 2.44), (0.56, 2.32), (0.24, 2.27), (0.20, 1.98), (-0.20, 1.98), (-0.24, 2.27), (-0.56, 2.32)], 0.05)
    skid = skid[::-1] if C.area(skid) < 0 else skid
    holes = [C.rounded([(-0.11, 2.06), (0.11, 2.06), (0.13, 2.22), (-0.13, 2.22)], 0.03)] if d.level < 2 else []
    m.plate(skid, 0.035, bk.place((0, 0, 0.577)), "BlackPlastic", holes=holes, edge=0.01)
    brace = C.rounded([(-0.52, 2.42), (0.0, 2.485), (0.52, 2.42), (0.50, 2.33), (0.14, 2.30), (0.10, 2.10), (-0.10, 2.10), (-0.14, 2.30), (-0.50, 2.33)], 0.04)
    brace = brace[::-1] if C.area(brace) < 0 else brace
    m.plate(brace, 0.035, bk.place((0, 0, 0.787)), "TrimPaint", edge=0.011)
    if d.trinkets:
        for s in (-1, 1):
            H.socket_screw(m, (s * 0.38, 2.385, 0.805), (0, 0, 1), 0.055)
            m.rod((s * 0.05, 2.125, 0.59), (s * 0.05, 2.125, 0.785), 0.028, *ALLOY)
        H.socket_screw(m, (0, 2.15, 0.805), (0, 0, 1), 0.055)
        # Pad for a front weapon.
        m.box((0.18, 0.03, 0.10), (0, 2.532, 0.700), "BrushedSteel", round=0.009)
        for s in (-1, 1):
            H.socket_screw(m, (s * 0.058, 2.547, 0.700), (0, 1, 0), 0.034)


def wheelie_bar(m):
    """Part_RearBumper: two plates with small wheels that stop the car from flipping, and a guard for the motor."""
    d = bk.detail()
    for s in (-1, 1):
        outline = C.rounded([(-1.93, 0.60), (-1.93, 0.73), (-2.14, 0.70), (-2.41, 0.535), (-2.45, 0.485), (-2.41, 0.435), (-2.34, 0.45), (-2.12, 0.60)], [0.02, 0.03, 0.12, 0.05, 0.03, 0.04, 0.05, 0.12])
        holes = [C.rounded([(-2.12, 0.655), (-2.27, 0.565), (-2.24, 0.54), (-2.11, 0.625)], 0.012)] if d.level < 2 else []
        m.plate(outline[::-1], 0.034, bk.side_plane(s * 0.205), *ALLOY, holes=[h[::-1] for h in holes], edge=0.008)
        # Wheels with an O-ring tyre.
        at = (s * 0.29, -2.40, 0.485)
        m.lathe([(0.070, -0.042), (0.098, -0.034), (0.108, 0.0), (0.098, 0.034), (0.070, 0.042)], at, (1, 0, 0), "TireRubber", closed=False)
        m.lathe([(0, -0.03), (0.032, -0.046), (0.070, -0.046), (0.070, 0.046), (0.032, 0.046), (0, 0.03)], at, (1, 0, 0), "ColorPlastic", D.LABEL)
        H.bolt(m, (s * 0.336, -2.40, 0.485), (s, 0, 0), 0.05, washer=False)
        if d.trinkets:
            for y, z in ((-1.965, 0.665),):
                H.socket_screw(m, (s * 0.222, y, z), (s, 0, 0), 0.045)
    m.rod((-0.34, -2.40, 0.485), (0.34, -2.40, 0.485), 0.021, "BrushedSteel")
    m.rod((-0.21, -2.17, 0.65), (0.21, -2.17, 0.65), 0.028, *ALLOY)
    # Guard hoop with the pad for a rear weapon, so high that the flame of the rocket comes out below the weapon.
    pad = D.REAR_MOUNT[2]
    # It passes between the tail lamps.
    half = [(0.20, -1.95, 0.70), (0.21, -2.02, 0.80), (0.21, -2.255, 0.90), (0.21, -2.255, pad)]
    m.tube(half + [(-x, y, z) for x, y, z in reversed(half)], 0.030, "TrimPaint", bend=0.09)
    m.plate(C.rect(0.24, 0.16, 0.035), 0.034, bk.front_plane(-2.272) @ bk.place((0, pad, 0)), "BrushedSteel", edge=0.009)
    for x in (-0.085, 0.085):
        for z in (pad - 0.05, pad + 0.05):
            H.socket_screw(m, (x, -2.287, z), (0, -1, 0), 0.036)


ROCKET_FOOT = (0.0, -1.86, 0.80)


def rocket(m):
    """Exhaust_0: a cardboard rocket motor held by a clamp and a rubber band. Boost comes out of its clay nozzle."""
    d = bk.detail()
    x, y, z = D.EXHAUST
    r = 0.083
    back = (0, -1, 0)
    front = ROCKET_FOOT[1]
    length = front - y
    m.lathe([(0, 0), (r * 0.9, 0), (r, 0.01), (r, length), (r - 0.022, length + 0.004), (r - 0.026, length - 0.05)], (x, front, z), back, "Cardboard")
    # The burnt nozzle. Dark in the game until somebody sets its heat; the preview always shows it hot.
    m.lathe([(r - 0.024, length - 0.045), (0.032, length - 0.085), (0.026, length - 0.12), (0, length - 0.12)], (x, front, z), back, "HotMetal")
    if d.level < 2:
        # A printed band and the rubber that keeps the tube in its cradle.
        m.lathe([(r + 0.0005, 0.20), (r + 0.004, 0.203), (r + 0.004, 0.36), (r + 0.0005, 0.363)], (x, front, z), back, "ColorPlastic", D.RED, closed=True)
        for at in (0.10, 0.42):
            m.lathe([(r + 0.001, at - 0.016), (r + 0.014, at - 0.012), (r + 0.014, at + 0.012), (r + 0.001, at + 0.016)], (x, front, z), back, *ALLOY, closed=True)
            m.box((0.05, 0.03, 0.06), (x, front - at, z - r - 0.02), *ALLOY, round=0.008)


def cradle(m):
    """What carries the rocket; stays with the body."""
    for at in (0.10, 0.30):
        m.box((0.10, 0.05, 0.12), (0, ROCKET_FOOT[1] - at, D.EXHAUST[2] - 0.14), "BlackPlastic", round=0.012)
    m.box((0.10, 0.45, 0.04), (0, -2.0, 0.625), "BlackPlastic", round=0.01)


# Gun barrels sweep a circle of 1.16 around the ring, a missile rack begins at y -1.0 and opens its lids beyond the
# flanks, the rear tyre ends at x -1.0. This is the spot between the three.
ANTENNA_FOOT = (-0.925, -0.950, 1.266)


def antenna_arm(m):
    """An alloy arm over the end of the left pod that carries the antenna; stays with the body."""
    d = bk.detail()
    x, y, z = ANTENNA_FOOT
    root = shell.SKIN.beside(y, z - 0.016, -1)[0]
    half = 0.040
    outline = C.rounded([(root[0] + 0.02, y - 0.055), (root[0] + 0.02, y + 0.055), (x + 0.10, y + half), (x - half, y + half), (x - half, y - half), (x + 0.10, y - half)][::-1],
                        [0.06, 0.036, 0.036, 0.06, 0, 0])
    slot = [C.rounded([(x + 0.30, y - 0.018), (x + 0.30, y + 0.018), (x + 0.12, y + 0.014), (x + 0.12, y - 0.014)], 0.012)] if d.level == 0 else []
    m.plate(outline, 0.032, bk.place((0, 0, z - 0.016)), *ALLOY, holes=slot, edge=0.008)
    if d.level > 1:
        return
    foot, out = shell.SKIN.beside(y - 0.045, 1.085, -1)
    m.rod(foot - out * 0.02, (x + 0.15, y - 0.028, z - 0.03), 0.017, "BrushedSteel")
    if d.trinkets:
        for dy in (-0.032, 0.032):
            at, away = shell.SKIN.beside(y + dy, z + 0.045, -1)
            H.socket_screw(m, at, away, 0.040)
        # The receiver's wire comes out of the flank and runs up into the tube.
        at, away = shell.SKIN.beside(-1.075, 1.19, -1)
        m.lathe([(0.016, -0.01), (0.036, -0.01), (0.036, 0.006), (0.028, 0.014), (0.016, 0.014)], at, away, "BlackPlastic", closed=True)
        H.hose(m, [at - away * 0.03, at + away * 0.05, (x + 0.17, y - 0.085, z - 0.055), (x + 0.03, y - 0.050, z - 0.065), (x, y, z - 0.035)], 0.0155)


def antenna(m):
    """A thin plastic tube with a red cap; the receiver's wire runs inside."""
    d = bk.detail()
    x, y, z = ANTENNA_FOOT
    if d.level < 2:
        m.lathe([(0.036, -0.004), (0.036, 0.020), (0.027, 0.026), (0.027, 0.062), (0.019, 0.078)], (x, y, z), slot=ALLOY[0], color=ALLOY[1], sides=6 if d.level else 12)
    # It stands straight as long as something could touch it and bends back above that.
    path = C.smooth([(x, y, z - 0.012), (x - 0.010, y, z + 0.45), (x - 0.022, y - 0.012, z + 1.00), (x - 0.040, y - 0.150, z + 1.60)], (6, 4, 2, 1)[d.level])
    m.pipe(path, 0.0175, "ColorPlastic", D.TUBE, sides=8 if d.level == 0 else 4)
    way = C.unit(path[-1] - path[-2])
    m.lathe([(0.018, -0.05), (0.026, -0.045), (0.026, 0.012), (0.018, 0.028), (0, 0.032)], path[-1], way, "ColorPlastic", D.RED, sides=10 if d.level == 0 else 5)
