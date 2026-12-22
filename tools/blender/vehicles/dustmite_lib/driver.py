# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""The Dustmite's driver: a moulded figure in overalls with a peaked helmet and goggles, belted into the seat."""

import numpy as np

import buggy_kit as bk
from buggy_kit import curves as C

from . import dims as D

SUIT = "#2f5f9e"
SKIN = "#e8b088"
HEAD = np.array([0.0, -0.475, 1.655])
R = 0.148


def _limb(m, points, radii, slot, color, sides=None):
    d = bk.detail()
    path = C.smooth(points, (4, 2, 2, 1)[d.level])
    share = C.lengths(path) / C.lengths(path)[-1]
    size = np.interp(share, np.linspace(0, 1, len(radii)), radii)
    m.pipe(path, size, slot, color, ends=("round", "round") if d.level < 2 else ("flat", "flat"), sides=sides or (10, 7, 5, 4)[d.level])


def _band(m, spread, low, high, radius, thickness, slot, color=None, dip=0.0):
    """A strip bent around the front of the helmet, `spread` degrees to each side."""
    n = (14, 8, 5, 3)[bk.detail().level]
    sections = []
    for a in np.radians(np.linspace(-spread, spread, n)):
        out = np.array([np.sin(a), np.cos(a), 0.0])
        drop = dip * np.cos(a)
        sections.append([HEAD + out * r + (0, 0, z + drop) for r, z in ((radius, low), (radius + thickness, low + 0.008), (radius + thickness, high - 0.008), (radius, high))])
    m.loft(sections, slot, color, angle=60)


def figure(m):
    d = bk.detail()
    suit = ("ColorPlastic", SUIT)
    # Trunk: rounded sections from the hips to the neck.
    n = (16, 10, 7, 5)[d.level]
    turn = C.TAU * np.arange(n) / n
    trunk = []
    for y, z, wide, deep in ((-0.330, 0.930, 0.150, 0.100), (-0.345, 1.010, 0.165, 0.115), (-0.385, 1.140, 0.158, 0.112), (-0.420, 1.270, 0.182, 0.118), (-0.450, 1.375, 0.196, 0.108),
                             (-0.470, 1.440, 0.150, 0.085), (-0.480, 1.485, 0.075, 0.066), (-0.480, 1.560, 0.062, 0.060)):
        back = np.array([0, 0.97, 0.24])  # sections lean with the seat
        trunk.append([np.array([0, y, z]) + np.array([1, 0, 0]) * wide * np.cos(a) + back * deep * np.sin(a) for a in turn])
    m.loft(trunk, *suit, angle=70)
    for s in (-1, 1):
        _limb(m, [(s * 0.19, -0.455, 1.395), (s * 0.268, -0.27, 1.255), (s * 0.245, -0.08, 1.225), (s * 0.185, 0.16, 1.315), (s * 0.150, 0.305, 1.372)], [0.058, 0.052, 0.048, 0.042, 0.036], *suit)
        _limb(m, [(s * 0.080, -0.30, 0.985), (s * 0.110, -0.02, 1.050), (s * 0.115, 0.20, 1.055), (s * 0.095, 0.42, 0.930), (s * 0.085, 0.74, 0.800)], [0.082, 0.078, 0.070, 0.056, 0.046], *suit)
        # Gloves around the rim and shoes.
        m.ball((s * 0.145, 0.345, 1.388), 0.043, "BlackPlastic", squash=0.85)
        if d.level < 3:
            m.box((0.075, 0.17, 0.07), (s * 0.082, 0.80, 0.80), "BlackPlastic", round=0.028 if d.level < 2 else 0, turn=(28, 0, 0))
    # Head, helmet with a peak, goggles with a strap, chin bar.
    m.ball(HEAD + (0, 0.028, -0.052), R * 0.80, "ColorPlastic", SKIN)
    m.lathe([(R * np.cos(a), R * 1.02 * np.sin(a)) for a in np.linspace(-0.62, np.pi / 2, (10, 6, 4, 3)[d.level])], HEAD, (0, -0.16, 1), "TrimPaint", angle=60, sides=(24, 14, 8, 6)[d.level])
    _band(m, 62, -0.062, 0.030, R * 0.90, 0.036, "BlackPlastic")
    _band(m, 50, -0.047, 0.016, R * 0.90, 0.044, "WindowTint")
    if d.level < 3:
        _band(m, 72, -0.150, -0.085, R * 0.90, 0.045, "TrimPaint", dip=-0.012)
        peak = C.rounded([(-0.115, 0.075), (0.115, 0.075), (0.095, 0.255), (-0.095, 0.255)], [0.0, 0.0, 0.05, 0.05])
        m.plate(peak, 0.030, bk.place(HEAD + (0, 0.0, 0.058), rx=-3), "TrimPaint", edge=0.008)
    if d.trinkets:
        _band(m, 178, -0.030, 0.008, R * 1.0, 0.012, "BlackPlastic")
        for s in (-1, 1):
            m.lathe([(0.030, 0), (0.030, 0.012), (0.018, 0.02), (0, 0.02)], HEAD + (s * R * 0.985, 0.03, 0.0), (s, 0, 0), "Chrome", sides=10)
