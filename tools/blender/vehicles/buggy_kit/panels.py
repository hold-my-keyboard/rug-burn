# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Moulded panels: a smooth B-spline surface, cut to shape, given a thickness and rolled edges.

A `Skin` is the endless surface, described by rows of control points along the car. `panel` cuts a piece
out of it with signed distance functions (negative = keep), so windows, wheel arches and bolt holes come out
with clean curved edges, and two panels cut from the same skin line up perfectly along their gap.
"""

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.geometry import delaunay_2d_cdt

from . import curves
from .curves import unit
from .mesher import box_uv, detail


class Skin:
    """A smooth surface through rows of control points.

    With `mirror`, every row runs from the middle of the car (x = 0) outwards and is completed on the other side.
    With `closed`, the rows are rings. `inside` is a point behind the surface; the default is its middle.
    """

    def __init__(self, rows, mirror=False, closed=False, inside=None, relief=None):
        ctrl = np.array(rows, dtype=float)
        if mirror:
            left = ctrl[:, :0:-1] * np.array([-1.0, 1.0, 1.0])
            ctrl = np.concatenate([left, ctrl], axis=1)
        self.ctrl, self.closed, self.relief = ctrl, closed, relief
        self.inside = np.asarray(inside, dtype=float) if inside is not None else ctrl.reshape(-1, 3).mean(0)
        self._tree = None

    def grid(self, along, across):
        """Points and outward normals, (rows, columns, 3). The arguments are samples per span."""
        bv, dv = curves.spline_basis(self.ctrl.shape[0], along)
        bu, du = curves.spline_basis(self.ctrl.shape[1], across, self.closed)
        p = np.einsum("ij,jkc,lk->ilc", bv, self.ctrl, bu)
        pu = np.einsum("ij,jkc,lk->ilc", bv, self.ctrl, du)
        pv = np.einsum("ij,jkc,lk->ilc", dv, self.ctrl, bu)
        n = np.cross(pu, pv)
        n = self._mended(n)
        turned = np.sum(n * (p - self.inside)) < 0
        n = -n if turned else n
        if self.relief is not None:
            p = p + n * self.relief(p.reshape(-1, 3)).reshape(p.shape[:2])[..., None]
            gv = np.gradient(p, axis=0)
            gu = (np.roll(p, -1, 1) - np.roll(p, 1, 1)) if self.closed else np.gradient(p, axis=1)
            n = self._mended(np.cross(gu, gv)) * (-1 if turned else 1)
        return p, n, turned

    @staticmethod
    def _mended(n):
        """Unit normals; a row that shrinks to a point borrows its neighbours' average."""
        size = np.linalg.norm(n, axis=-1)
        weak = size < 1e-7
        n = n / np.maximum(size, 1e-12)[..., None]
        for i in np.nonzero(weak.any(axis=1))[0]:
            near = i + 1 if i == 0 else i - 1
            good = ~weak[near]
            n[i, weak[i]] = unit(n[near, good].mean(0)) if good.any() else np.array([0.0, 0.0, 1.0])
        return n

    def ray(self, origin, direction):
        """Where a ray meets the surface, with the normal there. None if it misses."""
        if self._tree is None:
            p, n, _ = self.grid(8, 8)
            rows, cols = p.shape[:2]
            faces = [
                (i * cols + j, i * cols + (j + 1) % cols, (i + 1) * cols + (j + 1) % cols, (i + 1) * cols + j)
                for i in range(rows - 1) for j in range(cols if self.closed else cols - 1)
            ]
            self._tree = BVHTree.FromPolygons([Vector(v) for v in p.reshape(-1, 3)], faces), faces, n.reshape(-1, 3)
        tree, faces, normals = self._tree
        hit, _, face, _ = tree.ray_cast(Vector(origin), Vector(direction).normalized())
        if hit is None:
            return None
        return np.array(hit), unit(normals[list(faces[face])].mean(0))

    def section(self, y):
        """The outline (x, z) of the surface where it crosses the plane at y."""
        p, _, _ = self.grid(8, 4)
        if p[0, 0, 1] > p[-1, 0, 1]:
            p = p[::-1]
        return np.array([[np.interp(y, p[:, j, 1], p[:, j, 0]), np.interp(y, p[:, j, 1], p[:, j, 2])] for j in range(p.shape[1])])

    def above(self, x, y):
        """The point of the surface over (x, y) and its normal."""
        return self.ray((x, y, 50.0), (0, 0, -1))

    def beside(self, y, z, side=1):
        """The point of the surface seen from the side at (y, z) and its normal."""
        return self.ray((50.0 * side, y, z), (-side, 0, 0))


FINE = 12, 9, 6, 4  # samples per span on which the cuts are traced, per level; the triangles use only the lines they need


def panel(mesher, skin, thickness, slot="BodyPaint", color=None, keep=None, edge=0.016, inner=None, lift=0.0, fine=1.0, loose=1.0):
    """Cuts a panel out of a skin and adds it to the mesher as a closed solid.

    `keep(points)` gives a signed distance for an (n, 3) array: negative stays. `lift` moves the panel out along the
    normals (negative: a pane set back from its frame). `inner` is the slot of the back. `fine` scales the density of
    the tracing grid, for all or as (along, across); `loose` > 1 makes fewer triangles where nobody looks closely.
    Returns the border loops as (points, normals, outward, closed), longest first, for seals that follow the edge.
    """
    d = detail()
    along, across = fine if isinstance(fine, tuple) else (fine, fine)
    trace = FINE[d.level]
    p, n, turned = skin.grid(max(2, round(trace * along)), max(2, round(trace * across)))
    p = p + n * lift
    roll = min(edge, thickness * 0.49)
    roll = roll if d.rounding(roll) else 0.0
    front = _lines(p, n, d.error * loose, d.bend * loose, d.cell * loose, skin.closed)
    back = _lines(p, n, d.error * 3 * loose, d.bend * 2 * loose, d.cell * 2 * loose, skin.closed)
    if keep is None:
        pos, nrm, faces = _whole(p, n, front, skin.closed)
        back_faces = faces
    else:
        pos, nrm, faces, back_faces = _cut(p, n, front, back, lambda q: keep(q) + roll, d.error * loose)
    if not faces:
        return []
    if turned:
        faces = [f[::-1] for f in faces]
        back_faces = [f[::-1] for f in back_faces]
    return _solid(mesher, pos, nrm, faces, back_faces, thickness, roll, slot, color, inner)


def _lines(p, n, error, bend, cell, closed):
    """The rows and columns of the fine grid that are needed to stay within `error` and `bend` radians per step.

    Flat stretches get few lines and tight shoulders many. `cell` limits the distance, so that dents still find points.
    """
    out = []
    for axis in (0, 1):
        wrap = closed and axis == 1
        count = p.shape[axis]
        if wrap:
            ahead, back = np.roll(p, -1, 1), np.roll(p, 1, 1)
            curve = np.abs(np.sum((ahead - 2 * p + back) * n, -1))
            turn = np.linalg.norm(np.roll(n, -1, 1) - n, axis=-1)
            size = np.linalg.norm(ahead - p, axis=-1)
        else:
            curve = np.zeros(p.shape[:2])
            mid = np.diff(p, 2, axis=axis)
            inner = n[1:-1] if axis == 0 else n[:, 1:-1]
            if axis == 0:
                curve[1:-1] = np.abs(np.sum(mid * inner, -1))
            else:
                curve[:, 1:-1] = np.abs(np.sum(mid * inner, -1))
            turn = np.linalg.norm(np.diff(n, axis=axis), axis=-1)
            size = np.linalg.norm(np.diff(p, axis=axis), axis=-1)
        other = 1 - axis
        curve, turn, size = (np.quantile(x, 0.97, axis=other) for x in (curve, turn, size))
        lines, at = [0], 0
        while at < count - 1:
            stop = at + 1
            while stop < count - 1:
                span = stop + 1 - at
                if (span**2 / 8 * curve[at : stop + 2].max() > error or turn[at : stop + 1].sum() > bend or size[at : stop + 1].sum() > cell):
                    break
                stop += 1
            lines.append(stop)
            at = stop
        if len(lines) > 2 and lines[-1] - lines[-2] == 1 and not wrap:
            # Shift a last thin strip into its neighbour.
            lines[-2] = (lines[-3] + lines[-1]) // 2 if lines[-1] - lines[-3] > 1 else lines[-2]
        out.append(sorted(set(lines)))
    return out


def _whole(p, n, lines, closed):
    """The needed lines as quads, with rows that shrink to a point welded."""
    r, c = lines
    pos, nrm = p[np.ix_(r, c)].reshape(-1, 3), n[np.ix_(r, c)].reshape(-1, 3)
    w = len(c)
    quads = [
        (i * w + j, i * w + (j + 1) % w, (i + 1) * w + (j + 1) % w, (i + 1) * w + j)
        for i in range(len(r) - 1) for j in range(w if closed else w - 1)
    ]
    return _welded(pos, nrm, quads)


def _welded(pos, nrm, faces, split=None):
    """Joins points at the same place and drops faces that vanish. With `split`, the faces from there on come back
    as a list of their own."""
    keys = np.round(pos / 2e-5).astype(np.int64)
    _, first, same = np.unique(keys, axis=0, return_index=True, return_inverse=True)
    same = first[same.reshape(-1)]
    out = []
    for k, f in enumerate(faces):
        f = [int(same[v]) for v in f]
        f = [v for i, v in enumerate(f) if v != f[i - 1]]
        if len(set(f)) > 2:
            out.append((f, k))
    used = np.unique(np.concatenate([np.array(f) for f, _ in out]))
    index = np.full(len(pos), -1)
    index[used] = np.arange(len(used))
    if split is None:
        return pos[used], nrm[used], [tuple(int(index[v]) for v in f) for f, _ in out]
    parts = [tuple(int(index[v]) for v in f) for f, k in out if k < split], [tuple(int(index[v]) for v in f) for f, k in out if k >= split]
    return pos[used], nrm[used], parts


def _cut(p, n, front, back, keep, tolerance):
    """The part of the grid where `keep` is negative, with a border that is as exact as the tolerance.

    The border is traced on the full grid, thinned out, and filled with triangles together with the crossings of the
    grid lines in `front` or `back`. So narrow posts between two windows survive at every level of detail.
    Returns points, normals and the triangles of both sides.
    """
    rows, cols = p.shape[:2]
    value = keep(p.reshape(-1, 3)).reshape(rows, cols)
    value = np.where(np.abs(value) < 1e-9, -1e-9, value)

    def sample(uv, grid):
        u, v = np.clip(uv[:, 0], 0, cols - 1 - 1e-9), np.clip(uv[:, 1], 0, rows - 1 - 1e-9)
        j, i = u.astype(int), v.astype(int)
        fu, fv = (u - j)[:, None], (v - i)[:, None]
        top = grid[i, j] * (1 - fu) + grid[i, j + 1] * fu
        return top * (1 - fv) + (grid[i + 1, j] * (1 - fu) + grid[i + 1, j + 1] * fu) * fv

    loops = _outline(p, value, keep)
    if not loops:
        return None, None, [], []

    spacing = np.linalg.norm(np.gradient(p, axis=1), axis=-1), np.linalg.norm(np.gradient(p, axis=0), axis=-1)
    reach = detail().cell * 1.5
    thinned = []
    for loop in loops:
        path = sample(loop, p)
        kept = loop[curves.needed(path, tolerance, reach)]
        if len(kept) > 2:
            thinned.append(kept)
    # Triangles are made in the flat plane of the grid, scaled to about real lengths.
    scale = np.array([float(np.median(spacing[0])), float(np.median(spacing[1]))])
    links, base = [], 0
    for loop in thinned:
        links += [(base + k, base + (k + 1) % len(loop)) for k in range(len(loop))]
        base += len(loop)
    border = np.concatenate(thinned)

    def fill(lines):
        # Points right behind the border would only make slivers.
        near = 0.3 * np.minimum(*(np.median(np.diff(line)) for line in lines)) * scale.min()
        inner = [(j, i) for i in lines[0][1:-1] for j in lines[1][1:-1] if value[i, j] < -near]
        flat = np.concatenate([border, np.array(inner, dtype=float).reshape(-1, 2)]) * scale
        verts, _, tris, *_ = delaunay_2d_cdt([Vector(v) for v in flat], links, [], 0, 1e-7, False)
        uv = np.array([tuple(v) for v in verts]) / scale
        tris = np.array([t for t in tris if len(t) == 3])
        if not len(tris):
            return uv, []
        # A triangle belongs to the panel if the border runs once around it.
        middle = uv[tris].mean(1)
        around = np.zeros(len(tris))
        for loop in thinned:
            a, b = loop, np.roll(loop, -1, 0)
            side = (b[:, 0] - a[:, 0]) * (middle[:, None, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (middle[:, None, 0] - a[:, 0])
            up = (a[:, 1] <= middle[:, None, 1]) & (b[:, 1] > middle[:, None, 1]) & (side > 0)
            down = (a[:, 1] > middle[:, None, 1]) & (b[:, 1] <= middle[:, None, 1]) & (side < 0)
            around += up.sum(1) - down.sum(1)
        tris = tris[around > 0.5]
        first, second = uv[tris[:, 1]] - uv[tris[:, 0]], uv[tris[:, 2]] - uv[tris[:, 0]]
        turn = first[:, 0] * second[:, 1] - first[:, 1] * second[:, 0]
        return uv, [tuple(t) if s > 0 else tuple(t[::-1]) for t, s in zip(tris.tolist(), turn) if abs(s) > 1e-9]

    uv_front, faces = fill(front)
    uv_back, back_faces = fill(back)
    if not faces or not back_faces:
        return None, None, [], []
    count = len(uv_front)
    uv = np.concatenate([uv_front, uv_back])
    both = faces + [tuple(v + count for v in f) for f in back_faces]
    pos, nrm, both = _welded(sample(uv, p), unit(sample(uv, n)), both, len(faces))
    return pos, nrm, both[0], both[1]


def _outline(p, value, keep):
    """Closed loops of (column, row) positions around the part of the grid where `value` is negative."""
    rows, cols = value.shape
    points, values, low = p.reshape(-1, 3), value.reshape(-1), value < 0
    # Where the border crosses the grid lines, by a few steps of the secant method, all at once.
    crossings = {}
    for ahead, changes in ((1, low[:, :-1] != low[:, 1:]), (cols, low[:-1] != low[1:])):
        i, j = np.nonzero(changes)
        a = i * cols + j
        b = a + ahead
        lo, hi, at_lo, at_hi = np.zeros(len(a)), np.ones(len(a)), values[a], values[b]
        t = at_lo / (at_lo - at_hi)
        for _ in range(3):
            now = keep(points[a] + (points[b] - points[a]) * t[:, None]) if len(a) else t
            near = (now < 0) == (at_lo < 0)
            lo, at_lo = np.where(near, t, lo), np.where(near, now, at_lo)
            hi, at_hi = np.where(near, hi, t), np.where(near, at_hi, now)
            gap = at_lo - at_hi
            share = np.where(np.abs(gap) < 1e-12, 0.5, at_lo / np.where(np.abs(gap) < 1e-12, 1.0, gap))
            t = lo + (hi - lo) * np.clip(share, 0.02, 0.98)
        u, v = (j + t, i.astype(float)) if ahead == 1 else (j.astype(float), i + t)
        crossings.update(zip(zip(a.tolist(), b.tolist()), zip(u.tolist(), v.tolist())))

    # Grid cells that the border runs through, cut down to their inner part. Edges without a partner are the border;
    # whole edges between two inner points always have one, except at the rim of the grid.
    edges = set()
    count = low[:-1, :-1].astype(int) + low[:-1, 1:] + low[1:, 1:] + low[1:, :-1]
    for i, j in zip(*(k.tolist() for k in np.nonzero((count > 0) & (count < 4)))):
        cell = ((i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j))
        shape = []
        for k, (r, c) in enumerate(cell):
            r2, c2 = cell[(k + 1) % 4]
            if low[r, c]:
                shape.append(((float(c), float(r)), True))
            if low[r, c] != low[r2, c2]:
                a, b = r * cols + c, r2 * cols + c2
                shape.append((crossings[min(a, b), max(a, b)], False))
        for k, (a, whole) in enumerate(shape):
            b, also = shape[(k + 1) % len(shape)]
            if a == b or (whole and also):
                continue
            if (b, a) in edges:
                edges.remove((b, a))
            else:
                edges.add((a, b))
    last, top = cols - 1, rows - 1
    for j in range(last):
        edges.update([((float(j), 0.0), (j + 1.0, 0.0))] if low[0, j] and low[0, j + 1] else [])
        edges.update([((j + 1.0, float(top)), (float(j), float(top)))] if low[top, j] and low[top, j + 1] else [])
    for i in range(top):
        edges.update([((float(last), float(i)), (float(last), i + 1.0))] if low[i, last] and low[i + 1, last] else [])
        edges.update([((0.0, i + 1.0), (0.0, float(i)))] if low[i, 0] and low[i + 1, 0] else [])

    follow = {}
    for a, b in sorted(edges):
        follow.setdefault(a, []).append(b)
    loops = []
    while follow:
        chain, a = [], next(iter(follow))
        while a in follow:
            chain.append(a)
            following = follow[a]
            b = following.pop()
            if not following:
                del follow[a]
            a = b
        if len(chain) > 2:
            loops.append(np.array(chain))
    return loops


def _solid(mesher, pos, nrm, faces, back_faces, thickness, roll, slot, color, inner):
    """Gives a sheet its back and an edge all around that is rounded towards the outside."""
    d = detail()
    directed = {(f[k - 1], f[k]) for f in faces for k in range(len(f))}
    border = {a: b for a, b in directed if (b, a) not in directed}
    came_from = {b: a for a, b in border.items()}
    outward = {}
    for a, b in border.items():
        before = came_from.get(a)
        sides = [unit(np.cross(unit(pos[b] - pos[a]), nrm[a]))]
        if before is not None:
            sides.append(unit(np.cross(unit(pos[a] - pos[before]), nrm[a])))
        mean = unit(np.sum(sides, axis=0))
        outward[a] = mean / max(float(mean @ sides[0]), 0.55)

    if roll:
        # (outwards, down, share of the normal, share of outwards) from the face around the edge to the back.
        angles = np.linspace(0, np.pi / 2, d.rounding(roll) + 1)
        steps = [(roll * np.sin(a), roll * (1 - np.cos(a)), np.cos(a), np.sin(a)) for a in angles]
        steps += [(roll * 0.8, thickness, -0.4, 0.9)]
        # A narrow strip leads from there to the back, which has the outline of the face.
        steps += [(0.0, thickness, -1.0, 0.0)]
    else:
        steps = [(0.0, 0.0, 0.0, 1.0), (0.0, thickness, 0.0, 1.0)]
    ids = {a: k for k, a in enumerate(border)}
    rim_pos = [pos[a] + outward[a] * x - nrm[a] * z for a in border for x, z, _, _ in steps]
    rim_nrm = [unit(nrm[a] * c + unit(outward[a]) * s) for a in border for _, _, c, s in steps]
    m = len(steps)
    rim_faces = [
        (ids[a] * m + s, ids[a] * m + s + 1, ids[b] * m + s + 1, ids[b] * m + s)
        for a, b in border.items() if b in ids for s in range(m - 1)
    ]

    back = pos - nrm * thickness
    back_faces = [f[::-1] for f in back_faces]
    back_slot = inner if isinstance(inner, tuple) else (inner, None) if inner else (slot, color)
    for points, side, its_slot, sign in ((pos, faces, (slot, color), 1), (back, back_faces, back_slot, -1)):
        used = np.unique([v for f in side for v in f])
        index = np.zeros(len(points), dtype=int)
        index[used] = np.arange(len(used))
        mesher.add(points[used], [tuple(int(index[v]) for v in f) for f in side], *its_slot, sign * nrm[[v for f in side for v in f]], box_uv(points, side))
    if rim_faces:
        rim_pos, rim_nrm = np.array(rim_pos), np.array(rim_nrm)
        mesher.add(rim_pos, rim_faces, slot, color, rim_nrm[[v for f in rim_faces for v in f]], box_uv(rim_pos, rim_faces))

    loops, left = [], dict(border)
    while left:
        start = next(iter(left))
        chain, a = [], start
        while a in left:
            chain.append(a)
            a = left.pop(a)
        loops.append((pos[chain], nrm[chain], unit(np.array([outward[i] for i in chain])), a == start))
    return sorted(loops, key=lambda loop: -len(loop[0]))


# ---------------------------------------------------------------------------------------------
# Cuts, seen from one side


def from_side(f, side=0):
    """Reads a flat signed distance as (y, z). With `side` = 1 or -1 it only applies to that half of the car."""
    def g(p):
        d = f(p[:, 1], p[:, 2])
        return d if side == 0 else np.maximum(d, -p[:, 0] * side)

    return g


def from_top(f):
    return lambda p: f(p[:, 0], p[:, 1])


def from_front(f):
    return lambda p: f(p[:, 0], p[:, 2])


def groove(skin, points, width):
    """A shut line on both flanks along points (y, z). Measured on the surface, so it keeps its width where the
    skin turns away from the side."""
    path = [skin.beside(y, z) for y, z in curves.smooth(np.array([(*q, 0.0) for q in points]), 6)[:, :2]]
    path = np.array([hit[0] for hit in path if hit is not None])

    def f(p):
        q = np.abs(p * (1, 0, 0)) + p * (0, 1, 1)
        near = np.full(len(q), np.inf)
        for a, b in zip(path[:-1], path[1:]):
            t = np.clip((q - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
            near = np.minimum(near, np.linalg.norm(q - a - t[:, None] * (b - a), axis=1))
        return near - width / 2

    return f


def inside(*fs):
    """Keeps only what is inside every shape."""
    return lambda p: np.max([f(p) for f in fs], axis=0)


def without(f):
    """Turns a shape into a hole."""
    return lambda p: -f(p)


def grown(f, by):
    return lambda p: f(p) - by


def half(axis, limit, above=True):
    """Keeps the side of a plane: axis 0, 1, 2 = x, y, z."""
    return lambda p: (limit - p[:, axis]) if above else (p[:, axis] - limit)
