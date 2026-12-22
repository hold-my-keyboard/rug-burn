# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Big Gulch: the load bed. Ribbed box, fuel cell, missile stand, roll bar with lamps, chrome stacks."""

import math

import numpy as np

import gulch_shape as g
import sculpt as sd
from crawler_fittings import lamp
from crawler_kit import Kit

# A missile rack fills the bed from y -1.49 to -3.08, up to x 0.97, and its base lies on z 3.03. The tray tilts up and the
# lids swing out over the rails, higher than z 3.8. So everything on the floor stays below its base, and the bar stands
# on the rails in front of it: low enough for a barrel that is turned backwards and points down 11 degrees.
RACK_BASE = 3.03
TOWER_Y, TOWER_TOP = -1.50, 3.97
TOWER_FOOT, TOWER_X = 1.13, 1.08   # half distance of the feet on the rails and of the upper corners


def box():
    """Corrugated floor, side walls and headboard as one pressing."""

    def f(x, y, z):
        ax = np.abs(x)
        wall = 0.022
        wave = 0.018 * sd.ramp(-0.35, 0.35, np.cos(x * math.tau / 0.23))
        floor = np.abs(z - g.FLOOR - wave) - wall
        sides = np.abs(ax - 1.045 + 0.012 * sd.ramp(-0.3, 0.3, np.cos(y * math.tau / 0.34)) * sd.ramp(2.9, 2.95, z)) - wall
        head = np.abs(y - (g.BED_FRONT + 0.03) + 0.012 * sd.ramp(-0.3, 0.3, np.cos(x * math.tau / 0.3))) - wall
        f = sd.join(floor, sides, 0.05)
        f = sd.join(f, head, 0.05)
        f = np.maximum(f, np.maximum(ax - 1.068, np.maximum(g.FLOOR - 0.03 - z, z - g.RAIL + 0.03)))
        return np.maximum(f, np.maximum(y - (g.BED_FRONT + 0.053), -3.33 - y))

    k = Kit()
    # Cross sills under the floor and a cap on the headboard.
    for y in (-1.5, -2.02, -2.68, -3.18):
        k.box((0, y, g.FLOOR - 0.06), (2.0, 0.1, 0.07), "BlackPlastic", bevel=0.012)
    k.box((0, g.BED_FRONT + 0.03, g.RAIL - 0.01), (2.14, 0.09, 0.06), "BodyPaint", bevel=0.02)
    return [sd.carve(f, (-1.15, -3.4, 2.7), (1.15, -1.1, 3.35), "BlackPlastic", triangles=1500, h=0.0135, label="bed"), k]


def wheelhouses():
    """Inner arches over all four wheels, between the frame and the skin."""

    def f(x, y, z):
        ax = np.abs(x)
        inner = np.where(y > 0, 0.88, 1.04)
        sheet = np.abs(g.arches(x, y, z) - 0.035) - 0.016
        f = np.maximum(sheet, np.maximum(inner - ax, g.lower(x, y, z, g.WALL - 0.01)))
        lip = np.maximum(np.abs(ax - inner - 0.016) - 0.016, np.abs(g.arches(x, y, z) - 0.02) - 0.05)
        f = sd.join(f, np.maximum(lip, g.lower(x, y, z, g.WALL)), 0.015)
        return np.maximum(f, 2.32 - z)

    return sd.carve(f, (-1.45, -3.5, 2.25), (1.45, 3.5, 3.1), "BlackPlastic", triangles=1000, h=0.0135, label="wheelhouses")


def cargo():
    """Fuel cell with straps, battery, and the stand for the missile rack with its plate at the hardpoint."""
    k = Kit()
    z0 = g.FLOOR + 0.03
    k.box((0, -2.99, z0 + 0.075), (1.3, 0.46, 0.15), "ColorPlastic", "#c8232c", bevel=0.04)
    for x in (-0.42, 0.42):
        k.ribbon([(x, -2.745, z0), (x, -2.745, z0 + 0.16), (x, -3.235, z0 + 0.16), (x, -3.235, z0)], 0.09, 0.018, "BrushedSteel",
                 radius=0.04)
        k.box((x, -2.99, z0 + 0.175), (0.06, 0.12, 0.02), "Gunmetal", bevel=0.006)
    # The filler cap sits behind the end of the rack.
    k.lathe([(0.052, 0), (0.052, 0.035), (0.04, 0.05), (0, 0.05)], "Chrome", (0, -3.15, z0 + 0.145), "Z", sides=20)
    k.tube([(0.2, -2.8, z0 + 0.08), (0.2, -2.66, z0 + 0.08), (0.34, -2.56, z0 + 0.04), (0.62, -2.5, z0 + 0.03)], 0.025, "ColorPlastic",
           "#2a6fd6", radius=0.06, sides=8)
    # The stand: two bent feet under a plate with four studs, top at the height of the hardpoint.
    x, y, z = 0.0, -2.2, 3.05
    k.box((x, y, z - 0.02), (0.86, 0.6, 0.04), "BrushedSteel", bevel=0.012)
    for dy in (-0.2, 0.2):
        k.tube([(-0.62, y + dy, z0), (-0.5, y + dy, z - 0.07), (0.5, y + dy, z - 0.07), (0.62, y + dy, z0)], 0.034, "TrimPaint", radius=0.07,
               sides=10)
        k.bolts([(s * 0.34, y + dy, z) for s in (-1, 1)], "Z", 0.034)
    for s in (-1, 1):
        k.box((s * 0.82, -1.95, z0 + 0.07), (0.24, 0.4, 0.14), "BlackPlastic", bevel=0.03)
        k.box((s * 0.82, -1.95, z0 + 0.15), (0.2, 0.34, 0.03), "ColorPlastic", "#f2c21a", bevel=0.01)
        k.rod((s * 0.82, -1.85, z0 + 0.15), (s * 0.82, -1.85, RACK_BASE - 0.01), 0.025, "ZincAlloy", sides=8)
    return k


def roll_bar():
    """`Part_Topside`: a chrome bar with four lamps on the bed rails behind the cab, braced backwards along the rails."""
    k = Kit()
    foot = g.RAIL
    x0, x1 = TOWER_FOOT, TOWER_X
    k.tube([(x0, TOWER_Y, foot), (x1, TOWER_Y, TOWER_TOP), (-x1, TOWER_Y, TOWER_TOP), (-x0, TOWER_Y, foot)], 0.062, "Chrome", radius=0.26, sides=12,
           steps=4)
    k.rod((-x1, TOWER_Y, TOWER_TOP - 0.135), (x1, TOWER_Y, TOWER_TOP - 0.135), 0.036, "Chrome", sides=10)
    # The braces end where the lids of the rack begin to swing over them.
    k.tube([(x1 + 0.012, TOWER_Y - 0.03, 3.72), (x0, -2.45, foot + 0.05)], 0.05, "Chrome", sides=12, sym=True)
    k.rod((x0 - 0.012, TOWER_Y, 3.44), (x0 - 0.004, -1.98, 3.445), 0.036, "Chrome", sides=10, sym=True)
    for y in (TOWER_Y, -2.45):
        k.lathe([(0.1, -0.05), (0.1, 0.012), (0.088, 0.026), (0, 0.026)], "BrushedSteel", (x0, y, foot), "Z", sides=18, sym=True)
        k.bolts([(x0 + 0.078 * math.cos(a), y + 0.078 * math.sin(a), foot + 0.022) for a in (0.8, 2.4, 3.9, 5.5)], "Z", 0.018, sym=True,
                washer=False)
    for i in range(4):
        lamp(k, (-0.6 + 0.4 * i, TOWER_Y + 0.1, TOWER_TOP + 0.12), r=0.125, cover="#ffc21a")
    # Wiring along the back of the bar, up into every lamp.
    high, low, y0, y1 = TOWER_TOP + 0.12, TOWER_TOP + 0.05, TOWER_Y - 0.085, TOWER_Y - 0.055
    k.tube([(-0.6, y0, high), (-0.4, y1, low), (-0.2, y0, high), (0.0, y1, low), (0.2, y0, high), (0.4, y1, low), (0.6, y0, high),
            (0.84, y1, low), (x1 + 0.005, TOWER_Y - 0.06, TOWER_TOP - 0.18), (x0 - 0.01, TOWER_Y - 0.065, foot + 0.12)], 0.014, "BlackPlastic", radius=0.07,
           sides=6, steps=3)
    return k


def stack(right):
    """One exhaust stack; the tip ends at the exhaust hardpoint."""
    s = 1 if right else -1
    x, y = s * 1.15, -1.12
    k = Kit()
    k.lathe([(0.1, 2.3), (0.1, 3.62), (0.112, 3.63), (0.112, 3.68), (0.1, 3.69)], "Chrome", (x, y, 0), "Z", sides=22, cap=False)
    # Turned-out tip with a visible bore.
    path = [(x, y, 3.66), (x, y, 3.78), (x + s * 0.05, y - 0.08, 3.9), (x + s * 0.09, y - 0.15, 3.96)]
    k.tube(path, 0.1, "Chrome", radius=0.1, sides=18, steps=3)
    d = (s * 0.42, -0.62, 0.5)
    k.lathe([(0.098, -0.03), (0.108, -0.01), (0.108, 0.02), (0.088, 0.024), (0.085, -0.0)], "Chrome", path[-1], d, sides=22, cap=False)
    k.lathe([(0.086, 0.004), (0.0, 0.004)], "InteriorDark", path[-1], d, sides=20)
    # Heat shield: a slotted sleeve on standoffs.
    for i in range(7):
        z = 2.62 + i * 0.13
        k.lathe([(0.118, 0), (0.135, 0.012), (0.135, 0.075), (0.118, 0.087)], "BrushedSteel", (x, y, z), "Z", sides=16, cap=False)
    for a in (0.5, 2.1, 3.7, 5.3):
        k.box((x + 0.126 * math.cos(a), y + 0.126 * math.sin(a), 3.05), (0.02, 0.03, 0.92), "BrushedSteel", bevel=0.005,
              turn=(0, 0, math.degrees(a)))
    for z in (2.56, 3.55):
        k.lathe([(0.1, 0), (0.125, 0.0), (0.125, 0.035), (0.1, 0.035)], "Gunmetal", (x, y, z), "Z", sides=18, cap=False)
    return k
