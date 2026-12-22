# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Ridgeback: the straight six with its turbo, seen when the hood is gone and through the wheel openings."""

import math

import numpy as np

import sculpt as sd
from crawler_kit import Kit

X, Y, TOP = -0.1, 1.6, 2.68


def block():
    def f(x, y, z):
        u, v = x - X, y - Y
        lean = u - 0.12 * (z - 2.4)
        f = sd.box(lean, v, z, (0, 0, 2.4), (0.34, 0.8, 0.5), 0.05)
        f = sd.join(f, sd.box(lean, v, z, (0, 0, 2.18), (0.28, 0.72, 0.2), 0.06), 0.05)
        for i in range(6):
            y0 = -0.32 + 0.128 * i
            f = sd.join(f, sd.drum(u, v, z, (0.16, y0, 2.42), (0.21, y0, 2.42), 0.04, 0.012), 0.015)
            f = sd.cut(f, np.maximum(sd.box(lean, v, z, (-0.19, y0 + 0.064, 2.36), (0.05, 0.03, 0.32), 0.012), -1.0), 0.01)
        front = sd.drum(u, v, z, (0.0, 0.38, 2.3), (0.0, 0.45, 2.3), 0.17, 0.02)
        return sd.join(f, front, 0.03)

    return sd.carve(f, (-0.6, 1.0, 2.0), (0.4, 2.2, 2.8), "ColorPlastic", "#38424a", triangles=1200, h=0.0155, sym=False, label="engine")


def ancillaries():
    k = Kit()
    # Valve cover with fins and a filler cap, coil packs along the middle.
    k.box((X + 0.03, Y, TOP + 0.045), (0.3, 0.76, 0.1), "ColorPlastic", "#1f8fe8", bevel=0.03)
    for i in range(5):
        k.box((X - 0.07 + 0.05 * i, Y - 0.03, TOP + 0.1), (0.016, 0.58, 0.03), "ColorPlastic", "#1f8fe8", bevel=0.006)
    k.lathe([(0.05, 0), (0.05, 0.04), (0.035, 0.05), (0, 0.05)], "BlackPlastic", (X + 0.03, Y + 0.31, TOP + 0.09), "Z", sides=14)
    k.bolts([(X + 0.03 + s * 0.13, Y + dy, TOP + 0.075) for s in (-1, 1) for dy in (-0.33, -0.11, 0.11, 0.33)], "Z", 0.018, washer=False)
    # Exhaust manifold and turbo on the left.
    for i in range(6):
        y = Y - 0.31 + 0.124 * i
        k.tube([(X - 0.15, y, 2.5), (X - 0.27, y, 2.5), (X - 0.32, y, 2.42)], 0.034, "Copper", radius=0.06, sides=7, steps=2)
    k.rod((X - 0.32, Y - 0.36, 2.42), (X - 0.32, Y + 0.3, 2.42), 0.055, "Copper", sides=12, edge=0.015)
    turbo = (X - 0.34, Y + 0.42, 2.5)
    k.lathe([(0.05, -0.12), (0.125, -0.1), (0.14, -0.05), (0.125, 0.0), (0.055, 0.015), (0.055, 0.05), (0.13, 0.065), (0.145, 0.115), (0.12, 0.16),
             (0.075, 0.17), (0.075, 0.22), (0.06, 0.22), (0.05, 0.16), (0, 0.15)], "ZincAlloy", turbo, "Y", sides=16)
    k.tube([(X - 0.34, Y + 0.64, 2.5), (X - 0.34, Y + 0.78, 2.52), (-0.2, 2.5, 2.74), (0.35, 2.42, 2.75), (0.66, 2.1, 2.72), (0.66, 1.9, 2.7)], 0.062, "BlackPlastic",
           radius=0.14, sides=9, steps=2)
    # Air box on the right, fed by the snorkel.
    k.box((0.66, 1.74, 2.68), (0.28, 0.36, 0.24), "BlackPlastic", bevel=0.035)
    k.box((0.66, 1.74, 2.7), (0.3, 0.38, 0.03), "Gunmetal", bevel=0.01)
    k.tube([(0.66, 1.6, 2.68), (0.7, 1.46, 2.68), (0.95, 1.38, 2.68), (1.17, 1.35, 2.7)], 0.05, "BlackPlastic", radius=0.12, sides=10, steps=3)
    # Intake plenum on the right of the head.
    k.rod((X + 0.27, Y - 0.34, 2.6), (X + 0.27, Y + 0.34, 2.6), 0.07, "ZincAlloy", sides=14, edge=0.03)
    for i in range(6):
        y = Y - 0.31 + 0.124 * i
        k.rod((X + 0.12, y, 2.56), (X + 0.27, y, 2.6), 0.034, "ZincAlloy", sides=8)
    # Belt drive.
    y = Y + 0.47
    for x, z, q in ((X, 2.3, 0.12), (X + 0.2, 2.46, 0.07), (X - 0.17, 2.42, 0.06), (X + 0.02, 2.56, 0.08)):
        k.lathe([(q, 0), (q, 0.05), (q * 0.7, 0.055), (q * 0.7, 0.03), (0, 0.03)], "BrushedSteel", (x, y - 0.02, z), "Y", sides=14)
    k.tube([(X + 0.12, y + 0.005, 2.3), (X + 0.27, y + 0.005, 2.46), (X + 0.21, y + 0.005, 2.53), (X + 0.02, y + 0.005, 2.645),
            (X - 0.22, y + 0.005, 2.44), (X - 0.12, y + 0.005, 2.28), (X, y + 0.005, 2.18)], 0.014, "TireRubber", closed=True, sides=6)
    # Radiator, fan, shroud, battery, bottles.
    y = 2.9
    k.box((0, y, 2.4), (1.1, 0.08, 0.62), "Gunmetal", bevel=0.01)
    for i in range(13):
        k.box((0, y - 0.045, 2.14 + i * 0.044), (1.02, 0.012, 0.013), "ZincAlloy", bevel=0)
    k.box((0, y, 2.74), (1.14, 0.12, 0.09), "BlackPlastic", bevel=0.02)
    k.rod((-0.36, y, 2.78), (-0.36, y, 2.83), 0.045, "ZincAlloy", sides=12, edge=0.01)
    k.lathe([(0.24, 0), (0.26, 0), (0.26, -0.07), (0.24, -0.07)], "BlackPlastic", (0, y - 0.05, 2.42), "Y", sides=26, cap=False)
    k.box((-0.66, 2.2, 2.7), (0.26, 0.36, 0.17), "BlackPlastic", bevel=0.02)
    k.box((-0.66, 2.2, 2.79), (0.27, 0.37, 0.025), "ColorPlastic", "#f2c21a", bevel=0.01)
    for dy, color in ((-0.11, "#d8232c"), (0.11, "#22262b")):
        k.lathe([(0.03, 0), (0.026, 0.035), (0, 0.035)], "ZincAlloy", (-0.7, 2.2 + dy, 2.8), "Z", sides=10)
        k.tube([(-0.7, 2.2 + dy, 2.815), (-0.6, 2.2 + dy, 2.82), (-0.5, 2.05, 2.7), (-0.47, 1.9, 2.5)], 0.016, "ColorPlastic", color, radius=0.05, sides=6, steps=3)
    k.rod((-0.72, 1.74, 2.6), (-0.72, 1.74, 2.77), 0.09, "ColorPlastic", "#e9f0ee", sides=14, edge=0.025)
    k.rod((-0.72, 1.74, 2.77), (-0.72, 1.74, 2.81), 0.045, "ColorPlastic", "#1f5fd0", sides=12)
    # Air compressor for the lockers on the right, brace between the shock towers.
    k.rod((0.6, 2.36, 2.72), (0.84, 2.36, 2.72), 0.075, "ZincAlloy", sides=16, edge=0.02)
    for x in (0.64, 0.7, 0.76):
        k.lathe([(0.075, 0), (0.092, 0.002), (0.092, 0.018), (0.075, 0.02)], "ZincAlloy", (x, 2.36, 2.72), "X", sides=16, cap=False)
    k.rod((0.84, 2.36, 2.72), (0.88, 2.36, 2.72), 0.06, "ColorPlastic", "#d8232c", sides=14, edge=0.012)
    k.rod((-0.64, 2.52, 2.755), (0.64, 2.52, 2.755), 0.028, "TrimPaint", sides=10)
    # Trays that carry all this, from the rails to the fenders.
    k.box((-0.68, 2.0, 2.605), (0.42, 0.86, 0.03), "BlackPlastic", bevel=0.008)
    k.box((0.7, 1.95, 2.555), (0.36, 1.0, 0.03), "BlackPlastic", bevel=0.008)
    return k


def fan(model):
    """A node of its own, because it turns."""
    k = Kit()
    x, y, z = at = (0.0, 2.8, 2.42)
    for i in range(7):
        a = math.tau * i / 7
        k.box((x + 0.14 * math.cos(a), y, z + 0.14 * math.sin(a)), (0.2, 0.012, 0.07), "ColorPlastic", "#f2c21a", bevel=0.004,
              turn=(24, -math.degrees(a), 0))
    k.rod((x, y - 0.03, z), (x, y + 0.02, z), 0.05, "ZincAlloy", sides=12)
    model.node("Spin_Z_Fan", [k], origin=at)


def exhaust():
    """From the turbo along the left rail, over the axle, a muffler across the tail and the tip on the right."""
    k = Kit()
    k.tube([(X - 0.34, Y + 0.42, 2.38), (-0.6, Y + 0.1, 2.2), (-0.62, 1.1, 1.94), (-0.62, -1.0, 1.94), (-0.64, -1.5, 2.2), (-0.64, -1.8, 2.39),
            (-0.64, -2.6, 2.39), (-0.56, -2.93, 2.36), (0.84, -2.93, 2.36), (1.03, -2.96, 2.2), (1.05, -2.98, 2.03), (1.05, -3.12, 2.0)], 0.052,
           "BrushedSteel", radius=0.12, sides=9, steps=2)
    k.rod((-0.36, -2.93, 2.36), (0.4, -2.93, 2.36), 0.095, "BrushedSteel", sides=16, edge=0.025)
    k.lathe([(0.055, -0.14), (0.085, -0.08), (0.085, 0.06), (0.07, 0.066), (0.066, -0.04), (0, -0.04)], "Chrome", (1.05, -3.14, 2.0), "-Y", sides=20)
    k.lathe([(0.067, -0.03), (0, -0.03)], "InteriorDark", (1.05, -3.14, 2.0), "-Y", sides=18)
    return k


def build():
    return [block(), ancillaries(), exhaust()]
