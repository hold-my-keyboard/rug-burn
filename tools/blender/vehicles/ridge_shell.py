# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Ridgeback: the painted panels. Body, hood and half doors cut from one form, and the tailgate."""

import numpy as np

import lettering
import ridge_shape as r
import sculpt as sd
from crawler_kit import Kit

LO, HI = (-1.45, -3.3, 1.7), (1.45, 3.3, 3.95)
GAP = 0.02
EDGE = 0.02             # rounding along the shut lines; below the cell size the edges would fray
FINE = 0.0118


def skin(x, y, z):
    ax = np.abs(x)
    f = sd.cut(r.solid(x, y, z), r.solid(x, y, z, r.WALL), 0.012)
    f = sd.both(f, r.ROCKER - z, 0.02)
    # The deck is open; the cab stands on the tub.
    deck = np.maximum(ax - 1.13, sd.rect(y, z, (-2.44, 2.9), (1.26, 1.2), 0.05))
    f = sd.cut(f, deck, 0.02)
    # Trapezoid wheel openings. The face keeps its corners beside the lamps; below them they are gone,
    # there the front tyre swings through at full lock.
    f = sd.cut(f, np.maximum(np.maximum(r.arches(y, z), y - 2.87), 0.70 - ax), 0.022)
    f = sd.cut(f, np.maximum(np.maximum(0.86 - ax, 2.78 - y), z - 2.26), 0.022)
    f = sd.cut(f, r.windows(x, y, z), 0.02)
    view = np.maximum(sd.poly(y, z, r.DOOR_VIEW, 0.1), 0.8 - ax)
    return sd.cut(f, view, 0.02)


def _hood_region(x, y, z, grow):
    side = np.maximum(np.abs(x) - r.HOOD_HALF, r.HOOD_LIP - z)
    return sd.both(side, r.HOOD_BACK - y, 0.04) - grow


def _door_region(x, y, z, grow):
    return np.maximum(sd.poly(y, z, r.DOOR, 0.06), 0.9 - np.abs(x)) - grow


def body(x, y, z):
    f = skin(x, y, z)
    f = sd.cut(f, _hood_region(x, y, z, GAP), EDGE)
    f = sd.cut(f, np.maximum(_door_region(x, y, z, GAP), z - 2.87), EDGE)
    # Opening for the black mask of the face.
    mask = np.maximum(sd.rect(x, z, (0, 2.46), (2.0, 0.48), 0.1), 2.7 - y)
    f = sd.cut(f, mask, EDGE)
    gate = np.maximum(sd.rect(x, z, (0, 2.5), (1.62, 0.9), 0.04), y + 2.9)
    f = sd.cut(f, gate, EDGE)
    lamp = np.maximum(sd.rect(np.abs(x), z, (1.0, 2.45), (0.24, 0.34), 0.05), y + 2.95)
    return sd.cut(f, lamp, EDGE)


def _vents(x, y, grow=0.0):
    return sd.rect(np.abs(x), y, (0.74, 1.92), (0.2, 0.58), 0.04) - grow


def hood(x, y, z):
    f = sd.both(skin(x, y, z), _hood_region(x, y, z, -GAP), EDGE)
    # Openings for the two louvre inserts, with a raised rim.
    f = sd.cut(f, np.maximum(_vents(x, y), 2.7 - z), 0.012)
    rim = np.sqrt(_vents(x, y, 0.012) ** 2 + r.top(x, y, z) ** 2) - 0.022
    return sd.join(f, np.maximum(rim, 2.7 - z), 0.015)


def louvres():
    """Black inserts in the hood that let the heat out."""
    k = Kit()
    for m in (-1, 1):
        for i in range(8):
            y = 1.695 + 0.064 * i
            z = r.HOOD - 0.0148 - 0.09 * ((y - 1.3) / 1.8) ** 2
            k.box((m * 0.74, y, z - 0.03), (0.21, 0.075, 0.018), "BlackPlastic", bevel=0.006, turn=(32, 0, 0))
    return k


def half_door(x, y, z):
    """The right half door: outer skin, inner tray, rolled top edge."""
    outer = np.maximum(r.side(x, y, z), -r.side(x, y, z) - 0.07)
    f = sd.both(outer, sd.poly(y, z, [(p[0], min(p[1], 2.84)) for p in r.DOOR], 0.06) + GAP, EDGE)
    rail = sd.rod(x, y, z, (1.215, -0.45, 2.83), (1.215, 0.92, 2.83), 0.034)
    f = sd.join(f, rail, 0.03)
    tray = np.maximum(sd.rect(y, z, (0.2, 2.24), (1.0, 0.34), 0.06), x - (1.255 - 0.035))
    f = sd.cut(f, tray, 0.015)
    return np.maximum(f, 0.8 - x)


LETTERS = lettering.strokes("RIDGEBACK", 0.18, (0.0, 2.52))


def tailgate(x, y, z):
    face = r.TAIL + 0.02 * x * x
    f = sd.both(sd.rect(x, z, (0, 2.48), (1.57, 0.76), 0.04), np.abs(y - (face + 0.04)) - 0.04, 0.018)
    for s in (-1, 1):
        rib = sd.both(np.abs(z - 2.52 - s * 0.19) - 0.028, np.abs(x) - 0.62, 0.0)
        f = sd.join(f, np.maximum(rib, np.abs(y - face) - 0.022), 0.02)
    return f


def name_plate(x, y, z):
    """The raised letters on the tailgate."""
    face = r.TAIL + 0.02 * x * x
    return sd.both(lettering.written(x, z, LETTERS, 0.0235), np.abs(y - face) - 0.034, 0.01)


def back(x, y, z):
    """Is this on the inside of the panels?"""
    return r.solid(x, y, z) < -0.6 * r.WALL


def pieces():
    main = sd.carve(body, LO, HI, "BodyPaint", triangles=10500, h=FINE, label="body", hidden=back)
    gate = [sd.carve(tailgate, (-0.9, -3.25, 2.0), (0.9, -2.95, 2.95), "BodyPaint", triangles=900, h=0.011, label="tailgate"),
            sd.carve(name_plate, (-0.9, -3.2, 2.35), (0.9, -3.05, 2.7), "BrushedSteel", triangles=1600, h=0.0085, sym=False, label="letters")]
    lid = sd.carve(hood, (-1.1, 1.3, 2.6), (1.1, 3.2, 3.15), "BodyPaint", triangles=2800, h=FINE, label="hood", hidden=back)
    door = sd.carve(half_door, (1.0, -0.6, 1.85), (1.4, 1.1, 2.95), "BodyPaint", triangles=1500, h=FINE, sym=False, label="half door")
    return main, gate, lid, door
