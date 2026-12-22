# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Pressed sheets: panels that follow a smooth surface, with thickness, rolled rims, holes, stamped ribs and
dimples, and printed areas.

This is how the tin and the armour plates of the tanks are made. A surface is a function of two numbers
(u, v), as close to centimetres along the sheet as possible. A panel is an outline in these numbers. Its inside
is filled with triangles that have edges along every rib and every print border, so that the stamping is
crisp and the printing needs no texture. All normals come from the surface function.
"""

import math

import numpy as np
from mathutils import Matrix, Vector

from tank_geo import Piece, unit
from tank_loops import (
    around, borders, ccw, distance, fill, inside, leaks, move_loop, refine, refine_loop, signed_area,
)

# ---------------------------------------------------------------------------------------------
# Curves


class Curve:
    """A smooth curve by arc length, in any number of dimensions. Goes on straight beyond both ends."""

    STEP = 0.01
    PAD = 400

    def __init__(self, points, soft=0.0):
        p = np.asarray(points, dtype=float)
        self.length, p = self._even(p)
        if soft > 0:
            # Rounding the change of curvature: highlights then run across a bend without a kink.
            reach = int(3 * soft / self.STEP)
            kernel = np.exp(-0.5 * (np.arange(-reach, reach + 1) * self.STEP / soft) ** 2)
            kernel /= kernel.sum()
            wide = self._pad(p, reach)
            p = np.stack([np.convolve(wide[:, k], kernel, mode="valid") for k in range(p.shape[1])], axis=1)
            self.length, p = self._even(p)
        self.step = self.length / (len(p) - 1)
        self.points = self._pad(p, self.PAD)

    @classmethod
    def _even(cls, p):
        s = np.concatenate(([0.0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))))
        keep = np.concatenate(([True], np.diff(s) > 1e-9))
        s, p = s[keep], p[keep]
        count = max(8, int(s[-1] / cls.STEP)) + 1
        t = np.linspace(0.0, s[-1], count)
        return float(s[-1]), np.stack([np.interp(t, s, p[:, k]) for k in range(p.shape[1])], axis=1)

    @staticmethod
    def _pad(p, n):
        k = np.arange(1, n + 1)[:, None]
        return np.concatenate((p[0] - (p[1] - p[0]) * k[::-1], p, p[-1] + (p[-1] - p[-2]) * k))

    def at(self, s):
        """Points at arc lengths `s`."""
        x = np.asarray(s, dtype=float) / self.step + self.PAD
        x = np.clip(x, 1.0, len(self.points) - 3.0)
        i = np.floor(x).astype(int)
        f = (x - i)[..., None]
        a, b, c, d = (self.points[i + k] for k in (-1, 0, 1, 2))
        return 0.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f**2 + (3 * b - a - 3 * c + d) * f**3)

    def tangent(self, s):
        return unit(self.at(np.asarray(s) + 0.01) - self.at(np.asarray(s) - 0.01))

    def find(self, axis, value, near=0.5):
        """Arc length where a coordinate passes `value`, the crossing closest to the share `near`."""
        c = self.points[self.PAD : len(self.points) - self.PAD, axis] - value
        hits = np.nonzero(np.sign(c[:-1]) != np.sign(c[1:]))[0]
        if len(hits) == 0:
            raise ValueError(f"curve never reaches {value} on axis {axis}")
        i = min(hits, key=lambda k: abs(k / len(c) - near))
        return float((i + c[i] / (c[i] - c[i + 1])) * self.step)


def natural_spline(points, per=60):
    """Dense points of a curve that runs through all `points` with continuous curvature."""
    p = np.asarray(points, dtype=float)
    n = len(p)
    h = np.sqrt(np.linalg.norm(np.diff(p, axis=0), axis=1))
    a = np.zeros((n, n))
    rhs = np.zeros_like(p)
    a[0, 0] = a[-1, -1] = 1.0
    for i in range(1, n - 1):
        a[i, i - 1], a[i, i], a[i, i + 1] = h[i - 1], 2 * (h[i - 1] + h[i]), h[i]
        rhs[i] = 6 * ((p[i + 1] - p[i]) / h[i] - (p[i] - p[i - 1]) / h[i - 1])
    m = np.linalg.solve(a, rhs)
    out = []
    for i in range(n - 1):
        t = np.linspace(0.0, h[i], per, endpoint=i == n - 2)[:, None]
        u = h[i] - t
        out.append(
            (m[i] * u**3 + m[i + 1] * t**3) / (6 * h[i])
            + (p[i] / h[i] - m[i] * h[i] / 6) * u
            + (p[i + 1] / h[i] - m[i + 1] * h[i] / 6) * t
        )
    return np.concatenate(out)


# ---------------------------------------------------------------------------------------------
# Surfaces


class Surf:
    """A surface from a function that takes arrays u, v and returns n x 3 points. `flip` turns the outside."""

    EPS = 2e-3

    def __init__(self, fn, flip=False):
        self.fn = fn
        self.flip = flip

    def at(self, uv):
        uv = np.asarray(uv, dtype=float).reshape(-1, 2)
        return self.fn(uv[:, 0], uv[:, 1])

    def frame(self, uv):
        """Points, both tangents and the outward normals."""
        uv = np.asarray(uv, dtype=float).reshape(-1, 2)
        e = self.EPS
        u, v = uv[:, 0], uv[:, 1]
        pu = (self.fn(u + e, v) - self.fn(u - e, v)) / (2 * e)
        pv = (self.fn(u, v + e) - self.fn(u, v - e)) / (2 * e)
        n = unit(np.cross(pu, pv))
        return self.fn(u, v), pu, pv, -n if self.flip else n

    def matrix(self, u, v, lift=0.0, spin=0.0):
        """Placing on the surface: local +Z outward, local +Y along growing v."""
        p, _, pv, n = self.frame([(u, v)])
        z = Vector(n[0])
        y = Vector(pv[0])
        y = (y - z * y.dot(z)).normalized()
        m = Matrix((y.cross(z), y, z)).transposed().to_4x4()
        m.translation = Vector(p[0]) + z * lift
        return m @ Matrix.Rotation(math.radians(spin), 4, "Z") if spin else m

    def scale(self, u, v):
        """Centimetres per unit of u and of v at a point."""
        _, pu, pv, _ = self.frame([(u, v)])
        return float(np.linalg.norm(pu[0])), float(np.linalg.norm(pv[0]))

    def path(self, uv, spacing, ends=True, lift=0.0, spin=0.0, closed=False):
        """Evenly spaced placings along a line on the surface. The spacing is stretched to fit."""
        uv = np.asarray(uv, dtype=float)
        if closed:
            uv = np.concatenate((uv, uv[:1]))
        fine = refine(uv, 0.03)
        p = self.at(fine)
        s = np.concatenate(([0.0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))))
        count = max(1, round(s[-1] / spacing))
        t = np.linspace(0.0, s[-1], count + 1)
        if closed:
            t = t[:-1]
        elif not ends:
            t = (t[1:] + t[:-1]) / 2
        return [self.matrix(np.interp(x, s, fine[:, 0]), np.interp(x, s, fine[:, 1]), lift, spin) for x in t]

    def line(self, uv, step=0.05, lift=0.0):
        """A line on the surface as points in space."""
        fine = refine(np.asarray(uv, dtype=float), step)
        p, _, _, n = self.frame(fine)
        return p + n * lift


def plane(origin, u_axis, v_axis):
    """A flat surface through `origin`. The outside is u_axis x v_axis."""
    o = np.asarray(origin, dtype=float)
    a, b = (np.asarray(x, dtype=float) / np.linalg.norm(x) for x in (u_axis, v_axis))
    return Surf(lambda u, v: o + np.multiply.outer(u, a) + np.multiply.outer(v, b))


# ---------------------------------------------------------------------------------------------
# Stamping and printing. Every feature gives lines the triangles must follow, and a height.


class Rib:
    """A pressed ridge along a line, `half` wide on each side and `height` tall (negative: a groove)."""

    def __init__(self, points, half, height, closed=False, step=0.25, shares=(0.33, 0.66, 1.0)):
        self.line = refine_loop(points, step) if closed else refine(points, step)
        self.half, self.rise, self.closed, self.shares = half, height, closed, shares

    def lines(self):
        yield self.line, self.closed
        for share in self.shares:
            yield from around(self.line, self.half * share, self.closed)

    def height(self, uv):
        d, _, _ = distance(uv, self.line, self.closed)
        return np.where(d < self.half, self.rise * 0.5 * (1 + np.cos(np.pi * np.minimum(d / self.half, 1.0))), 0.0)


class Dimple:
    """A round dent (or a knob, if `depth` is negative). `scale` is `Surf.scale` where the surface is stretched."""

    def __init__(self, center, radius, depth, sides=10, scale=(1.0, 1.0), shares=(0.4, 0.75, 1.0)):
        self.center = np.asarray(center, dtype=float)
        self.radius, self.depth, self.sides, self.shares = radius, depth, sides, shares
        self.scale = np.asarray(scale, dtype=float)

    def lines(self):
        for k, share in enumerate(self.shares):
            a = math.tau * (np.arange(self.sides) + 0.5 * (k % 2)) / self.sides
            ring = np.stack((np.cos(a), np.sin(a)), axis=1) * self.radius * share / self.scale
            yield self.center + ring, True
        yield self.center[None], False

    def height(self, uv):
        d = np.linalg.norm((uv - self.center) * self.scale, axis=1) / self.radius
        return np.where(d < 1, -self.depth * np.maximum(1 - d**2, 0) ** 1.5, 0.0)


class Plateau:
    """An area pressed up (or down) by `height`, with a soft edge of width `ramp` inside its outline."""

    def __init__(self, outline, height, ramp=0.06, step=0.25, shares=(0.0, 0.3, 0.7, 1.0)):
        self.outline = refine_loop(ccw(outline), step)
        self.rise, self.ramp, self.shares = height, ramp, shares

    def lines(self):
        for share in self.shares:
            yield move_loop(self.outline, self.ramp * share), True

    def height(self, uv):
        d, _, _ = distance(uv, self.outline, True)
        t = np.where(inside(uv, self.outline), np.minimum(d / self.ramp, 1.0), 0.0)
        return self.rise * t * t * (3 - 2 * t)


class Print:
    """An area in another colour, flush with the sheet, like the printing on a tin toy."""

    def __init__(self, outline, slot="TrimPaint", holes=(), step=0.4):
        self.slot = slot
        self.loops = [refine_loop(ccw(outline), step)] + [refine_loop(ccw(h), step) for h in holes]

    def lines(self):
        for loop in self.loops:
            yield loop, True

    def covers(self, uv):
        hit = inside(uv, self.loops[0])
        for hole in self.loops[1:]:
            hit &= ~inside(uv, hole)
        return hit


def pinline(outline, inset, width, slot="TrimPaint"):
    """A thin printed line that runs along the inside of an outline."""
    outer = move_loop(ccw(outline), inset)
    return Print(outer, slot, holes=[move_loop(outer, width)])


# ---------------------------------------------------------------------------------------------
# The panel


def _inset(surf, loop, d):
    """The loop moved into the material by `d` centimetres along the surface."""
    _, pu, pv, n = surf.frame(loop)
    sign = np.sign((np.cross(pu, pv) * n).sum(axis=1))[:, None]
    step = np.roll(loop, -1, axis=0) - loop
    ahead = unit(pu * step[:, :1] + pv * step[:, 1:])
    behind = np.roll(ahead, 1, axis=0)
    n1, n2 = np.cross(n, behind) * sign, np.cross(n, ahead) * sign
    middle = unit(n1 + n2)
    move = middle * (d / np.clip((middle * n1).sum(axis=1), 0.4, 1.0))[:, None]
    e, f, g = (pu * pu).sum(1), (pu * pv).sum(1), (pv * pv).sum(1)
    a, b = (pu * move).sum(1), (pv * move).sum(1)
    det = e * g - f * f
    return loop + np.stack(((g * a - f * b) / det, (e * b - f * a) / det), axis=1)


LONGEST = 0.7  # Dents move vertices, so even a flat sheet has one every few millimetres.


def _thin(surf, line, closed, off=0.0015, bend=0.2):
    """Leaves out points of a line where the surface is straight anyway. They would only cost triangles."""
    p, _, _, n = surf.frame(line)
    count = len(line)
    end = count if closed else count - 1
    keep, i = [0], 0
    while i < end:
        j = i + 1
        while j < end:
            k = (j + 1) % count
            chord, flat = p[k] - p[i], line[k] - line[i]
            size, length = float(np.linalg.norm(chord)), float(np.linalg.norm(flat))
            if not 1e-6 < size <= LONGEST or n[i] @ n[k] < math.cos(bend):
                break
            between = np.arange(i + 1, j + 1)
            away = np.linalg.norm(np.cross(p[between] - p[i], chord), axis=1).max() / size
            to = line[between] - line[i]
            if away > off or np.abs(to[:, 0] * flat[1] - to[:, 1] * flat[0]).max() / length > 3 * off:
                break
            j += 1
        i = j
        if i < count:
            keep.append(i)
    return line[keep]


def panel(
    surf, outline, thick=0.07, r=0.03, holes=(), feats=(), prints=(), grid=None, slot="BodyPaint", inner=None,
    edge=None, steps=2, lift=0.0,
):
    """A sheet over `surf` inside `outline` (points in u, v): a list of (slot, Piece).

    `thick` is measured inward, `r` rounds the rims, `holes` are outlines too. `grid` is the distance of the
    vertices inside (a number, or two lists of u and v), needed where the surface bends. `edge` is the longest
    step along the rims. `inner` is the slot of the back side. `lift` moves the sheet outward. `steps` is the
    number of facets of the rounded front edge; the back edge gets one, nobody looks there."""
    if edge is None:
        edge = grid if isinstance(grid, (int, float)) else None
    rims = [ccw(outline)] + [ccw(h)[::-1] for h in holes]
    if edge:
        rims = [_thin(surf, refine_loop(rim, edge), True) for rim in rims]
    r = min(r, 0.6 * thick)
    insets = [_inset(surf, rim, r) for rim in rims]

    free, slack = None, 0.0
    if grid is not None:
        low, high = insets[0].min(axis=0), insets[0].max(axis=0)
        if isinstance(grid, (int, float)):
            count = np.maximum(np.ceil((high - low) / (grid, grid * 0.866)).astype(int), 1)
            us, vs = (np.linspace(low[k], high[k], count[k] + 1) for k in range(2))
            mesh = np.stack(np.meshgrid(us, vs, indexing="ij"), axis=2)
            mesh[:, 1::2, 0] += 0.5 * (us[1] - us[0])
            slack = 0.45 * grid
        else:
            us, vs = (np.asarray(g, dtype=float) for g in grid)
            mesh = np.stack(np.meshgrid(us, vs, indexing="ij"), axis=2)
            slack = 0.3 * min(np.diff(us).min(), np.diff(vs).min())
        free = mesh.reshape(-1, 2)
        free = free[inside(free, insets[0])]
        for hole in insets[1:]:
            free = free[~inside(free, hole)]
        for rim in insets:  # a vertex right on a rim would split its edge on one side of the sheet only
            if len(free):
                free = free[distance(free, rim, True)[0] > 0.4 * slack]

    lines = [(_thin(surf, line, closed) if len(line) > 3 else line, closed) for f in list(feats) + list(prints) for line, closed in f.lines()]
    uv, tris, _ = fill(insets, lines, free, slack)

    def height(at):
        h = np.zeros(len(at))
        for f in feats:
            part = f.height(at)
            h = np.where(np.abs(part) > np.abs(h), part, h)
        return h

    base, pu, pv, normal = surf.frame(uv)
    top, top_n = base + normal * lift, normal
    if feats:
        rise = height(uv)
        if rise.min() < 0.01 - thick:
            raise ValueError("a dent as deep as the sheet is thick: its flat back would show through")
        eps = 1e-3
        hu = (height(uv + (eps, 0)) - height(uv - (eps, 0))) / (2 * eps)
        hv = (height(uv + (0, eps)) - height(uv - (0, eps))) / (2 * eps)
        e, f, g = (pu * pu).sum(1), (pu * pv).sum(1), (pv * pv).sum(1)
        det = e * g - f * f
        slope = pu * ((g * hu - f * hv) / det)[:, None] + pv * ((e * hv - f * hu) / det)[:, None]
        top = top + normal * rise[:, None]
        top_n = unit(normal - slope)

    # The outside of the surface decides which way round the triangles go.
    turned = float((np.cross(pu, pv) * normal).sum(axis=1).mean()) < 0
    region = np.zeros(len(tris), dtype=int)
    slots = [slot]
    middle = uv[tris].mean(axis=1)
    for p in prints:
        if p.slot not in slots:
            slots.append(p.slot)
        region[p.covers(middle)] = slots.index(p.slot)

    verts, normals, faces, face_slot = [top], [top_n], tris.tolist(), region.tolist()
    total = len(top)
    back = min(r, thick - r)
    share = back / r
    profile = [(math.sin(a), -r * (1 - math.cos(a)), a) for a in np.linspace(0, math.pi / 2, steps + 1)[1:]]
    if thick - r - back > 1e-4:
        profile.append((1.0, -(thick - back), math.pi / 2))
    for a in np.linspace(math.pi / 2, math.pi, max(1, steps // 2) + 1)[1:]:
        profile.append((1 - share * (1 - math.sin(a)), -thick + back * (1 + math.cos(a)), a))

    back_loops, back_ids = [], []
    lines_in = [np.asarray(i) for i in insets]
    for walk, used in borders(tris):
        here = uv[walk]
        if abs(signed_area(here)) < 1e-5:
            continue
        found = [distance(here, line, True) for line in lines_in]
        which = int(np.argmin([f[0].max() for f in found]))
        _, index, t = found[which]
        rim = rims[which]
        out_uv = rim[index] + (rim[(index + 1) % len(rim)] - rim[index]) * t[:, None]
        flat = base[walk] + normal[walk] * lift
        away = surf.at(out_uv) + normal[walk] * lift - flat
        direction = unit(away)
        previous = np.asarray(walk)
        count = len(walk)
        for reach, depth, a in profile:
            verts.append(flat + away * reach + normal[walk] * depth)
            normals.append(normal[walk] * math.cos(a) + direction * math.sin(a))
            ring = total + np.arange(count)
            total += count
            for i in range(count):
                j = (i + 1) % count
                faces.append([previous[j], previous[i], ring[i], ring[j]])
                face_slot.append(int(region[used[i]]))
            previous = ring
        back_loops.append(here + (out_uv - here) * profile[-1][0])
        back_ids.append(previous)

    # Back side: only the rims and, where the sheet bends, a few points inside.
    order = max(range(len(back_loops)), key=lambda k: abs(signed_area(back_loops[k])))
    back_loops.insert(0, back_loops.pop(order))
    back_ids.insert(0, back_ids.pop(order))
    coarse = None if free is None else free[:: 2]
    buv, btris, source = fill(back_loops, [], coarse, slack)
    ids = np.concatenate(back_ids)
    bp, _, _, bn = surf.frame(buv)
    remap = np.empty(len(buv), dtype=int)
    extra_v, extra_n = [], []
    for i, origin in enumerate(source):
        rim_vertex = next((k for k in origin if k < len(ids)), None)
        if rim_vertex is not None:
            remap[i] = ids[rim_vertex]
        else:
            remap[i] = total + len(extra_v)
            extra_v.append(bp[i] + bn[i] * (lift - thick))
            extra_n.append(-bn[i])
    if extra_v:
        verts.append(np.array(extra_v))
        normals.append(np.array(extra_n))
    faces += remap[btris][:, ::-1].tolist()
    if inner and inner not in slots:
        slots.append(inner)
    face_slot += [slots.index(inner or slot)] * len(btris)

    verts, normals = np.concatenate(verts), np.concatenate(normals)
    torn = leaks(faces, verts)
    if torn:
        print(f"  WARNING: a {slot} sheet around {np.round(verts.mean(axis=0), 2)} has {torn} open edges")
    out = []
    face_slot = np.asarray(face_slot)
    for k, name in enumerate(slots):
        mine = [faces[i] for i in np.nonzero(face_slot == k)[0]]
        if turned:
            mine = [f[::-1] for f in mine]
        mine = [g for g in (list(dict.fromkeys(f)) for f in mine) if len(g) > 2]
        if not mine:
            continue
        sizes = np.fromiter((len(f) for f in mine), dtype=np.int64, count=len(mine))
        loops = np.fromiter((i for f in mine for i in f), dtype=np.int64, count=int(sizes.sum()))
        used, inverse = np.unique(loops, return_inverse=True)
        out.append((name, Piece(verts[used], inverse, sizes, normals[loops])))
    return out
