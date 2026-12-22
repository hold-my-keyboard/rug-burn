# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Ridgeback: the exo-cage, the snorkel and the loaded roof rack."""

import math

import numpy as np

import ridge_shape as r
import sculpt as sd
from crawler_kit import Kit

TUBE = 0.045
RUNNER = 1.06          # half distance of the tubes along the roof
OVER = 3.9             # their height
RACK = 3.965           # floor of the roof rack


def cage():
    """Tubes outside of the body: over the fenders, along the pillars, over the roof, down to the tail."""
    k = Kit()
    c = "TrimPaint"

    def run(points, radius=0.12, t=TUBE):
        k.tube(points, t, c, radius=radius, sides=10, sym=True, steps=4)

    run([(0.84, 3.17, 1.97), (0.95, 3.16, 2.14), (1.1, 3.06, 2.6), (1.12, 2.98, 2.88), (1.12, 2.7, 2.91), (1.1, 1.5, 2.93), (1.13, 1.33, 3.05), (RUNNER, 1.1, OVER),
         (RUNNER, -1.68, OVER), (1.14, -2.95, 2.96)], 0.16)
    # Leg behind the door, down to the rock slider.
    run([(RUNNER, -0.62, OVER), (1.2, -0.62, 3.55), (1.31, -0.62, 2.84), (1.32, -0.62, 1.76)], 0.2)
    for y in (1.1, -1.68):
        k.rod((-RUNNER, y, OVER), (RUNNER, y, OVER), TUBE, c, sides=12)
    # Brace over the quarter window.
    k.rod((1.17, -0.62, 3.6), (1.08, -1.72, 3.86), 0.036, c, sides=10, sym=True)
    # Feet on the fenders and at the tail, with gussets.
    for y, z, x in ((1.62, 2.83, 1.1), (2.66, 2.79, 1.12)):
        k.rod((x, y, z - 0.03), (x, y, z + 0.09), 0.036, c, sides=10, sym=True)
        k.lathe([(0.085, -0.02), (0.085, 0.014), (0.075, 0.022)], "Gunmetal", (x, y, z), "Z", sides=16, sym=True, cap="end")
        k.bolts([(x + 0.06 * math.cos(a), y + 0.06 * math.sin(a), z + 0.018) for a in (0.8, 2.4, 3.9, 5.5)], "Z", 0.014, sym=True, washer=False)
    # Feet on the front bumper.
    k.lathe([(0.085, -0.03), (0.085, 0.014), (0.075, 0.022)], "Gunmetal", (0.84, 3.165, 1.998), "Z", sides=16, sym=True, cap="end")
    k.bolts([(0.84 + 0.062 * math.cos(a), 3.165 + 0.062 * math.sin(a), 2.016) for a in (0.8, 2.4, 3.9, 5.5)], "Z", 0.014, sym=True, washer=False)
    k.lathe([(0.1, -0.03), (0.1, 0.014), (0.088, 0.024)], "Gunmetal", (1.145, -2.95, 2.875), "Z", sides=18, sym=True, cap="end")
    k.tube([(1.14, -2.95, 2.98), (1.145, -2.95, 2.88)], TUBE, c, sides=12, sym=True)
    k.bolts([(1.145 + 0.07 * math.cos(a), -2.95 + 0.07 * math.sin(a), 2.895) for a in (0.8, 2.4, 3.9, 5.5)], "Z", 0.016, sym=True, washer=False)
    return k


def snorkel():
    """Raised air intake on the right pillar, bolted on, with a ram head."""

    def f(x, y, z):
        body = sd.rod(x, y, z, (1.24, 1.34, 2.72), (1.29, 1.21, 2.98), 0.07, 0.06)
        body = sd.blend(body, sd.rod(x, y, z, (1.29, 1.21, 2.98), (1.21, 0.97, 3.86), 0.058, 0.055), 0.05)
        base = sd.box(x, y, z, (1.24, 1.34, 2.72), (0.07, 0.26, 0.17), 0.03)
        body = sd.blend(body, base, 0.05)
        neck = sd.rod(x, y, z, (1.21, 0.97, 3.86), (1.21, 0.97, 4.0), 0.06)
        head = sd.blend(sd.ball(x, y, z, (1.21, 0.97, 4.03), 0.085), sd.box(x, y, z, (1.21, 1.06, 4.04), (0.17, 0.16, 0.17), 0.045), 0.05)
        head = sd.cut(head, sd.box(x, y, z, (1.21, 1.14, 4.04), (0.12, 0.14, 0.12), 0.03), 0.01)
        return sd.join(sd.blend(body, neck, 0.03), head, 0.015)

    k = Kit()
    for i in range(3):
        k.box((1.21, 1.095, 4.0 + i * 0.04), (0.13, 0.03, 0.012), "Gunmetal", bevel=0.003)
    k.lathe([(0.06, 0), (0.07, 0.005), (0.07, 0.03), (0.06, 0.035)], "BrushedSteel", (1.21, 0.97, 3.92), "Z", sides=16, cap=False)
    for t in (0.25, 0.75):
        p = (1.29 - 0.08 * t, 1.21 - 0.24 * t, 2.98 + 0.88 * t)
        k.box((p[0] - 0.05, p[1] - 0.02, p[2]), (0.13, 0.05, 0.05), "Gunmetal", bevel=0.01)
    return [sd.carve(f, (1.05, 0.8, 2.55), (1.45, 1.55, 4.2), "BlackPlastic", triangles=900, h=0.0135, sym=False, label="snorkel"), k]


def jerry_can():
    """A fuel can lying on its side, centred on the origin: 0.5 long, 0.4 wide, 0.17 high."""

    def f(x, y, z):
        ay = np.abs(y)
        body = sd.box(x, y, z, (0, 0, 0), (0.46, 0.4, 0.165), 0.045)
        waist = np.maximum(np.abs(z) - 0.012, -body - 0.03)
        body = sd.cut(body, np.maximum(waist, -body - 0.012), 0.006)
        cross = np.minimum(np.abs(x - y), np.abs(x + y)) * 0.7071 - 0.02
        press = np.maximum(sd.rect(x, y, (-0.01, 0), (0.34, 0.29), 0.06), 0.072 - np.abs(z))
        body = sd.cut(body, np.maximum(press, -cross), 0.012)
        grip = np.maximum(np.abs(np.sqrt((x - 0.24) ** 2 + z**2) - 0.03) - 0.012, ay - 0.13)
        grip = sd.join(grip, sd.rod(x, y, z, (0.265, -0.13, 0), (0.265, 0.13, 0), 0.016), 0.01)
        cap = sd.drum(x, y, z, (0.2, 0.19, 0), (0.29, 0.25, 0), 0.045, 0.01)
        return sd.join(sd.join(body, grip, 0.01), cap, 0.01)

    return f


def _boards():
    """Two recovery boards stacked: a ramp plate with rows of studs, open grips at the ends."""

    def f(x, y, z):
        u = x + 0.815
        out = None
        for z0 in (0.03, 0.085):
            plan = sd.rect(u, y, (0, -0.3), (0.32, 2.1), 0.07)
            w = z - RACK - z0
            sheet = sd.both(np.abs(w) - 0.02, plan, 0.008)
            for y0 in (0.63, -1.23):
                sheet = sd.cut(sheet, sd.rect(np.abs(u), y, (0.07, y0), (0.09, 0.06), 0.025), 0.006)
            out = sheet if out is None else np.minimum(out, sheet)
        w = z - RACK - 0.085
        studs = np.maximum(np.maximum(np.abs((u + 0.0375) % 0.075 - 0.0375) - 0.016, np.abs((y + 0.045) % 0.09 - 0.045) - 0.022),
                           np.maximum(np.abs(w - 0.022) - 0.02, np.maximum(np.abs(u) - 0.13, np.abs(y + 0.3) - 0.82)))
        return sd.join(out, studs, 0.006)

    return sd.carve(f, (-1.02, -1.45, RACK - 0.03), (-0.62, 0.85, RACK + 0.16), "ColorPlastic", "#ff6a13", triangles=1500, h=0.0115, sym=False,
                    label="recovery boards")


def roof_rack():
    """`Part_Topside`: basket with light bar, jerry cans, recovery boards, shovel and axe. Everything stays low enough
    for the weapon to turn above it."""
    k = Kit()
    slot = "BlackPlastic"
    half, front, back = 0.985, 1.0, -1.6
    loop = [(half, front), (half, back), (-half, back), (-half, front)]

    def ring(z, t):
        k.tube([(x, y, z) for x, y in _rounded(loop, 0.12)], t, slot, sides=8, closed=True)

    ring(RACK, 0.03)
    ring(RACK + 0.125, 0.026)
    for y in (0.86, 0.3, -0.3, -0.9, -1.46):
        k.rod((half, y, RACK), (half, y, RACK + 0.125), 0.02, slot, sides=8, sym=True)
        k.box((half + 0.04, y, RACK - 0.035), (0.1, 0.06, 0.05), "Gunmetal", bevel=0.01, sym=True)
    for x in (-0.6, 0.0, 0.6):
        k.rod((x, back, RACK), (x, back, RACK + 0.125), 0.02, slot, sides=8)
    for y in (0.86, 0.7, 0.54, -1.0, -1.16, -1.32, -1.48):
        k.box((0, y, RACK - 0.012), (2 * half, 0.07, 0.024), slot, bevel=0.006)
    for x in (0.7, 0.92):
        k.box((x, -0.28, RACK - 0.012), (0.06, 2.5, 0.022), slot, bevel=0.006, sym=True)
    # Light bar with eight cells on two brackets.
    y, z = 1.05, RACK + 0.06
    k.box((0, y, z), (1.62, 0.12, 0.15), "BlackPlastic", bevel=0.03)
    k.box((0, y - 0.07, z), (1.5, 0.05, 0.1), "Gunmetal", bevel=0.01)
    for i in range(8):
        x = -0.7 + 0.2 * i
        k.box((x, y + 0.057, z), (0.175, 0.02, 0.115), "Chrome", bevel=0.01)
        k.box((x, y + 0.066, z), (0.15, 0.026, 0.09), "HeadlightLens", bevel=0.012)
    for m in (-1, 1):
        k.box((m * 0.84, y - 0.02, z), (0.03, 0.16, 0.11), "Gunmetal", bevel=0.008)
        k.bolts([(m * 0.855, y, z)], (m, 0, 0), 0.024)
    # Cans, held by two straps.
    cans = []
    shape = jerry_can()
    for x, color in ((-0.3, "#3f7d3a"), (0.3, "#e9b21e")):
        can = sd.carve(shape, (-0.32, -0.3, -0.12), (0.34, 0.32, 0.12), "ColorPlastic", color, triangles=800, h=0.0115, sym=False, label="jerry can")
        m = np.eye(4)
        m[:3, 3] = (x, -1.26, RACK + 0.09)
        cans.append(can.moved(m))
    for x in (-0.36, 0.22):
        k.ribbon([(x, -1.02, RACK), (x, -1.045, RACK + 0.18), (x, -1.475, RACK + 0.18), (x, -1.5, RACK)], 0.05, 0.014, "BlackPlastic", radius=0.03)
        k.box((x, -1.2, RACK + 0.19), (0.07, 0.07, 0.02), "Chrome", bevel=0.006)
    for y in (0.42, -0.9):
        k.ribbon([(-1.0, y, RACK), (-0.985, y, RACK + 0.13), (-0.645, y, RACK + 0.13), (-0.63, y, RACK)], 0.05, 0.014, "BlackPlastic", radius=0.03)
        k.box((-0.8, y, RACK + 0.14), (0.07, 0.065, 0.02), "Chrome", bevel=0.006)
    # Shovel and axe on the right.
    z = RACK + 0.045
    k.rod((0.83, 0.62, z), (0.83, -0.85, z), 0.028, "ColorPlastic", "#b98146", sides=10)
    k.tube([(0.83, 0.62, z), (0.77, 0.72, z), (0.77, 0.8, z), (0.89, 0.8, z), (0.89, 0.72, z), (0.83, 0.62, z)], 0.02, "BlackPlastic", radius=0.03, sides=8)
    k.plate([(-0.03, 0.02), (0.03, 0.02), (0.1, -0.08), (0.105, -0.36), (0.0, -0.46), (-0.105, -0.36), (-0.1, -0.08)], 0.028, "BrushedSteel",
            (0.83, -0.84, z + 0.005), u="X", v="Y", bevel=0.009)
    k.rod((0.69, 0.5, z), (0.69, -0.62, z), 0.024, "ColorPlastic", "#d8952a", sides=10)
    k.plate([(-0.05, -0.05), (0.05, -0.05), (0.14, -0.1), (0.14, 0.12), (0.05, 0.05), (-0.05, 0.05)], 0.045, "ColorPlastic", (0.7, -0.6, z), u="X", v="Y",
            color="#d8232c", bevel=0.012)
    for y in (0.3, -0.45):
        k.box((0.76, y, z + 0.02), (0.24, 0.06, 0.05), "BlackPlastic", bevel=0.015)
    return [k, _boards(), *cans]


def _rounded(loop, radius, steps=4):
    """Corners of a rectangle in the XY plane, rounded; for closed tubes."""
    out = []
    n = len(loop)
    for i, (x, y) in enumerate(loop):
        px, py = loop[i - 1]
        nx, ny = loop[(i + 1) % n]
        a = np.array([px - x, py - y]) / math.hypot(px - x, py - y)
        b = np.array([nx - x, ny - y]) / math.hypot(nx - x, ny - y)
        mid = np.array([x, y]) + (a + b) * radius
        for j in range(steps + 1):
            t = j / steps * math.pi / 2
            p = mid - b * radius * math.cos(t) - a * radius * math.sin(t)
            out.append((float(p[0]), float(p[1])))
    return out
