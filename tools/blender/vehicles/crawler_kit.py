# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Turned, bent and plate parts for the two Monster Crawlers, with levels of detail built in.

`Kit` collects small solids: bolts, tubes, brackets, springs. Every method adds the part to all four levels
of detail at once, each time with fewer sides, and leaves it out of the levels where it would be smaller
than a pixel. That keeps silhouettes clean where a general mesh simplifier would crumple thin tubes.
crawler_model.py merges kits and carved pieces (sculpt.py) into the finished file.

Blender axes: +X right, +Y forward, +Z up, in centimetres.
"""

import math

import numpy as np
from mathutils import Euler, Quaternion, Vector
from mathutils.geometry import tessellate_polygon

from sculpt import Piece, inset, simplify

LEVELS = 4
# Parts smaller than this (geometric mean of their two longest sides) are left out of a level.
DROP = (0.0, 0.1, 0.27, 0.62)
# These shine, also from the other end of the room, so they are on every level.
GLOWING = ("HeadlightLens", "TaillightLens", "SignalLens")
# Share of the sides of round things that is left on each level.
ROUND = (1.0, 0.6, 0.42, 0.3)
# A round part gets no more sides than it needs to stay this close to a true circle; about one pixel when
# the car fills the screen.
ROUNDNESS = 0.0024
# Edges flatter than this are shaded round, so a single chamfer reads as a rounded edge. Round things with
# few sides raise it for themselves (see `_round_limit`).
SMOOTH = 50.0

MIRROR = np.diag([-1.0, 1.0, 1.0, 1.0])
AXES = {"X": (1, 0, 0), "-X": (-1, 0, 0), "Y": (0, 1, 0), "-Y": (0, -1, 0), "Z": (0, 0, 1), "-Z": (0, 0, -1)}


def direction(axis):
    return Vector(AXES[axis]) if isinstance(axis, str) else Vector(axis).normalized()


def frame(at, axis="Z", x_hint=None):
    """4x4 numpy transform that puts the origin at `at` and turns local +Z towards `axis`."""
    z = direction(axis)
    hint = Vector(x_hint) if x_hint is not None else (Vector((1, 0, 0)) if abs(z.x) < 0.9 else Vector((0, 1, 0)))
    x = (hint - z * hint.dot(z)).normalized()
    y = z.cross(x)
    m = np.eye(4)
    m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = x, y, z, at
    return m


# ---------------------------------------------------------------------------------------------
# Paths


def bend(points, radius, steps=5):
    """Replaces the corners of a polyline by arcs. `radius` is one number or one per point."""
    pts = [Vector(p) for p in points]
    radii = list(radius) if isinstance(radius, (list, tuple)) else [radius] * len(pts)
    out = [pts[0]]
    for i in range(1, len(pts) - 1):
        a, b, c = pts[i - 1], pts[i], pts[i + 1]
        u, w = a - b, c - b
        lu, lw = u.length, w.length
        angle = u.angle(w) if lu > 1e-6 and lw > 1e-6 else math.pi
        if radii[i] <= 0 or angle > math.pi - 0.02 or angle < 0.02:
            out.append(b)
            continue
        u, w = u / lu, w / lw
        reach = min(radii[i] / math.tan(angle / 2), lu * 0.49, lw * 0.49)
        r = reach * math.tan(angle / 2)
        center = b + (u + w).normalized() * (r / math.sin(angle / 2))
        v0, v1 = b + u * reach - center, b + w * reach - center
        turn = v0.rotation_difference(v1)
        axis, sweep = turn.to_axis_angle()
        for k in range(steps + 1):
            out.append(center + Quaternion(axis, sweep * k / steps) @ v0)
    out.append(pts[-1])
    return out


def helix(radius, length, turns, per_turn, flat=0.7):
    """Centre line of a coil spring along +Z from 0 to `length`, with closed end coils."""
    total = turns + 2 * flat
    count = max(8, int(total * per_turn))
    out = []
    for i in range(count + 1):
        turn = total * i / count
        z = length * min(1.0, max(0.0, (turn - flat) / turns))
        a = turn * math.tau
        out.append(Vector((radius * math.cos(a), radius * math.sin(a), z)))
    return out


def _thin(path, level):
    """Fewer points along a bent path for the lower levels; the ends stay."""
    if level == 0 or len(path) < 4:
        return path
    limit = (0, 14, 26, 45)[level]
    out = [path[0]]
    for i in range(1, len(path) - 1):
        a, b = path[i] - out[-1], path[i + 1] - path[i]
        if a.length > 1e-6 and b.length > 1e-6 and math.degrees(a.angle(b)) * 1.6 > limit:
            out.append(path[i])
    if len(out) == 1 and len(path) > 2:
        out.append(path[len(path) // 2])
    out.append(path[-1])
    return out


# ---------------------------------------------------------------------------------------------
# The collector


class Kit:
    def __init__(self):
        self.solids = [[] for _ in range(LEVELS)]  # per level: (slot, color, verts, tris, smoothing angle)

    def _add(self, level, verts, tris, slot, color, sym, matrix=None, limit=SMOOTH):
        v = np.asarray(verts, dtype=float).reshape(-1, 3)
        t = np.asarray(tris, dtype=np.int64).reshape(-1, 3)
        if matrix is not None:
            m = np.asarray(matrix, dtype=float)
            v = v @ m[:3, :3].T + m[:3, 3]
            if np.linalg.det(m[:3, :3]) < 0:
                t = t[:, ::-1]
        self.solids[level].append((slot, color, v, t, limit))
        if sym:
            self.solids[level].append((slot, color, v * (-1.0, 1.0, 1.0), t[:, ::-1], limit))

    @staticmethod
    def _seen(level, *sizes, slot=None):
        a, b = sorted(sizes, reverse=True)[:2]
        return slot in GLOWING or math.sqrt(max(a, 0) * max(b, 0)) >= DROP[level]

    def add(self, other, matrix=None):
        """Copies another kit into this one."""
        for level, solids in enumerate(other.solids):
            for slot, color, v, t, limit in solids:
                self._add(level, v, t, slot, color, False, matrix, limit)

    # --- plain solids ------------------------------------------------------------------------

    def box(self, at, size, slot, color=None, bevel=0.02, turn=None, sym=False):
        """Box with chamfered edges, turned by `turn` degrees around x, y and z."""
        m = np.eye(4)
        if turn is not None:
            m[:3, :3] = Euler([math.radians(a) for a in turn]).to_matrix()
        m[:3, 3] = at
        h = [s / 2 for s in size]
        for level in range(LEVELS):
            if not self._seen(level, *size, slot=slot):
                continue
            b = min(bevel, min(h) * 0.9)
            chamfer = b > 0 and (level == 0 or (level == 1 and b > 0.03))
            v, t = _chamfered_box(h, b) if chamfer else _plain_box(h)
            self._add(level, v, t, slot, color, sym, m)

    def lathe(self, profile, slot, at=(0, 0, 0), axis="Z", color=None, sides=24, sym=False, cap=True, far=False):
        """Turned part. `profile` is a list of (radius, height along the axis). `cap` closes the ends;
        "end" leaves the first one open, for parts that are sunk into something. `far` keeps a small one on the third level."""
        m = frame(at, axis)
        wide = 2 * max(r for r, _ in profile)
        tall = max(h for _, h in profile) - min(h for _, h in profile)
        for level in range(LEVELS):
            if not self._seen(level, wide, max(tall, wide * 0.5), slot=slot) and not (far and level < 3):
                continue
            n = max(5 if level > 1 else 6, round(_sides(sides, wide / 2) * ROUND[level]))
            if sides <= 6:
                n = sides
            prof = profile if level < 2 else _coarse(profile, 0.03 if level == 2 else 0.08)
            v, t = _turned(prof, n, cap)
            self._add(level, v, t, slot, color, sym, m, _round_limit(n) if sides > 6 else SMOOTH)

    def rod(self, a, b, r, slot, color=None, sides=16, r2=None, edge=0.0, sym=False):
        """Cylinder or cone between two points, with an optional chamfer at the rims."""
        a, b = Vector(a), Vector(b)
        length = (b - a).length
        r2 = r if r2 is None else r2
        e = min(edge, r * 0.6, length * 0.4)
        prof = [(r - e, 0), (r, e), (r2, length - e), (r2 - e, length)] if e > 0 else [(r, 0), (r2, length)]
        self.lathe(prof, slot, a, (b - a) / length, color, sides, sym)

    def ball(self, at, r, slot, color=None, sides=16, sym=False):
        n = max(4, sides // 2)
        self.lathe([(max(r * math.sin(math.pi * i / n), 0.0), -r * math.cos(math.pi * i / n)) for i in range(n + 1)],
                   slot, at, "Z", color, sides, sym)

    def bolts(self, spots, axis, r=0.045, slot="ZincAlloy", color=None, sym=False, washer=True):
        """Hex heads, each on a washer. `spots` are on the surface the heads stand on."""
        head = [(r, -0.02), (r, r * 0.95), (r * 0.8, r * 1.2)] if r > 0.027 else [(r, -0.02), (r, r * 1.1)]
        for at in spots:
            if washer:
                self.lathe([(r * 1.45, -0.02), (r * 1.45, r * 0.3)], slot, at, axis, color, 10, sym, "end")
            self.lathe(head, slot, at, axis, color, 6, sym, "end")

    def rivets(self, spots, axis, r=0.035, slot="ZincAlloy", color=None, sym=False):
        for at in spots:
            self.lathe([(r, -0.01), (r * 0.8, r * 0.5), (0, r * 0.8)], slot, at, axis, color, 7, sym, "end")

    def closed(self, slot, color, verts, faces, limit=35.0, shares=(1.0, 0.45, 0.2, 0.07)):
        """A ready made closed solid with convex faces; the lower levels are simplified from it."""
        span = np.ptp(np.asarray(verts), axis=0)
        tris = [(f[0], f[i], f[i + 1]) for f in faces for i in range(1, len(f) - 1)]
        for level in range(LEVELS):
            if self._seen(level, *span):
                v, t = (verts, tris) if level == 0 else simplify(verts, tris, max(12, len(tris) * shares[level]))
                self._add(level, v, t, slot, color, False, limit=limit)

    # --- shapes along paths ----------------------------------------------------------------------

    def tube(self, points, r, slot, color=None, sides=12, radius=0.0, steps=5, sym=False, closed=False, r_end=None, far=False):
        """Round bar through `points`; corners are bent with `radius`. `far` keeps a thin one on the third level."""
        path = bend(points, radius, steps) if radius else [Vector(p) for p in points]
        span = sum((b - a).length for a, b in zip(path, path[1:]))
        for level in range(LEVELS):
            if not self._seen(level, 2 * r, span) and not (far and level < 3):
                continue
            n = max(3 if r < 0.06 and level > 1 else 4, round(_sides(sides, r) * ROUND[level]))
            v, t = _swept(path if closed else _thin(path, level), r, n, closed, r_end)
            self._add(level, v, t, slot, color, sym, limit=_round_limit(n))

    def spring(self, a, b, radius, wire, turns, slot, color=None, sides=6, sym=False, per_turn=12):
        """Coil spring from `a` to `b`; far away it becomes a slim column that covers as much of the picture."""
        a, b = Vector(a), Vector(b)
        m = frame(a, b - a)
        length = (b - a).length
        for level in range(LEVELS):
            if level < 2 or (level == 2 and self._seen(level, 2 * radius, length)):
                n = sides if level == 0 else 3
                path = helix(radius, length, turns, (per_turn, 7, 5)[level])
                v, t = _swept(path, wire, n)
            else:
                n = 5
                v, t = _turned([(radius * 0.75, 0), (radius * 0.75, length)], n, True)
            self._add(level, v, t, slot, color, sym, m, _round_limit(n))

    def ribbon(self, points, width, thick, slot, color=None, across="X", radius=0.0, sym=False):
        """Flat strap through `points`, `width` wide along the axis `across`."""
        path = bend(points, radius, 4) if radius else [Vector(p) for p in points]
        side = direction(across)
        span = sum((b - a).length for a, b in zip(path, path[1:]))
        for level in range(LEVELS):
            if not self._seen(level, width, span):
                continue
            line = _thin(path, level)
            rings = []
            for i, p in enumerate(line):
                along = (line[min(i + 1, len(line) - 1)] - line[max(i - 1, 0)]).normalized()
                up = along.cross(side).normalized() * thick / 2
                half = side * width / 2
                rings.append([p - half - up, p + half - up, p + half + up, p - half + up])
            v, t = _skinned(rings)
            self._add(level, v, t, slot, color, sym)

    # --- plates ------------------------------------------------------------------------------

    def plate(self, outline, thick, slot, at=(0, 0, 0), u="Y", v="Z", color=None, bevel=0.012, sym=False, holes=()):
        """Flat plate with chamfered edges, centred on its plane. `outline` is 2D points along the directions `u`
        and `v` from `at`; `holes` are outlines too."""
        u, v = direction(u), direction(v)
        m = np.eye(4)
        m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = u, v, u.cross(v), at
        us, vs = [p[0] for p in outline], [p[1] for p in outline]
        size = (max(us) - min(us), max(vs) - min(vs))
        if _area(outline) < 0:
            outline = outline[::-1]
        holes = [h if _area(h) < 0 else h[::-1] for h in holes]
        for level in range(LEVELS):
            if not self._seen(level, *size):
                continue
            chamfer = bevel if level == 0 and bevel < thick / 2 else 0
            verts, tris = _slab(outline, holes if level < 2 else [], thick, chamfer)
            self._add(level, verts, tris, slot, color, sym, m)

    def loft(self, rings, slot, color=None, sym=False, size=None):
        """Skins closed rings (lists of points, same count) and closes both ends."""
        pts = np.array([[tuple(p) for p in ring] for ring in rings])
        span = np.ptp(pts.reshape(-1, 3), axis=0) if size is None else size
        for level in range(LEVELS):
            if not self._seen(level, *span):
                continue
            step = (1, 1, 2, 3)[level]
            ring_step = step if len(rings[0]) >= 12 else 1
            keep = sorted(set(list(range(0, len(rings), step)) + [len(rings) - 1]))
            v, t = _skinned([rings[i][::ring_step] for i in keep])
            self._add(level, v, t, slot, color, sym)

    def triangles(self, level=0):
        return sum(len(solid[3]) for solid in self.solids[level])

    def pieces(self):
        """One `Piece` per material."""
        keys = []
        for solids in self.solids:
            keys.extend((solid[0], solid[1]) for solid in solids if (solid[0], solid[1]) not in keys)
        out = []
        for key in keys:
            piece = Piece(*key)
            for solids in self.solids:
                vs, ts, ns, base = [], [], [], 0
                for slot, color, v, t, limit in solids:
                    if (slot, color) == key:
                        v, t = _clean(v, t)
                        vs.append(v)
                        ts.append(t + base)
                        ns.append(soft_normals(v, t, limit))
                        base += len(v)
                if vs:
                    piece.levels.append((np.concatenate(vs), np.concatenate(ts), np.concatenate(ns)))
                else:
                    piece.levels.append((np.zeros((0, 3)), np.zeros((0, 3), dtype=np.int64), np.zeros((0, 3, 3))))
            out.append(piece)
        return out


# ---------------------------------------------------------------------------------------------
# Raw shapes: (vertices, triangles) with outward winding


def _area(poly):
    return 0.5 * sum(poly[i - 1][0] * p[1] - p[0] * poly[i - 1][1] for i, p in enumerate(poly))


def _plain_box(h):
    v = [(sx * h[0], sy * h[1], sz * h[2]) for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
    quads = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    return v, [t for a, b, c, d in quads for t in ((a, b, c), (a, c, d))]


def _chamfered_box(h, b):
    signs = [(sx, sy, sz) for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
    index = {s: i for i, s in enumerate(signs)}
    v = []
    for s in signs:
        for face in range(3):
            v.append([s[k] * (h[k] if k == face else h[k] - b) for k in range(3)])
    at = lambda s, face: index[tuple(s)] * 3 + face  # noqa: E731
    polys = [[at(s, 0), at(s, 1), at(s, 2)] for s in signs]
    for face in range(3):
        u, w = (face + 1) % 3, (face + 2) % 3
        for sign in (-1, 1):
            ring = []
            for a, c in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                s = [0, 0, 0]
                s[face], s[u], s[w] = sign, a, c
                ring.append(at(s, face))
            polys.append(ring)
        for a in (-1, 1):
            for c in (-1, 1):
                s0, s1 = [0, 0, 0], [0, 0, 0]
                s0[face], s0[u], s0[w] = -1, a, c
                s1[face], s1[u], s1[w] = 1, a, c
                polys.append([at(s0, u), at(s1, u), at(s1, w), at(s0, w)])
    pts = np.array(v)
    tris = []
    for poly in polys:
        for i in range(1, len(poly) - 1):
            t = (poly[0], poly[i], poly[i + 1])
            n = np.cross(pts[t[1]] - pts[t[0]], pts[t[2]] - pts[t[0]])
            tris.append(t if n @ pts[list(poly)].mean(axis=0) > 0 else (t[0], t[2], t[1]))
    return v, tris


def _turned(profile, sides, cap):
    v, rings = [], []
    for r, h in profile:
        if r < 1e-5:
            rings.append([len(v)])
            v.append((0, 0, h))
        else:
            rings.append(list(range(len(v), len(v) + sides)))
            v.extend((r * math.cos(math.tau * i / sides), r * math.sin(math.tau * i / sides), h) for i in range(sides))
    tris = []
    for a, b in zip(rings, rings[1:]):
        for i in range(sides):
            j = (i + 1) % sides
            if len(a) > 1 and len(b) > 1:
                tris += [(a[i], a[j], b[j]), (a[i], b[j], b[i])]
            elif len(a) > 1:
                tris.append((a[i], a[j], b[0]))
            elif len(b) > 1:
                tris.append((a[0], b[j], b[i]))
    if cap:
        for ring, up in ((rings[0], False), (rings[-1], True))[1 if cap == "end" else 0:]:
            for i in range(1, len(ring) - 1):
                tris.append((ring[0], ring[i], ring[i + 1]) if up else (ring[0], ring[i + 1], ring[i]))
    # A profile that runs downwards is wound the other way round.
    area = sum((a[0] + b[0]) * (b[1] - a[1]) for a, b in zip(profile, profile[1:]))
    return v, tris if area >= 0 else [t[::-1] for t in tris]


def _swept(path, r, sides, closed=False, r_end=None):
    count = len(path)
    normal = None
    v = []
    for i, p in enumerate(path):
        back = path[i - 1] if i or closed else p
        ahead = path[(i + 1) % count] if i < count - 1 or closed else p
        along = (ahead - back).normalized()
        if normal is None:
            normal = along.orthogonal().normalized()
        normal = (normal - along * normal.dot(along))
        normal = normal.normalized() if normal.length > 1e-6 else along.orthogonal().normalized()
        side = along.cross(normal)
        rad = r if r_end is None else r + (r_end - r) * i / (count - 1)
        # Widen the ring in tight corners so that the tube keeps its thickness.
        if 0 < i < count - 1:
            half = (p - path[i - 1]).angle(path[i + 1] - p, 0.0) / 2
            stretch = min(1.0 / max(math.cos(half), 0.5), 1.6)
            miter = ((path[i + 1] - p).normalized() - (p - path[i - 1]).normalized())
            miter = miter.normalized() if miter.length > 1e-6 else None
        else:
            stretch, miter = 1.0, None
        for k in range(sides):
            a = math.tau * k / sides
            d = (normal * math.cos(a) + side * math.sin(a)) * rad
            if miter is not None:
                d += miter * d.dot(miter) * (stretch - 1)
            v.append(p + d)
    tris = []
    for i in range(count if closed else count - 1):
        a, b = i * sides, ((i + 1) % count) * sides
        for k in range(sides):
            j = (k + 1) % sides
            tris += [(a + k, a + j, b + j), (a + k, b + j, b + k)]
    if not closed:
        last = (count - 1) * sides
        for k in range(1, sides - 1):
            tris += [(0, k + 1, k), (last, last + k, last + k + 1)]
    return [tuple(p) for p in v], tris


def _skinned(rings):
    n = len(rings[0])
    pts = [Vector(p) for ring in rings for p in ring]
    tris = []
    for i in range(len(rings) - 1):
        a, b = i * n, (i + 1) * n
        for k in range(n):
            j = (k + 1) % n
            tris += [(a + k, a + j, b + j), (a + k, b + j, b + k)]
    # The tessellator does not promise a winding, so every cap triangle is turned to match its ring.
    for base, facing in ((0, -1), ((len(rings) - 1) * n, 1)):
        ring = pts[base:base + n]
        around = sum((ring[k - 1].cross(ring[k]) for k in range(n)), Vector())
        for a, b, c in tessellate_polygon([ring]):
            if (ring[b] - ring[a]).cross(ring[c] - ring[a]).dot(around) * facing < 0:
                b, c = c, b
            tris.append((base + a, base + b, base + c))
    volume = sum(pts[a].dot(pts[b].cross(pts[c])) for a, b, c in tris)
    return [tuple(p) for p in pts], tris if volume > 0 else [t[::-1] for t in tris]


def _slab(outline, holes, thick, chamfer):
    loops = [list(outline)] + [list(h) for h in holes]
    h = thick / 2
    v, tris = [], []
    top, bottom = [], []
    for index, loop in enumerate(loops):
        n = len(loop)
        shrunk = inset(loop, chamfer if index == 0 else -chamfer) if chamfer else loop
        layers = [(shrunk, -h), (loop, -h + chamfer), (loop, h - chamfer), (shrunk, h)] if chamfer else [(loop, -h), (loop, h)]
        base = len(v)
        for pts, z in layers:
            v.extend((p[0], p[1], z) for p in pts)
        for layer in range(len(layers) - 1):
            a, b = base + layer * n, base + (layer + 1) * n
            for k in range(n):
                j = (k + 1) % n
                tris += [(a + k, a + j, b + j), (a + k, b + j, b + k)]
        bottom.append((base, shrunk))
        top.append((base + (len(layers) - 1) * n, shrunk))
    lookup = [i for base, pts in top for i in range(base, base + len(pts))]
    drop = [i for base, pts in bottom for i in range(base, base + len(pts))]
    for a, b, c in tessellate_polygon([[Vector((p[0], p[1], 0)) for p in pts] for _, pts in top]):
        pa, pb, pc = (Vector(v[lookup[i]]) for i in (a, b, c))
        if (pb - pa).cross(pc - pa).z < 0:
            b, c = c, b
        tris.append((lookup[a], lookup[b], lookup[c]))
        tris.append((drop[a], drop[c], drop[b]))
    return v, tris


def _coarse(profile, limit):
    out = [profile[0]]
    for p in profile[1:-1]:
        if math.dist(p, out[-1]) > limit:
            out.append(p)
    out.append(profile[-1])
    return out


def _sides(wanted, r):
    """How many sides a round part of radius `r` gets on the finest level, at most `wanted`."""
    if wanted <= 6:
        return wanted
    return min(wanted, max(6, math.ceil(math.pi / math.acos(max(1 - ROUNDNESS / max(r, 1e-6), 0.0)))))


def _round_limit(sides):
    """Smoothing angle that makes a prism with that many sides shade like a round bar, with sharp ends."""
    return max(SMOOTH, min(360.0 / sides + 4.0, 125.0))


def _clean(v, t):
    """Drops triangles without area."""
    n = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    return v, t[(n * n).sum(axis=1) > 1e-14]


def soft_normals(v, t, angle=SMOOTH):
    """Corner normals: the area-weighted mean of the faces around a vertex that are not too steep to each
    other. Big faces win, so flat sides stay flat and chamfers shade as roundings."""
    cross = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    area = np.linalg.norm(cross, axis=1)
    face = cross / np.maximum(area, 1e-15)[:, None]
    corner_vertex = t.reshape(-1)
    corner_face = np.repeat(np.arange(len(t)), 3)
    order = np.argsort(corner_vertex, kind="stable")
    sorted_vertex = corner_vertex[order]
    start = np.searchsorted(sorted_vertex, sorted_vertex, side="left")
    count = np.searchsorted(sorted_vertex, sorted_vertex, side="right") - start
    left = np.repeat(np.arange(len(order)), count)
    first = np.repeat(np.cumsum(count) - count, count)
    right = np.repeat(start, count) + np.arange(len(left)) - first
    fa, fb = corner_face[order[left]], corner_face[order[right]]
    close = (face[fa] * face[fb]).sum(axis=1) > math.cos(math.radians(angle))
    total = np.zeros((len(order), 3))
    np.add.at(total, order[left[close]], cross[fb[close]])
    total /= np.maximum(np.linalg.norm(total, axis=1, keepdims=True), 1e-15)
    return total.reshape(-1, 3, 3)
