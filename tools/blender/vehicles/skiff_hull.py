# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Skiff: hull, deck, transom, inflated skirt and the toy's base plate."""

import math

import numpy as np

import toylib as tk
from loader_kit import *

C = tk.contract("skiff")
# Thrust propeller at the stern. The hull has a round trough for its duct.
HUB = (0.0, -2.62, 1.86)
DUCT, TROUGH, TROUGH_Y = 0.66, 0.71, -2.27
# Lift fans in the foredeck.
FAN_X, FAN_Y, FAN_R = 0.86, 1.93, 0.47


def section(y, w, low, sheer, crown, rake=0.0, chine=0.93):
    """One cross-section of the hull: bottom middle, right side, deck, left side. Columns 7 and 13 are the sheer."""
    c = w * chine
    right = [
        (c * 0.5, low), (c - 0.12, low), (c, low + 0.03), (c + (w - c) * 0.35, low + 0.17),
        (w - 0.012, (low + sheer) / 2 + 0.1), (w + 0.012, sheer - 0.09), (w - 0.005, sheer + 0.01),
        (w - min(0.15, w * 0.2), sheer + 0.07), (w * 0.52, crown - 0.012),
    ]
    ring_ = [(0.0, low), *right, (0.0, crown), *[(-x, z) for x, z in reversed(right)]]
    return [(x, y + rake * (z - 1.4), z) for x, z in ring_]


HULL = Skin([section(*r) for r in (
    (-3.00, 1.46, 1.00, 1.800, 1.930), (-2.50, 1.60, 1.00, 1.785, 1.930), (-1.70, 1.70, 1.00, 1.765, 1.925),
    (-0.80, 1.745, 1.00, 1.750, 1.915), (0.20, 1.74, 1.00, 1.750, 1.915), (1.05, 1.68, 1.00, 1.762, 1.918),
    (1.75, 1.56, 1.005, 1.785, 1.918), (2.28, 1.37, 1.02, 1.800, 1.905, 0.15), (2.66, 1.11, 1.04, 1.790, 1.865, 0.25),
    (2.90, 0.83, 1.07, 1.740, 1.785, 0.25), (3.02, 0.62, 1.10, 1.675, 1.705, 0.2), (3.05, 0.53, 1.125, 1.620, 1.645, 0.15),
    (2.99, 0.500, 1.135, 1.600, 1.625, 0.1), (2.88, 0.49, 1.14, 1.595, 1.62, 0.05),
)], (0, 0, 1.45), loop_v=True)
MOUTH = 11.0  # row of the foremost edge around the grapple's mouth


def along_y(y, v=10.0):
    """Row of the hull skin at a given place along the vehicle."""
    return HULL.find("XY" if 6 < v < 14 else "YZ", [(0.0, y)] if 6 < v < 14 else [(y, 1.4)], (np.interp(y, [-3, 3], [0, 10]), v))[0][0]


def on_deck(points, guess):
    """Grid coordinates of points on the deck given from above."""
    return HULL.find("XY", points, guess)


def deck_at(x, y):
    """Grid coordinates of one point on the deck."""
    return tuple(on_deck([(x, y)], (np.interp(y, [-3, 3], [0, 10]), 10 - x * 2.2))[0])


def flank_at(y, z):
    """Grid coordinates of one point on the right-hand flank; the left one has 20 minus the column."""
    return tuple(HULL.find("YZ", [(y, z)], (np.interp(y, [-3, 3], [0, 10]), 5.0))[0])


def deck_loop(x0, x1, y0, y1, r):
    """A rounded rectangle on the deck, as a loop for `panel`."""
    return rounded(HULL, [deck_at(x1, y0), deck_at(x0, y0), deck_at(x0, y1), deck_at(x1, y1)], r)


SHEER = 7.22
LAMP = (0.74, 1.45)  # x and height of the right-hand headlamp
QUARTER = -1.93  # shut line between the long flank and the quarter panel
HATCH = (-0.66, 0.66, -1.24, -2.10)


def pit():
    """The cockpit opening from above. It narrows towards the bow, because the glass above it does."""
    return outline([(-0.43, 0.17, 0.12), (0.43, 0.17, 0.12), (0.43, 0.84, 0.22), (0.225, 1.15, 0.07), (-0.225, 1.15, 0.07), (-0.43, 0.84, 0.22)])


def flanks():
    """Both hull sides and the nose ring with the mouth for the grapple."""
    split, quarter = along_y(2.78), along_y(QUARTER, 5.0)
    side = Group()
    for a, b in ((0.0, quarter - 0.018), (quarter + 0.018, split - 0.03)):
        side += panel(HULL, rounded(HULL, [(a, 2.6), (b, 2.6), (b, SHEER - 0.06), (a, SHEER - 0.06)], 0.0), thick=0.06, r=0.02, step=(0.2, 0.11)).paint("BodyPaint")
    # A dark strip closes the shut line from behind.
    side += panel(HULL, rounded(HULL, [(quarter - 0.06, 2.7), (quarter + 0.06, 2.7), (quarter + 0.06, SHEER - 0.1), (quarter - 0.06, SHEER - 0.1)], 0.0), thick=0.03, r=0.0, step=(0.2, 0.2), lift=-0.045).paint("InteriorDark")
    # The nose bends back beside the lamps, so without openings its sheet would cut through their reflectors.
    lamps = [HULL.find("XZ", circle(0.160, s * LAMP[0], LAMP[1], 24).p, (9.4, 10 - s * 4.6)) for s in (1, -1)]
    nose = panel(HULL, rounded(HULL, [(split + 0.03, 0.05), (13.0, 0.05), (13.0, 19.95), (split + 0.03, 19.95)], 0.0), lamps, thick=0.05, r=0.018, step=(0.1, 0.09)).paint("BodyPaint")
    out = group(both(side), nose)
    out += both(HULL.bead([(0.02, SHEER), (split, SHEER)], 0.036, lift=0.004, step=0.15, ends=1.0).paint("Chrome"))
    lip = HULL(np.full(600, MOUTH), np.linspace(0, 20, 601)[:-1])
    out += tube(pick(lip, (56, 32, 18, 12)[Q.level], closed=True), 0.03, closed=True).paint("Chrome")
    return out


def deck():
    """The painted deck from stern to foredeck, with the notch for the duct and the cockpit opening."""
    front = along_y(1.34)
    y1 = TROUGH_Y
    # Square to the duct, with small roundings inside.
    e = 0.055
    turn = [(TROUGH - e + e * math.cos(a), y1 - e + e * math.sin(a)) for a in np.linspace(0, math.pi / 2, (6, 4, 2, 2)[Q.level])]
    notch = [(TROUGH, -2.98), *turn, *[(-x, y) for x, y in turn[::-1]], (-TROUGH, -2.98)]
    uv = [on_deck([p], (0.5, 10 - p[0] * 2.4))[0] for p in notch]
    uv[0][0] = uv[-1][0] = 0.0
    border = rounded(HULL, [(front, SHEER + 0.06), (front, 20 - SHEER - 0.06), (0.0, 20 - SHEER - 0.06), *[tuple(p) for p in uv[::-1]], (0.0, SHEER + 0.06)], 0.0)
    hole = on_deck(pit().p, (4.6, 10.0))
    # Rubber seal around the cockpit, on which the canopy closes.
    seal = sweep(HULL(hole[:, 0], hole[:, 1]) - np.array([0, 0, 0.022]), rrect(0.044, 0.088, 0.02), closed=True).paint("TireRubber")
    x0, x1, y0, y1 = HATCH
    g = 0.026
    opening = deck_loop(x0 - g, x1 + g, y0 + g, y1 - g, 0.15)
    out = group(seal, panel(HULL, border, [hole, opening], thick=0.055, r=0.02, step=(0.2, 0.14)).paint("BodyPaint"))
    out += panel(HULL, deck_loop(x0, x1, y0, y1, 0.125), thick=0.05, r=0.022, step=(0.2, 0.16), lift=0.004).paint("BodyPaint")
    out += panel(HULL, deck_loop(x0 - 0.09, x1 + 0.09, y0 + 0.09, y1 - 0.08, 0.1), thick=0.03, r=0.0, step=(0.4, 0.4), lift=-0.058).paint("InteriorDark")
    return out


def hood():
    """The part that comes off: foredeck with both fan grilles and the badge."""
    a, b = along_y(1.38), along_y(2.74)
    holes = [on_deck(circle(FAN_R, s * FAN_X, FAN_Y).p, (6.6, 10 - s * 2.2)) for s in (1, -1)]
    out = group(panel(HULL, rounded(HULL, [(a, SHEER + 0.06), (b, SHEER + 0.06), (b, 20 - SHEER - 0.06), (a, 20 - SHEER - 0.06)], 0.06), holes, thick=0.05, r=0.02, step=(0.13, 0.11)).paint("BodyPaint"))
    out += HULL.drape(emblem(0.30), *deck_at(0.0, 2.40), up=(0, -1, 0))
    for s in (1, -1):
        for r, wire in ((FAN_R + 0.01, 0.038), (0.34, 0.017), (0.22, 0.017), (0.11, 0.022)):
            uv = on_deck(circle(r, s * FAN_X, FAN_Y, 40 if r > 0.3 else 24).p, (6.6, 10 - s * 2.2))
            p, _, _, n = HULL.all(uv[:, 0], uv[:, 1])
            out += tube(p + n * 0.022, wire, closed=True).paint("Chrome")
        for k in range(3):
            a0 = math.radians(60 * k + 30)
            line = [(s * FAN_X + math.cos(a0) * t, FAN_Y + math.sin(a0) * t) for t in np.linspace(-FAN_R, FAN_R, 7)]
            uv = on_deck(line, (6.6, 10 - s * 2.2))
            p, _, _, n = HULL.all(uv[:, 0], uv[:, 1])
            out += tube(p + n * 0.012, 0.016).paint("Chrome")
    return out


def transom():
    """The stern plate with the round cut-out, and the trough behind it that takes the duct."""
    # The plate sits a little inside the shell, so its rim follows the stern section drawn in by a constant distance.
    p = HULL(np.zeros(121), np.linspace(0.0, 10.0, 121))[:, [0, 2]]
    t = unit(np.gradient(p, axis=0))
    p = p - np.stack([t[:, 1], -t[:, 0]], 1) * 0.055
    p[:, 0] = np.maximum(p[:, 0], 0.0)
    r = TROUGH + 0.03
    top = p[(p[:, 0] < r) & (p[:, 1] > 1.6)][0, 1]
    right = [tuple(k) for k in p[1:] if not (k[0] < r and k[1] > 1.5)]
    cut = trough(r, top)
    shape = outline([tuple(p[0]), *right, *cut, *[(-a, b) for a, b in reversed(right)]])
    out = group(slab(shape, -2.965, -2.90, "XZ", r=0.0, r_lo=0.012).paint("BodyPaint"))
    # The stern is squarer than the skirt below it: a floor closes both corners.
    out += slab(outline([(-1.35, -2.95), (1.35, -2.95), (1.41, -2.1), (-1.41, -2.1)]), 1.036, 1.072).paint("BodyPaint").upto(2)
    band, outer = trough(TROUGH, 1.87), trough(TROUGH + 0.035, 1.87)
    out += slab(outline(outer + band[::-1]), -2.985, TROUGH_Y, "XZ").paint("BodyPaint")
    out += slab(outline(band), TROUGH_Y, TROUGH_Y + 0.05, "XZ").paint("InteriorDark")
    return out


def trough(r, top):
    """The round cut for the duct, from its right rim at height `top` below the hub to the left one."""
    x, _, z = HUB
    if top >= z:
        return [(r, top), *arc(x, z, r, 0, -180, 28), (-r, top)]
    a = math.degrees(math.asin((top - z) / r))
    return arc(x, z, r, a, -180 - a, 28)


def skirt_line():
    """Plan of the line where the skirt hangs from the hull."""
    right = [(0.0, 2.80), (0.58, 2.70), (1.05, 2.36), (1.35, 1.85), (1.49, 1.15), (1.54, 0.2), (1.54, -0.9), (1.49, -1.9), (1.40, -2.5), (1.20, -2.80), (0.75, -2.89), (0.0, -2.90)]
    return spline(right + [(-x, y) for x, y in reversed(right[1:-1])], 0.02, closed=True)


def skirt():
    """An inflated bag with a row of fingers below it, as one closed rubber body."""
    line = skirt_line()
    seg = np.linalg.norm(np.roll(line, -1, axis=0) - line, axis=1)
    s = np.concatenate([[0], np.cumsum(seg)])
    fingers = (44, 44, 22, 11)[Q.level]
    inside = ((0.0, 0.06, 0.18, 0.34, 0.50, 0.66, 0.82, 0.94), (0.0, 0.14, 0.5, 0.86), (0.0, 0.5), (0.0,))[Q.level]
    t = np.concatenate([(k + np.array(inside)) / fingers for k in range(fingers)])
    looped = np.vstack([line, line[:1]])
    p = np.stack([np.interp(t * s[-1], s, looped[:, k]) for k in (0, 1)], 1)
    d = unit(np.roll(p, -1, axis=0) - np.roll(p, 1, axis=0))
    out_ = np.stack([-d[:, 1], d[:, 0]], 1)
    if np.sum(out_ * p) < 0:
        out_ = -out_
    # Radius outwards, height, how deep the seams pull in. Outside from the clamp down to the hem, then back up inside.
    profile = [
        (0.00, 1.075, 0.0), (0.07, 1.075, 0.0), (0.165, 1.035, 0.25), (0.22, 0.95, 0.45), (0.225, 0.86, 0.5), (0.18, 0.77, 0.6),
        (0.105, 0.70, 0.75), (0.105, 0.64, 1.0), (0.11, 0.56, 1.05), (0.07, 0.44, 1.0), (0.0, 0.335, 0.9), (-0.04, 0.332, 0.9),
        (0.0, 0.50, 0.7), (-0.02, 1.0, 0.0),
    ]
    if Q.level == 1:
        profile = [profile[k] for k in (0, 1, 3, 5, 6, 8, 10, 12, 13)]
    elif Q.level >= 2:
        profile = [profile[k] for k in (0, 1, 4, 6, 8, 10, 13)] if Q.level == 2 else [profile[k] for k in (0, 1, 4, 10, 13)]
    wave = np.abs(np.sin(np.pi * t * fingers)) ** 0.75 if Q.level < 3 else np.ones(len(t))
    r = np.array([k[0] for k in profile])[None] - np.array([k[2] for k in profile])[None] * 0.075 * (1 - wave[:, None])
    z = np.array([k[1] for k in profile])[None] + np.where(np.array([k[1] for k in profile]) < 0.4, 0.045, 0.0)[None] * (1 - wave[:, None])
    v = np.stack([p[:, :1] + out_[:, :1] * r, p[:, 1:] + out_[:, 1:] * r, np.broadcast_to(z, r.shape)], -1)
    n = unit(np.cross(np.roll(v, -1, 0) - np.roll(v, 1, 0), np.roll(v, -1, 1) - np.roll(v, 1, 1)))
    if np.sum(n[:, 3, :2] * out_) < 0:
        n = -n
    out = group(grid(v, n, close_a=True, close_b=True, solid=True).paint("TireRubber").upto(3))
    if Q.fine():
        # One rivet on every seam holds the bag below its clamp strip.
        for k in range(0, fingers, 2):
            i = int(np.argmin(np.abs(t - k / fingers)))
            out += cylinder(0.021, 0.03, sides=6).paint("Chrome").face((*out_[i], 0.0), (*(p[i] + out_[i] * 0.081), 1.085))
    clamp = np.column_stack([p + out_ * 0.045, np.full(len(p), 1.085)])
    pick = clamp[:: (5, 3, 1, 1)[Q.level]]
    out += sweep(pick, rrect(0.075, 0.04, 0.012), closed=True).paint("BrushedSteel")
    return out


PADS = [(0.62 * w["pos"][0], 0.92 * w["pos"][1]) for w in C["wheels"]]
PAD_R = 0.40


def base():
    """The flat plate inside the skirt: a toy's underside with its casting marks and a seat for each hover pad."""
    low = 1.03
    # A little wider than the line of the skirt: its rim ends inside the rubber and nothing shows between them.
    line = skirt_line()[:: (6, 9, 16, 30)[Q.level]]
    along_ = unit(np.roll(line, -1, axis=0) - np.roll(line, 1, axis=0))
    away = np.stack([-along_[:, 1], along_[:, 0]], 1)
    plate = outline([tuple(k) for k in line + away * (0.05 if np.sum(away * line) > 0 else -0.05)])
    out = group(slab(plate, low, 1.10).paint("ZincAlloy"))

    def below(part, x, y, turn=0.0):
        """Lays a part under the plate, readable from below."""
        return part.turn("Z", turn).turn("X", 180).move(x, y, low + 0.002)

    for x, y in PADS:
        out += lathe([(PAD_R - 0.03, -0.02), (PAD_R + 0.05, -0.02), (PAD_R + 0.04, 0.035), (PAD_R - 0.03, 0.035)], ring=True).face((0, 0, -1), (x, y, low)).paint("ZincAlloy")
    # Gearbox below the propeller drive and the pipe that carries air from the fans to the stern.
    out += below(slab(rrect(0.56, 0.50, 0.1), -0.02, 0.09, r=0.045).paint("ZincAlloy"), 0, -1.55)
    out += below(slab(rrect(0.44, 0.34, 0.08), -0.02, 0.07, r=0.035).paint("ZincAlloy"), 0, 1.72)
    for s in (-1, 1):
        out += tube(path([(s * 0.15, 1.56, low), (s * 0.62, 1.15, low, 0.25), (s * 0.62, -0.95, low, 0.25), (s * 0.22, -1.36, low)]), 0.042).paint("ZincAlloy")
        out += lathe([(0, -0.02), (0.13, -0.02), (0.13, 0.03, 0.02), (0.06, 0.07, 0.035), (0.03, 0.045), (0, 0.045)]).face((0, 0, -1), (s * 1.16, 0.05, low)).paint("BrushedSteel")
    # The hole for the peg of the shop display.
    out += lathe([(0.075, -0.01), (0.12, -0.01), (0.12, 0.03, 0.012), (0.075, 0.03, 0.01)], ring=True).face((0, 0, -1), (0, -0.98, low)).paint("ZincAlloy")
    out += slab(circle(0.085, 0, -0.98), low - 0.006, low + 0.01).paint("InteriorDark")
    if Q.fine():
        out += below(text("RUG BURN", 0.13, 0.03, "NotoSans-Bold").paint("ZincAlloy"), 0, 0.40, 180).upto(0)
        out += below(text("SKIFF  1:64", 0.13, 0.03, "NotoSans-Bold").paint("ZincAlloy"), 0, 0.14, 180).upto(0)
        out += below(emblem(0.36, "ZincAlloy", "ZincAlloy"), 0, -0.42, 180)
    return out
