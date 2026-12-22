# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Hardware that several tactical items share, so that they look like one catalogue."""

import toyparts as rp

STEEL = "#3b474f"


def rear_bracket(width=0.9, height=0.56, z=0.0, arms=0.34, reach=0.5, shelf=-0.36):
    """The bolt-on plate at the tail of a car with two arms to the rear. The mounting face is y = 0."""
    parts = [rp.slab(rp.rect(width, height, 0.07, (0, z)), 0.055, "EnamelMetal", STEEL, [rp.slot_hole(width * 0.36, 0.13, (0, z + height * 0.1), 0, 6)], 0.012, 2, at=(0, -0.0275, 0), z=(0, -1, 0), x=(1, 0, 0))]
    for x in (-width / 2 + 0.09, width / 2 - 0.09):
        for dz in (-height / 2 + 0.09, height / 2 - 0.09):
            parts.append(rp.bolt((x, -0.054, z + dz), (0, -1, 0), 0.042, 0.04))
    top, low = z + height / 2 - 0.08, shelf
    arm = rp.fillet([(-0.04, low), (-0.04, top), (-0.12, top), (-0.24, low + 0.17), (-reach, low + 0.08), (-reach, low)], [0, 0, 0.03, 0.1, 0.02, 0.02], 4)
    for x in (-arms, arms):
        parts.append(rp.slab(arm, 0.045, "EnamelMetal", STEEL, [rp.circle(0.045, 12, (-0.115, low + 0.13))], 0.01, 1, at=(x, 0, 0), z=(1, 0, 0), x=(0, 1, 0)))
    return parts


def front_bracket(width=0.86, height=0.5, z=0.0, reach=0.5, arms=0.3):
    """The plate at the nose of a car with two arms to the front. The mounting face is y = 0."""
    parts = [rp.slab(rp.rect(width, height, 0.07, (0, z)), 0.055, "EnamelMetal", STEEL, (), 0.012, 2, at=(0, 0.0275, 0), z=(0, -1, 0), x=(1, 0, 0))]
    for x in (-width / 2 + 0.09, width / 2 - 0.09):
        for dz in (-height / 2 + 0.09, height / 2 - 0.09):
            parts.append(rp.bolt((x, 0.054, z + dz), (0, 1, 0), 0.042, 0.04))
    low, top = z - height / 2 + 0.03, z + height / 2 - 0.06
    arm = rp.fillet([(0.04, low), (reach, low), (reach, low + 0.09), (0.26, low + 0.16), (0.13, top), (0.04, top)], [0, 0.02, 0.03, 0.1, 0.03, 0], 4)
    for x in (-arms, arms):
        parts.append(rp.slab(arm, 0.045, "EnamelMetal", STEEL, [rp.circle(0.04, 12, (0.13, low + 0.13))], 0.01, 1, at=(x, 0, 0), z=(1, 0, 0), x=(0, 1, 0)))
    return parts
