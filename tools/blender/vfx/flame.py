# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""A tongue of fire as a film that runs in a loop, painted with noise that scrolls upwards.

A simulated flame of this size is mostly a warm smoke column. What the eye knows as fire are thin,
pointed tongues that tear off at the top, and those are quicker to paint than to simulate.
"""

import numpy as np

# Heights the flame rises during one loop. Whole numbers of noise cells, so the loop has no seam.
RISE = 6
# The sprite is twice as high as wide.
HEIGHT = 2.0


def lattice_noise(rng, x, y, z, period_y, period_z):
    """Smooth noise from 0 to 1 that repeats in y and z. The arrays must have the same shape."""
    table = rng.random((period_z, period_y, 64), np.float32)

    def corner(ix, iy, iz):
        return table[iz % period_z, iy % period_y, ix % 64]

    def split(v):
        low = np.floor(v)
        f = (v - low).astype(np.float32)
        return low.astype(np.int64), f * f * f * (f * (f * 6 - 15) + 10)

    (ix, fx), (iy, fy), (iz, fz) = split(x), split(y), split(z)
    out = 0.0
    for dz, wz in ((0, 1 - fz), (1, fz)):
        for dy, wy in ((0, 1 - fy), (1, fy)):
            for dx, wx in ((0, 1 - fx), (1, fx)):
                out = out + corner(ix + dx, iy + dy, iz + dz) * wx * wy * wz
    return out


def fractal(rng, x, y, time, scale_x, scale_y, change, octaves):
    """Several layers of noise. `y` counts sprite heights; everything drifts up by RISE per loop."""
    total, weight, share = 0.0, 0.0, 1.0
    for _ in range(octaves):
        cells = max(round(scale_y), 1)
        total = total + share * lattice_noise(rng, x * scale_x + 17.0, (y - time * RISE) * cells, time * change, cells * RISE, change)
        weight += share
        share *= 0.55
        scale_x, scale_y, change = scale_x * 2, scale_y * 2, change + 5
    return total / weight


def step(low, high, v):
    t = np.clip((v - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def tongue(rng, x, y, time, middle, width, height):
    """How hot one tongue is at every point."""
    y = y / height
    sway = lattice_noise(rng, np.zeros_like(x), (y - time * RISE) * 2, time * 5, 2 * RISE, 5) - 0.5
    ripple = lattice_noise(rng, np.zeros_like(x), (y - time * RISE) * 5, time * 7, 5 * RISE, 7) - 0.5
    x = (x - middle) + sway * (0.10 + 0.85 * y) + ripple * 0.30 * y
    body = width * (0.45 + 0.55 * np.sqrt(np.clip(y / 0.24, 0, 1))) * np.clip((1.02 - y) / 0.78, 0, 1) ** 0.85
    inside = 1.0 - np.abs(x) / np.maximum(body, 0.02)
    torn = fractal(rng, x, y, time, 2.6, 2.2, 6, 4)
    fine = fractal(rng, x, y, time, 7.5, 3.0, 9, 3)
    hot = inside * 1.05 + 0.42 - torn * (0.55 + 1.25 * y) - (fine - 0.5) * (0.5 + 0.6 * y)
    # A tip ends in a wisp, not in a hair.
    hot = hot * step(0.0, 0.16, body)
    # Hot sheets and cooler gaps between them.
    sheets = 0.45 + 1.1 * step(0.30, 0.72, fine)
    return step(0.0, 1.15, np.where(y < 1.02, hot, 0.0)) * sheets * (1 - 0.30 * y)


def paint_flame(frames, size):
    """[frame, row from the top, column]: brightness of the fire, 0 to 1."""
    column = (np.arange(size) + 0.5) / size * 2 - 1
    row = 1 - (np.arange(size) + 0.5) / size
    pictures = []
    for index in range(frames):
        y, x = np.meshgrid(row, column, indexing="ij")
        time = np.full_like(x, index / frames)
        dark = 1.0
        # A tall tongue with two smaller ones in front of it.
        for seed, middle, width, height, bright in ((3, 0.0, 0.62, 0.97, 0.85), (8, -0.24, 0.42, 0.66, 0.6), (21, 0.27, 0.40, 0.56, 0.6)):
            rng = np.random.default_rng(seed)
            dark = dark * (1 - np.clip(bright * tongue(rng, x, y - 0.02, time, middle, width, height), 0, 1))
        # The foot of a flame is round, and nearly invisible because it burns blue.
        foot = step(0.0, 1.0, (y / 0.16) ** 0.8 - 0.55 * x * x)
        edge = step(0.0, 0.10, 1 - np.abs(x))
        pictures.append((1 - dark) * foot * edge)
    return np.stack(pictures).astype(np.float32)
