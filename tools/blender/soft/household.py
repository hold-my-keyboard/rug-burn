# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Curtains, bed skirt, lamp shade, scarf, towel and cap. `tools/game model soft/household --preview [-- name]`"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np  # noqa: E402

import clothsim as cs  # noqa: E402
import footwear as fw  # noqa: E402
import softlib as sl  # noqa: E402

tk = sl.tk


def finish(name, parts, shots, lift=0.0, angle=65):
    obj = tk.join("Thing", parts)
    sl.report([obj], name)
    tk.shade(obj, angle)
    tk.export("soft/" + name)
    if tk.wants_preview():
        obj.location.z = lift
        for k, (eye, target, fov) in enumerate(shots):
            sl.shoot(f"{name}_{k}", eye, target, fov)


def cloth_object(name, grid, thick, slots, uv, up=None):
    """A sheet with a body from a grid of points. `slots` = (pairs, index per face of the front); the back
    gets the same materials."""
    nu, nv = grid.shape[:2]
    faces = sl.grid_faces(nu, nv)
    verts = grid.reshape(-1, 3)
    if up is not None and (sl.vertex_normals(verts, faces) @ np.asarray(up, float)).sum() < 0:
        faces = faces[:, ::-1]
    both, every, _ = sl.thicken(verts, faces, 0.0, thick)
    pairs, index = slots
    index = np.asarray(index).reshape(-1)
    wall = np.zeros(len(every) - 2 * len(faces), int)
    obj = sl.make_mesh(name, both, every, face_slots=(pairs, np.concatenate([index, index, wall])))
    sl.set_uv(obj, np.vstack([uv.reshape(-1, 2)] * 2))
    return obj


def lengths(grid, axis):
    """Running length along an axis of a grid, averaged over the other one."""
    step = np.linalg.norm(np.diff(grid, axis=axis), axis=2).mean(axis=1 - axis)
    return np.concatenate([[0.0], np.cumsum(step)])


# ---------------------------------------------------------------------------------------------


RING_GAP = 3.4  # the rings of the curtain rod are this far apart
PLEATS = 9


def curtain(side):
    """A lined curtain, pinched into pleats at the rings and held back by a cord. `side` -1 hangs at the left
    end of the rod, +1 at the right one."""
    def build():
        sl.start()
        mustard, navy, cream = "#d79f3c", "#2b3d5e", "#f0e6cc"
        nu, nv = PLEATS * 10 + 1, 52
        u = np.linspace(0, 1, nu)
        z = -2.3 - 143.6 * np.linspace(0, 1, nv) ** 1.05
        phase = 2 * np.pi * PLEATS * u
        rng = np.random.default_rng(5 + side)
        half = RING_GAP * PLEATS / 2
        tie = -97.0
        near = np.exp(-(((z - tie) / 13.0) ** 2))
        fall = sl.smoothstep(-4.0, -26.0, z)
        # Middle and half width of the bundle at every height: the cord pulls it to the outer side.
        middle = side * 7.4 * np.where(z > tie, sl.smoothstep(-20.0, tie, z), 0.72 + 0.28 * near)
        wide = half * (1 - 0.66 * np.where(z > tie, sl.smoothstep(-18.0, tie, z) ** 1.3, 1 - 0.62 * sl.smoothstep(tie, -146.0, z) ** 0.8))
        grid = np.empty((nv, nu, 3))
        # Every pleat starts with the same size. Further down some die away and their neighbours take the cloth.
        share = np.array([1.0, 0.45, 1.25, 0.9, 0.35, 1.3, 0.55, 1.1, 0.85]) * rng.uniform(0.9, 1.1, PLEATS)
        share /= share.mean()
        knots, inside = np.linspace(0, 1, PLEATS + 1), (np.arange(PLEATS) + 0.5) / PLEATS
        bent = np.interp(u, knots, np.concatenate([[0.0], np.cumsum(share)]) / PLEATS)
        size = np.interp(u, inside, share)
        for k in range(nv):
            f = fall[k]
            across = u * (1 - f) + bent * f
            sway = 0.55 * np.sin(z[k] / 21.0 + 5.0 * u * side) * f
            p = phase + sway
            # Pinch pleats on top, round soft folds below; under the cord they are pressed together.
            pitch = 2 * wide[k] / PLEATS * (size * f + 1 - f)
            deep = 1.15 * (1 - f) + f * (0.45 + 0.66 * pitch)
            fold = np.cos(p)
            x = middle[k] + (across - 0.5) * 2 * wide[k] - 0.13 * pitch * np.sin(2 * p) * f
            y = deep * fold
            # Under the cord the bundle is round.
            y = y + near[k] * 2.6 * np.sqrt(np.clip(1 - (2 * across - 1) ** 2, 0, 1)) * np.sign(fold)
            grid[k] = np.stack([x, y, np.full(nu, z[k])], -1)
        grid += np.stack([0 * grid[..., 0], 0.32 * sl.fbm(grid / [5.0, 5.0, 11.0], 3, seed=8) * fall[:, None], 0 * grid[..., 0]], -1)
        # Drawn up where the cord holds it.
        grid[..., 2] += (1.6 * near * np.sign(z - tie) * -0.5)[:, None]
        drop = np.concatenate([[0.0], -np.cumsum(np.diff(z))])
        gu, gv = np.meshgrid(u * 74.0, drop, indexing="xy")
        rows = np.repeat(drop[:-1, None], nu - 1, 1)
        index = np.where(rows > 128.0, 1, np.where((rows > 124.5) & (rows < 126.6), 2, 0))
        body = cloth_object("Curtain", grid, 0.18, ([("Canvas", mustard), ("Canvas", navy), ("Canvas", cream)], index), np.stack([gu, gv], -1), up=(0, -1, 0))
        parts = [body]
        # Header tape with hooks into the rings, and stitches where the pleats are pinched.
        for k in range(PLEATS + 1):
            x = -half + k * RING_GAP
            column = int(round(k / PLEATS * (nu - 1)))
            top = grid[0, column]
            hook = sl.spline([(x, top[1], -4.6), (x, top[1] * 0.4, -3.2), (x, 0.0, -2.2), (x, 0.35, -1.75)], 12)
            parts.append(sl.tube_object("Hook", hook, 0.12, 6, "Brass"))
            line = grid[1:6, column] + np.array([0.0, -0.05 if top[1] < 0 else 0.05, 0.0])
            if 0 < k < PLEATS:
                parts.append(fw.stitch_line("Pinch", sl.resample(line, 12), np.repeat([[0.0, np.sign(top[1]), 0.0]], 12, 0), cream, thick=0.12))
        for y0, color in ((131.0, cream), (142.4, cream)):
            row = int(np.argmin(np.abs(drop - y0)))
            n = sl.vertex_normals(grid.reshape(-1, 3), sl.grid_faces(nv, nu)).reshape(grid.shape)[row]
            n = n * np.sign((n[:, 1] * -1.0).sum())
            parts.append(fw.stitch_line("Hem", grid[row] + n * 0.02, n, color, length=0.6, gap=0.4, thick=0.11))
        # The cord with its tassel.
        a = np.linspace(0, 2 * np.pi, 40)
        ring_row = int(np.argmin(np.abs(z - tie)))
        ring = grid[ring_row]
        cx, cy = (ring[:, 0].min() + ring[:, 0].max()) / 2, (ring[:, 1].min() + ring[:, 1].max()) / 2
        rx, ry = np.ptp(ring[:, 0]) / 2 + 0.35, np.ptp(ring[:, 1]) / 2 + 0.35
        for lift in (0.0, 1.1):
            loop = np.stack([cx + rx * np.cos(a), cy + ry * np.sin(a), np.full(40, tie + lift) + 0.8 * np.cos(a) * side], -1)
            parts.append(twisted_cord("Cord", loop, 0.55, cream))
        knot = np.array([cx - side * 0.4 * rx, cy - 0.94 * ry, tie])
        parts += tassel(knot + [0, -0.5, -0.4], 9.0, cream, navy)
        rail = [("curtain_left", -1), ("curtain_right", 1)][(side + 1) // 2][0]
        finish(rail, parts, [((70, -170, -10 + 146), (0, 0, 74), 48), ((-16, -46, 30), (0, 0, 30), 44)], lift=146.0)

    return build


def twisted_cord(name, points, radius, color):
    """A cord laid from three strands."""
    points = np.asarray(points, float)
    count = len(points) * 2
    line = sl.resample(points, count)
    _, normal, binormal = sl.frames(line)
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    strands = []
    for k in range(3):
        a = along / (radius * 3.4) * 2 * np.pi * 0.5 + k * 2.094
        strands.append(sl.tube_object(name, line + radius * 0.5 * (np.cos(a)[:, None] * normal + np.sin(a)[:, None] * binormal), radius * 0.58, 5, "Canvas", color))
    return tk.join(name, strands)


def tassel(at, length, color, band):
    """A tassel hanging from a point."""
    at = np.asarray(at, float)
    head = tk.cylinder("TasselHead", 0.85, 1.7, tuple(at - [0, 0, 1.0]), slot="Canvas", color=color, sides=16, bevel=0.35)
    ring = tk.cylinder("TasselBand", 0.92, 0.5, tuple(at - [0, 0, 1.75]), slot="Canvas", color=band, sides=16, bevel=0.1)
    tk.uv_cm(head), tk.uv_cm(ring)
    parts = [head, ring]
    rng = np.random.default_rng(3)
    for _ in range(22):
        a, r = rng.uniform(0, 2 * np.pi), 0.75 * math.sqrt(rng.random())
        way = np.array([math.cos(a), math.sin(a), 0.0])
        end = at + way * r * 1.9 - [0, 0, length * rng.uniform(0.93, 1.03)]
        line = sl.spline([at + way * r - [0, 0, 1.9], at + way * r * 1.5 - [0, 0, length * 0.5], end], 6)
        parts.append(sl.tube_object("Thread", line, 0.17, 5, "Canvas", color))
    return parts


def bed_skirt():
    sl.start()
    white, blue = "#dde5f2", "#5877ad"
    width, drop = 70.0, 23.6
    nu, nv = 211, 14
    u = np.linspace(-1, 1, nu)
    t = np.linspace(0, 1, nv)
    grid = np.empty((nv, nu, 3))
    phase = u * width / 2 * 2 * np.pi / 4.6
    for k, d in enumerate(t):
        deep = 0.25 + 1.35 * d**0.8
        wander = 0.9 * np.sin(u * 7.0 + 1.0) * d
        fold = np.sin(phase + wander)
        grid[k] = np.stack([
            u * width / 2 - 0.5 * np.sin(2 * (phase + wander)) * d,
            deep * np.sign(fold) * np.abs(fold) ** 0.8 + 0.6 * sl.vnoise(np.stack([u * 6, 0 * u + d, 0 * u], -1), 4) * d,
            np.full(nu, -d * drop) + 0.12 * np.cos(phase * 2) * (d > 0.99),
        ], -1)
    index = np.where(np.repeat(t[:-1, None], nu - 1, 1) > 0.86, 1, 0)
    gu, gv = np.meshgrid(u * width, t * drop, indexing="xy")
    body = cloth_object("Skirt", grid, 0.12, ([("BedSheet", white), ("BedSheet", blue)], index), np.stack([gu, gv], -1), up=(0, -1, 0))
    parts = [body]
    band = np.stack([np.linspace(-width / 2, width / 2, 12), np.zeros(12), np.full(12, -0.7)], -1)
    parts.append(sl.ribbon_object("Band", band, (0, 0, 1), 1.8, 0.9, "BedSheet", white))
    row = int(np.argmin(np.abs(t - 0.82)))
    n = sl.vertex_normals(grid.reshape(-1, 3), sl.grid_faces(nv, nu)).reshape(grid.shape)[row]
    n = n * np.sign(-n[:, 1].sum())
    parts.append(fw.stitch_line("Seam", grid[row] + n * 0.02, n, blue, length=0.5, gap=0.35, thick=0.09))
    finish("bed_skirt", parts, [((26, -56, 12), (0, 0, 11), 40), ((-6, -24, 5), (2, 0, 10), 50)], lift=24.0)


def lamp_shade():
    sl.start()
    trim, metal = "#8a4b2f", "Brass"
    flutes, per = 44, 6
    m = flutes * per
    a = np.arange(m) / m * 2 * np.pi
    levels = np.linspace(0, 1, 9)
    loops = []
    for t in levels:
        r = 11.55 + (7.1 - 11.55) * t ** 0.92
        deep = 0.42 * (0.55 + 0.45 * (1 - t))
        wave = np.abs(((a * flutes / (2 * np.pi)) % 1.0) * 2 - 1) ** 0.85
        loops.append(np.stack([(r + deep * (wave - 0.5)) * np.cos(a), (r + deep * (wave - 0.5)) * np.sin(a), np.full(m, 0.35 + 16.2 * t)], -1))
    outside = np.array(loops)
    inside = outside[::-1] * [0.985, 0.985, 1.0]
    verts, faces = sl.skin(np.concatenate([outside, inside]), wrap=True)
    shade = sl.recalc(sl.make_mesh("Shade", verts, faces, "LampShade"))
    tk.uv_cm(shade)
    parts = [shade]
    b = np.linspace(0, 2 * np.pi, 48, endpoint=False)
    for r, z, w in ((11.62, 0.6, 0.62), (7.15, 16.35, 0.5)):
        ring = np.stack([r * np.cos(b), r * np.sin(b), np.full(48, z)], -1)
        parts.append(sl.tube_object("Trim", ring, w * 0.62, 8, "Canvas", trim, closed=True))
        n = np.stack([np.cos(b), np.sin(b), 0 * b], -1)
        parts.append(fw.stitch_line("TrimStitch", np.vstack([ring, ring[:1]]) + np.vstack([n, n[:1]]) * w * 0.62, np.vstack([n, n[:1]]), "#e9c98f", length=0.42, gap=0.3, thick=0.1))
        parts.append(sl.tube_object("Wire", ring * [0.965, 0.965, 1.0], 0.14, 6, metal, closed=True))
    # The spider that carries the shade on the lamp.
    for k in range(3):
        q = k * 2.094 + 0.4
        way = np.array([math.cos(q), math.sin(q), 0.0])
        parts.append(sl.tube_object("Arm", sl.spline([way * 6.9 + [0, 0, 16.2], way * 4.0 + [0, 0, 14.6], way * 1.6 + [0, 0, 14.3]], 10), 0.16, 6, metal))
    ring = np.stack([1.65 * np.cos(b[::2]), 1.65 * np.sin(b[::2]), np.full(24, 14.3)], -1)
    parts.append(sl.tube_object("Collar", ring, 0.26, 8, metal, closed=True))
    c = np.linspace(0, 2 * np.pi, 20, endpoint=False)
    pts = np.vstack([np.stack([r * np.cos(c), r * np.sin(c), np.full(20, z)], -1) for r, z in ((11.9, 0.0), (11.9, 1.2), (7.5, 16.9))])
    sl.solid("Shade", pts, None, "Fabric", False, "shade")
    finish("lamp_shade", parts, [((26, -38, 14), (0, 0, 8), 34), ((14, -26, -6 + 9), (0, 0, 9), 40)])


# ---------------------------------------------------------------------------------------------


def scarf():
    sl.start()
    red, cream, dark = "#c14a38", "#efe2c6", "#6e2430"
    width, length = 16.6, 98.0
    nu, nv = 121, 34
    v = np.linspace(-0.5, 0.5, nv)
    s = np.linspace(0, 1, nu)
    y = (s - 0.5) * length
    bend = 3.4 * np.sin(s * 6.0 + 0.5) + 1.2 * np.sin(s * 13.0)
    path = np.stack([bend, y], -1)
    tangent = np.gradient(path, axis=0)
    tangent /= np.linalg.norm(tangent, axis=1, keepdims=True)
    side = np.stack([tangent[:, 1], -tangent[:, 0]], -1)
    narrow = 1 - 0.08 * np.sin(s * 17.0) ** 2
    grid = np.empty((nu, nv, 3))
    grid[..., :2] = path[:, None] + side[:, None] * (v * width)[None, :, None] * narrow[:, None, None]
    # Low folds across, like cloth that slid over the floor: bumps for a car, never a wall.
    z = 0.55 + 0.0 * grid[..., 0]
    rng = np.random.default_rng(6)
    for at in np.arange(-41.0, 42.0, 6.4) + rng.uniform(-1.6, 1.6, 13):
        slope, wide, tall = rng.uniform(-0.45, 0.45), rng.uniform(1.0, 1.7), rng.uniform(0.35, 1.05)
        d = (y[:, None] - at - slope * v[None] * width) / wide
        z += tall * np.exp(-(d**2)) * (0.45 + 0.55 * np.cos(np.pi * np.clip(v[None] - rng.uniform(-0.3, 0.3), -0.5, 0.5)))
    z += 0.16 * sl.fbm(np.stack([grid[..., 0] / 3.0, grid[..., 1] / 3.0, 0 * z], -1), 2, seed=3)
    edge = sl.smoothstep(0.5, 0.44, np.abs(v))[None] * sl.smoothstep(0.0, 0.015, np.minimum(s, 1 - s))[:, None]
    ribs = 0.16 * np.where(np.arange(nv) % 2 == 0, 1.0, -0.4)[None]
    grid[..., 2] = 0.24 + (z - 0.24) * edge + ribs * edge
    along = lengths(grid, 0)
    row = np.repeat(along[:-1, None], nv - 1, 1)
    end = np.minimum(row, along[-1] - row)
    index = np.where((end > 5.0) & (end < 9.5), 1, np.where((end > 11.0) & (end < 13.0), 1, np.where((end > 9.5) & (end < 11.0), 2, 0)))
    gu, gv = np.meshgrid(along, (v + 0.5) * width, indexing="ij")
    body = cloth_object("Scarf", grid, 0.42, ([("Knit", red), ("Knit", cream), ("Knit", dark)], index), np.stack([gv, gu], -1), up=(0, 0, 1))
    b = sl.vertices(body)
    b[:, 2] = np.maximum(b[:, 2], 0.02)
    sl.set_vertices(body, b)
    parts = [body]
    for row_, way in ((0, -1.0), (nu - 1, 1.0)):
        for k in range(1, nv - 1, 3):
            root = grid[row_, k]
            out = np.array([*(tangent[row_] * way), 0.0])
            sway = side[row_] * rng.uniform(-1.4, 1.4)
            tip = root[:2] + out[:2] * rng.uniform(5.0, 6.4) + sway
            line = sl.spline([root - out * 0.4, root + out * 0.5 + [0, 0, 0.25], [*(root[:2] + out[:2] * 2.6 + sway * 0.3), 0.32], [*tip, 0.2]], 8)
            for off in (-0.32, 0.32):
                spread = np.linspace(0.2, 1.0, 8)[:, None] * np.array([*side[row_], 0.0]) * off
                parts.append(sl.tube_object("Fringe", line + spread, 0.24, 5, "Knit", red if k % 2 else cream))
            knot = tk.box("Knot", (0.95, 0.8, 0.7), tuple(root + out * 0.3 + [0, 0, 0.12]), "Knit", red if k % 2 else cream, bevel=0.28, segments=2)
            tk.uv_cm(knot)
            parts.append(knot)
    sl.top_solid([body], "Fabric", 1.2, 2)
    finish("scarf", parts, [((30, -72, 26), (0, -14, 0), 38), ((3, -64, 5), (0, -30, 0.5), 36)])


def towel():
    sl.start()
    yellow, cream = "#e5bd60", "#f5eedd"
    width, length, step = 40.0, 76.0, 1.35
    nu, nv = int(width / step) + 1, int(length / step) + 1
    u, v = np.linspace(-width / 2, width / 2, nu), np.linspace(-length / 2, length / 2, nv)
    gu, gv = np.meshgrid(u, v, indexing="ij")
    rest = np.stack([gu, gv, 0 * gu], -1)
    # Kicked together at one end, flat at the other.
    push = np.interp(v, [-38, -22, 0, 38], [0.0, 0.5, 6.5, 14.5])
    start = rest.copy()
    start[..., 1] -= push[None]
    start[..., 0] *= 1 - 0.07 * sl.smoothstep(-10, 30, gv)
    start[..., 0] += 2.4 * sl.smoothstep(-20, 38, gv)
    start[..., 2] = 1.0 + 1.5 * sl.smoothstep(-26, 0, gv) * (1 + np.sin(gv * 0.62 + 0.10 * gu)) + 1.1 * sl.fbm(rest / 6.0, 2, seed=7) * sl.smoothstep(-30, -5, gv)
    sim = cs.ClothSim(0.02)
    sim.floor(0.0, gap=0.25, friction=25.0)
    cloth = sim.cloth("Towel", start.reshape(-1, 3), sl.grid_faces(nu, nv), rest=rest.reshape(-1, 3), thickness=0.5, self_collision=False, quality=7, mass=0.5, tension=20.0,
                      compression=18.0, shear=8.0, bending=9.0, friction=25.0, air=2.0)
    sim.run(60)
    p = sim.positions(cloth).reshape(nu, nv, 3)
    sim.close()
    fine = 2
    grid = sl.refine(p, (nu - 1) * fine + 1, (nv - 1) * fine + 1)
    grid[..., 2] = np.maximum(grid[..., 2], 0.1) + 0.55
    fu, fv = np.linspace(0, width, grid.shape[0]), np.linspace(0, length, grid.shape[1])
    end = np.minimum(fv, length - fv)
    grid[..., 2] += 0.22 * sl.smoothstep(2.6, 2.0, end)[None]
    column = np.repeat(end[None, :-1], grid.shape[0] - 1, 0)
    index = np.where(((column > 6.0) & (column < 9.0)) | ((column > 10.2) & (column < 11.4)), 1, 0)
    a, b = np.meshgrid(fu, fv, indexing="ij")
    body = cloth_object("Towel", grid, 0.6, ([("Terry", yellow), ("Terry", cream)], index), np.stack([a, b], -1), up=(0, 0, 1))
    w = sl.vertices(body)
    w[:, 2] = np.maximum(w[:, 2], 0.02)
    sl.set_vertices(body, w)
    parts = [body]
    middle = (sl.vertices(body).min(axis=0) + sl.vertices(body).max(axis=0)) / 2
    hang = grid[len(fu) // 2, 1]
    loop = sl.spline([hang + [-1.6, 0.4, 0.1], hang + [-1.5, -1.9, 0.0], hang + [0, -2.9, -0.2], hang + [1.5, -1.9, 0.0], hang + [1.6, 0.4, 0.1]], 20)
    loop[:, 2] = np.maximum(loop[:, 2], 0.12)
    parts.append(sl.ribbon_object("Loop", loop, (0, 0, 1.0), 0.3, 0.7, "Canvas", cream))
    for o in parts:
        sl.move(o, [-middle[0], -middle[1], 0.0])
    sl.top_solid([body], "Fabric", 1.4, 2, soft_edge=2.8)
    finish("towel", parts, [((40, -66, 30), (0, 0, 0), 38), ((6, -52, 6), (0, 0, 1.5), 36)])


def cap():
    sl.start()
    blue, cream, amber, inner = "#2d5b9e", "#f2ead6", "#efab2f", "#20304a"
    centre, size = np.array([0.0, -4.6, 0.0]), np.array([8.7, 9.6, 11.0])
    around, rows = 120, 22
    a = np.arange(around) / around * 2 * np.pi
    t = np.linspace(0, 1, rows)
    # The front stands up more than the back.
    front = np.clip(np.sin(a), 0, 1)
    lift = t[:, None] * np.pi / 2
    r = np.cos(lift) ** (0.80 - 0.18 * front[None])
    grid = np.stack([centre[0] + size[0] * r * np.cos(a), centre[1] + size[1] * r * np.sin(a), 0.15 + (size[2] - 0.15) * np.sin(lift) ** 0.92 * np.ones_like(a)[None]], -1)
    grid[-1] = [*centre[:2], size[2]]
    n = sl.vertex_normals(grid.reshape(-1, 3), sl.grid_faces(rows, around, wrap_v=True)).reshape(grid.shape)
    n *= np.sign((n * (grid - centre)).sum())
    n[-1] = [0, 0, 1]
    # Six panels: a sunk seam between them, the cloth in between is a little fuller. The left side is dented.
    panel = (a / (2 * np.pi) * 6 + 0.5) % 1.0
    from_seam = np.minimum(panel, 1 - panel)[None] * r * 9.6
    shape = 0.22 * np.sin(np.pi * panel)[None] - 0.16 * np.exp(-((from_seam / 0.28) ** 2))
    dent = -0.85 * np.exp(-(((a[None] - 3.5) / 0.55) ** 2) - ((t[:, None] - 0.62) / 0.24) ** 2)
    soft = 0.16 * sl.fbm(grid / 2.6, 3, seed=5)
    out = grid + n * (shape + dent + soft)[..., None]
    within = out[::-1] - n[::-1] * 0.32
    verts, faces = sl.skin(np.concatenate([out, within[1:]]), wrap=True)
    slots = np.where(np.arange(len(faces)) >= rows * around, 1, 0)
    dome = sl.recalc(sl.make_mesh("Dome", verts, faces, face_slots=([("Canvas", blue), ("Canvas", inner)], slots)))
    tk.uv_cm(dome)
    parts = [dome]
    # Seams with two rows of thread, eyelets, and the button on top.
    for k in range(6):
        angle = (k + 0.5) / 6 * 2 * np.pi
        column = int(round(angle / (2 * np.pi) * around))
        for shift in (-2, 2):
            line = out[1:rows - 2, (column + shift) % around]
            parts.append(fw.stitch_line("Seam", sl.resample(line, 40) , np.stack([np.interp(np.linspace(0, 1, 40), np.linspace(0, 1, rows - 3), n[1:rows - 2, (column + shift) % around, c]) for c in range(3)], -1), cream, length=0.4, gap=0.26, thick=0.08))
        mid = int(round((k + 1) / 6 * around)) % around
        row = int(rows * 0.66)
        parts.append(fw.eyelet("Eyelet", out[row, mid] + n[row, mid] * 0.03, n[row, mid], 0.34, 0.12, "Canvas", cream))
    button = tk.cylinder("Button", 0.95, 0.55, (centre[0], centre[1], size[2] + 0.12), slot="Canvas", color=amber, sides=24, bevel=0.22)
    tk.uv_cm(button)
    parts.append(button)
    # Emblem: a rocket trail around a planet.
    disc = sl.flat_shape("Planet", sl.disc(1.75, 26), 0.22, "Canvas", amber, edge=0.6)
    parts.append(sl.project(disc, dome, (-0.2, 4.4, 6.4), (-1, 0, 0), (0, -0.35, 1), 0.02))
    ring = np.stack([3.1 * np.cos(np.linspace(0, 2 * np.pi, 44, endpoint=False)), 0.95 * np.sin(np.linspace(0, 2 * np.pi, 44, endpoint=False))], -1)
    ring_in = ring * [0.80, 0.52]
    orbit = sl.flat_shape("Orbit", ring, 0.2, "Canvas", cream, holes=[ring_in[::-1]], edge=0.6)
    parts.append(sl.project(orbit, [dome, disc], (-0.2, 4.4, 6.4), (-1, 0, 0.32), (0, -0.35, 1), 0.02))
    # The brim: a ramp from the floor up to the front, almost flat across.
    ways, across = 26, 41
    q = np.linspace(-1, 1, across)
    s = np.linspace(0, 1, ways)
    foot = np.stack([centre[0] + size[0] * 0.985 * np.sin(q * 1.18), centre[1] + size[1] * 0.985 * np.cos(q * 1.18)], -1)
    tip = np.stack([8.3 * np.sin(q * 1.35) / math.sin(1.35), 4.6 + 9.5 * np.cos(q * 1.35)], -1)
    flat = foot[None] * (1 - s[:, None, None]) + tip[None] * s[:, None, None]
    height = (0.5 + 2.5 * np.cos(q * 1.2) ** 1.4)[None] * (1 - s[:, None]) ** 0.9 + 0.32 * (1 - 0.35 * q**2)[None] * s[:, None]
    brim = np.concatenate([flat, height[..., None]], -1)
    m = sl.vertex_normals(brim.reshape(-1, 3), sl.grid_faces(ways, across)).reshape(brim.shape)
    m *= np.sign(m[..., 2].sum())
    pad = np.full((ways, across), 0.34)
    pad[-1], pad[:, 0], pad[:, -1] = 0.12, 0.12, 0.12
    sheet_v, sheet_f, count = sl.thicken(brim.reshape(-1, 3), sl.grid_faces(ways, across) if sl.vertex_normals(brim.reshape(-1, 3), sl.grid_faces(ways, across))[:, 2].sum() > 0 else sl.grid_faces(ways, across, flip=True),
                                         pad.reshape(-1) * 0.5, pad.reshape(-1) * 0.5)
    sheet_v[:, 2] = np.maximum(sheet_v[:, 2], 0.02)
    plate = sl.make_mesh("Brim", sheet_v, sheet_f, face_slots=([("Canvas", blue), ("Canvas", amber)], np.where((sheet_f >= count).all(axis=1), 1, 0)))
    tk.uv_cm(plate)
    parts.append(plate)
    for share in (0.22, 0.36, 0.50, 0.64, 0.78, 0.90):
        k = int(round(share * (ways - 1)))
        parts.append(fw.stitch_line("BrimSeam", brim[k, 1:-1] + m[k, 1:-1] * 0.18, m[k, 1:-1], cream, length=0.42, gap=0.28, thick=0.08))
    # The strap at the back with its buckle.
    b = np.linspace(-0.5 * np.pi - 0.42, -0.5 * np.pi + 0.42, 20)
    band = np.stack([centre[0] + (size[0] + 0.3) * np.cos(b), centre[1] + (size[1] + 0.3) * np.sin(b), np.full(20, 1.25)], -1)
    parts.append(sl.ribbon_object("Strap", band, (0, 0, 1.0), 1.7, 0.22, "ColorLeather", "#7a4a2a"))
    buckle = tk.box("Buckle", (1.5, 0.3, 2.1), (0.8, centre[1] - size[1] - 0.42, 1.25), "Brass", bevel=0.1)
    tk.uv_cm(buckle)
    parts.append(buckle)
    sl.top_solid([dome, plate], "Fabric", 0.8, 1)
    finish("cap", parts, [((22, 34, 14), (0, 0, 3.5), 34), ((-30, -22, 13), (0, -2, 4), 34), ((3, 40, 5), (0, 0, 4), 28)])


ITEMS = {"curtain_left": curtain(-1), "curtain_right": curtain(1), "bed_skirt": bed_skirt, "lamp_shade": lamp_shade, "scarf": scarf, "towel": towel, "cap": cap}


def main():
    wanted = [a for a in sys.argv if a in ITEMS]
    for name in wanted or ITEMS:
        ITEMS[name]()


if __name__ == "__main__":
    main()
