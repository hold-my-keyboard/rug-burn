# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Pieces: small closed meshes with exact normals, and the primitives that make them.

A `Piece` is a numpy mesh with one material slot. A `Group` is a list of pieces that is moved, turned and
mirrored as one. Nothing here touches the Blender scene until `scene.py` joins the pieces into nodes.
"""

import math
import os

import bpy
import numpy as np
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

import toylib as tk

from .curve import Outline, Q, TAU, area, circle, frames, outline, rrect, unit

AXES = {"X": (1.0, 0.0, 0.0), "Y": (0.0, 1.0, 0.0), "Z": (0.0, 0.0, 1.0)}
WELD = 4e-5


def rotation(axis, degrees):
    x, y, z = unit(AXES.get(axis, axis))
    a = math.radians(degrees)
    c, s, k = math.cos(a), math.sin(a), 1 - math.cos(a)
    return np.array([
        [c + x * x * k, x * y * k - z * s, x * z * k + y * s],
        [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
        [z * x * k - y * s, z * y * k + x * s, c + z * z * k],
    ])


def facing(direction, up=None):
    """Rotation that turns local +Z onto `direction` and local +Y as near as possible to `up`."""
    z = unit(AXES.get(direction, direction) if isinstance(direction, str) else direction)
    hint = np.array([0.0, 0.0, 1.0]) if up is None else np.asarray(up, float)
    if abs(float(unit(hint) @ z)) > 0.99:
        hint = np.array([0.0, 1.0, 0.0]) if abs(z[1]) < 0.9 else np.array([1.0, 0.0, 0.0])
    x = unit(np.cross(hint, z))
    return np.stack([x, np.cross(z, x), z], 1)


class Movable:
    def move(self, x=0.0, y=0.0, z=0.0):
        return self.place(np.eye(3), (x, y, z))

    def at(self, p):
        return self.place(np.eye(3), p)

    def turn(self, axis, degrees, about=(0, 0, 0)):
        r = rotation(axis, degrees)
        about = np.asarray(about, float)
        return self.place(r, about - r @ about)

    def face(self, direction, at=(0, 0, 0), up=None):
        """Lays local +Z along `direction` and moves the origin to `at`."""
        return self.place(facing(direction, up), at)

    def scale(self, x, y=None, z=None):
        y = x if y is None else y
        z = x if z is None else z
        return self.place(np.diag([float(x), float(y), float(z)]), (0, 0, 0))

    def mirror(self, axis="X"):
        d = np.ones(3)
        d["XYZ".index(axis)] = -1.0
        return self.place(np.diag(d), (0, 0, 0))


class Piece(Movable):
    """`v` points, `f` triangles and quads (triangles end in -1), `c` one normal per face corner."""

    def __init__(self, v, f, c, slot=None):
        self.v = np.asarray(v, float).reshape(-1, 3)
        self.f = np.asarray(f, int).reshape(-1, 4)
        self.c = np.asarray(c, float).reshape(-1, 4, 3)
        self.slot = slot
        self.keep = None

    def place(self, m, t):
        """A copy moved by a matrix (rotation, mirror or stretch) and an offset."""
        m = np.asarray(m, float)
        out = Piece(self.v @ m.T + np.asarray(t, float), self.f, unit(self.c @ np.linalg.inv(m)), self.slot)
        out.keep = self.keep
        if np.linalg.det(m) < 0:
            out.f, out.c = _reversed(out.f, out.c)
        return out

    def paint(self, slot, color=None):
        self.slot = (slot, color)
        return self

    def upto(self, level):
        """Keeps this piece up to a level of detail whatever its size."""
        self.keep = level
        return self

    def triangles(self):
        return int(np.sum(np.where(self.f[:, 3] >= 0, 2, 1)))

    def size(self):
        return float(np.linalg.norm(self.v.max(0) - self.v.min(0))) if len(self.v) else 0.0

    def pieces(self):
        return [self]

    def __add__(self, other):
        return Group([*self.pieces(), *other.pieces()])


class Group(list, Movable):
    def place(self, m, t):
        return Group([p.place(m, t) for p in self])

    def paint(self, slot, color=None):
        for p in self:
            p.paint(slot, color)
        return self

    def upto(self, level):
        for p in self:
            p.upto(level)
        return self

    def pieces(self):
        return [q for p in self for q in p.pieces()]

    def __add__(self, other):
        return Group([*self.pieces(), *other.pieces()])

    def __iadd__(self, other):
        self.extend(other.pieces())
        return self


def group(*parts):
    """Flattens pieces, groups and lists into one group. `None` is skipped."""
    out = Group()
    for p in parts:
        if p is None:
            continue
        if isinstance(p, (Piece, Group)):
            out.extend(p.pieces())
        else:
            out.extend(group(*p))
    return out


def both(*parts):
    """The parts and their mirror image across the middle plane."""
    g = group(*parts)
    return g + g.mirror("X")


def around(part, count, axis="Z", about=(0, 0, 0), start=0.0, sweep=360.0):
    """Copies spread over a circle."""
    return group(*[part.turn(axis, start + sweep * i / count, about) for i in range(count)])


def _reversed(f, c):
    tri = f[:, 3] < 0
    g, d = f.copy(), c.copy()
    g[tri, :3], d[tri, :3] = f[tri, 2::-1], c[tri, 2::-1]
    g[~tri], d[~tri] = f[~tri, ::-1], c[~tri, ::-1]
    return g, d


def weld(v):
    """Merges points closer than `WELD`. Returns the points left and the new number of every old one."""
    label = np.arange(len(v))
    # Two equal points may fall on different sides of a cell border, so look at eight shifted grids.
    for shift in range(8):
        offset = np.array([shift & 1, shift >> 1 & 1, shift >> 2 & 1]) * 0.5
        key = np.floor(v / WELD + offset).astype(np.int64)
        _, group_ = np.unique(key, axis=0, return_inverse=True)
        lowest = np.full(group_.max() + 1 if len(v) else 0, len(v))
        np.minimum.at(lowest, group_.reshape(-1), label)
        label = lowest[group_.reshape(-1)]
    while (label[label] != label).any():
        label = label[label]
    used, new = np.unique(label, return_inverse=True)
    return v[used], new.reshape(-1)


def make(v, f, c, solid=False):
    """Welds equal points, drops empty faces and turns every face to agree with its normals.

    `solid` also checks that the whole piece faces outwards.
    """
    v, f, c = np.asarray(v, float), np.asarray(f, int).copy(), np.asarray(c, float).copy()
    v, same = weld(v)
    f = np.where(f >= 0, same[f], -1)
    quad = f[:, 3] >= 0
    # A quad with two neighbouring corners in one place is a triangle.
    for k in range(4):
        same = quad & (f[:, k] == f[:, (k + 1) % 4])
        if same.any():
            keep = [(k + 1) % 4, (k + 2) % 4, (k + 3) % 4]
            f[same, :3], c[same, :3] = f[same][:, keep], c[same][:, keep]
            f[same, 3] = -1
            quad = f[:, 3] >= 0
    a, b, d = f[:, 0], f[:, 1], f[:, 2]
    good = (a != b) & (b != d) & (a != d) & (~quad | ((f[:, 3] != b) & (f[:, 3] != a) & (f[:, 3] != d)))
    f, c, quad = f[good], c[good], quad[good]
    p = v[np.where(f >= 0, f, 0)]
    flat = np.where(quad[:, None], np.cross(p[:, 2] - p[:, 0], p[:, 3] - p[:, 1]), np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]))
    big = np.linalg.norm(flat, axis=1) > 1e-10
    f, c, quad, flat, p = f[big], c[big], quad[big], flat[big], p[big]
    if solid and len(f):
        # Six times the volume, with every face oriented by its normals.
        mean = np.where(quad[:, None], c.sum(1), c[:, :3].sum(1))
        sign = np.where(np.sum(flat * mean, 1) >= 0, 1.0, -1.0)
        if np.sum(sign * np.sum(p[:, 0] * flat, 1)) < 0:
            c = -c
    mean = np.where(quad[:, None], c.sum(1), c[:, :3].sum(1))
    wrong = np.sum(flat * mean, 1) < 0
    if wrong.any():
        f[wrong], c[wrong] = _reversed(f[wrong], c[wrong])
    return Piece(v, f, c)


def grid(points, normals, close_a=False, close_b=False, solid=False):
    """A piece from an (a, b, 3) grid of points and their normals."""
    a, b = points.shape[:2]
    i = np.arange(a * b).reshape(a, b)
    if close_a:
        i = np.vstack([i, i[:1]])
    if close_b:
        i = np.hstack([i, i[:, :1]])
    f = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
    n = normals.reshape(-1, 3)
    return make(points.reshape(-1, 3), f, n[f], solid)


def merge(pieces):
    """Several pieces of one material as one piece."""
    pieces = [p for p in pieces if len(p.f)]
    v, f, c, base = [], [], [], 0
    for p in pieces:
        v.append(p.v)
        f.append(np.where(p.f >= 0, p.f + base, -1))
        c.append(p.c)
        base += len(p.v)
    out = Piece(np.vstack(v), np.vstack(f), np.vstack(c), pieces[0].slot)
    out.keep = pieces[0].keep
    return out


def fuse(pieces):
    """Several pieces that touch along whole edges as one closed piece."""
    one = merge(pieces)
    out = make(one.v, one.f, one.c)
    out.slot, out.keep = one.slot, one.keep
    return out


def triangulate(loops, extra=None):
    """Fills flat loops (the first is the outside, the others are holes), using the `extra` points inside.

    Returns points, triangles, and for every point the number of the input point it is (-1 for new ones).
    """
    pts = np.vstack([*loops] + ([extra] if extra is not None and len(extra) else []))
    edges, base = [], 0
    for loop in loops:
        n = len(loop)
        for i in range(n):
            j = (i + 1) % n
            if np.abs(loop[i] - loop[j]).max() > 1e-7:
                edges.append((base + i, base + j))
        base += n
    verts, _, faces, origin, _, _ = delaunay_2d_cdt([Vector(p) for p in pts.tolist()], edges, [], 1, 1e-7, True)
    first = np.array([o[0] if o else -1 for o in origin])
    if (first < 0).any():
        raise ValueError(f"an outline crosses itself or a hole near {tuple(verts[int(np.argmin(first))])}: rounding too large?")
    out = np.array([pts[i] if i >= 0 else tuple(w) for w, i in zip(verts, first)])
    tri = np.array([t for t in faces if len(t) == 3], int).reshape(-1, 3)
    mid = out[tri].mean(1)
    inside = np.zeros(len(tri), bool)
    for loop in loops:
        a, b = loop, np.roll(loop, -1, axis=0)
        for lo in range(0, len(mid), 4096):
            m = mid[lo:lo + 4096]
            y = m[:, 1:2]
            cross = (a[None, :, 1] > y) != (b[None, :, 1] > y)
            dy = b[:, 1] - a[:, 1]
            dy = np.where(np.abs(dy) < 1e-12, 1e-12, dy)
            x = a[None, :, 0] + (y - a[None, :, 1]) * ((b[:, 0] - a[:, 0]) / dy)[None, :]
            inside[lo:lo + 4096] ^= (np.sum(cross & (m[:, 0:1] < x), 1) % 2).astype(bool)
    return out, tri[inside], first


# ---------------------------------------------------------------------------------------------
# Primitives


def _pad(tri):
    return np.hstack([tri, np.full((len(tri), 1), -1)])


def slab(shape, lo, hi, plane="XY", r=0.0, r_lo=None, holes=(), r_hole=None):
    """A plate: a flat outline between the heights `lo` and `hi` with rounded rims and holes.

    plane "XY": the outline is (x, y) and the plate lies flat. "XZ": seen from the front, thickness along y.
    "YZ": seen from the side, thickness along x. `r` rounds the rim at `hi`, `r_lo` the one at `lo`.
    """
    r_lo = r if r_lo is None else r_lo
    thick = hi - lo
    r, r_lo = min(r, thick * 0.49), min(r_lo, thick * 0.49)
    loops = [(shape, r_lo, r)] + [(h.hole(), *((r_lo, r) if r_hole is None else (r_hole, r_hole))) for h in holes]
    pieces, caps_lo, caps_hi = [], [], []
    for loop, ra, rb in loops:
        rows = []
        sa, sb = Q.arc(ra), Q.arc(rb)
        for k in range(sa + 1 if sa else 0):
            t = math.pi / 2 * k / sa
            rows.append((ra * (1 - math.sin(t)), lo + ra * (1 - math.cos(t)), math.sin(t), -math.cos(t)))
        if not sa:
            rows.append((0.0, lo, 1.0, 0.0))
        for k in range(sb + 1 if sb else 0):
            t = math.pi / 2 * k / sb
            rows.append((rb * (1 - math.cos(t)), hi - rb * (1 - math.sin(t)), math.cos(t), math.sin(t)))
        if not sb:
            rows.append((0.0, hi, 1.0, 0.0))
        p = np.array([np.column_stack([loop.inset(d), np.full(len(loop.p), w)]) for d, w, _, _ in rows])
        n = np.array([np.column_stack([loop.m * a, np.full(len(loop.p), b)]) for _, _, a, b in rows])
        pieces.append((p, n))
        caps_lo.append(loop.inset(ra if sa else 0.0))
        caps_hi.append(loop.inset(rb if sb else 0.0))
    v, f, c, base = [], [], [], 0
    for p, n in pieces:
        a, b = p.shape[:2]
        i = np.arange(a * b).reshape(a, b)
        i = np.hstack([i, i[:, :1]])
        q = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
        v.append(p.reshape(-1, 3)), f.append(q + base), c.append(n.reshape(-1, 3)[q])
        base += a * b
    for loops_, w, s in ((caps_lo, lo, -1.0), (caps_hi, hi, 1.0)):
        pts, tri, _ = triangulate(loops_)
        v.append(np.column_stack([pts, np.full(len(pts), w)]))
        f.append(np.where(_pad(tri) >= 0, _pad(tri) + base, -1))
        c.append(np.tile([0.0, 0.0, s], (len(tri), 4, 1)))
        base += len(pts)
    v, f, c = np.vstack(v), np.vstack(f), np.vstack(c)
    order = {"XY": [0, 1, 2], "XZ": [0, 2, 1], "YZ": [2, 0, 1]}[plane]
    return make(v[:, order], f, c[:, :, order])


def lathe(profile, at=(0, 0, 0), axis="Z", sides=None, r=0.0, ring=False):
    """A turned part. `profile` holds (radius, height[, corner radius]) from the bottom outwards and up.

    `ring=True` closes the profile into a loop that does not touch the axis: tyres, bushings, pipes.
    """
    prof = profile if isinstance(profile, Outline) else outline(profile, r, closed=ring)
    n = sides or Q.sides(float(prof.p[:, 0].max()))
    a = TAU * (np.arange(n) + 0.5) / n
    c, s = np.cos(a), np.sin(a)
    p = np.stack([prof.p[:, :1] * c, prof.p[:, :1] * s, np.repeat(prof.p[:, 1:2], n, 1)], -1)
    m = np.stack([prof.m[:, :1] * c, prof.m[:, :1] * s, np.repeat(prof.m[:, 1:2], n, 1)], -1)
    return grid(p, m, close_a=ring or prof.closed, close_b=True, solid=True).face(axis, at)


def ring(radius, thick, at=(0, 0, 0), axis="Z"):
    """A round bar bent to a circle."""
    c = circle(thick, sides=Q.sides(thick, 6)).moved(radius, 0.0)
    return lathe(c, at, axis, ring=True)


def cylinder(radius, length, at=(0, 0, 0), axis="Z", r=0.0, sides=None):
    """A solid cylinder centred on `at`, with rounded rims."""
    h = length / 2
    return lathe([(0, -h), (radius, -h, r), (radius, h, r), (0, h)], at, axis, sides)


def rod(a, b, radius, r=0.0, sides=None):
    """A round bar from point `a` to point `b`."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    return cylinder(radius, float(np.linalg.norm(b - a)), (a + b) / 2, b - a, r, sides)


def dome(radius, height, at=(0, 0, 0), axis="Z", foot=0.0, sides=None):
    """A low cap: rivet heads, lenses, bosses. `foot` sinks it below its base plane."""
    steps = max(1, Q.arc(max(radius, height)))
    if height < radius * 0.999:
        big = (radius**2 + height**2) / (2 * height)
        top = math.degrees(math.asin(min(1.0, radius / big)))
        pts = [(big * math.sin(math.radians(top * (1 - k / steps))), height - big + big * math.cos(math.radians(top * (1 - k / steps)))) for k in range(steps + 1)]
    else:
        pts = [(radius * math.cos(math.pi / 2 * k / steps), height * math.sin(math.pi / 2 * k / steps)) for k in range(steps + 1)]
    prof = [(0.0, -foot)] + ([(radius, -foot, 0.0)] if foot else []) + pts
    return lathe(prof, at, axis, sides)


def box(size, at=(0, 0, 0), r=0.0):
    """A box centred on `at` with all edges and corners rounded by `r`."""
    h = np.asarray(size, float) / 2
    r = min(r, float(h.min()) * 0.98)
    # Each face covers half of the rounding on its rims.
    steps = Q.arc(r) if r > 0 else 0
    if steps < (1, 1, 2, 2)[Q.level]:
        steps, r = 0, 0.0
    half = max(1, math.ceil(steps / 2)) if steps else 0
    t = np.tan(np.radians(np.linspace(45, 0, half + 1))) if half else np.array([0.0])
    side = np.concatenate([-np.ones(len(t)), np.ones(len(t))])
    slope = np.concatenate([-t, t[::-1]])
    v, f, c, base = [], [], [], 0
    for axis in range(3):
        for s in (-1.0, 1.0):
            j, k = (axis + 1) % 3, (axis + 2) % 3
            a, b = np.meshgrid(np.arange(len(side)), np.arange(len(side)), indexing="ij")
            d = np.zeros((*a.shape, 3))
            d[..., axis], d[..., j], d[..., k] = s, slope[a], slope[b]
            d = unit(d)
            p = np.zeros_like(d)
            p[..., axis], p[..., j], p[..., k] = s, side[a], side[b]
            piece = p * (h - r) + d * r
            n = d if steps else np.broadcast_to(np.eye(3)[axis] * s, d.shape)
            i = np.arange(a.size).reshape(a.shape)
            q = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
            v.append(piece.reshape(-1, 3)), f.append(q + base), c.append(n.reshape(-1, 3)[q])
            base += a.size
    return make(np.vstack(v), np.vstack(f), np.vstack(c)).at(at)


def sweep(points, section, up=None, closed=False, scale=None, cap=True):
    """Pulls a closed outline along a path. Outline x runs sideways (right of the path), y along `up`."""
    p = np.asarray(points, float)
    t, side, ups = frames(p, up, closed)
    k = np.ones(len(p)) if scale is None else np.asarray(scale, float)
    pos = p[:, None] + side[:, None] * (section.p[None, :, :1] * k[:, None, None]) + ups[:, None] * (section.p[None, :, 1:] * k[:, None, None])
    nor = side[:, None] * section.m[None, :, :1] + ups[:, None] * section.m[None, :, 1:]
    body = grid(pos, nor, close_a=closed, close_b=True)
    if closed or not cap:
        return body
    pts, tri, _ = triangulate([section.p])
    ends = [body]
    for i, s in ((0, -1.0), (-1, 1.0)):
        v = p[i] + side[i] * (pts[:, :1] * k[i]) + ups[i] * (pts[:, 1:] * k[i])
        ends.append(make(v, _pad(tri), np.tile(t[i] * s, (len(tri), 4, 1))))
    return fuse(ends)


def tube(points, radius, ends=0.35, closed=False, sides=None):
    """A round bar along a path. `ends` rounds the rims of its flat ends as a share of the radius.

    `radius` may be a list with one number per point.
    """
    p = np.asarray(points, float)
    rad = np.full(len(p), radius) if np.isscalar(radius) else np.asarray(radius, float)
    t, side, ups = frames(p, None, closed)
    n = sides or Q.sides(float(rad.max()), (6, 5, 4, 3)[Q.level])
    a = TAU * np.arange(n) / n
    rows = [(p[i], rad[i], i, 0.0) for i in range(len(p))]

    def rim(end, sign, steps):
        """Rings of a rounded end. They eat into the length instead of adding to it."""
        e = rad[end] * ends
        out = []
        for k in range(steps + 1):
            q = math.pi / 2 * k / steps
            back = -e * (1 - math.cos(q))
            out.append((p[end] + t[end] * sign * back, rad[end] - e * (1 - math.sin(q)), end, sign * math.cos(q)))
        return out

    if not closed and Q.arc(rad[0] * ends):
        rows = rim(0, -1.0, Q.arc(rad[0] * ends)) + rows[1:-1] + rim(-1, 1.0, Q.arc(rad[-1] * ends) or 1)[::-1]
    c, s = np.cos(a), np.sin(a)
    pos, nor = [], []
    for at, r, i, tilt in rows:
        d = side[i] * c[:, None] + ups[i] * s[:, None]
        pos.append(at + d * r)
        nor.append(d * math.sqrt(max(0.0, 1 - tilt * tilt)) + t[i] * tilt)
    body = grid(np.array(pos), np.array(nor), close_a=closed, close_b=True)
    if closed:
        return body
    out = [body]
    for row, i, sign in ((pos[0], 0, -1.0), (pos[-1], -1, 1.0)):
        fan = np.column_stack([np.zeros(n, int), 1 + np.arange(n), 1 + (np.arange(n) + 1) % n])
        v = np.vstack([row.mean(0)[None], row])
        out.append(make(v, _pad(fan), np.tile(t[i] * sign, (n, 4, 1))))
    return fuse(out)


def pipe(points, outer, inner, depth=None):
    """An open pipe along a path: outside, inside and rounded rims at both ends."""
    p = np.asarray(points, float)
    t, side, ups = frames(p)
    n = Q.sides(outer)
    a = TAU * np.arange(n) / n
    lip = (outer - inner) / 2
    steps = max(1, Q.arc(lip, 180.0))
    rows = [(p[i], outer, i, 1.0, 0.0) for i in range(len(p))]
    for k in range(1, steps):
        q = math.pi * k / steps
        rows.append((p[-1] + t[-1] * lip * math.sin(q), inner + lip + lip * math.cos(q), -1, math.cos(q), math.sin(q)))
    rows += [(p[i], inner, i, -1.0, 0.0) for i in range(len(p) - 1, -1, -1)]
    for k in range(1, steps):
        q = math.pi * k / steps
        rows.append((p[0] - t[0] * lip * math.sin(q), inner + lip - lip * math.cos(q), 0, -math.cos(q), -math.sin(q)))
    c, s = np.cos(a), np.sin(a)
    pos, nor = [], []
    for at, r, i, out_, along in rows:
        d = side[i] * c[:, None] + ups[i] * s[:, None]
        pos.append(at + d * r)
        nor.append(d * out_ + t[i] * along)
    return grid(np.array(pos), np.array(nor), close_a=True, close_b=True)


# ---------------------------------------------------------------------------------------------
# Letters

_FONTS = {}


def glyphs(body, size, font, spacing):
    """Closed curves of a line of text. `size` is the height of a capital."""
    path_ = os.path.join(tk.ROOT, "assets", "fonts", font + ".ttf")
    if path_ not in _FONTS or _FONTS[path_] not in list(bpy.data.fonts):
        _FONTS[path_] = bpy.data.fonts.load(path_)
    curve = bpy.data.curves.new("Text", "FONT")
    curve.font, curve.body, curve.size, curve.space_character = _FONTS[path_], body, size * 1.4, spacing
    obj = bpy.data.objects.new("Text", curve)
    bpy.context.scene.collection.objects.link(obj)
    shapes = obj.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_curve(bpy.context.evaluated_depsgraph_get())
    # The small print below a toy needs no rounder letters than the font's own corner points give.
    loops, bends = [], (4 if size > 0.15 else 1, 2, 1, 1)[Q.level]
    for part in shapes.splines:
        knots, pts = list(part.bezier_points), []
        for k, a in enumerate(knots):
            b = knots[(k + 1) % len(knots)]
            p = np.array([a.co[:2], a.handle_right[:2], b.handle_left[:2], b.co[:2]])
            d = p[3] - p[0]
            bulge = np.abs((p[1:3, 0] - p[0, 0]) * d[1] - (p[1:3, 1] - p[0, 1]) * d[0]).max()
            n = bends if bulge > 1e-3 * np.dot(d, d) else 1
            for t in np.arange(n) / n:
                pts.append(np.array([(1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t**3]) @ p)
        pts = np.array(pts)
        loops.append(pts[np.linalg.norm(pts - np.roll(pts, 1, axis=0), axis=1) > size * 1e-3])
    obj.to_curve_clear()
    bpy.data.objects.remove(obj)
    bpy.data.curves.remove(curve)
    return loops


def text(body, size, depth, font="NotoSans-BlackItalic", edge=0.0, spacing=1.0, lean=0.0):
    """Solid letters lying flat, centred, from z = 0 up to `depth`. `size` is the height of a capital."""
    if size < (0.0, 0.12, 0.24, 9.0)[Q.level]:
        return Group()
    loops = glyphs(body, size, font, spacing)
    every = np.vstack(loops)
    middle = (every.min(0) + every.max(0)) / 2
    loops = [(q - middle) @ np.array([[1.0, 0.0], [lean, 1.0]]) for q in loops]

    def within(p, q):
        a, b = q, np.roll(q, -1, axis=0)
        cross = (a[:, 1] > p[1]) != (b[:, 1] > p[1])
        return bool(np.sum(cross & (p[0] < a[:, 0] + (p[1] - a[:, 1]) * (b[:, 0] - a[:, 0]) / np.where(b[:, 1] == a[:, 1], 1e-12, b[:, 1] - a[:, 1]))) % 2)

    around_ = [[j for j, q in enumerate(loops) if j != i and within(p[0], q)] for i, p in enumerate(loops)]
    out = []
    for i, p in enumerate(loops):
        if len(around_[i]) % 2:
            continue
        holes = [q for j, q in enumerate(loops) if len(around_[j]) == len(around_[i]) + 1 and i in around_[j]]
        shape, *inner = [outline([tuple(k) for k in (q if area(q) > 0 else q[::-1])]) for q in [p, *holes]]
        for r in (edge, edge * 0.6, edge * 0.35, 0.0) if Q.level == 0 and edge else (0.0,):
            try:
                out.append(slab(shape, 0.0, depth, r=r, r_lo=0.0, holes=inner))
                break
            except ValueError:
                # The rounding is too wide for a notch of this letter: try a finer one.
                continue
    return merge(out)


__all__ = [
    "AXES", "Group", "Piece", "around", "both", "box", "cylinder", "dome", "facing", "fuse", "grid", "group",
    "lathe", "make", "merge", "pipe", "ring", "rod", "rotation", "rrect", "slab", "sweep", "text", "triangulate", "tube",
]
