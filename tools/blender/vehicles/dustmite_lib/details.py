# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Lights, bumpers, antenna: what is bolted on around the Dustmite."""

import numpy as np

import buggy_kit as bk
from buggy_kit import curves as C
from buggy_kit import hardware as H

from . import dims as D


def headlight(m, side):
    """A round lamp on a stalk: chrome housing, a deep faceted reflector with the glass at its bottom, a peaked lid."""
    d = bk.detail()
    x, y, z = D.LAMP
    at = np.array([side * x, y, z])
    ahead = (0, 1, 0)
    r = 0.15
    round_ = (30, 18, 12, 7)[d.level]
    m.lathe([(0.0, -0.165), (0.045, -0.163), (0.095, -0.135), (0.13, -0.085), (r - 0.004, -0.03), (r, -0.008), (r, 0.004), (r - 0.010, 0.004), (r - 0.012, -0.05),
             (0.105, -0.095), (0.075, -0.128), (0.0, -0.130)], at, ahead, "Chrome", closed=False, angle=60, sides=round_)
    m.lathe([(r - 0.021, -0.012), (r + 0.007, -0.014), (r + 0.012, 0.0), (r + 0.006, 0.014), (r - 0.012, 0.018), (r - 0.021, 0.010)], at, ahead, "Chrome", closed=True, angle=70, sides=round_)
    H.lamp(m, at + (0, 0.002, 0), ahead, r - 0.018, 0.062, 0.088)
    # The lid over the upper half gives the car its look.
    if d.level < 3:
        lid = []
        steps = 15 if d.level == 0 else 7
        for a in np.radians(np.linspace(12, 168, steps)):
            lift = max(np.sin((a - np.radians(12)) / np.radians(156) * np.pi), 0.0) ** 0.6
            out = np.array([np.cos(a) * side, 0, np.sin(a)])
            section = [(r + 0.004, -0.06), (r + 0.024, -0.05), (r + 0.026, 0.02 + 0.05 * lift), (r + 0.012, 0.028 + 0.055 * lift), (r + 0.004, 0.02 + 0.045 * lift)]
            lid.append([at + out * a_ + np.array(ahead) * b for a_, b in section])
        m.loft(lid, "BodyPaint", angle=60)
    # Stalk, pivot and cable.
    foot = np.array([side * 0.345, 1.93, 0.875])
    m.tube([foot, (side * 0.42, 1.90, 0.93), (side * x, y - 0.085, z - 0.13)], D.THIN, "TrimPaint", bend=0.05, weld=(0.04, 0), ends=(None, None))
    m.lathe([(0.045, 0), (0.045, 0.02), (0.03, 0.03)], (side * x, y - 0.085, z - 0.15), (0, 0, 1), "Gunmetal")
    if d.trinkets:
        H.hose(m, [at + (0, -0.155, 0.0), at + (-side * 0.03, -0.215, -0.03), at + (-side * 0.09, -0.22, -0.12), at + (-side * 0.17, -0.16, -0.16)], 0.013, "BlackPlastic")


def taillight(m, side):
    d = bk.detail()
    x, y, z = D.TAIL_LAMP
    at = np.array([side * x, y, z])
    m.lathe([(0.0, -0.09), (0.05, -0.085), (0.085, -0.055), (0.092, -0.01), (0.092, 0.004), (0.078, 0.004), (0.07, -0.02), (0, -0.02)], at, (0, -1, 0), "BlackPlastic", angle=60)
    m.lathe([(0.092, -0.006), (0.099, 0.0), (0.092, 0.012), (0.078, 0.012), (0.074, 0.0)], at, (0, -1, 0), "Chrome", closed=True, angle=70)
    H.tail_lens(m, at, (0, -1, 0), 0.075)
    m.tube([(side * 0.385, -1.92, 0.955), (side * 0.47, -1.93, 1.00), (side * x, -1.925, 1.035)], 0.024, "TrimPaint", bend=0.05, weld=(0.035, 0), ends=(None, None))
    if d.trinkets:
        H.hose(m, [at + (0, 0.085, 0), at + (-side * 0.03, 0.12, -0.04), at + (-side * 0.09, 0.10, -0.12), at + (-side * 0.12, 0.05, -0.18)], 0.012, "BlackPlastic")


def number_plate(m):
    """The panel on the front hoop, with raised digits: 64, like the scale."""
    d = bk.detail()
    # Leans back like the hoop it hangs on; local x runs to the car's left because it is read from the front.
    base = bk.place((0, 1.575, 1.555), rx=90 - 16) @ bk.place(rz=180) @ bk.place(rx=180)
    outline = C.rounded([(-0.25, -0.125), (0.25, -0.125), (0.27, 0.0), (0.25, 0.125), (-0.25, 0.125), (-0.27, 0.0)], [0.05, 0.05, 0.1, 0.05, 0.05, 0.1])
    m.plate(outline, 0.034, base, "ColorPlastic", "#ece6d6", edge=0.011)
    m.text("64", 0.29, 0.03, base @ bk.place((0, 0, 0.018)), "BlackPlastic")
    if d.trinkets:
        for s in (-1, 1):
            x, y, z = (base @ (s * 0.205, 0, 0.018, 1))[:3]
            H.cross_screw(m, (x, y, z), base[:3, 2], 0.021)
            m.lathe([(0.053, -0.024), (0.066, -0.024), (0.066, 0.024), (0.053, 0.024)], (s * 0.205, D.SHOCK_Y, 1.535), (1, 0, 0), "BrushedSteel", closed=True)


def lights(m):
    number_plate(m)
    for side in (-1, 1):
        headlight(m, side)
        taillight(m, side)


def front_bumper(m):
    """Part_FrontBumper: a double hoop with a skid plate and a tow hook."""
    d = bk.detail()
    slot = "TrimPaint"
    for s in (-1, 1):
        m.lathe([(0.066, 0), (0.066, 0.05), (0.054, 0.058)], (s * 0.33, 2.015, 0.87), (0, 1, 0), "BrushedSteel")
        H.bolt(m, (s * 0.33, 2.04, 0.935), (0, 0, 1), 0.042)
        H.bolt(m, (s * 0.395, 2.04, 0.87), (s, 0, 0), 0.042)
    m.tube([(0.33, 2.06, 0.87), (0.33, 2.23, 0.80), (-0.33, 2.23, 0.80), (-0.33, 2.06, 0.87)], D.MAIN, slot, bend=0.1, ends=(None, None))
    m.tube([(0.30, 2.225, 0.81), (0.25, 2.245, 1.03), (-0.25, 2.245, 1.03), (-0.30, 2.225, 0.81)], D.BRACE, slot, bend=0.09, weld=(0.05, 0.05), ends=(None, None))
    for s in (-1, 1):
        m.tube([(s * 0.10, 2.235, 0.81), (s * 0.10, 2.247, 1.02)], D.THIN, slot, weld=(0.04, 0.04), ends=(None, None))
    # Skid plate: bent sheet under the nose with three pressed holes.
    outline = C.rounded([(-0.27, -0.24), (0.27, -0.24), (0.31, 0.04), (-0.31, 0.04)], 0.05)
    holes = [C.circle(0.04, 18, (x, -0.10)) for x in (-0.15, 0, 0.15)] if d.level < 2 else []
    m.plate(outline, 0.03, bk.place((0, 2.20, 0.775), rx=24), "BrushedSteel", holes=holes, edge=0.008)
    for s in (-1, 1):
        H.bolt(m, (s * 0.24, 2.21, 0.762), (0, 0.4, -1), 0.045)
    if d.trinkets:
        m.tube([(-0.05, 2.25, 0.80), (-0.05, 2.285, 0.80), (0.05, 2.285, 0.80), (0.05, 2.25, 0.80)], 0.022, "ColorPlastic", D.STRAP, bend=0.045)
    m.box((0.15, 0.026, 0.13), (0, 2.215, 0.915), "BrushedSteel", round=0.01)
    for x in (-0.048, 0.048):
        for z in (0.875, 0.955):
            H.socket_screw(m, (x, 2.228, z), (0, 1, 0), 0.03)


def rear_bumper(m):
    """Part_RearBumper: an engine guard of two bars and four uprights, open in the middle, with the hitch."""
    d = bk.detail()
    slot = "TrimPaint"
    for s in (-1, 1):
        m.lathe([(0.066, 0), (0.066, 0.05), (0.054, 0.058)], (s * 0.36, -2.045, 0.82), (0, -1, 0), "BrushedSteel")
        H.bolt(m, (s * 0.36, -2.07, 0.885), (0, 0, 1), 0.042)
    m.tube([(0.36, -2.09, 0.82), (0.46, -2.205, 0.81), (-0.46, -2.205, 0.81), (-0.36, -2.09, 0.82)], D.MAIN, slot, bend=0.09, ends=(None, None))
    m.tube([(0.46, -2.175, 0.81), (0.47, -2.20, 1.19), (-0.47, -2.20, 1.19), (-0.46, -2.175, 0.81)], D.BRACE, slot, bend=0.12, weld=(0.05, 0.05), ends=(None, None))
    for x in (-0.16, 0.16):
        m.tube([(x, -2.205, 0.82), (x, -2.20, 1.18)], D.THIN + 0.004, slot, weld=(0.04, 0.04), ends=(None, None))
    # Hitch plate at the height of the rear mount.
    holes = [C.circle(0.035, 16, (0, 0.0))] if d.level < 2 else []
    m.plate(C.rect(0.26, 0.20, 0.04), 0.03, bk.front_plane(-2.215) @ bk.place((0, 1.0, 0)), "BrushedSteel", holes=holes, edge=0.009)
    for x in (-0.095, 0.095):
        for z in (0.935, 1.065):
            H.bolt(m, (x, -2.23, z), (0, -1, 0), 0.042)
    if d.trinkets:
        for s in (-1, 1):
            m.lathe([(0.034, 0), (0.034, 0.012), (0.028, 0.02), (0, 0.022)], (s * 0.40, -2.238, 1.19), (0, -1, 0), "ColorPlastic", "#b81e14")


# Beside the missile rack and leaning away from it: the opened lids reach x 0.84. Behind the circle of the guns and
# the shock, inside the tyre.
ANTENNA_FOOT = (-0.80, -1.62, D.SHELF_Z)
ANTENNA_LEAN = C.unit((-0.14, -0.02, 1.0))


def antenna_arm(m):
    """A stub of tube on the rack's frame with a tab for the whip; stays with the body."""
    d = bk.detail()
    x, y, z = ANTENNA_FOOT
    m.tube([(-0.505, y, D.SHELF_Z - 0.003), (x + 0.04, y, z - 0.035)], D.THIN + 0.004, "TrimPaint", weld=(0.04, 0), ends=(None, "round"))
    if d.level < 2:
        m.tube([(-0.475, y + 0.02, 1.27), (x + 0.12, y, z - 0.045)], 0.020, "TrimPaint", ends=(None, None))
        m.lathe([(0, -0.045), (0.052, -0.045), (0.052, -0.012), (0, -0.012)], (x, y, z), ANTENNA_LEAN, "BrushedSteel", sides=14 if d.level == 0 else 6)


def antenna(m):
    """The whip with its flag."""
    d = bk.detail()
    foot, lean = np.array(ANTENNA_FOOT), ANTENNA_LEAN
    m.lathe([(0.044, -0.014), (0.044, 0.015), (0.03, 0.03)], foot, lean, "Gunmetal")
    if d.level < 2:
        coils = [(0.032 if k % 2 else 0.022, 0.0085 * k) for k in range(14)]
        m.lathe(coils, foot + lean * 0.03, lean, "BrushedSteel", angle=80, sides=11 if d.level == 0 else 6)
    m.lathe([(0.026, 0), (0.026, 0.03), (0.017, 0.045)], foot + lean * 0.145, lean, "Chrome")
    top = foot + (-0.195, -0.22, 1.56)
    path = C.smooth([foot + lean * 0.17, foot + lean * 0.55, foot + (-0.125, -0.07, 0.97), top], (6, 4, 2, 1)[d.level])
    m.pipe(path, np.linspace(0.021, 0.0155, len(path)), "BlackPlastic", sides=8 if d.level == 0 else 4, ends=(None, "round"))
    m.ball(top, 0.03, "ColorPlastic", "#ece6d6")
    # A pennant that flutters backwards.
    rows = []
    n = (12, 6, 3, 2)[d.level]
    for k in range(n + 1):
        u = k / n
        droop = np.array([0.045 * np.sin(u * 5.2) * u, -0.40 * u, -0.05 * u - 0.02 * np.sin(u * 5)])
        upper, lower = path[-1] - (0, 0, 0.035), path[-1] - (0, -0.028, 0.29)
        a, b = upper + droop, lower + droop
        middle = (a + b) / 2 + (0, 0, 0)
        half = (a - b) / 2 * (1 - 0.86 * u)
        thick = np.array([0.0155, 0, 0])
        rows.append([middle + half - thick, middle + half + thick, middle - half + thick, middle - half - thick])
    m.loft(rows, "ColorPlastic", D.FLAG)
