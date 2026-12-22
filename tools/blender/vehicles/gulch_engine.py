# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Big Gulch: the blown V8 under (and through) the hood, with headers, belt drive and radiator."""

import math

import numpy as np

import sculpt as sd
from crawler_kit import Kit

MID_Y = 2.32
CRANK_Z = 2.74


def block():
    """Block, heads and oil pan as one casting."""

    def f(x, y, z):
        ax = np.abs(x)
        v = y - MID_Y
        f = sd.both(sd.box(x, v, z, (0, 0, 2.84), (0.46, 0.96, 0.24), 0.05), ax - 0.2 - (z - 2.62) * 0.35, 0.03)
        # The deck and head of one bank, tilted 45 degrees.
        a, b = (ax - 0.02 + z - 2.76) * 0.7071, (z - 2.76 - ax + 0.02) * 0.7071
        bank = sd.box(a, v, b, (0.26, 0, 0), (0.42, 0.98, 0.26), 0.03)
        f = sd.join(f, bank, 0.05)
        for y0 in (-0.36, -0.12, 0.12, 0.36):
            f = sd.join(f, sd.drum(a, v, b, (0.3, y0, -0.1), (0.3, y0, -0.17), 0.075, 0.015), 0.02)
        pan = sd.box(x, v, z, (0, -0.42, 2.66), (0.36, 0.3, 0.2), 0.05)  # shallow: the axle rises to 2.7
        f = sd.join(f, pan, 0.04)
        return sd.join(f, sd.drum(x, v, z, (0, 0.46, CRANK_Z), (0, 0.55, CRANK_Z), 0.15, 0.02), 0.03)

    return sd.carve(f, (-0.7, 1.7, 2.3), (0.7, 3.0, 3.35), "ColorPlastic", "#2b2f36", triangles=1700, h=0.017, label="engine")


def valve_covers():
    k = Kit()
    for s in (-1, 1):
        d = 0.7071
        cx, cz = s * (0.02 + 0.52 * d), 2.76 + 0.52 * d
        k.box((cx, MID_Y, cz), (0.24, 0.92, 0.12), "Chrome", bevel=0.035, turn=(0, s * 45, 0))
        for i in range(3):
            o = (i - 1) * 0.06
            k.box((cx + s * d * 0.07 + o * d * 1.0, MID_Y, cz + d * 0.07 - s * o * d), (0.02, 0.78, 0.035), "Chrome", bevel=0.008,
                  turn=(0, s * 45, 0))
        k.rod((cx + s * 0.05, MID_Y - 0.3, cz + 0.05), (cx + s * 0.11, MID_Y - 0.3, cz + 0.11), 0.04, "ColorPlastic", "#c8232c",
              sides=12, edge=0.01)
        # Plug leads to a distributor at the back.
        for i in range(4):
            y0 = MID_Y - 0.33 + 0.22 * i
            k.tube([(s * 0.3, y0, 2.93), (s * 0.42, y0 - 0.02, 2.99), (s * 0.4, y0 - 0.1, 3.14), (s * 0.14, 1.8, 3.16)], 0.016,
                   "ColorPlastic", "#c8232c", sides=6, radius=0.06, steps=3)
    k.rod((0, 1.8, 2.95), (0, 1.8, 3.12), 0.07, "Gunmetal", sides=16)
    k.lathe([(0.1, 0), (0.1, 0.07), (0.06, 0.1), (0, 0.1)], "ColorPlastic", (0, 1.8, 3.12), color="#c8232c", sides=16)
    return k


def blower():
    """Manifold, ribbed blower case and the scoop with its three butterflies."""

    def case(x, y, z):
        ax = np.abs(x)
        v = y - MID_Y
        f = sd.box(x, v, z, (0, 0, 3.05), (0.36, 0.78, 0.16), 0.03)
        lobes = sd.join(sd.disc(ax, z, (0.095, 3.26), 0.14), np.maximum(ax - 0.1, np.abs(z - 3.26) - 0.14), 0.02)
        body = sd.both(lobes, np.abs(v) - 0.37, 0.03)
        ribs = np.abs(((v + 0.045) % 0.09) - 0.045) - 0.018
        body = sd.join(body, sd.both(np.maximum(lobes - 0.024, np.abs(v) - 0.33), ribs, 0.0), 0.012)
        f = sd.join(f, body, 0.03)
        plate = sd.box(x, v, z, (0, 0, 3.42), (0.42, 0.66, 0.05), 0.02)
        return sd.join(sd.join(f, plate, 0.02), sd.drum(x, v, z, (0, 0.34, 3.26), (0, 0.5, 3.26), 0.09, 0.015), 0.02)

    def scoop(x, y, z):
        ax = np.abs(x)
        v = y - MID_Y
        # Side profile: low at the back, a wide mouth at the front that leans forward.
        side = sd.poly(v, z, [(-0.36, 3.43), (0.33, 3.43), (0.42, 3.5), (0.51, 3.95), (0.3, 3.985), (0.0, 3.95), (-0.22, 3.86), (-0.37, 3.68)], 0.09)
        width = 0.21 + 0.075 * sd.ramp(-0.35, 0.45, v)
        f = sd.both(side, ax - width, 0.1)
        inner = sd.both(side + 0.035, ax - width + 0.035, 0.04)
        inner = np.maximum(inner, 3.5 - z)
        mouth = np.maximum(sd.poly(v, z, [(0.3, 3.53), (0.7, 3.53), (0.7, 3.93), (0.3, 3.93)], 0.02), ax - width + 0.035)
        f = sd.cut(sd.cut(f, inner, 0.0), mouth, 0.012)
        lip = np.sqrt((v - 0.42 - (z - 3.5) * 0.19) ** 2 + np.maximum(sd.rect(ax, z, (0, 3.72), (0.52, 0.46), 0.07), -1) ** 2) - 0.022
        return sd.join(f, lip, 0.012)

    parts = [sd.carve(case, (-0.4, 1.8, 2.9), (0.4, 2.9, 3.5), "ZincAlloy", triangles=1600, h=0.012, label="blower"),
             sd.carve(scoop, (-0.45, 1.8, 3.38), (0.45, 3.0, 4.05), "Chrome", triangles=1900, h=0.011, label="scoop")]
    k = Kit()
    for i in (-1, 0, 1):
        k.rod((i * 0.15, MID_Y + 0.3, 3.72), (i * 0.15, MID_Y + 0.315, 3.722), 0.068, "ColorPlastic", "#c8232c", sides=20)
        k.lathe([(0.072, -0.02), (0.085, -0.02), (0.085, 0.03), (0.072, 0.03)], "Chrome", (i * 0.15, MID_Y + 0.3, 3.72), "Y", sides=20,
                cap=False)
    k.rod((-0.24, MID_Y + 0.33, 3.72), (0.24, MID_Y + 0.33, 3.72), 0.012, "Gunmetal", sides=6)
    k.bolts([(sx * 0.18, MID_Y + dy, 3.445) for sx in (-1, 1) for dy in (-0.29, -0.1, 0.1, 0.29)], "Z", 0.022, washer=False)
    # Toothed belt over blower, idler and crank pulley.
    y = MID_Y + 0.55
    for x, z, r in ((0, 3.26, 0.12), (0.13, 3.03, 0.055), (0, CRANK_Z, 0.13)):
        k.rod((x, y - 0.07, z), (x, y + 0.08, z), r - 0.012, "BrushedSteel", sides=20, edge=0.01)
        k.lathe([(r * 0.9, 0), (r + 0.03, 0.0), (r + 0.03, 0.018), (r * 0.5, 0.03), (0, 0.03)], "BrushedSteel", (x, y + 0.075, z), "Y",
                sides=20)
    belt = _belt([((0, 3.26), 0.12), ((0, CRANK_Z), 0.13)])
    k.ribbon([(x, y, z) for x, z in belt], 0.12, 0.022, "TireRubber", across="Y")
    return parts + [k]


def _belt(pulleys):
    (c0, r0), (c1, r1) = pulleys
    out = []
    for i in range(13):
        a = math.pi * i / 12
        out.append((c0[0] + r0 * math.cos(a), c0[1] + r0 * math.sin(a)))
    for i in range(13):
        a = math.pi + math.pi * i / 12
        out.append((c1[0] + r1 * math.cos(a), c1[1] + r1 * math.sin(a)))
    return out + out[:1]


def headers():
    """Four pipes a side into a collector, then under the cab to the foot of the stack."""
    k = Kit()
    for i in range(4):
        y = MID_Y + 0.36 - 0.24 * i
        k.tube([(0.36, y, 2.86), (0.55 + 0.015 * i, y - 0.04, 2.84 - 0.02 * i), (0.62, 1.74 - 0.02 * i, 2.5 - 0.035 * i),
                (0.66, 1.44, 2.38)], 0.042, "Chrome", radius=0.13, sides=7, steps=2, sym=True)
        k.box((0.36, y, 2.86), (0.03, 0.13, 0.13), "ZincAlloy", turn=(0, 45, 0), bevel=0.01, sym=True)
    k.tube([(0.655, 1.5, 2.4), (0.72, 1.1, 2.28), (0.78, 0.4, 2.0), (0.8, -0.72, 2.0), (1.0, -1.02, 2.06), (1.15, -1.12, 2.2),
            (1.15, -1.12, 2.5)], 0.075, "Chrome", radius=0.16, sides=11, steps=2, sym=True)
    k.lathe([(0.075, 0), (0.095, 0.02), (0.095, 0.05), (0.075, 0.07)], "ZincAlloy", (0.77, 0.52, 2.05), (0.08, -0.92, -0.38), sides=14,
            sym=True, cap=False)
    # Mufflers under the doors.
    k.rod((0.79, 0.25, 2.0), (0.8, -0.5, 2.0), 0.13, "BrushedSteel", sides=18, edge=0.03, sym=True)
    return k


def cooling():
    """Radiator behind the grille, with its hoses."""
    k = Kit()
    y = 3.13
    k.box((0, y, 2.78), (1.06, 0.09, 0.6), "Gunmetal", bevel=0.012)
    for i in range(14):
        k.box((0, y - 0.05, 2.52 + i * 0.04), (1.0, 0.012, 0.012), "ZincAlloy", bevel=0)
    for z in (3.12, 2.44):
        k.box((0, y, z), (1.12, 0.14, 0.12), "Copper", bevel=0.03)
    k.rod((0.3, y, 3.17), (0.3, y, 3.24), 0.05, "ZincAlloy", sides=12, edge=0.01)
    k.tube([(-0.3, y, 3.12), (-0.3, 2.92, 3.14), (-0.12, 2.72, 3.08), (-0.1, 2.62, 3.05)], 0.045, "BlackPlastic", radius=0.12)
    k.tube([(0.36, y, 2.46), (0.36, 2.95, 2.46), (0.2, 2.75, 2.7)], 0.045, "BlackPlastic", radius=0.12)
    return k


def fan(model):
    """A node of its own, because it turns."""
    k = Kit()
    x, y, z = at = (0.0, 3.0, 2.95)
    k.rod((x, y - 0.03, z), (x, y + 0.02, z), 0.06, "ZincAlloy", sides=14)
    for i in range(6):
        a = math.tau * i / 6
        k.box((x + 0.15 * math.cos(a), y, z + 0.15 * math.sin(a)), (0.2, 0.012, 0.08), "ColorPlastic", "#f2c21a", bevel=0.004,
              turn=(24, -math.degrees(a), 0))
    model.node("Spin_Z_Fan", [k], origin=at)


def build():
    return [block(), valve_covers(), *blower(), headers(), cooling()]
