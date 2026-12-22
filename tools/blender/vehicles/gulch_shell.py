# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Big Gulch: the painted panels. One seamless form, cut into body, hood and rear fenders."""

import numpy as np

import gulch_shape as g
import lettering
import sculpt as sd

LO, HI = (-1.6, -3.6, 2.0), (1.6, 3.6, 4.35)
GAP = 0.022            # half the width of a shut line
EDGE = 0.02            # rounding along the shut lines; below the cell size the edges would fray
FINE = 0.0118          # cell size of the carving


def skin(x, y, z):
    """Pressed panels with wheel openings, rolled arch lips, windows and door gaps."""
    ax, ay = np.abs(x), np.abs(y)
    outer = g.solid(x, y, z)
    f = sd.cut(outer, g.solid(x, y, z, g.WALL), 0.012)
    f = sd.both(f, g.ROCKER + 0.17 * sd.ramp(2.9, 3.3, ay) - z, 0.025)

    # The load bed is open at the top, and there is air between cab and bed.
    bed = np.maximum(ax - 1.09, sd.rect(y, z, (-2.29, 3.2), (2.2, 2.4), 0.05))
    f = sd.cut(f, bed, 0.025)
    slot = np.maximum(np.abs(y - (g.CAB_BACK + g.BED_FRONT) / 2) - 0.085, z - 3.4)
    f = sd.cut(f, slot, 0.025)

    # Wheel openings with a rolled lip.
    arch = np.maximum(g.arches(x, y, z), 0.74 - ax)
    f = sd.cut(f, arch, 0.02)
    lip = np.sqrt(g.arches(x, y, z) ** 2 + (g.side(x, y, z) + 0.012) ** 2) - 0.042
    lip = np.maximum(lip, np.maximum(g.ROCKER + 0.02 - z, ay - 3.36))
    f = sd.join(f, lip, 0.03)

    f = sd.cut(f, g.windows(x, y, z), 0.02)

    # The doors: a real gap all around.
    return sd.cut(f, np.maximum(sd.path2(y, z, g.DOOR_LINE) - GAP, 0.9 - ax), EDGE)


def _hood_region(x, y, z, grow):
    ax = np.abs(x)
    return sd.both(np.maximum(ax - g.HOOD_HALF, 2.6 - z),
                   np.maximum(y - g.HOOD_FRONT + 0.06 * x * x, g.HOOD_BACK - y), 0.05) - grow


def _grille_hole(x, y, z):
    ring = sd.rect(np.abs(x), z, (0.0, 2.74), (2.5, 0.52), 0.22)
    return np.maximum(ring, 3.0 - y)


def _rear_fender_region(x, y, z, grow):
    return np.maximum(np.maximum(y - (g.BED_FRONT + 0.2), g.SIDE_REAR - y), 1.0 - np.abs(x)) - grow


FRONT_TIP = 2.70        # the front fenders end here, behind the chrome frame
REAR_TIP = 2.53         # and the corner posts here, under the lamps


def body(x, y, z):
    f = skin(x, y, z)
    f = sd.cut(f, _hood_region(x, y, z, GAP), EDGE)
    # The painted face ends with the grille.
    f = sd.cut(f, np.maximum(3.0 - y, z - 2.56), EDGE)
    # At the lower corners the skin would look out in front of the chrome frame.
    f = sd.cut(f, np.maximum(np.maximum(1.06 - np.abs(x), z - 2.68), -g.nose(x, y, z) - 0.09), EDGE)
    # The panels end in a soft corner, not in a thorn, where a wheel opening runs into the face or the tail.
    corner = sd.both(-g.arches(x, y, z) - 0.05, np.where(y > 0, FRONT_TIP, REAR_TIP) - z, 0.1)
    f = sd.both(f, np.where((np.abs(y) > g.WHEEL_Y) & (np.abs(x) > 0.74), corner, -1.0), EDGE)
    f = sd.cut(f, _grille_hole(x, y, z), 0.03)
    f = sd.cut(f, _rear_fender_region(x, y, z, GAP), EDGE)
    gate = np.maximum(sd.rect(x, z, (0, 2.98), (2.04, 1.2), 0.05), y + 3.1)
    return sd.cut(f, gate, EDGE)


def hood(x, y, z):
    f = sd.both(skin(x, y, z), _hood_region(x, y, z, -GAP), EDGE)
    hole = np.maximum(sd.rect(x, y, (0, 2.37), (0.72, 0.98), 0.14), 3.2 - z)
    f = sd.cut(f, hole, 0.015)
    # Raised rim around the blower opening.
    edge = np.sqrt(sd.rect(x, y, (0, 2.37), (0.78, 1.04), 0.17) ** 2 + g.top(x, y, z) ** 2) - 0.032
    return sd.join(f, edge, 0.03)


def gutter(x, y, z):
    """Channel under the hood gap; without it one looks through the gap down to the floor."""
    band = np.abs(_hood_region(x, y, z, 0.0)) - 0.075
    return sd.both(np.abs(g.top(x, y, z) + 0.112) - 0.014, band, 0.01)


def rear_fender(x, y, z):
    """The right one; the left is its mirror image."""
    return np.maximum(sd.both(skin(x, y, z), _rear_fender_region(x, y, z, -GAP), EDGE), 0.5 - x)


LETTERS = lettering.strokes("BIG GULCH", 0.225, (0.0, 2.84))


def tailgate(x, y, z):
    """Pressed gate with a framed field and raised lettering, readable from behind."""
    face = -3.425 + 0.03 * (x / 1.25) ** 2
    f = sd.both(sd.rect(x, z, (0, 2.835), (1.99, 0.83), 0.05), np.abs(y - (face + 0.045)) - 0.045, 0.02)
    field = sd.both(sd.rect(x, z, (0, 2.84), (1.8, 0.5), 0.09), y - (face + 0.028), 0.0)
    f = sd.cut(f, field, 0.02)
    return f


def name_plate(x, y, z):
    """The raised letters on the tailgate."""
    face = -3.425 + 0.03 * (x / 1.25) ** 2
    return sd.both(lettering.written(x, z, LETTERS, 0.031), np.abs(y - (face + 0.022)) - 0.036, 0.012)


def back(x, y, z):
    """Is this on the inside of the panels?"""
    return g.solid(x, y, z) < -0.6 * g.WALL


def pieces():
    """The panels: (body, tailgate and hood channel, hood, right rear fender)."""
    main = sd.carve(body, LO, HI, "BodyPaint", triangles=12500, h=FINE, label="body", hidden=back)
    gate = [sd.carve(tailgate, (-1.1, -3.55, 2.3), (1.1, -3.25, 3.35), "BodyPaint", triangles=1100, h=0.011, label="tailgate"),
            sd.carve(name_plate, (-1.0, -3.5, 2.65), (1.0, -3.3, 3.05), "Chrome", triangles=1600, h=0.0095, sym=False, label="letters"),
            sd.carve(gutter, (-1.1, 1.3, 3.0), (1.1, 3.4, 3.5), "BlackPlastic", triangles=500, h=0.015, label="hood channel")]
    lid = sd.carve(hood, (-1.0, 1.3, 2.7), (1.0, 3.5, 3.75), "BodyPaint", triangles=2800, h=FINE, label="hood", hidden=back)
    fender = sd.carve(rear_fender, (0.85, -3.3, 2.0), (1.6, -1.0, 3.4), "BodyPaint", triangles=1700, h=FINE, sym=False,
                      label="rear fender", hidden=back)
    return main, gate, lid, fender
