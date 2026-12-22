# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Things with a filling: pillows, the bean bag, the plush toys' stuffing. Two pieces of cloth share a seam
and are blown up by the solver, so wrinkles run into the seam like on a real cushion."""

import numpy as np

import clothsim as cs
import softlib as sl


def pillow(width, depth, pressure=9.0, step=1.3, seed=1, frames=70, mass=0.3, bending=0.3, plump=5.0, colliders=None):
    """A pillow lying on z = 0. Returns (verts, faces, uv, indices of the seam in order)."""
    nu, nv = int(round(width / step)) + 1, int(round(depth / step)) + 1
    u, v = np.linspace(-width / 2, width / 2, nu), np.linspace(-depth / 2, depth / 2, nv)
    gu, gv = np.meshgrid(u, v, indexing="ij")
    n = nu * nv
    ids = np.arange(n).reshape(nu, nv)
    seam = np.concatenate([ids[:, 0], ids[-1, 1:], ids[-2::-1, -1], ids[0, -2:0:-1]])
    inner = np.ones(n, bool)
    inner[seam] = False
    below = np.arange(n)
    below[inner] = n + np.arange(inner.sum())
    faces = sl.grid_faces(nu, nv)
    faces = np.vstack([faces, below[faces][:, ::-1]])
    flat = np.stack([gu, gv, 0 * gu], -1).reshape(-1, 3)
    rest = np.vstack([flat, flat[inner]])
    x, y = 2 * np.abs(flat[:, 0]) / width, 2 * np.abs(flat[:, 1]) / depth
    bulge = plump * (np.clip(1 - x**4, 0, 1) * np.clip(1 - y**4, 0, 1)) ** 0.6
    lumps = 0.5 * sl.fbm(flat / 7.0, 2, seed=seed) * inner
    top, bottom = flat.copy(), flat[inner].copy()
    top[:, 2], bottom[:, 2] = bulge + lumps, -bulge[inner]
    start = np.vstack([top, bottom])
    start[:, :2] *= 0.94
    start[:, 2] += plump + 1.0
    sim = cs.ClothSim(0.02)
    if colliders:
        colliders(sim)
    else:
        sim.floor(0.0, gap=0.25)
    obj = sim.cloth(
        "Pillow", start, faces, rest=rest, thickness=0.4, mass=mass, tension=30.0, compression=30.0, shear=10.0, bending=bending,
        quality=8, friction=10.0, self_collision=False, pressure=pressure, air=2.0,
    )
    sim.run(frames)
    p = sim.positions(obj)
    sim.close()
    uv = np.vstack([flat[:, :2], flat[inner][:, :2] + [width + 7.0, 0.0]])
    return p, faces, uv, seam
