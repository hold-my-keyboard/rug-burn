# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Skiff: canopy, cockpit, gun ring, lift fans, lamps and the machinery below the foredeck."""

import math

import numpy as np

from loader_kit import *
from skiff_hull import C, FAN_R, FAN_X, FAN_Y, HULL, LAMP, pit
from skiff_trim import life_ring

MOUNT = tuple(C["primary_mount"])
SCALE = C.get("mount_scale", 0.95)


def hoop(y, w, top, base=1.72):
    """One arch of the cabin from its right foot over the top to its left foot."""
    h = top - base
    right = [(w * 1.01, base), (w * 1.01, base + 0.38 * h), (w * 0.95, base + 0.70 * h), (w * 0.72, base + 0.95 * h), (w * 0.36, base + 1.03 * h)]
    return [(x, y, z) for x, z in [*right, (0.0, base + 1.035 * h), *[(-x, z) for x, z in reversed(right)]]]


# A drop: glass in front, painted back with the gun ring behind. Column 5 is the ridge.
CABIN = Skin([hoop(*r) for r in (
    (1.34, 0.10, 1.86), (1.28, 0.25, 1.99), (1.06, 0.43, 2.14), (0.74, 0.57, 2.265), (0.36, 0.655, 2.33), (0.0, 0.69, 2.345),
    (-0.38, 0.70, 2.345), (-0.70, 0.68, 2.335), (-0.90, 0.63, 2.28), (-1.00, 0.55, 2.13), (-1.05, 0.49, 1.96), (-1.06, 0.46, 1.84),
)], (0, 0, 1.6))
SPLIT = 4.34  # row where the glass ends


def canopy():
    """The part that comes off: tinted glass in a chrome frame, with latch and grab handles."""
    out = group(panel(CABIN, rounded(CABIN, [(0.25, 0.25), (SPLIT - 0.06, 0.25), (SPLIT - 0.06, 9.75), (0.25, 9.75)], 0.03), thick=0.035, r=0.012, step=(0.13, 0.1)).paint("WindowTint"))
    out += CABIN.bead([(SPLIT - 0.05, 0.25), (SPLIT - 0.05, 9.75)], 0.03).paint("Chrome")
    for side in (0.32, 9.68):
        out += CABIN.bead([(0.3, side), (SPLIT - 0.05, side)], 0.028).paint("Chrome")
    out += CABIN.bead([(0.3, 5.0), (SPLIT - 0.05, 5.0)], 0.02).paint("Chrome")
    # Cast nose piece where the frame's bars meet, with the latch.
    u, v = 0.62, 5.0
    with Q.finer(2.5):
        boss = lathe([(0, -0.04), (0.082, -0.04), (0.076, 0.018, 0.014), (0.045, 0.024), (0.036, 0.016), (0, 0.016)]).paint("Chrome")
    out += CABIN.on(boss, u, v, (0, -1, 0))
    if Q.fine(1):
        for s in (-1, 1):
            grip = path([(-0.11, 0, -0.01), (-0.09, 0, 0.045, 0.03), (0.09, 0, 0.045, 0.03), (0.11, 0, -0.01)])
            out += CABIN.on(tube(grip, 0.014).paint("Chrome"), 3.75, 5 + s * 3.35, (0, 0, 1))
    return out


def turtle_deck():
    """The painted rear half of the cabin with louvres, a life ring and the ring that carries the weapon."""
    x, y, z = MOUNT
    r = 0.5 * SCALE
    with Q.finer(2.2):
        hole = CABIN.find("XY", circle(r + 0.045, x, y).p, (6.0, 5.0))
    sheet = panel(CABIN, rounded(CABIN, [(SPLIT + 0.03, 0.2), (10.95, 0.2), (10.95, 9.8), (SPLIT + 0.03, 9.8)], 0.0), [hole], thick=0.05, r=0.02, step=(0.13, 0.11))
    out = group(sheet.paint("BodyPaint"))
    out += tube(CABIN(hole[:, 0], hole[:, 1]) + np.array([0, 0, 0.002]), 0.022, closed=True).paint("Chrome")
    with Q.finer(1.8):
        out += lathe([(0.27, z - 0.36), (r, z - 0.36, 0.02), (r, z, 0.022), (0.27, z, 0.02)], (x, y, 0), ring=True).paint("Gunmetal").upto(3)
        # Bearing race and slip ring below the opening.
        out += lathe([(0.20, z - 0.30), (0.30, z - 0.30), (0.30, z - 0.10), (0.20, z - 0.10, 0.02)], (x, y, 0), ring=True).paint("BrushedSteel")
    out += slab(circle(0.29, x, y), z - 0.34, z - 0.26).paint("InteriorDark")
    # A dark apron around the ring, so that nobody looks through the gap into the hull. Straight behind the seat.
    apron = circle(0.57, x, y, 40).p.copy()
    apron[:, 1] = np.minimum(apron[:, 1], 0.13)
    out += slab(outline([tuple(p) for p in apron]), z - 0.35, z - 0.32, holes=[circle(0.40, x, y, 24)]).paint("InteriorDark").upto(1)
    out += cylinder(0.055, 0.08, (x, y, z - 0.23), r=0.01).paint("Brass")
    out += around(bolt(0.026, 0.024).move(0.39, 0, 0), 8, start=22.5).move(x, y, z - 0.003)
    # Louvres low on both sides feed the engine; the life ring hangs to port.
    if Q.fine(1):
        for k in range(4):
            out += CABIN.on(louvre(0.34, 0.075, 0.03, fine=0.8), 6.35, 0.86 + k * 0.33, (0, 0, 1))
        out += life_ring(CABIN, 6.3, 8.32)
    return out


# Middle and top of the seat cushion (y, z). The driver sits as low in the hull as the base plate allows, so that
# head and shoulders fill the bubble. The yoke is where the hands of a figure of this size come to rest.
SEAT = (0.52, 1.27)
SIZE = 0.72
GRIP = (0.135, 0.80, 1.745)


def cockpit():
    """Tub, tuck-and-roll seat, dash with dials, yoke and throttles under the glass."""
    wall = pit().grown(0.03)
    out = group(slab(wall, 1.12, 1.16).paint("InteriorDark"))
    # A light lining: behind tinted glass a dark one would be a black hole.
    out += slab(wall, 1.14, 1.87, holes=[pit().grown(0.005)]).paint("ColorPlastic", "#8d836f")
    # Seat.
    y, z = SEAT
    out += box((0.58, 0.50, 0.10), (0, y, z - 0.09), 0.03).paint("TrimPaint")
    with Q.finer(0.45):
        rows = (4, 3, 2, 1)[Q.level]
        out += rolls(0.50, 0.44, 0.09, rows).move(0, y + 0.01, z - 0.08)
        back = group(slab(rrect(0.62, 0.86, (0.06, 0.06, 0.2, 0.2), 0, 0.43), -0.05, 0.0, r=0.02).paint("TrimPaint"), rolls(0.52, 0.76, 0.09, rows + 2 - Q.level // 2).move(0, 0.42, -0.015))
    out += back.turn("X", 90).turn("Z", 180).turn("X", 9).move(0, y - 0.265, z - 0.06)
    # Dash: a shelf that fills the front of the tub, three dials on a hood in its middle, warning lamps and the yoke.
    out += slab(outline([(-0.405, 0.935, 0.02), (0.405, 0.935, 0.02), (0.30, 1.09, 0.03), (-0.30, 1.09, 0.03)]), 1.50, 1.775, r=0.03).paint("BlackPlastic")
    out += slab(outline([(0.955, 1.60), (1.09, 1.60), (1.09, 1.93, 0.05), (1.025, 1.945, 0.05)]), -0.255, 0.255, "YZ", r=0.03, r_lo=0.03).paint("BlackPlastic")
    n = unit(np.array([0.0, -0.43, 0.09]))
    for x, r, share in ((-0.165, 0.058, 0.55), (0.0, 0.078, 0.3), (0.165, 0.058, 0.75)):
        out += gauge(r, share).face(n, (x, 1.001, 1.845), (0, 0, 1))
    for k, color in enumerate(("#c8281e", "#f5b800", "#3a9d4a")):
        out += dome(0.017, 0.014, (0.225 + k * 0.055, 0.936, 1.715), (0, -1, 0), 0.01).paint("ColorPlastic", color)
    x, y, z = GRIP
    out += rod((0, 1.0, z - 0.09), (0, y + 0.01, z - 0.07), 0.024).paint("BlackPlastic")
    out += tube(path([(-x, y - 0.01, z + 0.06), (-x, y, z - 0.07, 0.05), (x, y, z - 0.07, 0.05), (x, y - 0.01, z + 0.06)]), 0.021).paint("BlackPlastic")
    out += cylinder(0.04, 0.03, (0, y - 0.005, z - 0.07), "Y", 0.008).paint("Chrome")
    # Throttle box on the right, a switch panel on the left.
    out += box((0.09, 0.30, 0.40), (0.37, 0.72, 1.52), 0.02).paint("BlackPlastic")
    for k, color in enumerate(("#c8281e", "#f1ead6")):
        out += lever(0.12, color, 10 - 16 * k).move(0.37, 0.79 - k * 0.12, 1.715)
    out += box((0.09, 0.30, 0.40), (-0.37, 0.72, 1.52), 0.02).paint("BlackPlastic")
    if Q.fine():
        for k in range(4):
            out += cylinder(0.014, 0.03, (-0.37, 0.61 + k * 0.07, 1.73), r=0.004).paint("Chrome")
    return out


def driver():
    """The skimmer's pilot, both hands on the yoke. The legs are deep in the tub, where nobody sees them."""
    y, z = SEAT
    x, a, b = GRIP
    return person(
        hip=(0, y - 0.09, z), hands=[(-x, a, b), (x, a, b)], grip=(0, 0.1, 1), size=SIZE, lean=8, nod=-2,
        suit="ColorPlastic#d9662a", glove="ColorPlastic#23262c", stripe="ColorPlastic#d9662a",
    )


def bay():
    """The room below the foredeck: fan shafts with motors, battery, cables and the guide of the grapple's boom."""
    out = Group()
    for s in (1, -1):
        x, y = s * FAN_X, FAN_Y
        with Q.finer(1.1):
            out += lathe([(FAN_R + 0.005, 1.12), (FAN_R + 0.045, 1.12), (FAN_R + 0.045, 1.76), (FAN_R + 0.005, 1.76, 0.02)], (x, y, 0), ring=True).paint("Gunmetal")
            out += lathe([(FAN_R + 0.03, 1.70), (FAN_R + 0.085, 1.70, 0.01), (FAN_R + 0.085, 1.735, 0.01), (FAN_R + 0.03, 1.735)], (x, y, 0), ring=True).paint("BrushedSteel")
        # The air comes out glowing: a ring of light at the bottom of the shaft, behind the blades.
        out += lathe([(FAN_R - 0.075, 1.16), (FAN_R + 0.01, 1.16), (FAN_R + 0.01, 1.20), (FAN_R - 0.055, 1.185, 0.01)], (x, y, 0), ring=True).paint("EnergyGlow").upto(1)
        out += lathe([(0, 1.24), (0.115, 1.24, 0.02), (0.14, 1.29, 0.02), (0.14, 1.46, 0.02), (0.10, 1.50, 0.02), (0, 1.50)], (x, y, 0)).paint("ZincAlloy")
        for k in range(3):
            out += box((0.36, 0.045, 0.085), (0.30, 0, 1.36), 0.015).turn("Z", 120 * k + 30).move(x, y).paint("ZincAlloy")
        out += slab(circle(FAN_R + 0.04, x, y), 1.10, 1.14).paint("InteriorDark")
        # Battery against the bulkhead, with its strap and a cable to the motor.
        out += box((0.30, 0.17, 0.34), (s * 0.40, 1.465, 1.30), 0.025).paint("ColorPlastic", "#2f6fb5")
        out += box((0.312, 0.182, 0.05), (s * 0.40, 1.465, 1.36), 0.012).paint("BlackPlastic")
        for d, color in ((-0.07, "#c8281e"), (0.07, "#16171a")):
            out += terminal(color).move(s * 0.40 + d, 1.465, 1.47)
        cable = [(s * 0.33, 1.49, 1.54), (s * 0.33, 1.60, 1.66, 0.06), (s * 0.42, 1.68, 1.70)]
        out += tube(path(cable, 0.05), 0.018).paint("TireRubber")
    out += box((2.90, 0.035, 0.68), (0, 1.352, 1.44), 0.0).paint("InteriorDark")
    for a in (-1, 1):
        out += rod((a * 0.19, 1.36, 1.24), (a * 0.19, 2.44, 1.24), 0.02).paint("Chrome")
    collar = [circle(0.157, 0, 1.37)]
    out += slab(rrect(0.50, 0.42, 0.06, 0, 1.345), 2.38, 2.48, "XZ", r=0.012, holes=collar).paint("ZincAlloy")
    out += both(along(bolt(0.026, 0.024), [(0.205, 2.48, z) for z in (1.19, 1.50)], (0, 1, 0)))
    out += lathe([(0.10, 0), (0.19, 0), (0.19, 0.035, 0.01), (0.10, 0.035)], ring=True).face((0, 1, 0), (0, 1.36, 1.37)).paint("ZincAlloy")
    return out


def lift_fan(s):
    """One lift fan with seven blades."""
    at = (s * FAN_X, FAN_Y, 1.60)
    one = blade(0.10, FAN_R - 0.03, 0.17, 0.22, 34 * s, 20 * s, 0.045, 0.03, fine=(7, 10))
    parts = [around(one, 7).paint("ColorPlastic", "#f2f0ea"), lathe([(0, -0.06), (0.12, -0.06, 0.01), (0.12, 0.04, 0.05), (0.05, 0.12, 0.05), (0, 0.13)]).paint("Chrome")]
    return Node("Spin_Y_FanR" if s > 0 else "Spin_Y_FanL", group(parts).move(*at), at)


def lamps():
    out = Group()
    for s in (1, -1):
        # Frenched lamps: a painted barrel grows out of the nose, so the round glass looks straight ahead.
        u, v = HULL.find("XZ", [(s * LAMP[0], LAMP[1])], (9.4, 10 - s * 4.6))[0]
        at = HULL(u, v) + np.array([0, 0.07, 0.0])
        with Q.finer(2.2):
            out += lathe([(0, -0.44), (0.11, -0.44), (0.172, -0.25, 0.1), (0.182, -0.03, 0.008), (0.166, -0.03), (0.166, -0.17), (0, -0.17)]).face((0, 1, 0), at).paint("BodyPaint")
        out += headlamp(0.15, 0.12).face((0, 1, 0), at)
        out += taillamp(0.105, 0.14).face((0, -1, 0), (s * 1.20, -3.02, 1.60))
    return out
