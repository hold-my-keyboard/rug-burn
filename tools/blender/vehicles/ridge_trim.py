# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Ridgeback: face, lamps, steel bumpers with the winch, flares, mirrors, handles, wipers."""

import math

import numpy as np

import ridge_shape as r
import sculpt as sd
from crawler_fittings import headlamp_lens, number_plate
from crawler_kit import Kit

LAMP = (0.85, 2.45)
TAIL_LAMP = (1.0, 2.45)
ROPE = "#ff8a1e"
HOOK = "#e8421a"


def _mask(x, z, shrink=0.0):
    return sd.rect(x, z, (0, 2.45), (2.0, 0.46), 0.1) + shrink


def face():
    """A black mask set into the body: five stout louvres between two deep round lamps."""

    def mask(x, y, z):
        ax = np.abs(x)
        depth = r.nose(x, y, z)
        ring = sd.both(np.abs(_mask(x, z) + 0.03) - 0.035, np.abs(depth + 0.05) - 0.075, 0.018)
        back = np.maximum(np.abs(depth + 0.17) - 0.022, _mask(x, z))
        f = sd.join(ring, back, 0.02)
        for k in range(4):
            z0 = 2.30 + 0.1 * k
            tilt = depth + 0.08 + 0.5 * (z - z0)
            bar = sd.both(np.abs(tilt) - 0.062, np.abs(z - z0 - 0.02) - 0.022, 0.012)
            f = np.minimum(f, np.maximum(bar, ax - 0.6))
        post = sd.both(np.abs(ax - 0.6) - 0.022, np.abs(depth + 0.09) - 0.075, 0.01)
        f = sd.join(f, np.maximum(post, _mask(x, z)), 0.012)
        cup = np.sqrt((ax - LAMP[0]) ** 2 + (z - LAMP[1]) ** 2)
        tube = sd.both(np.abs(cup - 0.19) - 0.018, np.abs(depth + 0.05) - 0.09, 0.01)
        return sd.join(sd.cut(f, np.maximum(cup - 0.18, -depth - 0.14), 0.0), tube, 0.012)

    def bezel(x, y, z):
        q = np.sqrt((np.abs(x) - LAMP[0]) ** 2 + (z - LAMP[1]) ** 2)
        rim = sd.both(np.abs(q - 0.158) - 0.02, np.abs(y - 3.06) - 0.05, 0.012)
        bowl = np.maximum(np.abs(np.sqrt(q * q + (y - 3.22) ** 2) - 0.24) - 0.014, np.maximum(q - 0.165, y - 3.09))
        return sd.join(rim, bowl, 0.01)

    lo, hi = (-1.15, 2.75, 2.15), (1.15, 3.25, 2.75)
    k = Kit()
    # Emblem: two peaks over a line, in a round badge on a stout middle post.
    y = r.NOSE + 0.02
    k.box((0, y - 0.08, 2.45), (0.09, 0.08, 0.38), "BlackPlastic", bevel=0.015)
    k.lathe([(0.115, -0.06), (0.115, 0.02), (0.102, 0.034), (0.094, 0.024), (0, 0.024)], "Chrome", (0, y - 0.01, 2.45), "Y", sides=24)
    k.plate([(-0.075, -0.035), (0.075, -0.035), (0.032, 0.028), (0.012, 0.0), (-0.018, 0.055)], 0.022, "TrimPaint", (0, y + 0.018, 2.45),
            u="-X", v="Z", bevel=0.005)
    k.box((0, y + 0.018, 2.396), (0.11, 0.02, 0.014), "TrimPaint", bevel=0.004)
    # Marker lamps on the fender fronts.
    for s in (-1, 1):
        k.box((s * 1.13, 2.935, 2.735), (0.17, 0.05, 0.075), "BlackPlastic", bevel=0.015)
        k.box((s * 1.13, 2.957, 2.735), (0.135, 0.03, 0.045), "SignalLens", bevel=0.01)
    headlamp_lens(k, (LAMP[0], 3.077, LAMP[1]), 0.144)
    return [sd.carve(mask, lo, hi, "BlackPlastic", triangles=1600, h=0.0125, label="mask"),
            sd.carve(bezel, lo, hi, "Chrome", triangles=1000, h=0.011, label="lamp bowls"), k]


def flares():
    """Bolted-on plastic lips around the trapezoid wheel openings."""

    def f(x, y, z):
        ax = np.abs(x)
        a, s = r.arches(y, z), r.side(x, y, z)
        lip = sd.both(np.abs(a - 0.02) - 0.045, np.abs(s - 0.0) - 0.034, 0.02)
        lip = np.maximum(lip, np.maximum(r.ROCKER + 0.03 - z, ax - 1.298))
        return np.maximum(np.maximum(lip, np.maximum(y - 2.86, -3.02 - y)), 1.12 - ax)

    k = Kit()
    for path in (r.ARCH_F, r.ARCH_R):
        (y0, z0), (y1, z1), (y2, _) = path[0], path[1], path[2]
        s = 1 if y0 > 0 else -1
        for t in (0.42, 0.62, 0.82):
            y, z = y0 + (y1 - y0) * t - s * 0.045, z0 + (z1 - z0) * t + 0.02
            k.rivets([(1.262, y, z)], "X", 0.024, "Gunmetal", sym=True)
        for t in (0.22, 0.45, 0.68, 0.88):
            k.rivets([(1.262, y1 + (y2 - y1) * t, z1 + 0.03)], "X", 0.024, "Gunmetal", sym=True)
    return [sd.carve(f, (-1.4, -3.1, 1.8), (1.4, 3.0, 2.85), "BlackPlastic", triangles=1300, h=0.0135, label="flares"), k]


def _bumper(front):
    """Folded steel plate: sloped chin, flat top, raised ends, cut-outs for the lamps."""
    s = 1 if front else -1
    wide = 0.92 if front else 0.97

    def f(x, y, z):
        ax, v = np.abs(x), s * y
        chin = 0.5 * np.maximum(ax - 0.55, 0)
        prof = [(3.08, 1.9), (3.1, 1.68), (3.2, 1.64), (3.27, 1.72), (3.27, 1.96), (3.22, 2.0), (3.08, 2.0)]
        wrap = 0.35 * np.maximum(ax - 0.6, 0) ** 2
        base = sd.both(sd.poly(v + wrap, z, prof, 0.03), ax - wide, 0.03)
        base = sd.both(base, 1.64 + chin - z, 0.02)
        hollow = np.maximum(sd.poly(v + wrap, z, prof, 0.03) + 0.05, ax - wide + 0.05)
        f = sd.cut(base, np.maximum(hollow, v - 3.3), 0.0)
        pocket = np.maximum(sd.rect(ax, z, (0.72, 1.86), (0.22, 0.13), 0.04), 3.05 - v)
        f = sd.cut(f, pocket, 0.012)
        # A pressed stiffening groove.
        groove = np.maximum(sd.rect(ax, z, (0, 1.945), (1.1, 0.03), 0.014), 3.255 - v - wrap)
        return sd.cut(f, groove, 0.008)

    y0, y1 = (2.85, 3.4) if front else (-3.4, -2.85)
    return sd.carve(f, (-1.1, y0, 1.55), (1.1, y1, 2.1), "Gunmetal", triangles=1200, h=0.0125, label="bumper")


def _bumper_fittings(k, s):
    """What both bumpers have: mount plate, shackles, pocket lamps, brackets. `s` is the direction along y."""
    k.plate([(-0.3, -0.12), (0.3, -0.12), (0.34, 0.0), (0.3, 0.12), (-0.3, 0.12), (-0.34, 0.0)], 0.05, "BrushedSteel", (0, s * 3.275, 1.85),
            u=(-s, 0, 0), v="Z")
    k.bolts([(sx * 0.24, s * 3.298, 1.85 + sz * 0.07) for sx in (-1, 1) for sz in (-1, 1)], (0, s, 0), 0.03)
    for m in (-1, 1):
        k.box((m * 0.46, s * 3.04, 1.9), (0.15, 0.2, 0.16), "Gunmetal", bevel=0.015)
        # Shackle: a bow through an ear on the bumper.
        x = m * 0.48
        k.box((x, s * 3.3, 1.79), (0.04, 0.12, 0.11), "Gunmetal", bevel=0.01)
        k.tube([(x - 0.062, s * 3.315, 1.79), (x - 0.07, s * 3.39, 1.75), (x, s * 3.47, 1.71), (x + 0.07, s * 3.39, 1.75), (x + 0.062, s * 3.315, 1.79)],
               0.024, "ColorPlastic", HOOK, radius=0.05, sides=8, steps=3)
        k.rod((x - 0.095, s * 3.32, 1.79), (x + 0.095, s * 3.32, 1.79), 0.021, "ZincAlloy", sides=8)


def front_bumper():
    k = Kit()
    _bumper_fittings(k, 1)
    # Pocket lamps in amber.
    for m in (-1, 1):
        k.box((m * 0.72, 3.17, 1.86), (0.2, 0.04, 0.11), "Chrome", bevel=0.012)
        k.box((m * 0.72, 3.185, 1.86), (0.17, 0.04, 0.085), "SignalLens", bevel=0.012)
    winch(k)
    # Hoop with two small driving lamps.
    k.tube([(0.52, 3.12, 1.98), (0.52, 3.22, 2.1), (0.44, 3.26, 2.68), (-0.44, 3.26, 2.68), (-0.52, 3.22, 2.1), (-0.52, 3.12, 1.98)], 0.036,
           "Gunmetal", radius=0.12, sides=12)
    for m in (-1, 1):
        k.box((m * 0.2, 3.26, 2.71), (0.05, 0.05, 0.06), "Gunmetal", bevel=0.008)
        k.lathe([(0.0, -0.13), (0.06, -0.11), (0.095, -0.03), (0.1, 0.02), (0.092, 0.035)], "BlackPlastic", (m * 0.2, 3.26, 2.83), "Y", sides=20)
        k.lathe([(0.088, 0.02), (0.084, 0.036), (0.05, 0.048), (0, 0.052)], "HeadlightLens", (m * 0.2, 3.26, 2.83), "Y", sides=20)
    return [_bumper(True), k]


def winch(k):
    """Drum with real turns of rope between two gear housings; the hook hangs on the right shackle."""
    y, z = 3.12, 2.1
    for m in (-1, 1):
        k.box((m * 0.27, y, z), (0.09, 0.22, 0.22), "ZincAlloy", bevel=0.03)
        k.bolts([(m * 0.315, y + dy, z + dz) for dy in (-0.07, 0.07) for dz in (-0.07, 0.07)], (m, 0, 0), 0.016, washer=False)
    k.rod((0.31, y, z), (0.52, y, z), 0.095, "BlackPlastic", sides=18, edge=0.03)
    k.rod((-0.31, y, z), (-0.47, y, z), 0.085, "BrushedSteel", sides=18, edge=0.03)
    k.rod((-0.23, y, z), (0.23, y, z), 0.058, "Gunmetal", sides=14)
    k.spring((-0.215, y, z), (0.215, y, z), 0.078, 0.0165, 12, "ColorPlastic", ROPE, sides=4, per_turn=9)
    k.box((0, 3.255, z), (0.34, 0.035, 0.13), "BrushedSteel", bevel=0.015)
    k.box((0, 3.275, z), (0.2, 0.012, 0.05), "BlackPlastic", bevel=0.005)
    # The rope leaves the fairlead and runs to the shackle.
    k.tube([(0.02, 3.22, z), (0.02, 3.31, z), (0.14, 3.345, 2.0), (0.36, 3.36, 1.9)], 0.017, "ColorPlastic", ROPE, radius=0.05, sides=6, steps=3)
    k.rod((0.35, 3.36, 1.904), (0.385, 3.363, 1.886), 0.026, "BlackPlastic", sides=8)
    k.tube([(0.385, 3.363, 1.886), (0.45, 3.37, 1.86), (0.51, 3.385, 1.82), (0.5, 3.4, 1.755), (0.45, 3.4, 1.745), (0.425, 3.39, 1.775)], 0.02,
           "ColorPlastic", HOOK, radius=0.03, sides=8, steps=2)


def rear_bumper():
    k = Kit()
    _bumper_fittings(k, -1)
    for m in (-1, 1):
        k.lathe([(0.075, -0.05), (0.075, 0.02), (0.066, 0.03)], "BlackPlastic", (m * 0.72, -3.17, 1.86), "-Y", sides=18)
        k.lathe([(0.064, 0.015), (0.06, 0.03), (0.03, 0.04), (0, 0.042)], "HeadlightLens", (m * 0.72, -3.17, 1.86), "-Y", sides=18)
    # Step with a tread pattern, number plate.
    k.box((0, -3.12, 2.01), (1.5, 0.17, 0.028), "BlackPlastic", bevel=0.008)
    for i in range(15):
        k.box((-0.7 + i * 0.1, -3.12, 2.026), (0.075, 0.018, 0.016), "BlackPlastic", bevel=0, turn=(0, 0, 35 if i % 2 else -35))
    number_plate(k, (-0.6, -3.2, 2.08), -1)
    for x in (-0.7, -0.5):
        k.box((x, -3.185, 2.02), (0.03, 0.02, 0.08), "Gunmetal", bevel=0.005)
    return [_bumper(False), k]


def tail_lamps():
    """Upright lamps in black frames: red over amber over white, with moulded ribs."""
    k = Kit()
    for m in (-1, 1):
        x, z = m * TAIL_LAMP[0], TAIL_LAMP[1]
        y = -3.1
        k.box((x, y + 0.02, z), (0.23, 0.12, 0.33), "BlackPlastic", bevel=0.025)
        for dz, high, slot in ((0.075, 0.13, "TaillightLens"), (-0.035, 0.07, "SignalLens"), (-0.112, 0.065, "HeadlightLens")):
            k.box((x, y - 0.04, z + dz), (0.18, 0.04, high), slot, bevel=0.012)
            for i in range(4):
                k.box((x - 0.06 + 0.04 * i, y - 0.06, z + dz), (0.012, 0.012, high * 0.8), slot, bevel=0)
        for z0 in (2.25, 2.71):
            k.rod((m * 0.8, -3.165, z0 - 0.05), (m * 0.8, -3.165, z0 + 0.05), 0.026, "Gunmetal", sides=10, edge=0.006)
            k.box((m * 0.74, -3.145, z0), (0.12, 0.03, 0.085), "Gunmetal", bevel=0.008)
    k.box((0, -3.165, 2.77), (0.34, 0.05, 0.08), "BlackPlastic", bevel=0.016)
    k.box((0, -3.19, 2.765), (0.24, 0.03, 0.035), "Gunmetal", bevel=0.008)
    return k


def body_fittings():
    """Mirrors, wipers, hood latches, fuel cap, tow eye covers."""
    k = Kit()
    for m in (-1, 1):
        k.tube([(m * 1.2, 0.98, 2.96), (m * 1.4, 1.0, 3.0), (m * 1.43, 1.0, 3.12)], 0.024, "BlackPlastic", radius=0.05, sides=8)
        k.box((m * 1.45, 0.99, 3.22), (0.22, 0.09, 0.28), "BlackPlastic", bevel=0.035, turn=(0, 0, m * 8))
        k.box((m * 1.444, 0.942, 3.22), (0.17, 0.012, 0.22), "WindowTint", bevel=0.004, turn=(0, 0, m * 8))
        # Rubber latches that hold the hood down.
        for y in (1.9, 2.5):
            z = r.HOOD - 0.02 - 0.09 * ((y - 1.3) / 1.8) ** 2 - 0.018
            k.box((m * 1.035, y, r.FENDER + 0.005), (0.05, 0.1, 0.05), "Gunmetal", bevel=0.01)
            k.tube([(m * 1.035, y, r.FENDER + 0.02), (m * 1.02, y, z - 0.01), (m * 0.96, y, z + 0.028), (m * 0.91, y, z + 0.02)], 0.02, "BlackPlastic",
                   radius=0.03, sides=6)
            k.box((m * 0.905, y, z + 0.018), (0.05, 0.1, 0.03), "BlackPlastic", bevel=0.008)
        base = (m * 0.55, 1.35, 2.965)
        tip = (m * 0.1, 1.295, 3.13)
        k.rod(base, (base[0], base[1] + 0.03, base[2] + 0.02), 0.028, "BlackPlastic", sides=10)
        k.tube([(base[0], base[1] + 0.03, base[2] + 0.02), (tip[0], tip[1] + 0.03, tip[2])], 0.011, "BlackPlastic", sides=6)
        k.box((m * 0.36, 1.327, 3.075), (0.5, 0.018, 0.024), "BlackPlastic", bevel=0.005, turn=(0, m * 18, 0))
    k.lathe([(0.1, -0.02), (0.1, 0.02), (0.085, 0.035), (0.08, 0.02), (0, 0.02)], "BlackPlastic", (-1.25, -0.86, 2.62), "-X", sides=20)
    k.lathe([(0.055, 0.0), (0.055, 0.04), (0.045, 0.05), (0, 0.05)], "Chrome", (-1.25, -0.86, 2.62), "-X", sides=16)
    # Cowl vent in front of the windscreen.
    for i in range(7):
        k.box((-0.42 + 0.14 * i, 1.4, 2.985), (0.09, 0.035, 0.03), "BlackPlastic", bevel=0.006, turn=(30, 0, 0))
    return k


def door_fittings():
    """Hinges, handle, latch strap and arm rest of the right half door."""
    k = Kit()
    for z in (2.08, 2.66):
        k.rod((1.275, 0.985, z - 0.06), (1.275, 0.985, z + 0.06), 0.028, "Gunmetal", sides=10, edge=0.006)
        k.box((1.258, 0.9, z), (0.026, 0.16, 0.075), "Gunmetal", bevel=0.008)
        k.bolts([(1.27, y, z) for y in (0.86, 0.92)], "X", 0.016, washer=False)
    k.box((1.24, -0.32, 2.69), (0.03, 0.2, 0.09), "BlackPlastic", bevel=0.012)
    k.box((1.268, -0.33, 2.7), (0.03, 0.15, 0.036), "Chrome", bevel=0.01)
    k.box((1.15, 0.1, 2.6), (0.08, 0.5, 0.06), "BlackPlastic", bevel=0.02)
    return k


def build():
    return [*face(), *flares(), tail_lamps(), body_fittings()]
