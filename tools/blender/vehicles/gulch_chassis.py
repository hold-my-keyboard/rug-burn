# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Big Gulch: tube frame, transfer case, axles, shocks, four-link bars, drive shafts, skid plate."""

import numpy as np

import crawler_chassis as cc
import gulch_shape as g
import lettering
import sculpt as sd
from crawler_kit import Kit

FRAME = "TrimPaint"
SPRING = "#ffc21a"
AXLE_Y, AXLE_Z = g.WHEEL_Y, g.HUB_Z
RAIL_X, LOW_X = 0.5, 0.46
LOW_Z, MID_Z, HIGH_Z = 1.62, 2.12, 2.6

# Strut points of the front right corner: (chassis end, axle end). Other corners are mirror images.
REAR_DROP = 0.11       # the rear hoops stand lower than the front ones: the base of a missile rack lies above them
SHOCKS = {"A": ((0.74, AXLE_Y + 0.4, 3.02), (0.84, AXLE_Y + 0.17, 1.47)),
          "B": ((0.74, AXLE_Y - 0.4, 3.02), (0.84, AXLE_Y - 0.17, 1.47))}
LINKS = {"Lower": ((LOW_X, 0.8, 1.62), (0.86, AXLE_Y - 0.2, 1.2)), "Upper": ((0.56, 0.86, 2.1), (0.3, AXLE_Y - 0.1, 1.73))}


def corner(p, front, right):
    return (p[0] if right else -p[0], p[1] if front else -p[1], p[2])


def frame():
    """Bent main rails that arch over both axles, a zigzag between them, cross tubes, shock hoops."""
    k = Kit()
    for sy in (1, -1):
        k.tube([(RAIL_X, sy * 3.3, 2.26), (RAIL_X, sy * 3.08, 2.56), (RAIL_X, sy * 1.74, HIGH_Z + 0.02), (0.56, sy * 1.24, MID_Z),
                (0.56, 0, MID_Z)], 0.082, FRAME, radius=0.24, steps=3, sides=10, sym=True)
        k.tube([(LOW_X, 0, LOW_Z), (LOW_X, sy * 1.06, LOW_Z), (RAIL_X, sy * 1.76, HIGH_Z - 0.04)], 0.07, FRAME, radius=0.2,
               sides=9, steps=3, sym=True)
        zigzag = [(LOW_X, 1.0, LOW_Z), (0.56, 0.68, MID_Z), (LOW_X, 0.34, LOW_Z), (0.56, 0.0, MID_Z)]
        for a, b in zip(zigzag, zigzag[1:]):
            k.tube([(a[0], sy * a[1], a[2]), (b[0], sy * b[1], b[2])], 0.045, FRAME, sides=7, sym=True)
        for y, x, z, r in ((1.06, LOW_X, LOW_Z, 0.06), (0.36, LOW_X, LOW_Z, 0.05), (1.24, 0.56, MID_Z, 0.06),
                           (3.1, RAIL_X, 2.54, 0.06)):
            k.rod((-x, sy * y, z), (x, sy * y, z), r, FRAME, sides=10)
        # Hoops that carry the upper shock mounts, braced to the rails.
        drop = 0.0 if sy > 0 else REAR_DROP
        k.tube([(RAIL_X, sy * (AXLE_Y + 0.62), HIGH_Z - 0.02), (0.74, sy * (AXLE_Y + 0.5), 3.08 - drop), (0.74, sy * (AXLE_Y - 0.5), 3.08 - drop),
                (RAIL_X, sy * (AXLE_Y - 0.62), HIGH_Z)], 0.055, FRAME, radius=0.13, sides=10, steps=3, sym=True)
        for dy in (-0.4, 0.4):
            for dx in (-0.09, 0.09):
                k.plate([(-0.075, -0.1), (0.075, -0.1), (0.06, 0.09), (-0.06, 0.09)], 0.03, "Gunmetal",
                        (0.74 + dx, sy * (AXLE_Y + dy), 3.05 - drop), sym=True, bevel=0)
        # Ears for the four-link bars.
        for _, (p, _) in LINKS.items():
            for dx in (-0.09, 0.09):
                k.plate([(-0.09, 0.09), (0.09, 0.09), (0.05, -0.1), (-0.05, -0.1)], 0.03, "Gunmetal", (p[0] + dx, sy * p[1], p[2]),
                        sym=True, bevel=0)
        # Outriggers under the cab and the bumper brackets.
        k.tube([(0.56, sy * 0.72, MID_Z), (1.16, sy * 0.72, MID_Z + 0.04)], 0.05, FRAME, sides=10, sym=True)
        k.rod((1.16, sy * 0.72, MID_Z), (1.16, sy * 0.72, MID_Z + 0.12), 0.09, "BlackPlastic", sides=14, sym=True)
        k.box((RAIL_X, sy * 3.36, 2.22), (0.2, 0.05, 0.34), "Gunmetal", bevel=0.012, sym=True)
        k.bolts([(RAIL_X + dx, sy * 3.385, 2.22 + dz) for dx in (-0.06, 0.06) for dz in (-0.11, 0.11)], (0, sy, 0), 0.028,
                sym=True, washer=False)
    # Rock steps under the doors.
    k.tube([(1.16, -0.86, MID_Z), (1.3, -0.72, 1.98), (1.3, 0.72, 1.98), (1.16, 0.86, MID_Z)], 0.05, FRAME, radius=0.12, sides=12, steps=4,
           sym=True)
    k.plate([(-0.62, -0.055), (0.62, -0.055), (0.62, 0.055), (-0.62, 0.055)], 0.03, "BlackPlastic", (1.24, 0, 2.015), u="Y",
            v="-X", sym=True)
    return k


def gearbox():
    """Bell housing, gearbox and transfer case as one casting."""

    def f(x, y, z):
        ax = np.abs(x)
        f = sd.rod(x, y, z, (0, 0.2, 1.98), (0, 1.05, 2.36), 0.16, 0.2)
        f = sd.blend(f, sd.rod(x, y, z, (0, 1.2, 2.44), (0, 1.62, 2.7), 0.24, 0.3), 0.12)
        case = sd.box(x, y, z, (0, 0.0, 1.88), (0.6, 0.56, 0.36), 0.12)
        f = sd.blend(f, case, 0.12)
        f = sd.join(f, sd.drum(x, y, z, (0, -0.4, 1.8), (0, 0.4, 1.8), 0.13, 0.02), 0.05)
        for y0 in (-0.13, 0.13):
            rib = np.maximum(np.maximum(np.abs(y - y0) - 0.02, ax - 0.33), np.abs(z - 1.88) - 0.205)
            f = sd.join(f, rib, 0.02)
        return f

    casting = sd.carve(f, (-0.6, -0.6, 1.5), (0.6, 2.05, 3.05), "ZincAlloy", triangles=1200, h=0.02, label="gearbox")
    k = Kit()
    for s in (-1, 1):
        k.rod((0, s * 0.4, 1.8), (0, s * 0.45, 1.8), 0.115, "BrushedSteel", sides=18, edge=0.02)
        k.bolts([(0.24, s * 0.285, 1.78), (0.24, s * 0.285, 1.97)], (0, s, 0), 0.028, sym=True, washer=False)
    return [casting, k]


SKID_TEXT = [(lettering.strokes("RUG BURN 1:64", 0.105, (0.0, 0.13)), 0.0125),
             (lettering.strokes("BIG GULCH", 0.17, (0.0, -0.13)), 0.018)]


def skid_plate():
    """The base plate of the toy, readable from below, with its two big rivets."""

    def f(x, y, z):
        lift = 0.55 * np.maximum(np.abs(y) - 0.86, 0) + 0.5 * np.maximum(np.abs(x) - 0.4, 0)
        sheet = np.abs(z - 1.525 - lift) - 0.022
        f = sd.both(sheet, sd.rect(x, y, (0, 0), (1.06, 2.16), 0.12), 0.012)
        for lines, weight in SKID_TEXT:
            words = sd.both(lettering.written(y, x, lines, weight), np.abs(z - 1.5) - 0.02, 0.006)
            f = sd.join(f, words, 0.005)
        border = np.maximum(np.abs(sd.rect(x, y, (0, 0), (0.76, 1.68), 0.08)) - 0.012, np.abs(z - 1.5) - 0.014)
        f = sd.join(f, border, 0.006)
        # Peg holes of the display box, with a raised rim.
        peg = sd.disc(x, np.abs(y), (0, 0.98), 0.062)
        f = sd.join(f, np.maximum(np.abs(peg) - 0.02, np.abs(z - 1.5 - lift) - 0.018), 0.006)
        f = sd.cut(f, peg, 0.008)
        return f

    plate = sd.carve(f, (-0.6, -1.15, 1.4), (0.6, 1.15, 1.8), "ZincAlloy", triangles=2100, h=0.009, sym=False, label="skid plate")
    k = Kit()
    for y in (-0.92, 0.92):
        for x in (-0.36, 0.36):
            k.lathe([(0.075, -0.02), (0.07, 0.02), (0.045, 0.035), (0.03, 0.02), (0.0, 0.015)], "BrushedSteel", (x, y, 1.53),
                    "-Z", sides=16)
    return [plate, k]


def running_gear(model):
    """Axles, shocks, links and shafts as nodes of their own."""
    for front in (True, False):
        letter = "F" if front else "R"
        links = [corner(b, front, s) for _, b in LINKS.values() for s in (True, False)]
        shocks = [corner(b, front, s) for _, b in SHOCKS.values() for s in (True, False)]
        cc.axle(model, f"Axle_{letter}", (0, AXLE_Y if front else -AXLE_Y, AXLE_Z), 1.42, pumpkin=0.32, toward=-1 if front else 1,
                links=links, shocks=shocks)
        for right in (True, False):
            tag = letter + ("R" if right else "L")
            for part, (a, b) in SHOCKS.items():
                a = (a[0], a[1], a[2] - (0.0 if front else REAR_DROP))
                cc.coilover(model, f"Shock_{tag}_{part}", corner(a, front, right), corner(b, front, right), SPRING, "Chrome",
                            reservoir=None)
            for part, (a, b) in LINKS.items():
                cc.link(model, f"Link_{tag}_{part}", corner(a, front, right), corner(b, front, right))
        s = 1 if front else -1
        cc.shaft(model, f"Shaft_{letter}", (0, s * 0.5, 1.8), (0, s * (AXLE_Y - 0.72), AXLE_Z + 0.052))
