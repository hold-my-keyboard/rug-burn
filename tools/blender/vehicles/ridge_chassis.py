# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Ridgeback: ladder frame, portal axles, long coil-overs, links, gearbox, skid plate, rock sliders."""

import numpy as np

import crawler_chassis as cc
import lettering
import ridge_shape as r
import sculpt as sd
from crawler_kit import Kit

SPRING = "#1f8fe8"
RAIL = 0.46
PORTAL = 0.2
TUBE_Z = r.HUB_Z + PORTAL
DIFF = 0.36            # the differentials sit right of the middle, clear of the engine

REAR_TOWER = 1.065     # between the missile rack (half width 0.92) and the rim of the deck (1.13): only slim coils fit
# Radius of the coils and of their wire.
FRONT_COIL, REAR_COIL = (0.13, 0.03), (0.095, 0.025)

# (chassis end, axle end) on the right side; mirrored for the left.
SHOCKS = {
    "F": {"A": ((0.64, r.FRONT_Y + 0.36, 2.66), (0.79, r.FRONT_Y + 0.15, 1.52)),
          "B": ((0.64, r.FRONT_Y - 0.36, 2.66), (0.79, r.FRONT_Y - 0.15, 1.52))},
    "R": {"A": ((REAR_TOWER, r.REAR_Y + 0.3, 3.44), (0.865, r.REAR_Y + 0.15, 1.52)),
          "B": ((REAR_TOWER, r.REAR_Y - 0.32, 3.08), (0.865, r.REAR_Y - 0.15, 1.52))},
}


def links(front):
    """Four bars per axle as (name, chassis end, axle end)."""
    s, hub = (1, r.FRONT_Y) if front else (-1, r.REAR_Y)
    out = []
    for right in (True, False):
        m = 1 if right else -1
        out.append(("R" if right else "L", "Lower", (m * RAIL, s * 0.76, 1.7), (m * 0.74, hub - s * 0.18, r.HUB_Z - 0.03)))
        crown = 0.29 if right else 0.125
        out.append(("R" if right else "L", "Upper", (m * 0.42, s * 0.84, 2.02), (m * 0.3, hub - s * 0.08, TUBE_Z + crown + 0.085)))
    return out


def frame():
    """Two boxed rails that rise over the axles, cross members, shock towers."""
    k = Kit()

    def rail(points, wide, high):
        rings = []
        for i, (y, z) in enumerate(points):
            a, b = points[max(i - 1, 0)], points[min(i + 1, len(points) - 1)]
            dy, dz = b[0] - a[0], b[1] - a[1]
            length = (dy * dy + dz * dz) ** 0.5
            ny, nz = -dz / length * high / 2, dy / length * high / 2
            c = 0.018
            ring = []
            for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                for cu, cv in (((c, 0), (0, c)) if u * v > 0 else ((0, c), (c, 0))):
                    x = u * (wide / 2 - cu)
                    t = v * (1 - cv / (high / 2))
                    ring.append((RAIL + x, y + ny * t, z + nz * t))
            rings.append(ring)
        k.loft(rings, "Gunmetal", sym=True)

    path = [(3.12, 2.0), (2.98, 2.12), (2.82, 2.37), (2.62, 2.46), (1.72, 2.46), (1.5, 2.34), (1.22, 1.96), (1.04, 1.86), (-1.0, 1.86),
            (-1.18, 1.96), (-1.46, 2.34), (-1.68, 2.46), (-2.62, 2.46), (-2.82, 2.37), (-2.98, 2.14), (-3.1, 2.04)]
    rail(path, 0.13, 0.165)
    for y, z, rad in ((2.95, 2.22, 0.05), (1.35, 2.14, 0.06), (0.55, 1.84, 0.05), (-0.55, 1.84, 0.05), (-1.3, 2.14, 0.06), (-2.74, 2.4, 0.045),
                      (-2.98, 2.18, 0.05)):
        k.rod((-RAIL, y, z), (RAIL, y, z), rad, "Gunmetal", sides=9)
    for y in (0.2, -0.2, 0.8, -0.8):
        k.lathe([(0.045, 0), (0.045, 0.012), (0.03, 0.012)], "Gunmetal", (RAIL + 0.064, y, 1.86), "X", sides=12, sym=True)
    # Front shock hoops and rear towers.
    k.tube([(RAIL + 0.03, r.FRONT_Y + 0.6, 2.42), (0.64, r.FRONT_Y + 0.46, 2.71), (0.64, r.FRONT_Y - 0.46, 2.71),
            (RAIL + 0.03, r.FRONT_Y - 0.6, 2.42)], 0.045, "Gunmetal", radius=0.1, sides=9, steps=3, sym=True)
    k.tube([(RAIL + 0.03, r.REAR_Y + 0.62, 2.46), (0.9, r.REAR_Y + 0.56, 2.6), (REAR_TOWER, r.REAR_Y + 0.42, 3.44), (REAR_TOWER, r.REAR_Y + 0.2, 3.47),
            (REAR_TOWER, r.REAR_Y - 0.38, 3.11), (0.98, r.REAR_Y - 0.52, 2.64), (RAIL + 0.03, r.REAR_Y - 0.6, 2.46)], 0.042, "TrimPaint",
           radius=0.1, sides=10, steps=3, sym=True)
    for letter in "FR":
        for top, _ in SHOCKS[letter].values():
            for dx in (-0.085, 0.085):
                k.plate([(-0.06, -0.08), (0.06, -0.08), (0.045, 0.035), (-0.045, 0.035)], 0.028, "Gunmetal", (top[0] + dx, top[1], top[2] + 0.02),
                        sym=True, bevel=0)
    for front in (True, False):
        for _, _, p, _ in links(front):
            for dx in (-0.085, 0.085):
                k.plate([(-0.09, 0.13), (0.09, 0.13), (0.05, -0.085), (-0.05, -0.085)] if p[2] < 1.86 else
                        [(-0.09, -0.12), (0.09, -0.12), (0.05, 0.085), (-0.05, 0.085)], 0.028, "Gunmetal", (p[0] + dx, p[1], p[2]), bevel=0)
    # Rock sliders: a stout tube with a kick-out, legs to the frame, dimpled step plate.
    k.tube([(1.12, 1.04, 1.79), (1.31, 0.9, 1.74), (1.33, -0.78, 1.74), (1.12, -0.94, 1.79)], 0.062, "BlackPlastic", radius=0.12, sides=11, steps=3,
           sym=True)
    k.rod((1.14, 0.98, 1.8), (1.14, -0.88, 1.8), 0.05, "BlackPlastic", sides=10, sym=True)
    for y in (0.72, 0.0, -0.66):
        k.rod((RAIL + 0.05, y, 1.84), (1.3, y, 1.755), 0.042, "BlackPlastic", sides=10, sym=True)
    k.plate([(-0.66, -0.045), (0.82, -0.045), (0.82, 0.045), (-0.66, 0.045)], 0.02, "BrushedSteel", (1.235, 0, 1.81), u="Y", v="-X", sym=True,
            bevel=0.005)
    for i in range(9):
        k.lathe([(0.03, -0.01), (0.022, 0.012), (0.014, 0.004)], "BrushedSteel", (1.235, -0.56 + 0.16 * i, 1.82), "Z", sides=8, sym=True, cap="end")
    return k


def gearbox():
    """Gearbox and a transfer case with its outputs right of the middle."""

    def f(x, y, z):
        f = sd.rod(x, y, z, (0, 0.25, 1.96), (0, 1.3, 2.2), 0.15, 0.19)
        f = sd.blend(f, sd.rod(x, y, z, (0, 1.3, 2.2), (0, 1.52, 2.3), 0.24, 0.27), 0.1)
        case = sd.blend(sd.drum(x, y, z, (0, -0.2, 1.94), (0, 0.24, 1.94), 0.2, 0.05), sd.drum(x, y, z, (DIFF, -0.2, 1.8), (DIFF, 0.2, 1.8), 0.19, 0.05), 0.12)
        f = sd.blend(f, case, 0.1)
        f = sd.join(f, sd.drum(x, y, z, (DIFF, -0.33, 1.8), (DIFF, 0.33, 1.8), 0.105, 0.02), 0.04)
        return f

    casting = sd.carve(f, (-0.5, -0.5, 1.45), (0.75, 1.9, 2.75), "ZincAlloy", triangles=1000, h=0.018, sym=False, label="gearbox")
    k = Kit()
    for s in (-1, 1):
        k.rod((DIFF, s * 0.32, 1.8), (DIFF, s * 0.37, 1.8), 0.1, "BrushedSteel", sides=16, edge=0.015)
    return [casting, k]


SKID_TEXT = [(lettering.strokes("RUG BURN 1:64", 0.1, (0.0, 0.13)), 0.012), (lettering.strokes("RIDGEBACK", 0.155, (0.0, -0.12)), 0.017)]


def skid_plate():
    """The base plate of the toy with raised lettering, hung under the frame, and its two rivets."""

    def f(x, y, z):
        lift = 0.6 * np.maximum(np.abs(y) - 0.78, 0)
        sheet = np.abs(z - 1.575 - lift) - 0.02
        f = sd.both(sheet, sd.rect(x, y, (0, 0), (1.0, 1.96), 0.1), 0.01)
        for lines, weight in SKID_TEXT:
            words = sd.both(lettering.written(y, x, lines, weight), np.abs(z - 1.552) - 0.02, 0.006)
            f = sd.join(f, words, 0.005)
        # Peg holes of the display box, with a raised rim.
        peg = sd.disc(x, np.abs(y), (0, 0.9), 0.05)
        f = sd.join(f, np.maximum(np.abs(peg) - 0.018, np.abs(z - 1.552 - lift) - 0.018), 0.006)
        f = sd.cut(f, peg, 0.007)
        for x0 in (-0.33, 0.33):
            slot = sd.rect(x, np.abs(y), (x0, 0.86), (0.2, 0.05), 0.024)
            f = sd.cut(f, slot, 0.006)
        return f

    plate = sd.carve(f, (-0.6, -1.1, 1.45), (0.6, 1.1, 1.8), "ZincAlloy", triangles=1800, h=0.009, sym=False, label="skid plate")
    k = Kit()
    for y in (-0.7, 0.7):
        k.lathe([(0.085, -0.02), (0.08, 0.02), (0.05, 0.036), (0.034, 0.02), (0.0, 0.015)], "BrushedSteel", (0, y, 1.558), "-Z", sides=18, cap="end")
    for y in (-0.55, 0.55):
        k.rod((-RAIL, y, 1.57), (-RAIL, y, 1.86), 0.035, "Gunmetal", sides=8, sym=True)
    return [plate, k]


def running_gear(model):
    for front in (True, False):
        letter = "F" if front else "R"
        hub = (0, r.FRONT_Y if front else r.REAR_Y, r.HUB_Z)
        bars = links(front)
        pins = [(m * b[0], b[1], b[2]) for _, b in SHOCKS[letter].values() for m in (1, -1)]
        cc.axle(model, f"Axle_{letter}", hub, 1.2, pumpkin=0.28, tube=0.12, offset=DIFF, toward=-1 if front else 1, portal=PORTAL,
                truss="TrimPaint", links=[b for _, _, _, b in bars], shocks=pins)
        for right in (True, False):
            m = 1 if right else -1
            tag = letter + ("R" if right else "L")
            for part, (a, b) in SHOCKS[letter].items():
                cc.coilover(model, f"Shock_{tag}_{part}", (m * a[0], a[1], a[2]), (m * b[0], b[1], b[2]), SPRING, "Chrome",
                            radius=(FRONT_COIL if front else REAR_COIL)[0], wire=(FRONT_COIL if front else REAR_COIL)[1],
                            turns=6.5 if front else 9, reservoir=None)
        for tag, part, a, b in bars:
            cc.link(model, f"Link_{letter}{tag}_{part}", a, b, r=0.055)
        s = 1 if front else -1
        cc.shaft(model, f"Shaft_{letter}", (DIFF, s * 0.42, 1.8), (DIFF, hub[1] - s * 0.68, TUBE_Z + 0.052), r=0.06)
