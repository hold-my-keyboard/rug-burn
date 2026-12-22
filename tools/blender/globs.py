# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Flying blobs of glue and oil: a fat head with a tail and a few drops that came loose."""

import random

import toyparts as rp

# The same oil as the puddles in game_client/src/vfx/puddles.rs: slot and tint.
OIL = ("SodaLiquid", "#463e34")


def glob(slot, color, seed, size=0.52):
    """Forward is +Y, the origin is in the head."""
    rng = random.Random(seed)
    balls = [((0, 0.05, 0), size), ((0.10, -0.22, 0.05), size * 0.74), ((-0.09, -0.46, -0.03), size * 0.52), ((0.03, -0.72, 0.05), size * 0.33), ((-0.02, -0.93, 0.02), size * 0.2)]
    for k in range(6):
        a = rp.TAU * k / 6 + rng.uniform(-0.3, 0.3)
        reach = size * rng.uniform(0.55, 0.8)
        balls.append(((reach * rp.math.cos(a), rng.uniform(-0.35, 0.18), reach * rp.math.sin(a)), size * rng.uniform(0.28, 0.42)))
    for k in range(4):
        a = rng.uniform(0, rp.TAU)
        reach = size * rng.uniform(0.5, 1.0)
        balls.append(((reach * rp.math.cos(a), rng.uniform(-1.25, -0.6), reach * rp.math.sin(a)), size * rng.uniform(0.14, 0.24)))
    return rp.goo(balls, slot, color, 0.07, 1700)
