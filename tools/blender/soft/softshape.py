# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Shapes for the soft things: noise, meshes from arrays, skins, tubes, ribbons, and moving them about.

Geometry is built with numpy (fast, and the same numbers always give the same model), then handed to Blender for the
things Blender does well: remeshing, decimation, export, renders. Axes are Blender's: +X right, +Y forward, +Z up,
1 unit = 1 cm.
"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import toylib as tk  # noqa: E402


# ---------------------------------------------------------------------------------------------
# Numbers


def smoothstep(edge0, edge1, x):
    t = np.clip((np.asarray(x, dtype=np.float64) - edge0) / (edge1 - edge0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def lerp(a, b, t):
    return a + (b - a) * t


def _lattice(ix, iy, iz, seed):
    """A repeatable random number in [-1, 1] for every integer lattice point."""
    u32 = np.uint32
    h = (
        ix.astype(np.int64).astype(u32) * u32(73856093)
        ^ iy.astype(np.int64).astype(u32) * u32(19349663)
        ^ iz.astype(np.int64).astype(u32) * u32(83492791)
        ^ u32((seed * 2654435761 + 12345) & 0xFFFFFFFF)
    )
    h = (h ^ (h >> u32(13))) * u32(1274126177)
    h = h ^ (h >> u32(16))
    return h.astype(np.float64) / 4294967295.0 * 2.0 - 1.0


def vnoise(p, seed=0):
    """Smooth value noise at points `p` (..., 3), in [-1, 1]."""
    p = np.asarray(p, dtype=np.float64)
    base = np.floor(p)
    f = p - base
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0)
    ix, iy, iz = base[..., 0], base[..., 1], base[..., 2]
    out = 0.0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                w = (
                    (f[..., 0] if dx else 1.0 - f[..., 0])
                    * (f[..., 1] if dy else 1.0 - f[..., 1])
                    * (f[..., 2] if dz else 1.0 - f[..., 2])
                )
                out = out + w * _lattice(ix + dx, iy + dy, iz + dz, seed)
    return out


def fbm(p, octaves=4, lacunarity=2.03, gain=0.5, seed=0):
    """Fractal noise, roughly in [-1, 1]. Every octave is turned a little so the grid never shows."""
    p = np.asarray(p, dtype=np.float64)
    total, amp, norm = 0.0, 1.0, 0.0
    turn = np.array([[0.8, -0.6, 0.0], [0.6, 0.8, 0.0], [0.0, 0.0, 1.0]])
    for octave in range(octaves):
        total = total + amp * vnoise(p, seed + octave * 17)
        norm += amp
        amp *= gain
        p = (p @ turn.T) * lacunarity + 11.7
    return total / norm


def ridged(p, octaves=3, lacunarity=2.0, gain=0.5, seed=0):
    """Sharp creases: 1 on the crease lines, 0 away from them."""
    p = np.asarray(p, dtype=np.float64)
    total, amp, norm = 0.0, 1.0, 0.0
    for octave in range(octaves):
        total = total + amp * (1.0 - np.abs(vnoise(p, seed + octave * 31)))
        norm += amp
        amp *= gain
        p = p * lacunarity + 5.3
    return (total / norm) ** 2


# ---------------------------------------------------------------------------------------------
# Meshes from arrays


def grid_faces(nu, nv, wrap_v=False, flip=False):
    """Quads for an (nu, nv) grid of vertices stored row by row (index = i * nv + j)."""
    i, j = np.meshgrid(np.arange(nu - 1), np.arange(nv if wrap_v else nv - 1), indexing="ij")
    j1 = (j + 1) % nv
    a, b, c, d = i * nv + j, (i + 1) * nv + j, (i + 1) * nv + j1, i * nv + j1
    quads = np.stack([a, b, c, d], axis=-1).reshape(-1, 4)
    return quads[:, ::-1] if flip else quads


def make_mesh(name, verts, faces, slot=None, color=None, face_slots=None, smooth=True):
    """An object from numpy arrays. `faces` is (n, 3) or (n, 4); `face_slots` is a list of
    (slot, colour) pairs with an index per face in `slot_index`-style: pass (pairs, indices)."""
    verts = np.asarray(verts, dtype=np.float64).reshape(-1, 3)
    faces = faces.tolist() if isinstance(faces, np.ndarray) else [tuple(int(i) for i in f) for f in faces]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts.tolist(), [], faces)
    mesh.update()
    if smooth:
        mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), dtype=bool))
    obj = tk.add_object(name, mesh)
    if face_slots is not None:
        pairs, indices = face_slots
        for slot_name, tint in pairs:
            mesh.materials.append(tk.material(slot_name, tint))
        mesh.polygons.foreach_set("material_index", np.asarray(indices, dtype=np.int32))
    elif slot:
        tk.paint(obj, slot, color)
    return obj


def set_uv(obj, uv):
    """One UV per vertex (centimetres), copied to every corner that uses the vertex."""
    mesh = obj.data
    layer = mesh.uv_layers.active or mesh.uv_layers.new(name="UVMap")
    corner = np.empty(len(mesh.loops), dtype=np.int32)
    mesh.loops.foreach_get("vertex_index", corner)
    uv = np.asarray(uv, dtype=np.float32).reshape(-1, 2)
    layer.data.foreach_set("uv", uv[corner].ravel())
    return obj


def vertices(obj):
    mesh = obj.data
    out = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
    mesh.vertices.foreach_get("co", out)
    return out.reshape(-1, 3).astype(np.float64)


def set_vertices(obj, verts):
    mesh = obj.data
    mesh.vertices.foreach_set("co", np.asarray(verts, dtype=np.float32).ravel())
    mesh.update()
    return obj


def face_indices(obj):
    """Triangles and quads as a list of tuples of vertex indices."""
    return [tuple(p.vertices) for p in obj.data.polygons]


def vertex_normals(verts, faces):
    """Area weighted vertex normals for triangles or quads."""
    faces = np.asarray(faces)
    normals = np.zeros_like(verts)
    for tri in ([faces[:, [0, 1, 2]], faces[:, [0, 2, 3]]] if faces.shape[1] == 4 else [faces]):
        a, b, c = verts[tri[:, 0]], verts[tri[:, 1]], verts[tri[:, 2]]
        n = np.cross(b - a, c - a)
        for k in range(3):
            np.add.at(normals, tri[:, k], n)
    length = np.linalg.norm(normals, axis=1, keepdims=True)
    return normals / np.maximum(length, 1e-12)


def shell(obj, thickness, offset=-1.0, rim=True):
    """Gives a one-sided surface a body: copies it `thickness` along the normals (offset -1 = inwards)
    and closes the rim. Returns the new object."""
    mod = obj.modifiers.new("Shell", "SOLIDIFY")
    mod.thickness = thickness
    mod.offset = offset
    mod.use_even_offset = True
    mod.use_rim = rim
    mod.use_quality_normals = True
    return tk.to_mesh(obj)


def thicken(verts, faces, up, down, normals=None):
    """Closed body from a one-sided surface: the front moved `up` and the back moved `down` along the vertex
    normals (numbers or one per vertex), joined around every open edge. Returns (verts, faces, count of
    front vertices). Unlike Blender's solidify it never makes spikes at sharp folds."""
    verts, faces = np.asarray(verts, float), np.asarray(faces, dtype=np.int64)
    if normals is None:
        normals = vertex_normals(verts, faces)
    count = len(verts)
    up, down = np.broadcast_to(up, count)[:, None], np.broadcast_to(down, count)[:, None]
    both = np.vstack([verts + normals * up, verts - normals * down])
    k = faces.shape[1]
    edges = np.stack([faces, np.roll(faces, -1, axis=1)], -1).reshape(-1, 2)
    key = np.sort(edges, axis=1)
    _, first, uses = np.unique(key[:, 0] * count + key[:, 1], return_index=True, return_counts=True)
    rim = edges[first[uses == 1]]
    wall = np.stack([rim[:, 1], rim[:, 0], rim[:, 0] + count, rim[:, 1] + count], -1)
    back = faces[:, ::-1] + count
    if k == 3:
        wall = np.vstack([wall[:, [0, 1, 2]], wall[:, [0, 2, 3]]])
    return both, np.vstack([faces, back, wall]), count


def recalc(obj):
    """Normals that point out of closed surfaces. Blender guesses the outside from the farthest face, which fails on
    bent slabs, so every closed part is checked again: its volume has to be positive."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    seen = set()
    for start in bm.faces:
        if start in seen:
            continue
        part, queue, closed = [], [start], True
        seen.add(start)
        while queue:
            face = queue.pop()
            part.append(face)
            for edge in face.edges:
                closed = closed and len(edge.link_faces) == 2
                for other in edge.link_faces:
                    if other not in seen:
                        seen.add(other)
                        queue.append(other)
        if closed:
            middle = part[0].calc_center_median()
            volume = sum((f.calc_center_median() - middle).dot(f.normal) * f.calc_area() for f in part)
            if volume < 0:
                bmesh.ops.reverse_faces(bm, faces=part)
    bm.to_mesh(obj.data)
    bm.free()
    return obj


def weld(obj, distance=1e-4):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=distance)
    bm.to_mesh(obj.data)
    bm.free()
    return obj


def triangulate(obj):
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(obj.data)
    bm.free()
    return obj


def smooth_shape(obj, factor=0.5, iterations=10):
    """Laplacian smoothing of the shape (not the shading)."""
    mod = obj.modifiers.new("Smooth", "SMOOTH")
    mod.factor = factor
    mod.iterations = iterations
    return tk.to_mesh(obj)


def subdivide(obj, levels=1, simple=False):
    mod = obj.modifiers.new("Subsurf", "SUBSURF")
    mod.levels = levels
    mod.render_levels = levels
    mod.subdivision_type = "SIMPLE" if simple else "CATMULL_CLARK"
    return tk.to_mesh(obj)


def displace(obj, func):
    """Moves every vertex by `func(positions, normals) -> new positions` (numpy arrays)."""
    verts = vertices(obj)
    mesh = obj.data
    normals = np.empty(len(mesh.vertices) * 3, dtype=np.float32)
    mesh.vertices.foreach_get("normal", normals)
    return set_vertices(obj, func(verts, normals.reshape(-1, 3).astype(np.float64)))


def remesh(obj, voxel):
    """Voxel remesh: merges overlapping closed parts into one smooth skin."""
    mod = obj.modifiers.new("Remesh", "REMESH")
    mod.mode = "VOXEL"
    mod.voxel_size = voxel
    mod.use_smooth_shade = True
    return tk.to_mesh(obj)


# ---------------------------------------------------------------------------------------------
# Swept shapes


def frames(points):
    """Tangent, normal, binormal along a polyline, turning as little as possible (parallel transport)."""
    points = np.asarray(points, dtype=np.float64)
    tangent = np.gradient(points, axis=0)
    tangent /= np.maximum(np.linalg.norm(tangent, axis=1, keepdims=True), 1e-12)
    up = np.array([0.0, 0.0, 1.0])
    if abs(tangent[0] @ up) > 0.95:
        up = np.array([0.0, 1.0, 0.0])
    normal = np.cross(up, tangent[0])
    normal /= np.linalg.norm(normal)
    normals, binormals = [], []
    for t in tangent:
        normal = normal - t * (normal @ t)
        normal /= max(np.linalg.norm(normal), 1e-12)
        normals.append(normal.copy())
        binormals.append(np.cross(t, normal))
    return tangent, np.array(normals), np.array(binormals)


def sweep(points, section, caps=True):
    """Skins a closed cross-section along a path. `section(k, count)` returns an (m, 2) array of
    (right, up) offsets for ring k of `count`; every ring needs the same number of points.
    Returns (verts, quads, ring_count, ring_size)."""
    points = np.asarray(points, dtype=np.float64)
    _, normal, binormal = frames(points)
    rings = []
    for k, p in enumerate(points):
        s = np.asarray(section(k, len(points)), dtype=np.float64)
        rings.append(p + s[:, :1] * normal[k] + s[:, 1:2] * binormal[k])
    rings = np.array(rings)
    n, m = rings.shape[:2]
    verts = rings.reshape(-1, 3)
    faces = grid_faces(n, m, wrap_v=True)
    if caps:
        first, last = verts.shape[0], verts.shape[0] + 1
        verts = np.vstack([verts, rings[0].mean(axis=0), rings[-1].mean(axis=0)])
        fan0 = np.array([[first, (j + 1) % m, j] for j in range(m)])
        fan1 = np.array([[last, (n - 1) * m + j, (n - 1) * m + (j + 1) % m] for j in range(m)])
        quads = faces
        tris = np.vstack([fan0, fan1])
        return verts, quads, tris, n, m
    return verts, faces, np.zeros((0, 3), dtype=np.int64), n, m


def ellipse(a, b, count=16, power=2.0):
    """A (super)ellipse section, counter clockwise, as (right, up) offsets."""
    t = np.linspace(0.0, 2 * np.pi, count, endpoint=False)
    c, s = np.cos(t), np.sin(t)
    return np.stack([a * np.sign(c) * np.abs(c) ** (2 / power), b * np.sign(s) * np.abs(s) ** (2 / power)], axis=1)


def rounded_rect(hx, hy, r, z=0.0, count=160):
    """`count` points around a rectangle with round corners, counter-clockwise, evenly spaced."""
    r = min(r, hx * 0.999, hy * 0.999)
    pts = []
    for cx, cy, a0 in ((hx - r, hy - r, 0.0), (-hx + r, hy - r, 0.5), (-hx + r, -hy + r, 1.0), (hx - r, -hy + r, 1.5)):
        a = (a0 + 0.5 * np.linspace(0, 1, 9)) * np.pi
        pts.append(np.stack([cx + r * np.cos(a), cy + r * np.sin(a)], -1))
    return resample(np.vstack(pts), count, closed=True, z=z)


def spline(points, count):
    """A smooth line through points (centripetal Catmull-Rom), evenly spaced."""
    p = np.asarray(points, float)
    p = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    fine = []
    for k in range(1, len(p) - 2):
        p0, p1, p2, p3 = p[k - 1:k + 3]
        t0 = 0.0
        t1 = t0 + max(np.linalg.norm(p1 - p0), 1e-6) ** 0.5
        t2 = t1 + max(np.linalg.norm(p2 - p1), 1e-6) ** 0.5
        t3 = t2 + max(np.linalg.norm(p3 - p2), 1e-6) ** 0.5
        t = np.linspace(t1, t2, 24, endpoint=k == len(p) - 3)[:, None]
        a1 = (t1 - t) / (t1 - t0) * p0 + (t - t0) / (t1 - t0) * p1
        a2 = (t2 - t) / (t2 - t1) * p1 + (t - t1) / (t2 - t1) * p2
        a3 = (t3 - t) / (t3 - t2) * p2 + (t - t2) / (t3 - t2) * p3
        b1 = (t2 - t) / (t2 - t0) * a1 + (t - t0) / (t2 - t0) * a2
        b2 = (t3 - t) / (t3 - t1) * a2 + (t - t1) / (t3 - t1) * a3
        fine.append((t2 - t) / (t2 - t1) * b1 + (t - t1) / (t2 - t1) * b2)
    return resample(np.vstack(fine), count)


def resample(points, count, closed=False, z=None):
    """Evenly spaced points along a polyline."""
    points = np.asarray(points, float)
    line = np.vstack([points, points[:1]]) if closed else points
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    t = np.linspace(0.0, along[-1], count, endpoint=not closed)
    out = np.stack([np.interp(t, along, line[:, k]) for k in range(line.shape[1])], -1)
    if z is not None:
        out = np.hstack([out, np.full((count, 1), float(z))])
    return out


def skin(loops, first_cap=False, last_cap=False, wrap=False):
    """Joins closed loops of equal size, listed so that the outside is on the right going from loop to loop
    (counter-clockwise loops from bottom to top face outwards). `wrap` also joins the last loop to the first
    one. Returns (verts, faces as tuples)."""
    loops = np.asarray(loops, float)
    n, m = loops.shape[:2]
    faces = [tuple(f) for f in grid_faces(n, m, wrap_v=True)[:, ::-1]]
    if wrap:
        k = (n - 1) * m
        faces += [(k + j, k + (j + 1) % m, (j + 1) % m, j) for j in range(m)]
    if first_cap:
        faces.append(tuple(range(m - 1, -1, -1)))
    if last_cap:
        faces.append(tuple(range((n - 1) * m, n * m)))
    return loops.reshape(-1, 3), faces


def refine(grid, count_u, count_v):
    """Cubic (Catmull-Rom) interpolation of a grid of points to `count_u` x `count_v` points."""
    def along(a, count):
        n = a.shape[0]
        t = np.linspace(0, n - 1, count)
        i = np.minimum(t.astype(int), n - 2)
        widen = (...,) + (None,) * (a.ndim - 1)
        f = (t - i)[widen]
        p1, p2 = a[i], a[i + 1]
        p0 = np.where((i > 0)[widen], a[np.maximum(i - 1, 0)], 2 * p1 - p2)
        p3 = np.where((i < n - 2)[widen], a[np.minimum(i + 2, n - 1)], 2 * p2 - p1)
        return 0.5 * (
            2 * p1 + (p2 - p0) * f + (2 * p0 - 5 * p1 + 4 * p2 - p3) * f**2 + (3 * p1 - p0 - 3 * p2 + p3) * f**3
        )
    return np.swapaxes(along(np.swapaxes(along(np.asarray(grid, float), count_u), 0, 1), count_v), 0, 1)


def relax(grid, amount=0.5, rounds=1):
    """Smooths a grid of points a little, keeping its border."""
    grid = np.array(grid, float)
    for _ in range(rounds):
        mean = 0.25 * (grid[:-2, 1:-1] + grid[2:, 1:-1] + grid[1:-1, :-2] + grid[1:-1, 2:])
        grid[1:-1, 1:-1] += amount * (mean - grid[1:-1, 1:-1])
    return grid


def ribbon_object(name, points, side, width, thick, slot=None, color=None):
    """A flat band through points: straps, laces, webbing. `side` is the direction of its width (one vector,
    or one per point)."""
    points = np.asarray(points, float)
    tangent = np.gradient(points, axis=0)
    tangent /= np.maximum(np.linalg.norm(tangent, axis=1, keepdims=True), 1e-12)
    side = np.broadcast_to(np.asarray(side, float), points.shape)
    side = side - tangent * (side * tangent).sum(1, keepdims=True)
    side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-12)
    up = np.cross(tangent, side)
    ring = np.array([(1, 0), (0.88, 1), (-0.88, 1), (-1, 0), (-0.88, -1), (0.88, -1)]) * [width / 2, thick / 2]
    loops = points[:, None] + side[:, None] * ring[None, :, :1] + up[:, None] * ring[None, :, 1:2]
    verts, faces = skin(loops, True, True)
    obj = recalc(make_mesh(name, verts, faces, slot, color))
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
    around = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(ring, axis=0), axis=1))])
    return set_uv(obj, np.stack([np.tile(around, len(points)), np.repeat(along, len(ring))], -1))


def tube_object(name, points, radius, sides=8, slot=None, color=None, flat=0.0, caps=True, closed=False):
    """A round (or flattened) bar through points. `radius` is a number or a function of 0..1."""
    if closed:
        points = np.asarray(points, float)
        points = np.vstack([points, points[:2]])
        caps = False
    fn = radius if callable(radius) else (lambda t: radius)

    def section(k, n):
        r = fn(k / max(n - 1, 1))
        return ellipse(r, r * (1.0 - flat), sides)

    verts, quads, tris, rings, size = sweep(points, section, caps)
    if closed:
        # The last ring lies on the second one: join it to the first instead.
        verts, quads = verts[: (rings - 2) * size], quads[quads.max(axis=1) < (rings - 1) * size]
        quads = quads % len(verts)
    faces = np.vstack([quads[:, :3], quads[:, [0, 2, 3]], tris]) if len(tris) else quads
    obj = recalc(make_mesh(name, verts, faces, slot, color))
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(np.asarray(points, float), axis=0), axis=1))])
    r = fn(0.5)
    uv = np.stack([np.tile(np.arange(size) / size * 2 * np.pi * r, rings), np.repeat(along, size)], -1)
    uv = np.vstack([uv, uv[:1], uv[-1:]])[: len(verts)]
    return set_uv(obj, uv)


# ---------------------------------------------------------------------------------------------
# Turning and resting


def flip(obj):
    """Turns the surface inside out."""
    obj.data.flip_normals()
    return obj


def _mean_normal(obj, reference):
    mesh = obj.data
    normals, areas, centres = (np.empty(len(mesh.polygons) * k, np.float32) for k in (3, 1, 3))
    mesh.polygons.foreach_get("normal", normals)
    mesh.polygons.foreach_get("area", areas)
    mesh.polygons.foreach_get("center", centres)
    normals, centres = normals.reshape(-1, 3), centres.reshape(-1, 3)
    towards = reference(centres)
    return float((normals * towards * areas[:, None]).sum())


def recalc_up(obj):
    """An open surface that should be seen from above."""
    return flip(obj) if _mean_normal(obj, lambda c: np.array([0.0, 0.0, 1.0])) < 0 else obj


def recalc_open_down(obj):
    """Open surfaces that should be seen from below."""
    return flip(obj) if _mean_normal(obj, lambda c: np.array([0.0, 0.0, -1.0])) < 0 else obj


def face_away(obj, point):
    """An open surface that should face away from a point behind it."""
    point = np.asarray(point, float).reshape(3)
    return flip(obj) if _mean_normal(obj, lambda c: c - point) < 0 else obj


def move(obj, by):
    return set_vertices(obj, vertices(obj) + np.asarray(by, float))


def mirror_all():
    """Turns everything built so far, collision shapes included, into its mirror image: right shoe, left shoe."""
    for obj in [o for o in bpy.context.scene.objects if o.type == "MESH"]:
        flip(set_vertices(obj, vertices(obj) * [-1.0, 1.0, 1.0]))


def turn(obj, axis, degrees, about=(0.0, 0.0, 0.0)):
    m = np.array(Matrix.Rotation(math.radians(degrees), 3, axis))
    return set_vertices(obj, (vertices(obj) - about) @ m.T + about)


def listed(objects):
    return list(objects) if isinstance(objects, (list, tuple)) else [objects]


def reach(objects):
    every = np.vstack([vertices(o) for o in listed(objects)])
    return every.min(axis=0), every.max(axis=0)


def centre(objects):
    """Puts the middle of the bounding box over the origin; the height stays. Returns the shift."""
    lo, hi = reach(objects)
    shift = np.array([-(lo[0] + hi[0]) / 2, -(lo[1] + hi[1]) / 2, 0.0])
    for obj in listed(objects):
        move(obj, shift)
    return shift


def rest_on_floor(objects, down=(0.0, 0.0, -1.0), least_area=2.0):
    """Tips things over so that they lie on the side that points along `down` now, like a real thing would: on
    a face of their convex hull. Returns (rotation matrix, shift) to do the same to other points."""
    objects = listed(objects)
    bm = bmesh.new()
    for obj in objects:
        for v in vertices(obj):
            bm.verts.new(Vector(v))
    bmesh.ops.convex_hull(bm, input=bm.verts)
    bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(2.0), verts=bm.verts, edges=bm.edges)
    bm.normal_update()
    down = Vector(down).normalized()
    best = max(bm.faces, key=lambda f: f.normal.dot(down) - (0.35 if f.calc_area() < least_area else 0.0))
    turn_ = np.array(best.normal.rotation_difference(Vector((0.0, 0.0, -1.0))).to_matrix())
    bm.free()
    for obj in objects:
        set_vertices(obj, vertices(obj) @ turn_.T)
    shift = np.array([0.0, 0.0, -reach(objects)[0][2]])
    for obj in objects:
        move(obj, shift)
    return turn_, shift
