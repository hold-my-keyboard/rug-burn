# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Sculpting with distance fields: smooth, seamless solids that boolean modifiers cannot give.

A shape is a function `f(x, y, z)` on numpy arrays that is negative inside, positive outside and roughly the
distance to the surface. Shapes are combined with the functions below; every join and every cut gets
a real fillet, the way die-cast metal and moulded plastic look. `carve` turns a field into
triangles: a fine net first, then a simplification for every level of detail, with normals taken from
the field itself, so that reflections on big panels stay clean however few triangles are left.

Blender axes: +X right, +Y forward, +Z up, in centimetres.
"""

import hashlib
import os
import sys
import time

import bpy
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
# Finished pieces are kept here (ignored by git), so that a rebuild only carves what has changed.
CACHE = os.path.join(HERE, "..", "..", "..", "cache", "carve")

# Share of the triangles that the seldom seen side of a panel may keep (see `carve`, `hidden`).
HIDDEN_SHARE = 0.18

# How steep a field may be compared with a true distance before `carve` could miss surface.
STEEPNESS = 1.6

CORNERS = np.array([(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)], dtype=np.int64)
EDGES = [(0, 4), (1, 5), (2, 6), (3, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 1), (2, 3), (4, 5), (6, 7)]


# ---------------------------------------------------------------------------------------------
# Numbers


def ramp(a, b, t):
    """Smooth step from 0 at `a` to 1 at `b`."""
    u = np.clip((t - a) / (b - a), 0.0, 1.0)
    return u * u * (3 - 2 * u)


def curve(points):
    """A smooth function through (t, value) points without overshoot (monotone cubic)."""
    t = np.array([p[0] for p in points], dtype=float)
    v = np.array([p[1] for p in points], dtype=float)
    h = np.diff(t)
    d = np.diff(v) / h
    m = np.zeros_like(v)
    m[0], m[-1] = d[0], d[-1]
    for i in range(1, len(v) - 1):
        if d[i - 1] * d[i] > 0:
            w1, w2 = 2 * h[i] + h[i - 1], h[i] + 2 * h[i - 1]
            m[i] = (w1 + w2) / (w1 / d[i - 1] + w2 / d[i])

    def value(q):
        q = np.clip(np.asarray(q, dtype=float), t[0], t[-1])
        i = np.clip(np.searchsorted(t, q, side="right") - 1, 0, len(h) - 1)
        u = (q - t[i]) / h[i]
        return (
            v[i] * (1 + 2 * u) * (1 - u) ** 2 + m[i] * h[i] * u * (1 - u) ** 2
            + v[i + 1] * u * u * (3 - 2 * u) + m[i + 1] * h[i] * u * u * (u - 1)
        )

    return value


# ---------------------------------------------------------------------------------------------
# Combining. `r` is the radius of the fillet along the seam.


def join(a, b, r=0.0):
    if r <= 0:
        return np.minimum(a, b)
    u, v = np.maximum(r - a, 0), np.maximum(r - b, 0)
    return np.maximum(r, np.minimum(a, b)) - np.sqrt(u * u + v * v)


def both(a, b, r=0.0):
    if r <= 0:
        return np.maximum(a, b)
    u, v = np.maximum(r + a, 0), np.maximum(r + b, 0)
    return np.minimum(-r, np.maximum(a, b)) + np.sqrt(u * u + v * v)


def cut(a, b, r=0.0):
    return both(a, -b, r)


def blend(a, b, k):
    """Union with a soft, clay-like transition of size `k`."""
    h = np.maximum(k - np.abs(a - b), 0) / k
    return np.minimum(a, b) - h * h * k * 0.25


def shell(f, wall):
    """Keeps a skin of thickness `wall` inside the surface of a solid."""
    return np.abs(f + wall / 2) - wall / 2


# ---------------------------------------------------------------------------------------------
# Solids


def box(x, y, z, at, size, r=0.0):
    """Rounded box centred on `at`; `size` is the full size."""
    qx = np.abs(x - at[0]) - size[0] / 2 + r
    qy = np.abs(y - at[1]) - size[1] / 2 + r
    qz = np.abs(z - at[2]) - size[2] / 2 + r
    outside = np.sqrt(np.maximum(qx, 0) ** 2 + np.maximum(qy, 0) ** 2 + np.maximum(qz, 0) ** 2)
    return outside + np.minimum(np.maximum(np.maximum(qx, qy), qz), 0) - r


def rect(u, v, at, size, r=0.0):
    """2D rounded rectangle."""
    qu = np.abs(u - at[0]) - size[0] / 2 + r
    qv = np.abs(v - at[1]) - size[1] / 2 + r
    return np.sqrt(np.maximum(qu, 0) ** 2 + np.maximum(qv, 0) ** 2) + np.minimum(np.maximum(qu, qv), 0) - r


def disc(u, v, at, r):
    return np.sqrt((u - at[0]) ** 2 + (v - at[1]) ** 2) - r


def ball(x, y, z, at, r):
    return np.sqrt((x - at[0]) ** 2 + (y - at[1]) ** 2 + (z - at[2]) ** 2) - r


def rod(x, y, z, a, b, r, r2=None):
    """Capsule from `a` to `b`; with `r2` it tapers."""
    ax, ay, az = b[0] - a[0], b[1] - a[1], b[2] - a[2]
    t = ((x - a[0]) * ax + (y - a[1]) * ay + (z - a[2]) * az) / (ax * ax + ay * ay + az * az)
    t = np.clip(t, 0, 1)
    d = np.sqrt((x - a[0] - ax * t) ** 2 + (y - a[1] - ay * t) ** 2 + (z - a[2] - az * t) ** 2)
    return d - (r if r2 is None else r + (r2 - r) * t)


def drum(x, y, z, a, b, r, edge=0.0):
    """Flat-ended cylinder from `a` to `b` with rounded rims."""
    ax, ay, az = b[0] - a[0], b[1] - a[1], b[2] - a[2]
    length = (ax * ax + ay * ay + az * az) ** 0.5
    ax, ay, az = ax / length, ay / length, az / length
    h = (x - a[0]) * ax + (y - a[1]) * ay + (z - a[2]) * az
    d = np.sqrt((x - a[0] - ax * h) ** 2 + (y - a[1] - ay * h) ** 2 + (z - a[2] - az * h) ** 2)
    return both(d - r, np.abs(h - length / 2) - length / 2, edge)


def poly(u, v, points, r=0.0):
    """2D polygon (any winding) with corners rounded by `r`: the outline is shrunk, then grown."""
    pts = [(float(a), float(b)) for a, b in points]
    if r > 0:
        pts = inset(pts, r)
    dist = None
    inside = None
    n = len(pts)
    for i in range(n):
        (au, av), (bu, bv) = pts[i - 1], pts[i]
        eu, ev = bu - au, bv - av
        wu, wv = u - au, v - av
        t = np.clip((wu * eu + wv * ev) / (eu * eu + ev * ev), 0, 1)
        d = (wu - eu * t) ** 2 + (wv - ev * t) ** 2
        dist = d if dist is None else np.minimum(dist, d)
        crosses = ((av > v) != (bv > v)) & (u < eu * (v - av) / (ev if ev else 1e-12) + au)
        inside = crosses if inside is None else inside ^ crosses
    d = np.sqrt(dist)
    return np.where(inside, -d, d) - r


def inset(points, by):
    """Moves every edge of a simple polygon inwards."""
    area = sum(points[i - 1][0] * p[1] - p[0] * points[i - 1][1] for i, p in enumerate(points))
    side = 1.0 if area > 0 else -1.0
    out = []
    n = len(points)
    for i in range(n):
        a, b, c = points[i - 1], points[i], points[(i + 1) % n]
        n1, n2 = _normal(a, b, side), _normal(b, c, side)
        k = 1 + n1[0] * n2[0] + n1[1] * n2[1]
        out.append((b[0] + (n1[0] + n2[0]) * by / k, b[1] + (n1[1] + n2[1]) * by / k))
    return out


def _normal(a, b, side):
    du, dv = b[0] - a[0], b[1] - a[1]
    length = (du * du + dv * dv) ** 0.5
    return (-dv / length * side, du / length * side)


def path2(u, v, points):
    """Distance to an open 2D polyline."""
    best = None
    for (au, av), (bu, bv) in zip(points, points[1:]):
        eu, ev = bu - au, bv - av
        t = np.clip(((u - au) * eu + (v - av) * ev) / max(eu * eu + ev * ev, 1e-12), 0, 1)
        d = (u - au - eu * t) ** 2 + (v - av - ev * t) ** 2
        best = d if best is None else np.minimum(best, d)
    return np.sqrt(best)


# ---------------------------------------------------------------------------------------------
# From field to triangles


def _call(f, p):
    return np.asarray(f(p[:, 0], p[:, 1], p[:, 2]))


def gradient(f, p, step):
    out = np.zeros_like(p)
    for k in ((1, -1, -1), (-1, -1, 1), (-1, 1, -1), (1, 1, 1)):
        k = np.array(k, dtype=p.dtype)
        out += k * _call(f, p + k * step)[:, None]
    return out / (4 * step)


def _unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=1, keepdims=True), 1e-12)


def _net(f, lo, hi, h, sym):
    """Surface net of the field: vertices and quads. With `sym` only the half x >= 0."""
    lo, hi = np.array(lo, dtype=float), np.array(hi, dtype=float)
    if sym:
        lo[0] = -h / 2  # the middle plane runs through the first layer of cells
    count = np.ceil((hi - lo) / h).astype(np.int64)
    depth = 5
    while depth > 0 and (count.max() >> depth) < 4:
        depth -= 1
    coarse = (count >> depth) + 1
    cells = np.stack(np.meshgrid(*[np.arange(c) for c in coarse], indexing="ij"), axis=-1).reshape(-1, 3)
    for level in range(depth, -1, -1):
        size = h * 2**level
        p = (lo + (cells + 0.5) * size).astype(np.float32)
        near = np.abs(_call(f, p)) <= size * 0.867 * STEEPNESS
        cells = cells[near]
        if level:
            cells = (cells[:, None, :] * 2 + CORNERS[None]).reshape(-1, 3)
    if not len(cells):
        raise ValueError("carve: the field has no surface in the given bounds")

    span = cells.max(axis=0) + 3
    weight = np.array([span[1] * span[2], span[2], 1], dtype=np.int64)
    keys = ((cells[:, None, :] + CORNERS[None]).reshape(-1, 3) * weight).sum(axis=1)
    unique, back = np.unique(keys, return_inverse=True)
    grid = np.stack([unique // weight[0], (unique // weight[1]) % span[1], unique % span[2]], axis=1)
    values = _call(f, (lo + grid * h).astype(np.float32))[back].reshape(-1, 8)
    inside = values < 0
    mixed = inside.any(axis=1) & ~inside.all(axis=1)
    cells, values, inside = cells[mixed], values[mixed], inside[mixed]

    total = np.zeros((len(cells), 3))
    hits = np.zeros((len(cells), 1))
    for a, b in EDGES:
        crossing = inside[:, a] != inside[:, b]
        va, vb = values[crossing, a], values[crossing, b]
        t = (va / (va - vb))[:, None]
        total[crossing] += CORNERS[a] + t * (CORNERS[b] - CORNERS[a])
        hits[crossing] += 1
    verts = lo + (cells + total / hits) * h
    middle = cells[:, 0] == 0 if sym else np.zeros(len(cells), dtype=bool)

    own = (cells * weight).sum(axis=1)
    order = np.argsort(own)
    own_sorted = own[order]

    def find(c):
        k = (c * weight).sum(axis=1)
        at = np.clip(np.searchsorted(own_sorted, k), 0, len(own_sorted) - 1)
        ok = (own_sorted[at] == k) & (c >= 0).all(axis=1)
        return np.where(ok, order[at], -1)

    quads = []
    for axis, far in ((0, 4), (1, 2), (2, 1)):
        u, v = (axis + 1) % 3, (axis + 2) % 3
        crossing = inside[:, 0] != inside[:, far]
        c = cells[crossing]
        du, dv = np.zeros(3, dtype=np.int64), np.zeros(3, dtype=np.int64)
        du[u], dv[v] = 1, 1
        quad = np.stack([find(c - du - dv), find(c - dv), np.nonzero(crossing)[0], find(c - du)], axis=1)
        inward = ~inside[crossing, 0]
        quad[inward] = quad[inward][:, ::-1]
        quads.append(quad[(quad >= 0).all(axis=1)])
    return verts, np.concatenate(quads), middle


def _settle(f, p, h, middle, rounds=3):
    """Pulls the net exactly onto the surface."""
    for _ in range(rounds):
        value = _call(f, p)[:, None]
        slope = gradient(f, p, h * 0.2)
        step = value * slope / np.maximum((slope * slope).sum(axis=1, keepdims=True), 0.05)
        length = np.linalg.norm(step, axis=1, keepdims=True)
        p = p - step * np.minimum(1.0, 0.5 * h / np.maximum(length, 1e-12))
        p[middle, 0] = 0.0
    return p


def simplify(verts, faces, target, only=None):
    """Blender's edge collapse down to about `target` triangles, if wanted `only` between the marked vertices.
    Returns verts, triangles."""
    mesh = bpy.data.meshes.new("carve")
    mesh.from_pydata(verts, [], faces)
    obj = bpy.data.objects.new("carve", mesh)
    bpy.context.scene.collection.objects.link(obj)
    now = sum(len(f) - 2 for f in faces) if isinstance(faces, list) else len(faces) * (faces.shape[1] - 2)
    if now > target:
        mod = obj.modifiers.new("Decimate", "DECIMATE")
        mod.ratio = max(target / now, 1e-4)
        mod.use_collapse_triangulate = True
        if only is not None:
            # Edges with an end of weight 0 are never collapsed.
            obj.vertex_groups.new(name="only").add(np.nonzero(only)[0].tolist(), 1.0, "REPLACE")
            mod.vertex_group = "only"
            mod.vertex_group_factor = 1.0
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    done = obj.evaluated_get(graph).to_mesh()
    done.calc_loop_triangles()
    v = np.empty(len(done.vertices) * 3, dtype=np.float32)
    done.vertices.foreach_get("co", v)
    t = np.empty(len(done.loop_triangles) * 3, dtype=np.int32)
    done.loop_triangles.foreach_get("vertices", t)
    obj.evaluated_get(graph).to_mesh_clear()
    bpy.data.objects.remove(obj)
    bpy.data.meshes.remove(mesh)
    return v.reshape(-1, 3).astype(float), t.reshape(-1, 3).astype(np.int64)


def _corner_normals(f, verts, tris, h):
    """Normals from the field. On a fillet a big flat triangle takes the normal just inside itself,
    otherwise the roundness of the edge would smear across the whole panel."""
    at_vertex = _unit(gradient(f, verts, h * 0.35))
    a, b, c = verts[tris[:, 0]], verts[tris[:, 1]], verts[tris[:, 2]]
    cross = np.cross(b - a, c - a)
    face = _unit(cross)
    large = np.linalg.norm(cross, axis=1) > 10 * h * h
    center = (a + b + c) / 3
    normals = at_vertex[tris]
    for corner in range(3):
        n = normals[:, corner]
        off = large & ((n * face).sum(axis=1) < 0.985)
        if not off.any():
            continue
        v = verts[tris[off, corner]]
        to = center[off] - v
        length = np.linalg.norm(to, axis=1, keepdims=True)
        p = v + to * np.minimum(0.6, 2.2 * h / np.maximum(length, 1e-9))
        inner = _unit(gradient(f, p, h * 0.35))
        better = (inner * face[off]).sum(axis=1) > (n[off] * face[off]).sum(axis=1)
        fixed = n[off]
        fixed[better] = inner[better]
        n = n.copy()
        n[off] = fixed
        normals[:, corner] = n
    # A field that is not smooth somewhere can give a normal pointing away: use the triangle there.
    wrong = (normals * face[:, None, :]).sum(axis=2) < 0.2
    normals[wrong] = np.broadcast_to(face[:, None, :], normals.shape)[wrong]
    return normals


class Piece:
    """Finished triangles of one material, for every level of detail."""

    def __init__(self, slot, color=None):
        self.slot, self.color = slot, color
        self.levels = []  # (verts, tris, corner normals)

    def triangles(self, level=0):
        return len(self.levels[level][1]) if level < len(self.levels) else 0

    def moved(self, matrix):
        """A copy under a 4x4 numpy transform (mirrored transforms are fine)."""
        out = Piece(self.slot, self.color)
        linear = matrix[:3, :3]
        turn = np.linalg.inv(linear).T
        flip = np.linalg.det(linear) < 0
        for v, t, n in self.levels:
            n2 = n @ turn.T
            n2 /= np.maximum(np.linalg.norm(n2, axis=2, keepdims=True), 1e-12)
            out.levels.append((v @ linear.T + matrix[:3, 3], t[:, ::-1] if flip else t, n2[:, ::-1] if flip else n2))
        return out


def carve(f, lo, hi, slot, color=None, triangles=4000, h=0.02, sym=True, label=None,
          shares=(1.0, 0.4, 0.15, 0.05), floor=60, hidden=None):
    """Turns a field into a `Piece`. `triangles` is the size of the finest level (both halves).

    With `sym` the field must be even in x; one half is computed and mirrored. `hidden` is a function like the
    field that is true on the back of panels: this side is thinned out first and leaves its triangles to the front.
    """
    began = time.time()
    piece = Piece(slot, color)
    stored = os.path.join(CACHE, _fingerprint(f, lo, hi, triangles, h, sym, shares, floor, hidden and hidden.__qualname__) + ".npz")
    if os.path.exists(stored):
        with np.load(stored) as data:
            piece.levels = [tuple(data[f"{part}{i}"] for part in "vtn") for i in range(len(shares))]
        return piece
    verts, quads, middle = _net(f, lo, hi, h, sym)
    verts = _settle(f, verts, h, middle)
    source, faces = verts, quads
    if hidden is not None:
        back = np.asarray(hidden(verts[:, 0], verts[:, 1], verts[:, 2]))
        front = 2 * int((~back[quads].all(axis=1)).sum())
        source, faces = simplify(verts, quads, front + HIDDEN_SHARE * triangles / (2 if sym else 1), only=back)
    for share in shares:
        target = max(triangles * share, floor)
        v, t = simplify(source, faces, target / (2 if sym else 1))
        source, faces = v, t
        if sym:
            v = v.copy()
            v[_on_boundary(v, t, h), 0] = 0.0
        n = _corner_normals(f, v, t, h)
        if sym:
            v, t, n = _mirror(v, t, n)
        piece.levels.append((v, t, n))
    print(f"  carved {label or slot:<18} {len(quads) * 2:>8} -> {piece.triangles():>6} triangles, "
          f"{time.time() - began:4.1f} s")
    os.makedirs(CACHE, exist_ok=True)
    np.savez(stored + ".tmp.npz", **{f"{part}{i}": level[j] for i, level in enumerate(piece.levels) for j, part in enumerate("vtn")})
    os.replace(stored + ".tmp.npz", stored)
    return piece


def _fingerprint(f, *numbers):
    """Name of a carving: changes with its numbers, the values the field closes over, and the source of every
    module here that the field's own module uses."""
    name = hashlib.sha1(repr(numbers).encode())
    seen = set()

    def sources(module):
        path = getattr(module, "__file__", None)
        if path and path not in seen and os.path.dirname(os.path.abspath(path)) == HERE:
            seen.add(path)
            with open(path, "rb") as file:
                name.update(file.read())
            for other in vars(module).values():
                if isinstance(other, type(sys)):
                    sources(other)

    def closed(function):
        name.update(function.__qualname__.encode())
        name.update(str(function.__code__.co_firstlineno).encode())
        for cell in function.__closure__ or ():
            value = cell.cell_contents
            closed(value) if callable(value) and hasattr(value, "__code__") else name.update(repr(value).encode())

    sources(sys.modules[f.__module__])
    closed(f)
    return name.hexdigest()


def _on_boundary(verts, tris, h):
    """Vertices on the open rim at the middle plane."""
    edges = np.sort(np.concatenate([tris[:, [0, 1]], tris[:, [1, 2]], tris[:, [2, 0]]]), axis=1)
    unique, count = np.unique(edges, axis=0, return_counts=True)
    rim = np.unique(unique[count == 1])
    return rim[np.abs(verts[rim, 0]) < h]


def _mirror(v, t, n):
    count = len(v)
    on_plane = np.abs(v[:, 0]) < 1e-9
    other = np.where(on_plane, np.arange(count), np.cumsum(~on_plane) - 1 + count)
    flip = np.array([-1.0, 1.0, 1.0])
    v2 = np.concatenate([v, v[~on_plane] * flip])
    t2 = np.concatenate([t, other[t][:, ::-1]])
    n2 = np.concatenate([n, (n * flip)[:, ::-1]])
    return v2, t2, n2
