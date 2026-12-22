# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Ridgeback: the open deck behind the cab. Floor, spare wheel, and the stand for a rack weapon above it."""

import numpy as np

import ridge_shape as r
import sculpt as sd
from crawler_fittings import spare
from crawler_kit import Kit

FLOOR = 2.58
STAND = (0.0, -2.42, 3.05)


def floor():
    """Ribbed floor between the shock towers and the closed back wall of the cab under its window."""

    def f(x, y, z):
        ax = np.abs(x)
        wave = 0.016 * sd.ramp(-0.35, 0.35, np.cos(x * 6.283 / 0.21))
        sheet = np.abs(z - FLOOR - wave) - 0.022
        pan = np.maximum(sheet, ax - 0.75)
        lip = np.maximum(np.abs(ax - 0.75) - 0.02, np.abs(z - FLOOR + 0.04) - 0.075)
        pan = sd.join(pan, lip, 0.03)
        pan = np.maximum(pan, np.abs(y + 2.4) - 0.66)
        ends = np.maximum(np.abs(np.abs(y + 2.4) - 0.65) - 0.02, np.maximum(np.abs(z - FLOOR + 0.04) - 0.075, ax - 0.77))
        return sd.join(pan, ends, 0.03)

    k = Kit()
    # Lip around the opening of the deck, on the inside of the skin.
    for m in (-1, 1):
        k.box((m * 1.155, -2.4, 2.845), (0.05, 1.3, 0.05), "BlackPlastic", bevel=0.015)
    # Wheel tubs: closed panels beside the floor, under the shock towers.
    k.plate([(-1.82, 2.68), (-2.98, 2.68), (-2.98, 2.5), (-1.82, 2.5)], 0.03, "BlackPlastic", (1.13, 0, 0), u="Y", v="Z", sym=True, bevel=0.008)
    return [sd.carve(f, (-0.85, -3.2, 2.4), (0.85, -1.65, 2.75), "BlackPlastic", triangles=1000, h=0.0135, label="deck"), k]


def cargo():
    """The spare lies flat, held by a cross strap; above it a frame with the mounting face for rack weapons."""
    k = Kit()
    x, y, z = STAND
    spare(k, (0, y, FLOOR + 0.21), 0.6, 0.36)
    k.rod((0, y, FLOOR), (0, y, FLOOR + 0.42), 0.035, "ZincAlloy", sides=8)
    k.lathe([(0.12, 0), (0.12, 0.03), (0.06, 0.05), (0.04, 0.09), (0, 0.09)], "ColorPlastic", (0, y, FLOOR + 0.31), "Z", color="#d8232c", sides=8)
    # Frame of the stand: two rails and three slats on four bent legs.
    for m in (-1, 1):
        k.box((m * 0.66, y, z - 0.03), (0.14, 1.12, 0.06), "BrushedSteel", bevel=0.012)
        for dy in (-0.47, 0.47):
            k.tube([(m * 0.66, y + dy, z - 0.05), (m * 0.68, y + dy, FLOOR + 0.2), (m * 0.68, y + dy * 1.12, FLOOR)], 0.036, "TrimPaint", radius=0.08,
                   sides=10, steps=2)
            k.lathe([(0.07, -0.01), (0.07, 0.02), (0.06, 0.03)], "Gunmetal", (m * 0.68, y + dy * 1.12, FLOOR + 0.015), "Z", sides=14, cap="end")
            k.bolts([(m * 0.66, y + dy, z)], "Z", 0.03)
    for dy in (-0.4, 0.4):
        k.box((0, y + dy, z - 0.035), (1.24, 0.12, 0.045), "BrushedSteel", bevel=0.01)
        k.bolts([(s * 0.36, y + dy, z - 0.013) for s in (-1, 1)], "Z", 0.026, washer=False)
    return k


def build():
    return [*floor(), cargo()]
