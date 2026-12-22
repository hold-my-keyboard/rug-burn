# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Light things that lie about and can be pushed: dust bunnies, a ball of paper, a used tissue.

`tools/game model soft/litter --preview [-- name name]`
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bmesh  # noqa: E402
import bpy  # noqa: E402
import numpy as np  # noqa: E402
from mathutils import Vector  # noqa: E402

import softlib as sl  # noqa: E402

tk = sl.tk


def finish(name, obj, shots, angle=70):
    sl.report([obj], name)
    tk.shade(obj, angle)
    tk.export("soft/" + name)
    if tk.wants_preview():
        for k, (eye, target, fov) in enumerate(shots):
            sl.shoot(f"{name}_{k}", eye, target, fov)


# ---------------------------------------------------------------------------------------------
# Dust


def strands(name, lines, radius, slot, color=None, sides=2):
    """Many thin bent hairs, thinner towards the ends. `lines` is (count, points, 3). Two sides make a flat ribbon
    that twists along its way: enough for fluff, a third of the triangles of a real bar."""
    lines = np.asarray(lines, float)
    count, n = lines.shape[:2]
    tangent = np.gradient(lines, axis=1)
    tangent /= np.maximum(np.linalg.norm(tangent, axis=2, keepdims=True), 1e-9)
    side = np.cross(tangent, np.array([0.31, 0.52, 0.79]))
    side /= np.maximum(np.linalg.norm(side, axis=2, keepdims=True), 1e-9)
    up = np.cross(tangent, side)
    t = np.linspace(0, 1, n)
    r = np.broadcast_to(np.asarray(radius, float).reshape(-1, 1), (count, 1)) * (0.25 + 0.75 * np.sin(np.pi * np.clip(t, 0.02, 0.98)) ** 0.5)
    corners = [lines + (side * math.cos(a) + up * math.sin(a)) * r[..., None] for a in np.arange(sides) / sides * 2 * np.pi]
    verts = np.stack(corners, 2).reshape(count, -1, 3)
    around = [(0, 1)] if sides == 2 else [(k, (k + 1) % sides) for k in range(sides)]
    faces = np.array([(i * sides + j, i * sides + k, (i + 1) * sides + k, (i + 1) * sides + j) for i in range(n - 1) for j, k in around])
    every = (faces[None] + np.arange(count)[:, None, None] * (n * sides)).reshape(-1, 4)
    obj = sl.make_mesh(name, verts.reshape(-1, 3), every, slot, color)
    sl.set_uv(obj, np.stack([np.tile(np.arange(n * sides) % sides * 0.1, count), np.tile(np.repeat(np.arange(n) * 0.3, sides), count)], -1))
    return obj if sides == 2 else sl.recalc(obj)


def tangle(rng, count, half, length, points, bend, wild=0.12):
    """Hairs grown step by step like wool: each one turns around an axis that slowly changes its mind, and is pulled
    back when it leaves the ellipsoid `half`. `bend` is the typical radius of a curl, `wild` the share that sticks out."""
    out = rng.normal(size=(count, 3))
    out /= np.linalg.norm(out, axis=1, keepdims=True)
    at = out * half * rng.uniform(0.55, 1.0, (count, 1))
    way = np.cross(out, rng.normal(size=(count, 3)))
    way /= np.linalg.norm(way, axis=1, keepdims=True)
    axis = out + 0.5 * rng.normal(size=(count, 3))
    step = length * rng.uniform(0.4, 1.2, (count, 1)) / (points - 1)
    radius = bend * rng.uniform(0.35, 1.6, (count, 1)) * rng.choice([-1.0, 1.0], (count, 1))
    free = rng.random((count, 1)) < wild
    line = [at]
    for _ in range(points - 1):
        axis = axis / np.linalg.norm(axis, axis=1, keepdims=True) + 0.33 * rng.normal(size=(count, 3))
        across = np.cross(axis, way)
        way = way + across / np.maximum(np.linalg.norm(across, axis=1, keepdims=True), 1e-9) * step / radius
        depth = np.linalg.norm(at / half, axis=1, keepdims=True)
        outwards = at / half**2 / np.maximum(np.linalg.norm(at / half**2, axis=1, keepdims=True), 1e-9)
        pull = np.where(free, 0.10, 1.1) * np.clip(depth - 0.92, 0.0, 0.5) - 0.7 * np.clip(0.62 - depth, 0.0, 0.5)
        way = way - outwards * (pull + np.where(free, 0.0, 0.5 * np.maximum((way * outwards).sum(1, keepdims=True), 0.0) * (depth > 0.95)))
        way = way / np.linalg.norm(way, axis=1, keepdims=True)
        at = at + way * step
        line.append(at)
    return np.stack(line, 1)


def dust_bunny(name, size, fibres, points, lint, seed):
    def build():
        sl.start()
        rng = np.random.default_rng(seed)
        half = np.array(size) / 2
        # The heart: matted fluff, as clumps melted together.
        parts = []
        for _ in range(16):
            d = rng.normal(size=3)
            d /= np.linalg.norm(d)
            at = d * half * rng.uniform(0.25, 0.46)
            mesh = bpy.data.meshes.new("Clump")
            bm = bmesh.new()
            bmesh.ops.create_icosphere(bm, subdivisions=2, radius=1.0)
            bm.to_mesh(mesh)
            bm.free()
            clump = tk.add_object("Clump", mesh)
            sl.set_vertices(clump, sl.vertices(clump) * half * rng.uniform(0.2, 0.32) + at)
            parts.append(clump)
        heart = sl.remesh(tk.join("Heart", parts), min(size) / 15.0)
        scale = min(size)
        heart = sl.displace(heart, lambda v, n: v + n * (scale * (0.10 * sl.fbm(v / (0.17 * scale), 3, seed=seed) + 0.07 * sl.ridged(v / (0.12 * scale), 2, seed=seed + 3) - 0.03))[:, None])
        heart = tk.paint(heart, "DustFluff", "#a8a49f")
        tk.uv_cm(heart)
        # Fluff in three greys (the game multiplies them with the grey of the material), then what a dust bunny has eaten: threads of cloth, a long hair.
        thin = 0.40 + 0.075 * scale
        parts = [heart]
        for color, share, reach in ((None, 0.6, 1.0), ("#d2ccc4", 0.25, 0.98), ("#a8a49f", 0.15, 0.94)):
            count = int(fibres * share)
            hair = tangle(rng, count, half * reach, 1.5 * scale, points, 0.17 * scale)
            parts.append(strands("Fibres", hair, rng.uniform(0.012, 0.026, count) * thin, "DustFluff", color))
        for color in lint:
            few = tangle(rng, 3, half * 1.0, 2.2 * scale, 30, 0.3 * scale, 0.0)
            parts.append(strands("Lint", few, np.full(3, 0.055 * thin), "Knit", color, sides=3))
        long_ = sl.spline([(-1.05 * half[0], 0.3 * half[1], 0.1), (-0.3 * half[0], -0.9 * half[1], 0.5 * half[2]), (0.7 * half[0], -0.5 * half[1], 0.9 * half[2]),
                           (0.9 * half[0], 0.7 * half[1], 0.2 * half[2]), (0.1 * half[0], 1.1 * half[1], -0.2 * half[2]), (-0.8 * half[0], 0.9 * half[1], 0.7 * half[2])], 46)
        parts.append(strands("Hair", long_[None], np.array([0.022]), "ColorPlastic", "#3a2417", sides=3))
        obj = tk.join("Dust", parts)
        v = sl.vertices(obj)
        low = -0.86 * half[2]
        v[:, 2] = np.maximum(v[:, 2], low + 0.12 * (v[:, 2] - low)) - low
        v[:, 2] = np.maximum(v[:, 2], 0.01)
        sl.set_vertices(obj, v)
        inside = np.abs(v[:, :2] / half[:2]).max(axis=1) < 0.92
        sl.solid("Dust", v[inside & (v[:, 2] < 2.0 * half[2] * 0.93)][::7], None, "Fabric", False, "ball")
        far = 2.5 * max(size)
        finish(name, obj, [((0.6 * far, -0.7 * far, 0.32 * far), (0, 0, 0.35 * size[2]), 30)])
    return build


# ---------------------------------------------------------------------------------------------
# Paper


def crumple(width, height, radius, folds, seed, flat=(1.0, 1.0, 1.0)):
    """A sheet folded again and again along random planes until it fits into a ball. Every fold cuts the mesh
    exactly along the crease, so the facets stay flat like real paper. Returns a bmesh with its UV map."""
    rng = np.random.default_rng(seed)
    bm = bmesh.new()
    uv = bm.loops.layers.uv.new("UVMap")
    n = 6
    grid = [[bm.verts.new(((i / n - 0.5) * width, (j / n - 0.5) * height, 0.0)) for j in range(n + 1)] for i in range(n + 1)]
    for i in range(n):
        for j in range(n):
            face = bm.faces.new((grid[i][j], grid[i + 1][j], grid[i + 1][j + 1], grid[i][j + 1]))
            for loop in face.loops:
                loop[uv].uv = (loop.vert.co.x + width / 2, loop.vert.co.y + height / 2)
    # Two hands close around the sheet: it is wrapped around a ball first, corners last.
    bmesh.ops.subdivide_edges(bm, edges=bm.edges[:], cuts=2, use_grid_fill=True)
    ball = 1.32 * radius
    for v in bm.verts:
        p = np.array(v.co)
        far = math.hypot(p[0], p[1])
        angle = min(far / ball, 0.55 + 0.72 * far / ball)
        away = ball * (1.0 - 0.012 * far) + 0.5 * float(sl.vnoise(p[None] / 3.5 + 3.0, seed)[0])
        ring = away * math.sin(angle) / max(far, 1e-6)
        v.co = Vector((p[0] * ring, p[1] * ring, -away * math.cos(angle)))
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    for k in range(folds):
        t = (k + 1) / folds
        d = rng.normal(size=3)
        d /= np.linalg.norm(d)
        co = np.array([v.co for v in bm.verts])
        reach = (co @ d).max()
        aim = radius * float(np.linalg.norm(d * flat)) * rng.uniform(0.86, 1.06)
        # First big folds, then smaller ones at the final size.
        at = max(aim, reach * (0.72 + 0.2 * t) if t < 0.4 else aim)
        if reach <= at:
            continue
        plane, normal = Vector(d * at), Vector(d)
        bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=plane, plane_no=normal, dist=1e-4)
        for v in bm.verts:
            over = (v.co - plane).dot(normal)
            if over > 0:
                v.co -= normal * (over * rng.uniform(1.55, 1.7))
        if len(bm.faces) > 9000:
            break
    return bm


def creases(points, seed, count):
    """Shifts points as pressed paper does: flat fields with sharp edges between them. A sum of zigzag waves in
    random directions is straight everywhere except on its creases, and moves layers that touch by the same way."""
    rng = np.random.default_rng(seed)
    shift = np.zeros_like(points)
    for k in range(count):
        along, way = (d / np.linalg.norm(d) for d in rng.normal(size=(2, 3)))
        length = 1.2 + 3.0 * k / count
        wave = np.abs(((points @ along) / length + rng.random()) % 1.0 - 0.5) * 4.0 - 1.0
        shift += (0.066 * length * wave)[:, None] * way
    return shift


def paper_ball():
    sl.start()
    bm = crumple(18.0, 24.0, 3.0, 75, 7, (1.0, 0.97, 0.94))
    bmesh.ops.triangulate(bm, faces=bm.faces[:])
    bmesh.ops.dissolve_degenerate(bm, edges=bm.edges[:], dist=0.012)
    for _ in range(6):
        long = [e for e in bm.edges if e.calc_length() > 0.55]
        if not long:
            break
        bmesh.ops.subdivide_edges(bm, edges=long, cuts=1)
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    mesh = bpy.data.meshes.new("Paper")
    bm.to_mesh(mesh)
    bm.free()
    mesh.validate()
    obj = tk.paint(tk.add_object("Paper", mesh), "PaperSheet")
    # The hand that pressed it left creases everywhere, no field between them is larger than a finger tip.
    obj = sl.displace(obj, lambda v, n: v + creases(v, 3, 12))
    # Paper is springy: nothing lies exactly on anything else.
    obj = sl.displace(obj, lambda v, n: v + 0.07 * np.stack([sl.vnoise(v / 1.1 + k * 9.1, 5 + k) for k in range(3)], -1))
    sl.rest_on_floor(obj, down=(0, 0, -1), least_area=0.5)
    sl.centre(obj)
    sl.hull_of(obj, "Paper", "ball")
    finish("paper_ball", obj, [((8, -13, 6), (0, 0, 2.7), 32), ((-13, 8, 4), (0, 0, 2.7), 32)], 14)


def tissue():
    """A tissue pulled up in the middle and dropped: a crooked peak, and folds that run out over the floor."""
    sl.start()
    n, size, pleats = 61, 21.0, 7
    u = np.linspace(-size / 2, size / 2, n)
    gx, gy = np.meshgrid(u, u, indexing="ij")
    d, angle = np.hypot(gx, gy), np.arctan2(gy, gx)
    # The sheet follows this line from the tip down to the floor and along it; lengths along it are lengths on the sheet.
    line = sl.resample(sl.spline([(0.0, 6.2), (0.55, 5.9), (1.25, 4.4), (2.0, 2.4), (3.1, 0.9), (4.8, 0.32), (7.2, 0.12), (10.5, 0.05)], 300), 300)
    run = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    r, z = np.interp(d, run, line[:, 0]), np.interp(d, run, line[:, 1])
    way = np.gradient(line, run, axis=0)
    out_r, out_z = np.interp(d, run, -way[:, 1]), np.interp(d, run, way[:, 0])
    # Around the peak there is more cloth than room: the rest goes into pleats, twisted a little by the fingers.
    excess = np.sqrt(np.maximum((d / np.maximum(r, 0.05)) ** 2 - 1, 0.0))
    deep = np.minimum(1.35 * r * excess / pleats, 1.5 + 0.1 * d) * sl.smoothstep(0.2, 2.5, d)
    twist = angle + 0.9 * np.exp(-d / 3.0) + 0.05 * d
    uneven = pleats * twist + 0.85 * np.sin(2 * twist + 1.0) + 0.6 * np.sin(3 * twist + 2.4)
    wave = np.cos(uneven) * (0.8 + 0.3 * np.sin(twist * 2 + 0.7)) + 0.24 * np.cos(17 * twist + 0.8 * d)
    flatness = sl.smoothstep(2.0, 5.0, d)  # on the floor folds only stand up
    push = deep * (wave + flatness * 1.05)
    r = r + out_r * push * 0.8
    z = z + out_z * push * 0.62
    points = np.stack([r * np.cos(angle), r * np.sin(angle), z], -1)
    points[..., 0] += 1.1 * sl.smoothstep(1.5, 6.0, z)
    crease = 0.30 * (sl.ridged(points / 1.7, 2, seed=5) - 0.45) + 0.12 * sl.fbm(points / 0.7, 2, seed=9)
    normal = sl.vertex_normals(points.reshape(-1, 3), sl.grid_faces(n, n)).reshape(points.shape)
    points = points + normal * crease[..., None]
    points[..., 2] = np.maximum(points[..., 2], 0.04)
    both, every, _ = sl.thicken(points.reshape(-1, 3), sl.grid_faces(n, n), 0.0, 0.05)
    obj = sl.make_mesh("Tissue", both, every, "PaperSheet")
    uv = np.stack([gx, gy], -1).reshape(-1, 2) + size / 2
    sl.set_uv(obj, np.vstack([uv, uv]))
    sl.centre(obj)
    sl.hull_of(obj, "Paper", "ball")
    finish("tissue", obj, [((13, -20, 9), (0, 0, 1.6), 32), ((-20, 12, 5), (0, 0, 1.6), 32)], 60)


ITEMS = {
    "dust_bunny_s": dust_bunny("dust_bunny_s", (3.2, 3.0, 2.2), 640, 15, ["#7fa3b8"], 3),
    "dust_bunny_m": dust_bunny("dust_bunny_m", (6.5, 6.0, 4.4), 1050, 15, ["#c8433c", "#7fa3b8"], 8),
    "dust_bunny_l": dust_bunny("dust_bunny_l", (12.0, 11.0, 7.5), 1650, 16, ["#c8433c", "#e2a93b", "#3f5f97"], 15),
    "paper_ball": paper_ball,
    "tissue": tissue,
}


def main():
    wanted = [a for a in sys.argv if a in ITEMS]
    for name in wanted or ITEMS:
        ITEMS[name]()


if __name__ == "__main__":
    main()
