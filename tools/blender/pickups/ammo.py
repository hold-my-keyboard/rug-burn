# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Ammunition pickup: a matchbox pushed open, full of nails, with one match alight between them."""

import random

import toymodel as rm
import toyparts as rp
from mathutils import Vector

RED = "#c5281c"
AMBER = "#f2a71b"
CREAM = "#f4ead2"
BLACK = "#1b1a1c"
GLOW = "#ff9a1e"
# The slot is pink by itself; this turns it into the red-brown of a striking surface.
STRIKER = "#657155"
W, D, H = 1.42, 0.70, 1.50
LOW = -1.20
OPEN = 0.52


def nail(length):
    """A wire nail pointing down, its head at the origin."""
    # The bottom end is deep inside the box: nobody sees that it is flat. Two rings under the head are the grip marks.
    shaft = [(0, -length), (0.034, -length), (0.034, -0.14), (0.041, -0.115), (0.034, -0.09), (0.034, 0.0), (0, 0.0)]
    return [rp.lathe(shaft, "BrushedSteel", None, 7),
            rp.lathe([(0, -0.012), (0.09, -0.012), (0.092, 0.012), (0.07, 0.024), (0, 0.024)], "BrushedSteel", None, 12)]


def flame(at, size=1.0):
    """A drop of light that leans a little."""
    drop = lambda r, h: [(0, 0), (r * 0.55, h * 0.05), (r, h * 0.24), (r * 0.82, h * 0.46), (r * 0.42, h * 0.74), (r * 0.12, h * 0.94), (0, h)]
    profile = rp.smooth_path([(r, h, 0) for r, h in drop(0.115 * size, 0.42 * size)], 2)
    profile = [(max(p[0], 0.0), p[1]) for p in profile]
    profile[0], profile[-1] = (0, profile[0][1]), (0, profile[-1][1])
    return [rp.round_shape(rp.lathe(profile, "ColorGlow", GLOW, 16, at=at, z=(0.10, 0.04, 1)))]


def sleeve():
    outline, hollow = rp.rect(W, D, 0.05), rp.rect(W - 0.07, D - 0.07, 0.03)
    middle = LOW + H / 2
    parts = [rp.slab(outline, H, "CardStock", RED, [hollow], 0.012, 2, at=(0, 0, middle))]
    for side in (-1, 1):
        y = side * D / 2
        n = (0, side, 0)
        # Label: a cream field with a frame, a burst and the name.
        parts.append(rp.on_surface(rp.rect(W - 0.12, H - 0.12, 0.05), 0.012, "PaperSheet", None, at=(0, y, middle), normal=n))
        parts.append(rp.on_surface(rp.rect(W - 0.20, H - 0.20, 0.05), 0.020, "ColorPlastic", RED, at=(0, y, middle), normal=n, holes=[rp.rect(W - 0.26, H - 0.26, 0.03)]))
        parts.append(rp.on_surface(rp.star(13, 0.47, 0.34, (0, 0)), 0.022, "ColorPlastic", AMBER, at=(0, y, middle + 0.17), normal=n))
        parts.append(rp.on_surface(rp.circle(0.285, 26), 0.032, "ColorPlastic", BLACK, at=(0, y, middle + 0.17), normal=n))
        # Three nails as an emblem.
        for k in (-1, 0, 1):
            spot = rp.facing((0, y + side * 0.026, middle + 0.17), n) @ rp.turn(-22 * k) @ rp.Matrix.Translation((0.0, 0.0, 0))
            shape = [(-0.055, 0.17), (-0.055, 0.135), (-0.02, 0.13), (-0.02, -0.12), (0, -0.19), (0.02, -0.12), (0.02, 0.13), (0.055, 0.135), (0.055, 0.17)]
            parts.append(rp.move(rp.slab(shape[::-1] if rp.area(shape) < 0 else shape, 0.022, "ColorPlastic", CREAM, edge=0.004, at=(0, 0, 0.004 * (k + 1))), spot))
        parts.append(rp.text("NAILS", 0.20, 0.026, "ColorPlastic", BLACK, (0, y + side * 0.006, middle - 0.46), n, font="BlackItalic", spacing=1.06))
    # Striking surfaces on the narrow sides, scratched, and the lights along the edges.
    for side in (-1, 1):
        parts.append(rp.on_surface(rp.rect(D - 0.14, H - 0.16, 0.02), 0.014, "Eraser", STRIKER, at=(side * W / 2, 0, middle), normal=(side, 0, 0)))
        for k in range(3):
            a = rp.on_surface(rp.rect(0.014, 0.50), 0.017, "PaperEdge", None, at=(side * W / 2, -0.10 + 0.09 * k, middle - 0.1 + 0.16 * k), normal=(side, 0, 0))
            parts.append(a)
    for z in (LOW + 0.055, LOW + H - 0.055):
        parts.append(rp.slab(rp.rect(W + 0.05, D + 0.05, 0.07), 0.06, "ColorGlow", GLOW, [rp.rect(W - 0.03, D - 0.03, 0.03)], 0.016, 1, at=(0, 0, z)))
    return parts


def drawer():
    """The inner tray, pushed up out of the sleeve."""
    w, d = W - 0.09, D - 0.09
    z0, z1 = LOW + OPEN - 0.25, LOW + H + OPEN
    middle, high = (z0 + z1) / 2, z1 - z0
    parts = []
    for x in (-w / 2 + 0.018, w / 2 - 0.018):
        parts.append(rp.box((0.036, d, high), "CardStock", CREAM, (x, 0, middle), 0.008, 1))
    parts.append(rp.box((w - 0.02, 0.036, high), "CardStock", CREAM, (0, d / 2 - 0.018, middle), 0.008, 1))
    parts.append(rp.box((w - 0.02, 0.036, high - 0.42), "CardStock", CREAM, (0, -d / 2 + 0.018, middle - 0.21), 0.008, 1))
    return parts


rm.tk.start()
rng = random.Random(7)
parts = sleeve() + drawer()
for row in range(3):
    for k in range(7):
        if (row, k) == (0, 4):
            continue
        x = -0.52 + 0.173 * k + rng.uniform(-0.03, 0.03) + 0.05 * (row % 2)
        y = -0.17 + 0.17 * row + rng.uniform(-0.02, 0.02)
        z = LOW + H + 0.30 + rng.uniform(-0.05, 0.30) + 0.08 * row
        lean = rp.turn(rng.uniform(-7, 7), "Y") @ rp.turn(rng.uniform(-5, 5), "X")
        parts += [rp.move(p, rp.Matrix.Translation((x, y, z)) @ lean) for p in nail(0.78 + 0.1 * row)]
# The match.
top = Vector((0.28, -0.20, LOW + H + 0.72))
foot = Vector((0.16, -0.17, LOW + H - 0.35))
parts.append(rp.slab(rp.rect(0.075, 0.075, 0.006), (top - foot).length, "PineRaw", None, edge=0.004, at=(top + foot) / 2, z=top - foot))
parts.append(rp.ball(0.085, "ColorPlastic", "#7a1d12", top, 14, 8, 1.35, top - foot))
parts += flame(top + Vector((0, 0, -0.03)), 1.25)
rm.part("Body", parts)
rm.finish("pickups/ammo", {"front": (155, 16, 1.0), "back": (-30, 20, 1.0), "far": (165, 25, 0.35)})
