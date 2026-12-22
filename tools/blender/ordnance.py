# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The missile and the cap mine: the same object in the rack, in the air and on the floor."""

import math

import toyparts as rp
from mathutils import Matrix, Vector

WHITE = "#efece2"
RED = "#d3221b"
YELLOW = "#f2b81d"
BLACK = "#17181b"

MISSILE_R = 0.13
MISSILE_HALF = 0.62

MINE_R = 0.5
MINE_H = 0.15


def missile(number=None, at=(0, 0, 0), turned=45.0):
    """A micro-missile along +Y, about 1.24 long and 0.26 thick, its middle at `at`."""
    y = (0, 1, 0)
    r = MISSILE_R
    groove = 0.007
    tube = [(0, -0.47), (r * 0.86, -0.47), (r, -0.40), (r, -0.245), (r - groove, -0.24), (r - groove, -0.225), (r, -0.22),
            (r, 0.075), (r - groove, 0.08), (r - groove, 0.095), (r, 0.10), (r, 0.20), (0, 0.20)]
    parts = [rp.lathe(tube, "ColorPlastic", WHITE, 22, z=y)]
    # The nose: a red ogive with a dark seeker eye in a chrome collar.
    nose = [(0, 0.19), (r + 0.004, 0.19), (r + 0.004, 0.215)]
    nose += [((r + 0.002) * math.cos(t * math.pi / 2) ** 0.62, 0.215 + 0.33 * t) for t in (0.18, 0.36, 0.54, 0.7, 0.84)]
    parts.append(rp.lathe(nose + [(0, nose[-1][1])], "ColorPlastic", RED, 22, z=y))
    tip = nose[-1]
    parts.append(rp.lathe([(0, tip[1] - 0.02), (tip[0] + 0.006, tip[1] - 0.02), (tip[0] + 0.006, tip[1] + 0.018), (0, tip[1] + 0.018)], "Chrome", None, 16, z=y))
    parts.append(rp.ball(tip[0] * 0.86, "WindowTint", at=(0, tip[1] + 0.012, 0), sides=12, rings=6, z=y))
    # A yellow warhead band and a checkered roll pattern, as on test rockets.
    parts.append(rp.lathe([(r - 0.01, 0.125), (r + 0.005, 0.125), (r + 0.005, 0.175), (r - 0.01, 0.175)], "ColorPlastic", YELLOW, 22, closed=True, z=y))
    for ring in range(2):
        for k in range(5):
            a = 360 / 5 * (k + 0.5 * ring) + 18
            tile = rp.arc_bar(r - 0.012, r + 0.004, 0, 0.058, a, a + 36, "ColorPlastic", BLACK, 3)
            parts.append(rp.move(tile, rp.frame((0, -0.20 + 0.058 * ring, 0), y)))
    # Tail: hollow nozzle bell, four swept fins, four small canards.
    bell = [(0.052, -0.45), (0.05, -0.50), (0.093, MISSILE_HALF * -1), (0.112, MISSILE_HALF * -1), (0.112, -0.60), (0.074, -0.51), (0.09, -0.45)]
    parts.append(rp.lathe(bell, "Gunmetal", None, 18, closed=True, z=y))
    parts.append(rp.disc(0.07, 0.02, "InteriorDark", None, 16, 0, at=(0, -0.485, 0), z=y))
    fin = [(-0.47, 0.10), (-0.245, 0.10), (-0.40, 0.232), (-0.555, 0.232), (-0.57, 0.215)]
    canard = [(0.105, 0.10), (0.215, 0.10), (0.165, 0.176), (0.115, 0.176)]
    for k in range(4):
        a = math.radians(turned + 90 * k)
        out = (math.cos(a), 0, math.sin(a))
        # Outline x runs along the missile, y points outwards.
        for outline, thick in ((fin, 0.03), (canard, 0.022)):
            piece = rp.slab(outline, thick, "ColorPlastic", RED, edge=0.008)
            parts.append(rp.move(piece, basis(y, out)))
    if number is not None:
        digit = rp.text(str(number), 0.12, 0.014, "ColorPlastic", BLACK, font="Bold")
        rp.wrap([digit], r - 0.001, detail=0.04)
        # wrap() leaves the text at the rear of an upright cylinder, reading upwards: lay it on top, forward = up.
        parts.append(rp.move(digit, rp.frame((0, 0.005, 0), y, (1, 0, 0))))
    return [rp.move(p, at) for p in parts]


def basis(x, y):
    """A matrix whose X and Y axes point where given."""
    x, y = Vector(x).normalized(), Vector(y).normalized()
    return Matrix((x, y, x.cross(y))).transposed().to_4x4()


def mine(color=RED, face="#f4efe2", at=(0, 0, 0), beacon=False, stacked=False):
    """A cap mine standing on z = 0: a crown cap with a ring of toy caps and a brass striker on top.
    1.0 across the skirt, 0.25 high with the striker. `stacked` leaves out what nobody sees in a magazine."""
    r, h = MINE_R * 0.93, MINE_H
    parts = [rp.crown_cap(r, h, "EnamelMetal", color, 21, inside=not stacked)]
    # Printed face inside the shoulder.
    parts.append(rp.lathe([(0, h - 0.02), (r * 0.70, h - 0.02), (r * 0.70, h + 0.006), (0, h + 0.006)], "EnamelMetal", face, 36, [0, 0.003, 0.004, 0]))
    # The eight-shot ring: a red plastic hoop with eight pips.
    hoop = r * 0.53
    if stacked:
        parts.append(rp.lathe([(0, h), (hoop + 0.05, h), (hoop + 0.05, h + 0.045), (0, h + 0.045)], "ColorPlastic", RED, 24))
        return [rp.move(p, at) for p in parts]
    parts.append(rp.ring(hoop, 0.026, "ColorPlastic", RED, 28, 6, at=(0, 0, h + 0.012), flat=0.8))
    for k in range(8):
        a = math.tau * k / 8
        spot = (hoop * math.cos(a), hoop * math.sin(a), h)
        parts.append(rp.lathe([(0, -0.01), (0.056, -0.01), (0.056, 0.035), (0.044, 0.05), (0.024, 0.052), (0.018, 0.034), (0, 0.034)], "ColorPlastic", RED, 12, at=spot))
        parts.append(rp.disc(0.02, 0.012, "InteriorDark", None, 8, 0, at=(spot[0], spot[1], h + 0.036)))
    # The striker: a sprung brass plunger under a claw of three steel feelers.
    parts.append(rp.lathe([(0, h - 0.01), (0.105, h - 0.01), (0.105, h + 0.012), (0.075, h + 0.02), (0, h + 0.02)], "BrushedSteel", None, 24, [0, 0.0, 0.005, 0, 0]))
    if not beacon:
        parts.append(rp.lathe([(0, h), (0.045, h), (0.045, h + 0.055), (0.07, h + 0.062), (0.07, h + 0.082), (0.045, h + 0.094), (0, h + 0.094)], "Brass", None, 18, [0, 0, 0, 0.005, 0.008, 0, 0]))
    parts.append(rp.coil(0.062, 0.016, 3, 0.007, "Chrome", None, (0, 0, h + 0.014), per_turn=12, sides=5))
    for k in range(3):
        a = math.tau * (k / 3 + 1 / 12)
        c, s = math.cos(a), math.sin(a)
        path = [(0.10, h + 0.008), (0.155, h + 0.055), (0.235, h + 0.08), (0.30, h + 0.062)]
        parts.append(rp.hose([(x * c, x * s, z) for x, z in path], 0.011, "Chrome", None, 6, 3))
        parts.append(rp.ball(0.02, "ColorPlastic", YELLOW, (0.30 * c, 0.30 * s, h + 0.062), 10, 6))
    # Little lightning bolts between the feelers.
    flash = [(0.023, 0.086), (-0.057, -0.014), (-0.006, -0.014), (-0.023, -0.086), (0.057, 0.016), (0.007, 0.016)]
    for k in range(3):
        parts.append(rp.move(rp.on_surface(flash, 0.012, "EnamelMetal", BLACK, at=(0, r * 0.33, h + 0.004)), rp.turn(120 * k)))
    return [rp.move(p, at) for p in parts]
