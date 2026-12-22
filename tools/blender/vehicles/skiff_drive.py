# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Skiff: thrust propeller with duct, cage and rudders, and the grapple in the bow."""

import math

import numpy as np

from loader_kit import *
from skiff_hull import DUCT, HUB

BOOM_Z = 1.37
REACH = 2.0  # how far the grapple slides out; its outer tube goes half the way
RUDDER = (0.27, HUB[1] - 0.415)  # right-hand rudder post


def duct():
    """Ring and cage: with the rudders this is what comes off when the stern is hit."""
    x, y, z = HUB
    with Q.finer(1.7):
        prof = [(DUCT - 0.095, -0.30, 0.02), (DUCT - 0.04, -0.31, 0.03), (DUCT - 0.01, -0.10, 0.3), (DUCT, 0.16, 0.2), (DUCT - 0.04, 0.29, 0.04), (DUCT - 0.1, 0.25, 0.06), (DUCT - 0.115, 0.0, 0.4)]
        out = group(lathe(prof, HUB, "Y", ring=True).paint("TrimPaint").upto(3))
        out += lathe([(DUCT - 0.02, 0.035), (DUCT + 0.009, 0.035, 0.006), (DUCT + 0.009, 0.075, 0.006), (DUCT - 0.02, 0.075)], HUB, "Y", ring=True).paint("Chrome")
    for at, radii in ((y - 0.31, (0.585, 0.42, 0.26, 0.10)), (y + 0.29, (0.585, 0.38))):
        for r in radii:
            # Thin wire: six corners in section, but round as a whole.
            wire = circle(0.016 if r < 0.5 else 0.024, sides=(6, 5, 4, 3)[Q.level]).moved(r, 0.0)
            out += lathe(wire, (x, at, z), "Y", ring=True, sides=(max(16, int(52 * r / 0.585)), 22, 12, 8)[Q.level]).paint("Chrome")
        count = 4 if len(radii) == 4 else 3
        for k in range(count):
            a = math.pi * k / count + 0.39
            c, s = math.cos(a) * 0.59, math.sin(a) * 0.59
            out += rod((x - c, at, z - s), (x + c, at, z + s), 0.014).paint("Chrome")
    # Arms that hold the rudder posts, with a servo on each upper one.
    px, py = RUDDER
    for s in (-1, 1):
        for up in (-1, 1):
            h = z + up * 0.535
            out += box((0.055, 0.15, 0.036), (s * px, y - 0.345, h), 0.012).paint("ZincAlloy")
            out += cylinder(0.038, 0.05, (s * px, py, h), r=0.008).paint("ZincAlloy")
        out += cylinder(0.046, 0.075, (s * px, py, z + 0.60), r=0.014).paint("BlackPlastic")
        out += tube(path([(s * px, py + 0.03, z + 0.61), (s * px, y - 0.26, z + 0.61, 0.05), (s * px * 0.96, y - 0.22, z + 0.55)]), 0.011).paint("TireRubber")
    # Feet on the deck, left and right of the trough.
    for s in (-1, 1):
        out += box((0.17, 0.20, 0.05), (s * 0.72, y + 0.02, z + 0.075), 0.018).paint("ZincAlloy")
        out += along(bolt(0.026, 0.024), [(s * 0.755, y + 0.02 + d, z + 0.10) for d in (-0.055, 0.055)])
    return out


def rudder(s):
    """A vane on its post, thick in front and thin behind. Turns around its own post when somebody steers it."""
    x, y = s * RUDDER[0], RUDDER[1]
    half = [(0.0, 0.058), (0.017, 0.044), (0.027, 0.012), (0.025, -0.05), (0.016, -0.14), (0.007, -0.235)]
    shape = outline([*half, *[(-a, b) for a, b in half[:0:-1]]])
    z = HUB[2]
    out = group(slab(shape, z - 0.455, z + 0.455, r=0.004).paint("TrimPaint").upto(3))
    for up in (-1, 1):
        out += slab(shape.grown(0.014), z + up * 0.455 - 0.012, z + up * 0.455 + 0.012, r=0.005).paint("Chrome")
    for h in (-0.2, 0.2):
        out += slab(shape.grown(0.005), z + h - 0.02, z + h + 0.02, r=0.003).paint("Chrome").upto(0)
    out += rod((0, 0, z - 0.56), (0, 0, z + 0.58), 0.017).paint("BrushedSteel")
    return Node("Rudder_R" if s > 0 else "Rudder_L", out.move(x, y), (x, y, z), parent="Part_RearBumper")


def motor():
    """Motor with cooling ribs on its struts inside the duct; stays when the ring is gone."""
    x, y, z = HUB
    out = group(lathe([(0, 0.08), (0.13, 0.08, 0.02), (0.15, 0.2, 0.1), (0.15, 0.38, 0.02), (0.10, 0.42, 0.02), (0, 0.42)], HUB, "Y").paint("ZincAlloy"))
    if Q.fine(1):
        for d in (0.16, 0.21, 0.26, 0.31):
            out += lathe([(0.13, d - 0.01), (0.172, d - 0.01), (0.172, d + 0.01), (0.13, d + 0.01)], HUB, "Y", ring=True).paint("ZincAlloy")
    for k, reach in enumerate((0.72, 0.59, 0.59)):
        # The lower strut stands on the floor of the trough and carries the motor alone when the ring is gone.
        out += box((reach - 0.13, 0.11, 0.04), ((reach + 0.13) / 2, 0, 0), 0.018).turn("Y", 120 * k + 90).move(x, y + 0.2, z).paint("ZincAlloy")
    out += tube(path([(0.05, y + 0.36, z - 0.12), (0.05, y + 0.30, z - 0.34, 0.06), (0.05, y + 0.22, z - 0.66)]), 0.016).paint("TireRubber")
    return out


def propeller():
    """Four brass blades with painted warning tips."""
    one = blade(0.08, DUCT - 0.135, 0.17, 0.14, 48, 20, 0.05, 0.05)
    parts = [around(one, 4).face((0, -1, 0)).paint("Brass"), lathe([(0, -0.17), (0.06, -0.14, 0.05), (0.105, -0.05, 0.05), (0.105, 0.05), (0.035, 0.05), (0.035, 0.10), (0, 0.10)], axis="Y").paint("Chrome")]
    return Node("Spin_Z_Prop", group(parts).move(*HUB), HUB)


# ---------------------------------------------------------------------------------------------
# Grapple


def boom_stage():
    """The outer tube of the grapple with a collar at its mouth."""
    at = (0, 0, BOOM_Z)
    with Q.finer(1.8):
        out = group(lathe([(0.105, 1.36), (0.135, 1.36, 0.01), (0.135, 2.39, 0.01), (0.105, 2.39, 0.01)], at, "Y", ring=True).paint("EnamelMetal", "#f5b800"))
        out += lathe([(0.100, 2.36), (0.1455, 2.36, 0.01), (0.1455, 2.425, 0.014), (0.100, 2.425, 0.01)], at, "Y", ring=True).paint("Chrome")
        for k in range(3):
            a = 1.60 + k * 0.25
            out += lathe([(0.12, a), (0.1385, a, 0.003), (0.1385, a + 0.09, 0.003), (0.12, a + 0.09)], at, "Y", ring=True, sides=Q.sides(0.1455)).paint("BlackPlastic")
    return out


JAW = (0.11, 2.66, BOOM_Z)
TEETH = 12


def boom():
    """The inner tube with the wrist that carries both jaws."""
    with Q.finer(1.8):
        out = group(cylinder(0.092, 1.16, (0, 1.90, BOOM_Z), "Y", 0.01).paint("Chrome"))
        out += lathe([(0, 2.435), (0.105, 2.435, 0.012), (0.125, 2.475, 0.012), (0.125, 2.51, 0.01), (0, 2.51)], (0, 0, BOOM_Z), "Y").paint("Gunmetal")
    x, y, z = JAW
    cheek = outline([(-0.10, 2.485, 0.02), (0.10, 2.485, 0.02), (0.185, 2.64, 0.05), (0.175, 2.725, 0.06), (0.10, 2.735, 0.05), (-0.10, 2.735, 0.05), (-0.175, 2.725, 0.06), (-0.185, 2.64, 0.05)])
    for up in (-1, 1):
        out += slab(cheek, z + up * 0.128 - 0.014, z + up * 0.128 + 0.014, r=0.006).paint("Gunmetal")
        for s in (-1, 1):
            out += slab(hexagon(0.026), 0, 0.018, r=0.004, r_lo=0.0).face((0, 0, up), (s * x, y, z + up * 0.142)).paint("BrushedSteel")
    out += box((0.17, 0.05, 0.23), (0, 2.505, z), 0.015).paint("Gunmetal")
    return out


def jaw(s):
    """One half of the claw, a bent double plate with a rubber pad. Its toothed foot meshes with the other one."""
    x, y, z = JAW
    line = spline([(0.0, 0.0), (0.115, 0.045), (0.192, 0.150), (0.165, 0.275), (0.060, 0.365), (-0.082, 0.412)], 0.035)
    wide = np.interp(np.linspace(0, 1, len(line)), [0, 0.2, 0.55, 0.85, 1.0], [0.125, 0.105, 0.092, 0.062, 0.020])
    plate = ribbon(line, wide, 0.012)
    out = Group()
    for up in (-1, 1):
        out += slab(plate, up * 0.088 - 0.019, up * 0.088 + 0.019, r=0.008).paint("EnamelMetal", "#f5b800").upto(3)
    # Spacers and a rubber pad with ribs on the inside.
    for i in (0.42, 0.72):
        k = line[int(i * (len(line) - 1))]
        out += cylinder(0.021, 0.225, (k[0], k[1], 0), r=0.004).paint("BrushedSteel")
    t = unit(np.gradient(line, axis=0))
    inner = line + np.column_stack([-t[:, 1], t[:, 0]]) * (wide[:, None] / 2 - 0.004)
    a, b = int(0.34 * len(line)), int(0.93 * len(line))
    out += slab(ribbon(inner[a:b], 0.034, 0.010), -0.069, 0.069, r=0.006).paint("TireRubber")
    if Q.fine():
        for i in range(a + 1, b - 1, 2):
            n = np.array([-t[i, 1], t[i, 0], 0.0])
            out += box((0.016, 0.018, 0.12), (0, 0, 0)).turn("Z", math.degrees(math.atan2(t[i, 1], t[i, 0])) - 90).at(np.array([*inner[i], 0.0]) + n * 0.017).paint("TireRubber")
    # Gear: the left foot is turned by half a tooth, so the teeth interlock.
    turn = 180.0 / TEETH if s < 0 else 0.0
    out += slab(star(0.121, 0.095, TEETH, r=0.0).turned(turn), -0.052, 0.052, r=0.005).paint("BrushedSteel")
    out += cylinder(0.030, 0.26, (0, 0, 0)).paint("Chrome")
    out = out if s > 0 else out.mirror()
    return Node("Claw_R" if s > 0 else "Claw_L", out.move(s * x, y, z), (s * x, y, z), parent="Lift")
