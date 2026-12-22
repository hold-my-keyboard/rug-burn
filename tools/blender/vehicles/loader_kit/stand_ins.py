# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Rough wheels and pads for the preview pictures only. The game's come from `asset_gen::wheels`."""

import math

from .curve import circle, spline
from .piece import around, cylinder, group, lathe


def mecanum(pos, radius, width):
    """A roller wheel: hub, two plates and nine barrel rollers at 45 degrees."""
    x, y, z = pos
    side = 1 if x > 0 else -1
    core = radius - 0.2
    out = group(
        lathe([(0, -width * 0.40), (radius * 0.62, -width * 0.40, 0.02), (radius * 0.62, width * 0.40, 0.02), (0, width * 0.40)]).paint("ZincAlloy"),
        cylinder(radius * 0.2, width * 0.98, r=0.03).paint("Chrome"),
    )
    for h in (-width * 0.42, width * 0.42):
        out += lathe([(radius * 0.3, h - 0.03), (core + 0.09, h - 0.03, 0.015), (core + 0.09, h + 0.03, 0.015), (radius * 0.3, h + 0.03)], ring=True).paint("BrushedSteel")
    length = width * 1.05
    prof = [(0, -length / 2)] + [(0.10 + 0.055 * math.cos(t * math.pi / 2), t * length / 2) for t in (-1, -0.66, -0.33, 0, 0.33, 0.66, 1)] + [(0, length / 2)]
    roller = lathe(prof).turn("X", 42 * side * (1 if y > 0 else -1)).move(core + 0.045).paint("TireRubber")
    out += around(roller, 9)
    return out.turn("Y", 90).move(x, y, z)


def pad(pos, width):
    """A hover pad: ring, dark throat and glow."""
    x, y, z = pos
    return group(
        lathe([(width * 0.36, -0.28), (width * 0.5, -0.22, 0.05), (width * 0.5, 0.0, 0.05), (width * 0.36, 0.0)], ring=True).paint("Gunmetal"),
        lathe([(0, -0.16), (width * 0.36, -0.16), (width * 0.36, -0.1), (0, -0.1)]).paint("EnergyGlow"),
    ).move(x, y, z)


__all__ = ["mecanum", "pad", "circle", "spline"]
