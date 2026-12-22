# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Skiff: fins, thruster pods, fenders and the fittings on deck and flanks."""

import math

import numpy as np

from loader_kit import *
from skiff_hull import C, HATCH, HULL, deck_at, deck_loop, flank_at


NAME_PLATE = (0.74, 0.26)  # length and height of the plate behind the name on the flank


def on_top(part, x, y, up=(0, 1, 0), lift=0.0):
    """Stands a part on the deck."""
    return HULL.on(part, *deck_at(x, y), up=up, lift=lift)


def fin():
    """Right tail fin of the jet age: it grows out of the deck, leans outwards and ends in a light."""
    half = ((0.0, 0.0), (0.03, 0.42), (0.11, 0.74), (0.33, 1.0), (0.66, 0.94), (0.92, 0.80), (1.0, 0.55))
    rows = []
    # Height, leading edge, trailing edge, half thickness.
    for z, front, rear, t in (
        (1.780, -0.92, -2.985, 0.185), (1.880, -1.10, -3.005, 0.130), (1.950, -1.42, -3.025, 0.088), (2.045, -1.84, -3.050, 0.066),
        (2.160, -2.25, -3.080, 0.053), (2.280, -2.62, -3.110, 0.043), (2.375, -2.90, -3.130, 0.033), (2.415, -3.03, -3.128, 0.019),
    ):
        x = 1.30 + (z - 1.8) * 0.2
        rows.append([(x + t * h, front + (rear - front) * s, z) for s, h in half] + [(x - t * h, front + (rear - front) * s, z) for s, h in half[:0:-1]])
    skin = Skin(rows, (1.33, -2.5, 1.93), loop_v=True)
    out = group(skin.solid((18, 12, 7, 4)[Q.level], (28, 18, 10, 6)[Q.level]).paint("BodyPaint").upto(3))
    out += skin.bead([(1.15, 0.0), (6.98, 0.0)], 0.02).paint("Chrome")
    out += box((0.05, 0.125, 0.026), (1.423, -3.078, 2.421), 0.011).paint("Chrome")
    out += skin.bead([(1.7, 6.5), (6.3, 6.5)], 0.03, lift=-0.004).paint("TaillightLens")
    return out


def fins():
    return both(fin())


# ---------------------------------------------------------------------------------------------
# Thruster pods: the side parts

# Axis and radius along the vehicle. Both ends bend away from the hull, so intake and nozzle breathe freely.
POD_Z = 1.41
POD = ((-1.585, 1.850, 0.116), (-1.42, 1.841, 0.137), (-1.10, 1.815, 0.167), (-0.60, 1.795, 0.187), (0.0, 1.795, 0.188), (0.42, 1.815, 0.169), (0.70, 1.846, 0.146))


def pod_skin():
    """Round sections along the axis. Column 0 faces the hull, column 6 looks outwards."""
    turn = [TAU * k / 12 for k in range(12)]
    return Skin([[(x - r * math.cos(a), y, POD_Z + r * math.sin(a)) for a in turn] for y, x, r in POD], (1.81, 0, POD_Z), loop_v=True)


def pod_at(y, column):
    """The pod's value (1: axis, 2: radius) at a place along the vehicle."""
    return table(y, [k[0] for k in POD], [k[column] for k in POD])


def flank_x(ys, zs):
    uv = HULL.find("YZ", np.column_stack([ys, zs]), (4.0, 5.0))
    return HULL(uv[:, 0], uv[:, 1])[:, 0]


def seam():
    """The line where the pod dives into the hull: over the top to the front and back along the bottom."""
    ends = []
    for free, deep in ((-1.56, -0.9), (0.69, 0.2)):
        for _ in range(22):
            y = (free + deep) / 2
            inside = pod_at(np.array([y]), 1) - pod_at(np.array([y]), 2) < flank_x([y], [POD_Z])
            free, deep = (free, y) if inside[0] else (y, deep)
        ends.append(deep)
    t = np.linspace(0, math.pi, (26, 16, 9, 5)[Q.level])
    ys = (ends[0] + ends[1]) / 2 - np.cos(t) * (ends[1] - ends[0]) / 2
    x, r = pod_at(ys, 1), pod_at(ys, 2)
    lines = []
    for s in (1, -1):
        lo, hi = np.full(len(ys), 0.2), np.full(len(ys), math.pi)
        for _ in range(24):
            a = (lo + hi) / 2
            outside = x + r * np.cos(a) > flank_x(ys, POD_Z + s * r * np.sin(a))
            lo, hi = np.where(outside, a, lo), np.where(outside, hi, a)
        lines.append(np.column_stack([x + r * np.cos(lo), ys, POD_Z + s * r * np.sin(lo)]))
    return np.vstack([lines[0], lines[1][-2:0:-1]])


def pod():
    """Right-hand thruster: intake with vanes, glowing slots and a nozzle that glows at the stern."""
    skin = pod_skin()
    out = group(panel(skin, rounded(skin, [(0.0, 0.02), (6.0, 0.02), (6.0, 11.98), (0.0, 11.98)], 0.0), thick=0.018, r=0.007, step=(0.17, 0.062)).paint("TrimPaint").upto(3))
    front, back = (1.841, 0, POD_Z), (1.848, 0, POD_Z)
    with Q.finer(2.0):
        out += lathe([(0, 0.33), (0.126, 0.33), (0.126, 0.695), (0.116, 0.695), (0.108, 0.37), (0, 0.37)], front, "Y").paint("BrushedSteel")
        out += lathe([(0.117, 0.675), (0.153, 0.675, 0.01), (0.150, 0.735, 0.022), (0.128, 0.745, 0.018), (0.117, 0.71)], front, "Y", ring=True).paint("Chrome")
        out += lathe([(0, 0.35), (0.050, 0.35), (0.050, 0.60, 0.05), (0.022, 0.705, 0.05), (0, 0.72)], front, "Y").paint("Chrome")
        out += lathe([(0, -1.445), (0.082, -1.445), (0.092, -1.585), (0.102, -1.585), (0.102, -1.40), (0, -1.40)], back, "Y").paint("BrushedSteel")
        out += lathe([(0.090, -1.612), (0.120, -1.612, 0.01), (0.125, -1.55, 0.01), (0.090, -1.55)], back, "Y", ring=True).paint("Chrome")
        out += slab(circle(0.090), -0.006, 0.012).face((0, -1, 0), (back[0], -1.446, POD_Z)).paint("EnergyGlow").upto(2)
    ends = np.linspace(0, 12, (32, 20, 12, 8)[Q.level] + 1)[:-1]
    for y in (-1.20, 0.38):
        u = skin.find("YZ", [(y, POD_Z)], (3.0, 6.0))[0][0]
        out += tube(skin(np.full(len(ends), u), ends), 0.011, closed=True, sides=(6, 4, 3, 3)[Q.level]).paint("Chrome")
    if Q.fine(1):
        vane = box((0.075, 0.010, 0.09), (0.078, 0, 0)).turn("X", 32)
        out += around(vane, 9).face((0, 1, 0), (front[0], 0.585, POD_Z)).paint("Chrome")
    for k in range(5):
        u, v = skin.find("YZ", [(-0.89 + k * 0.235, POD_Z)], (3.0, 6.0))[0]
        slot = group(slab(stadium(0.235, 0.070), -0.03, 0.010, r=0.0).paint("EnergyGlow").upto(3))
        slot += slab(stadium(0.272, 0.108), -0.03, 0.017, r=0.006, r_lo=0.0, holes=[stadium(0.235, 0.070)]).paint("Chrome")
        out += skin.drape(slot.turn("Z", 24), u, v)
    out += tube(seam(), 0.014, closed=True, sides=(6, 5, 4, 3)[Q.level]).paint("TireRubber")
    return out


def pod_seat():
    """What shows when a pod is gone: its mounting plate with studs, two air ports and a plug."""
    u, v = flank_at(-0.42, POD_Z)
    ports = [circle(0.075, x) for x in (-0.48, 0.42)]
    out = HULL.drape(slab(stadium(1.56, 0.23), -0.02, 0.016, r=0.008, r_lo=0.0, holes=ports).paint("ZincAlloy"), u, v)
    out += HULL.drape(group(*[slab(p.grown(0.012), -0.015, 0.004) for p in ports]).paint("InteriorDark"), u, v)
    for y in (-1.10, -0.70, -0.26, 0.26):
        out += HULL.on(bolt(0.036, 0.034), *flank_at(y, POD_Z), lift=0.014)
    plug = group(lathe([(0, 0), (0.052, 0), (0.052, 0.04, 0.008), (0.038, 0.04), (0.038, 0.022), (0, 0.022)]).paint("Brass"))
    if Q.fine():
        plug += around(cylinder(0.006, 0.026, (0.018, 0, 0.026)), 4).paint("Chrome")
    out += HULL.on(plug, *flank_at(-0.48, POD_Z), lift=0.012)
    return both(out)


# ---------------------------------------------------------------------------------------------
# Bow and stern


def bow_fender():
    """Rubber fender around the bow with a chrome strip in its groove, end caps and two mooring rings."""
    z = 1.13
    right = [(1.665, 1.08), (1.61, 1.55), (1.50, 1.98), (1.29, 2.46), (0.93, 2.84), (0.48, 3.04), (0.0, 3.09)]
    pts = right + [(-x, y) for x, y in reversed(right[:-1])]
    line = spline([(x, y, z) for x, y in pts], 0.12)[:: (1, 1, 2, 4)[Q.level]]
    body = outline([
        (-0.075, -0.085), (0.040, -0.085, 0.035), (0.075, -0.052, 0.02), (0.075, -0.024), (0.056, -0.018), (0.056, 0.018),
        (0.075, 0.024), (0.075, 0.052, 0.02), (0.040, 0.085, 0.035), (-0.075, 0.085),
    ])
    out = group(sweep(line, body).paint("TireRubber").upto(3))
    out += sweep(line, rrect(0.024, 0.030, 0.0, 0.064, 0.0)).paint("Chrome")
    for i, k in ((0, 1), (-1, -2)):
        d = unit(line[i] - line[k])
        cap = box((0.19, 0.205, 0.16), (0, 0, -0.012), 0.045)
        out += cap.face(d, line[i], (0, 0, 1)).paint("Chrome")
    if Q.fine(1):
        # Screws hold the strip every few centimetres.
        along_line = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
        for s in np.arange(0.34, along_line[-1] - 0.2, 0.42):
            i = min(int(np.searchsorted(along_line, s)), len(line) - 2)
            d = unit(line[i + 1] - line[i - 1])
            n = np.array([d[1], -d[0], 0.0])
            out += rivet(0.017, 0.012, "BrushedSteel").face(n, line[i] + n * 0.075)
    for s in (-1, 1):
        x, y = s * 0.50, 3.035
        n = unit(np.array([s * 0.22, 1.0, 0.0]))
        base = np.array([x, y, z]) + n * 0.078
        out += slab(rrect(0.12, 0.15, 0.03), -0.03, 0.022, r=0.01, r_lo=0.0).face(n, base, (0, 0, 1)).paint("Chrome")
        out += ring(0.062, 0.017, (0, 0, 0), "Y").turn("Z", -s * 12).at(base + n * 0.036 + np.array([0, 0, -0.075])).paint("Chrome")
        out += cylinder(0.026, 0.07, base + n * 0.034 + np.array([0, 0, -0.012]), (1, -s * 0.22, 0), 0.006).paint("Chrome")
    return out


def stern_rail():
    """Tube bumper across the transom on four feet, with two tow eyes and rubber sleeves at the corners."""
    z = 1.20
    pts = [(-1.36, -2.94, z), (-1.36, -3.17, z, 0.14), (1.36, -3.17, z, 0.14), (1.36, -2.94, z)]
    with Q.finer(1.6):
        out = group(tube(path(pts), 0.055).paint("Chrome").upto(3))
    for s in (-1, 1):
        out += eye(0.085, 0.03).turn("X", 90).move(s * 0.98, -3.20, z).paint("ZincAlloy")
        out += tube(path([(s * 0.62, -2.95, z), (s * 0.62, -3.17, z)]), 0.04).paint("Chrome")
        for x in (0.62, 1.36):
            with Q.finer(2.0):
                foot = lathe([(0, -0.03), (0.095, -0.03), (0.095, 0.016, 0.01), (0.070, 0.026, 0.01), (0.062, 0.05, 0.01), (0, 0.05)])
            out += foot.paint("Chrome").face((0, -1, 0), (s * x, -2.978, z))
        out += cylinder(0.068, 0.36, (s * 0.36, -3.17, z), "X", 0.014).paint("TireRubber")
    return out


# ---------------------------------------------------------------------------------------------
# On deck


def hatch():
    """Fittings of the engine hatch: hinges, latch, two banks of louvres and the four seats of the rack."""
    x0, x1, y0, y1 = HATCH
    out = Group()
    for s in (-1, 1):
        if Q.fine(1):
            out += on_top(hinge(0.26, 0.032), s * 0.40, y0 + 0.012, lift=-0.004)
        for k in range(4):
            out += on_top(louvre(0.40, 0.115, 0.034), s * 0.33, -1.46 - k * 0.135)
        for y in (y0 - 0.03, y1 + 0.02):
            seat = group(lathe([(0, -0.05), (0.072, -0.05), (0.066, 0.024, 0.01), (0, 0.024)]).paint("ZincAlloy"))
            seat += slab(hexagon(0.034), 0.02, 0.03, r=0.004, r_lo=0.0).paint("InteriorDark")
            out += on_top(seat, s * 0.79, y)
    out += on_top(handle(0.24, 0.05, 0.016), 0.0, y1 + 0.10)
    return out


def walkway():
    """Non-slip pads on the side decks."""
    out = Group()
    for k in range(6):
        y0 = 0.94 - k * 0.335
        out += panel(HULL, deck_loop(1.00, 1.38, y0, y0 - 0.295, 0.05), thick=0.03, r=0.01, step=(0.3, 0.2), lift=0.015).paint("TireRubber")
        if Q.fine():
            for j in range(3):
                h = y0 - 0.0725 - j * 0.075
                rib = HULL(*np.array([deck_at(1.05, h), deck_at(1.19, h), deck_at(1.33, h)]).T) + np.array([0, 0, 0.014])
                out += tube(rib, 0.012, sides=4).paint("TireRubber")
    return both(out)


def fittings():
    """Cleats, filler cap, navigation lights, a life ring on the cabin and the name on both bows."""
    out = Group()
    for s in (-1, 1):
        for y in (1.17, -1.12):
            out += on_top(cleat(0.25), s * 1.46, y, up=(1, 0, 0))
    out += on_top(fuel_cap(0.095), 1.06, -1.36)
    for s, color in ((1, "#1fd15a"), (-1, "#ff2a1c")):
        # Green to starboard, red to port, as at sea.
        x, y = s * 1.16, 1.18
        z = float(HULL(*deck_at(x, y))[2]) + 0.045
        out += lathe([(0, -0.20), (0.016, -0.19, 0.01), (0.048, -0.05, 0.12), (0.052, 0.02, 0.006), (0, 0.02)], (x, y, z), "Y").paint("Chrome")
        out += box((0.035, 0.12, 0.06), (x, y - 0.05, z - 0.04), 0.008).paint("Chrome")
        out += dome(0.043, 0.05, (x, y + 0.018, z), "Y", 0.01).paint("ColorGlow", color)
    # Chrome alone cannot be read on white paint in the sun, so the name stands on a black plate. Points along its
    # edges let it follow the bow.
    a, b = NAME_PLATE[0] / 2, NAME_PLATE[1] / 2
    low = [(-a, -b, 0.04), (-a / 2, -b), (0, -b), (a / 2, -b), (a, -b, 0.04)]
    name = group(slab(outline(low + [(-x, -y, *r) for x, y, *r in low]), -0.03, 0.008).paint("BlackPlastic"))
    name += text("SKIFF", 0.185, 0.045, "NotoSans-BlackItalic", edge=0.011, spacing=1.16).paint("Chrome")
    for s in (0, 1):
        u, v = flank_at(1.78, 1.515)
        out += HULL.drape(name, u, 20 - v if s else v, up=(0, 0, 1))
    return out


def life_ring(skin, u, v):
    """A small life ring on a chrome hook."""
    white, red = ("ColorPlastic", "#f4f0e6"), ("ColorPlastic", "#d8301f")
    r, t = 0.135, 0.040
    out = group(lathe(circle(t, sides=Q.sides(t, 8)).moved(r, 0.0), ring=True).paint(*white))
    for k in range(4):
        band = [(r * math.cos(a), r * math.sin(a), 0) for a in np.radians(np.linspace(90 * k + 32, 90 * k + 58, 5))]
        out += tube(band, t + 0.004, 0.1).paint(*red)
    out += box((0.05, 0.03, 0.10), (0, r + 0.02, -0.01), 0.01).paint("Chrome")
    return skin.on(out, u, v, lift=t - 0.004)


def exhaust(s):
    """A short tail pipe with a chrome rosette in the transom."""
    x, _, z = C["exhausts"][0]
    at = (s * abs(x), -2.95, z)
    with Q.finer(2.4):
        out = group(lathe([(0.046, -3.08), (0.062, -3.08, 0.006), (0.062, -2.88), (0.046, -2.88)], (at[0], 0, z), "Y", ring=True).paint("Chrome"))
        out += lathe([(0.055, 0.0), (0.098, 0.0), (0.090, 0.028, 0.012), (0.055, 0.034, 0.008)], ring=True).face((0, -1, 0), (at[0], -2.962, z)).paint("Chrome")
    out += slab(circle(0.05), -0.005, 0.005).face((0, 1, 0), (at[0], -2.93, z)).paint("InteriorDark")
    return Node("Exhaust_R" if s > 0 else "Exhaust_L", out, at)


def aerial():
    """Whip aerial on the left side deck, raked back."""
    x, y = -1.13, -1.33
    z = float(HULL(*deck_at(x, y))[2])
    line = spline([(x, y, z + 0.20), (x, y - 0.10, z + 0.68), (x, y - 0.30, z + 1.12)], 0.14)
    out = group(
        lathe([(0, -0.02), (0.06, -0.02), (0.06, 0.018, 0.01), (0.036, 0.05, 0.02), (0.022, 0.09), (0, 0.09)], (x, y, z)).paint("BlackPlastic"),
        spring((x, y, z + 0.08), (x, y - 0.01, z + 0.22), 0.018, 0.006, 7),
        tube(line, np.linspace(0.012, 0.006, len(line))).paint("BlackPlastic"),
        lathe([(0, -0.028), (0.028, -0.016, 0.02), (0.028, 0.016, 0.02), (0, 0.028)], tuple(line[-1])).paint("ColorPlastic", "#f5b800"),
    )
    return Node("Antenna_0", out, (x, y, z))
