# SPDX-FileCopyrightText: 2026 Mannsion/HMKGames
# SPDX-License-Identifier: GPL-3.0-or-later

"""Smooth master surfaces and the panels that are cut out of them.

A `Skin` is a cubic B-spline surface over a grid of control points: rows run along the vehicle (u), columns
around its cross-section (v). Row 2, column 5 is the place (u=2, v=5), so panel outlines are written in
grid numbers. `panel` cuts a sheet with thickness, rounded lips and openings out of a skin; every point of it
gets the exact normal of the surface, so panels next to each other reflect like one body.
"""

import math

import numpy as np

from .curve import Outline, Q, arc, outline, unit
from .piece import Group, Piece, facing, grid, group, make, merge, triangulate, tube, _pad


def _basis(t):
    # Products, not powers: numpy's vectorised power warns about invalid values for perfectly good numbers.
    r, t2 = 1 - t, t * t
    t3 = t2 * t
    w = np.stack([r * r * r, 3 * t3 - 6 * t2 + 4, -3 * t3 + 3 * t2 + 3 * t + 1, t3], -1) / 6
    d = np.stack([-r * r, 3 * t2 - 4 * t, -3 * t2 + 2 * t + 1, t2], -1) / 2
    return w, d


class Skin:
    def __init__(self, control, inside, loop_u=False, loop_v=False, through=False):
        """`control` is a grid (rows, columns, 3); `inside` is a point behind the surface: normals point away from it."""
        g = np.asarray(control, float)
        self.loop = (loop_u, loop_v)
        if through:
            g = self._solve(self._solve(g, 0, loop_u), 1, loop_v)
        self.shape = g.shape[:2]
        self.g = self._pad(self._pad(g, 0, loop_u), 1, loop_v)
        self.sign = 1.0
        u, v = np.meshgrid(np.linspace(0, self.shape[0] - 1, 9), np.linspace(0, self.shape[1] - 1, 9), indexing="ij")
        p, _, _, n = self.all(u, v)
        if np.sum((p - np.asarray(inside, float)) * n) < 0:
            self.sign = -1.0

    @staticmethod
    def _pad(g, axis, loop):
        g = np.moveaxis(g, axis, 0)
        if loop:
            g = np.concatenate([g[-1:], g, g[:2]])
        else:
            g = np.concatenate([2 * g[:1] - g[1:2], g, 2 * g[-1:] - g[-2:-1]])
        return np.moveaxis(g, 0, axis)

    @staticmethod
    def _solve(g, axis, loop):
        """Control points whose surface passes through `g`."""
        g = np.moveaxis(g, axis, 0)
        n = len(g)
        m = np.eye(n) * 4
        for i in range(n):
            if loop or i > 0:
                m[i, i - 1] += 1
            if loop or i < n - 1:
                m[i, (i + 1) % n] += 1
        rhs = g * 6
        if not loop:
            m[0], m[-1] = np.eye(n)[0], np.eye(n)[-1]
            rhs[0], rhs[-1] = g[0], g[-1]
        return np.moveaxis(np.linalg.solve(m, rhs.reshape(n, -1)).reshape(g.shape), 0, axis)

    def _cell(self, x, axis):
        n = self.shape[axis]
        if self.loop[axis]:
            x = np.mod(x, n)
            i = np.minimum(np.floor(x).astype(int), n - 1)
        else:
            i = np.clip(np.floor(x).astype(int), 0, n - 2)
        return i, x - i

    def all(self, u, v):
        """Points, derivatives along u and v, and outward normals."""
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        shape = u.shape
        u, v = u.reshape(-1), v.reshape(-1)
        i, s = self._cell(u, 0)
        j, t = self._cell(v, 1)
        wu, du = _basis(s)
        wv, dv = _basis(t)
        k = np.arange(4)
        c = self.g[(i[:, None] + k)[:, :, None], (j[:, None] + k)[:, None, :]]
        p = np.einsum("na,nb,nabc->nc", wu, wv, c)
        pu = np.einsum("na,nb,nabc->nc", du, wv, c)
        pv = np.einsum("na,nb,nabc->nc", wu, dv, c)
        n = unit(np.cross(pu, pv)) * self.sign
        return tuple(a.reshape(*shape, 3) for a in (p, pu, pv, n))

    def __call__(self, u, v):
        return self.all(u, v)[0]

    def find(self, axes, targets, guess):
        """Grid coordinates of the points whose world coordinates along two axes ("YZ", "XZ", "XY") are given."""
        a, b = ("XYZ".index(k) for k in axes)
        targets = np.asarray(targets, float).reshape(-1, 2)
        guess = np.asarray(guess, float)
        uv = np.tile(guess, (len(targets), 1)) if guess.ndim == 1 else guess.copy()
        for _ in range(40):
            p, pu, pv, _ = self.all(uv[:, 0], uv[:, 1])
            r = targets - p[:, [a, b]]
            det = pu[:, a] * pv[:, b] - pv[:, a] * pu[:, b]
            det = np.where(np.abs(det) < 1e-9, 1e-9, det)
            step = np.stack([(r[:, 0] * pv[:, b] - r[:, 1] * pv[:, a]) / det, (pu[:, a] * r[:, 1] - pu[:, b] * r[:, 0]) / det], 1)
            uv += np.clip(step, -0.35, 0.35)
            for k in (0, 1):
                if not self.loop[k]:
                    uv[:, k] = np.clip(uv[:, k], 0, self.shape[k] - 1)
            if np.abs(r).max() < 1e-6:
                break
        return uv

    def frame(self, u, v, up=(0, 0, 1)):
        """Position and rotation of something standing on the surface: local +Z outwards, +Y towards `up`."""
        p, _, _, n = self.all(u, v)
        return p, facing(n, up)

    def on(self, part, u, v, up=(0, 0, 1), lift=0.0):
        """Stands a part on the surface."""
        p, r = self.frame(u, v, up)
        return part.place(r, p + r[:, 2] * lift)

    def drape(self, part, u, v, up=(0, 0, 1), lift=0.0):
        """Bends a flat-lying part (letters, badges, strips) onto the surface around one point."""
        p0, r0 = self.frame(u, v, up)
        out = Group()
        for piece in part.pieces():
            target = piece.v[:, :1] * r0[:, 0] + piece.v[:, 1:2] * r0[:, 1]
            uv = np.tile([float(u), float(v)], (len(target), 1))
            for _ in range(8):
                p, pu, pv, n = self.all(uv[:, 0], uv[:, 1])
                e = target - (p - p0)
                a11, a12 = pu @ r0[:, 0], pv @ r0[:, 0]
                a21, a22 = pu @ r0[:, 1], pv @ r0[:, 1]
                e1, e2 = e @ r0[:, 0], e @ r0[:, 1]
                det = a11 * a22 - a12 * a21
                uv += np.stack([(e1 * a22 - e2 * a12) / det, (a11 * e2 - a21 * e1) / det], 1)
            p, _, _, n = self.all(uv[:, 0], uv[:, 1])
            q = Piece(p + n * (piece.v[:, 2:3] + lift), piece.f, piece.c, piece.slot)
            # Each corner normal turns with the surface under it.
            turn = np.stack([facing(k, up) for k in n])
            idx = np.where(piece.f >= 0, piece.f, piece.f[:, :1])
            q.c = np.einsum("fkij,fkj->fki", turn[idx], piece.c)
            q.keep = piece.keep
            out.append(q)
        return out

    def patch(self, u0, u1, v0, v1, step=(0.25, 0.12), offset=0.0, solid=False):
        """A bare piece of the surface as a regular grid, without thickness."""
        us, vs = self._lines(u0, u1, v0, v1, step)
        p, _, _, n = self.all(us[:, None], vs[None, :])
        return grid(p + n * offset, n, solid=solid)

    def solid(self, rows, columns):
        """The whole surface as one closed body with flat ends; the cross-section must run around (`loop_v`)."""
        u, v = np.linspace(0, self.shape[0] - 1, rows + 1), np.arange(columns) * self.shape[1] / columns
        p, _, _, n = self.all(u[:, None], v[None, :])
        parts = [grid(p, n, close_b=True)]
        fan = np.column_stack([np.zeros(columns, int), 1 + np.arange(columns), 1 + (np.arange(columns) + 1) % columns])
        for i, away in ((0, p[0].mean(0) - p[1].mean(0)), (-1, p[-1].mean(0) - p[-2].mean(0))):
            parts.append(make(np.vstack([p[i].mean(0)[None], p[i]]), _pad(fan), np.tile(unit(away), (columns, 4, 1))))
        whole = merge(parts)
        return make(whole.v, whole.f, whole.c, solid=True)

    def _lines(self, u0, u1, v0, v1, step):
        us, vs = np.linspace(u0, u1, 24), np.linspace(v0, v1, 24)
        p = self(us[:, None], vs[None, :])
        lu = np.linalg.norm(np.diff(p, axis=0), axis=2).sum(0).max()
        lv = np.linalg.norm(np.diff(p, axis=1), axis=2).sum(1).max()
        su, sv = (step, step) if np.isscalar(step) else step
        nu = max(2, math.ceil(lu / Q.step(su)))
        nv = max(2, math.ceil(lv / Q.step(sv)))
        return np.linspace(u0, u1, nu + 1), np.linspace(v0, v1, nv + 1)

    def line(self, uv, step=0.12, lift=0.0):
        """World points along a polyline drawn on the grid, and the normals under them."""
        uv = _dense(self, np.asarray(uv, float), Q.step(step), closed=False)
        p, _, _, n = self.all(uv[:, 0], uv[:, 1])
        return p + n * lift, n

    def bead(self, uv, radius, lift=0.0, step=0.1, ends=0.35):
        """A round bead lying on the surface: piping, arch lips, trim. `ends` = 1 closes it with half balls."""
        p, _ = self.line(uv, step, lift)
        return tube(p, radius, ends=ends)


def _dense(skin, uv, step, closed):
    """Adds points along a polyline in grid coordinates so that world distances stay below `step`."""
    out = []
    n = len(uv)
    for i in range(n if closed else n - 1):
        a, b = uv[i], uv[(i + 1) % n]
        t = np.linspace(0, 1, 9)[:, None]
        p = skin(*(a + (b - a) * t).T)
        k = max(1, math.ceil(np.linalg.norm(np.diff(p, axis=0), axis=1).sum() / step))
        out.extend(a + (b - a) * j / k for j in range(k))
    if not closed:
        out.append(uv[-1])
    return np.array(out)


def rounded(skin, corners, r=0.1):
    """A closed outline in grid coordinates through corners `(u, v[, radius])`, with radii in centimetres."""
    c = np.array([k[:2] for k in corners], float)
    _, pu, pv, _ = skin.all(c[:, 0], c[:, 1])
    m = np.array([np.linalg.norm(pu, axis=1).mean(), np.linalg.norm(pv, axis=1).mean()])
    shape = outline([(*(c[i] * m), k[2] if len(k) > 2 else r) for i, k in enumerate(corners)])
    return shape.p / m


def _loop(skin, uv, step):
    """Boundary points of a panel with their normal and the direction into the sheet."""
    uv = _dense(skin, uv, step, closed=True)
    p, pu, pv, n = skin.all(uv[:, 0], uv[:, 1])
    keep = np.linalg.norm(p - np.roll(p, 1, axis=0), axis=1) > 1e-5
    uv, p, pu, pv, n = uv[keep], p[keep], pu[keep], pv[keep], n[keep]
    e = unit(np.roll(p, -1, axis=0) - p)
    f = np.roll(e, 1, axis=0)
    t = unit(e + f)
    # `uv` runs counter-clockwise around the outside and clockwise around holes: the sheet is on the left.
    left = np.cross(n * skin.sign, t)
    share = np.clip(np.sum(e * t, 1), 0.35, 1.0)
    return uv, p, pu, pv, n, unit(left - n * np.sum(left * n, 1)[:, None]), share


def panel(skin, border, holes=(), thick=0.06, r=0.025, step=(0.2, 0.12), rim=None, back=1.7, lift=0.0):
    """A sheet cut out of a skin.

    `border` and `holes` are loops in grid coordinates (see `rounded`). `r` rounds the outer lip. `step` is the
    spacing of points along u and v. `back` coarsens the inside. `lift` raises the sheet off the skin.
    """
    su, sv = (step, step) if np.isscalar(step) else step
    rim = min(su, sv) * 1.3 if rim is None else rim
    loops = []
    for i, uv in enumerate([border, *holes]):
        uv = np.asarray(uv, float)
        a = 0.5 * np.sum(uv[:, 0] * np.roll(uv[:, 1], -1) - np.roll(uv[:, 0], -1) * uv[:, 1])
        loops.append(_loop(skin, uv if (a > 0) == (i == 0) else uv[::-1], Q.step(rim)))
    steps = Q.arc(r)
    r = r if steps else 0.0
    v, f, c, base = [], [], [], 0
    top, bottom = [], []
    for uv, p, pu, pv, n, inward, share in loops:
        p = p + n * lift
        rows, nor = [], []
        w = inward / share[:, None]
        if steps:
            for k in range(steps + 1):
                t = math.pi / 2 * k / steps
                rows.append(p + w * r * (1 - math.sin(t)) - n * r * (1 - math.cos(t)))
                nor.append(n * math.cos(t) - inward * math.sin(t))
        else:
            rows.append(p), nor.append(-inward)
        rows.append(p - n * thick)
        nor.append(-inward)
        rows, nor = np.array(rows), np.array(nor)
        a, b = rows.shape[:2]
        i = np.arange(a * b).reshape(a, b)
        i = np.hstack([i, i[:, :1]])
        q = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
        v.append(rows.reshape(-1, 3)), f.append(q + base), c.append(nor.reshape(-1, 3)[q])
        base += a * b
        # The flat of the sheet starts where the lip ends.
        d = w * r
        g11, g12, g22 = np.sum(pu * pu, 1), np.sum(pu * pv, 1), np.sum(pv * pv, 1)
        b1, b2 = np.sum(pu * d, 1), np.sum(pv * d, 1)
        det = g11 * g22 - g12 * g12
        top.append((uv + np.stack([(b1 * g22 - b2 * g12) / det, (g11 * b2 - g12 * b1) / det], 1), rows[0]))
        bottom.append((uv, rows[-1]))
    for loops_, offset, sign, coarse in ((top, 0.0, 1.0, 1.0), (bottom, -thick, -1.0, back)):
        pts, tri, origin = _fill(skin, [a for a, _ in loops_], su * coarse, sv * coarse)
        p, _, _, n = skin.all(pts[:, 0], pts[:, 1])
        p = p + n * (offset + lift)
        # Rim points must be exactly those of the lip, or cracks appear.
        world = np.vstack([b for _, b in loops_])
        on_rim = (origin >= 0) & (origin < len(world))
        p[on_rim] = world[origin[on_rim]]
        v.append(p)
        t = _pad(tri)
        f.append(np.where(t >= 0, t + base, -1))
        c.append((n * sign)[np.where(t >= 0, t, t[:, :1])])
        base += len(p)
    return make(np.vstack(v), np.vstack(f), np.vstack(c))


def _fill(skin, loops, su, sv):
    """Triangles over a region of the grid, evenly sized on the real surface: points, triangles, rim index or -1."""
    border = loops[0]
    lo, hi = border.min(0), border.max(0)
    gu, gv = np.linspace(lo[0], hi[0], 12), np.linspace(lo[1], hi[1], 12)
    _, pu, pv, _ = skin.all(gu[:, None], gv[None, :])
    # Even spacing in the plane of the triangulation is `su` by `sv` centimetres on the surface.
    m = np.array([np.linalg.norm(pu, axis=2).mean() / Q.step(su), np.linalg.norm(pv, axis=2).mean() / Q.step(sv)])
    span = (hi - lo) * m
    nu, nv = max(2, math.ceil(span[0])), max(2, math.ceil(span[1]))
    if nu * nv > 40000:
        raise ValueError(f"panel needs {nu} x {nv} points: step too small")
    a, b = np.meshgrid((np.arange(nu) + 0.5) / nu, (np.arange(nv) + 0.5) / nv, indexing="ij")
    pts = np.stack([a.reshape(-1), b.reshape(-1)], 1) * (hi - lo) + lo
    inside = np.zeros(len(pts), bool)
    near = np.full(len(pts), 1e9)
    for loop in loops:
        s, e = loop * m, np.roll(loop, -1, axis=0) * m
        q = pts * m
        for k in range(0, len(q), 2048):
            x = q[k:k + 2048]
            cross = (s[None, :, 1] > x[:, 1:2]) != (e[None, :, 1] > x[:, 1:2])
            dy = np.where(np.abs(e[:, 1] - s[:, 1]) < 1e-12, 1e-12, e[:, 1] - s[:, 1])
            at = s[None, :, 0] + (x[:, 1:2] - s[None, :, 1]) * ((e[:, 0] - s[:, 0]) / dy)[None]
            inside[k:k + 2048] ^= (np.sum(cross & (x[:, :1] < at), 1) % 2).astype(bool)
            d = e - s
            t = np.clip(np.sum((x[:, None] - s[None]) * d[None], 2) / np.maximum(np.sum(d * d, 1), 1e-12)[None], 0, 1)
            gap = np.linalg.norm(x[:, None] - (s[None] + d[None] * t[..., None]), axis=2).min(1)
            near[k:k + 2048] = np.minimum(near[k:k + 2048], gap)
    extra = pts[inside & (near > 0.45)]
    out, tri, origin = triangulate([loop * m for loop in loops], extra * m)
    return out / m, tri, origin


def arch(skin, y, z, radius, guess, a0=0.0, a1=180.0, below=None):
    """Grid coordinates of a wheel arch on the side of a skin: an arc in the side view, optionally with straight legs."""
    pts = arc(y, z, radius, a0, a1, max(8, Q.arc(radius, a1 - a0)))
    if below is not None:
        pts = [(pts[0][0], below)] + pts + [(pts[-1][0], below)]
    return skin.find("YZ", pts, guess)


def louvre(length, width, height, slot=("BodyPaint", None), fine=1.0):
    """A pressed louvre lying flat along x, open towards -y: a scoop with a dark mouth."""
    from .piece import slab

    m = (4 if fine >= 1.0 else 3, 3, 2, 1)[Q.level]
    # All the bending is in the two ends, so the straight middle needs no points.
    end = min(4.4 * height / length, 0.98)
    half = 1 - end * np.linspace(1, 0, (max(3, round(5 * fine)), 3, 2, 1)[Q.level] + 1)
    s, t = np.concatenate([-half[::-1], half]), np.linspace(0, 1, m + 1)
    ends = np.clip((1 - np.abs(s)) / end, 0, 1)
    bump = np.sin(ends * math.pi / 2)
    x, y = s * length / 2, (t - 0.5) * width
    z = height * bump[:, None] * (1 - np.sin(t * math.pi / 2) ** 1.6)[None]
    p = np.stack([np.repeat(x[:, None], m + 1, 1), np.repeat(y[None], len(s), 0), z], -1)
    top = grid(p, unit(np.stack([-np.gradient(z, x, axis=0), -np.gradient(z, y, axis=1), np.ones_like(z)], -1)))
    low = p * [1, 1, 0] - [0, 0, 0.02]
    front = np.stack([p[:, 0], low[:, 0]], 1)
    back = np.stack([p[:, -1], low[:, -1]], 1)
    body = [top, grid(low, np.broadcast_to([0.0, 0.0, -1.0], low.shape))]
    for wall, d in ((front, -1.0), (back, 1.0)):
        body.append(grid(wall, np.broadcast_to([0.0, d, 0.0], wall.shape)))
    for i, d in ((0, -1.0), (-1, 1.0)):
        side = np.stack([p[i], low[i]], 0)
        body.append(grid(side, np.broadcast_to([d, 0.0, 0.0], side.shape)))
    whole = merge([q for q in body if len(q.f)])
    whole = make(whole.v, whole.f, whole.c).paint(*slot)
    lip = [(a * 0.93, max(0.0, b * 0.8)) for a, b in zip(x, height * bump)]
    lip = [k for k in lip if k[1] > height * 0.1]
    mouth = outline([(lip[0][0], 0.004)] + lip + [(lip[-1][0], 0.004)])
    return group(whole, slab(mouth, -width / 2 - 0.006, -width / 2 + 0.01, "XZ").paint("InteriorDark"))


__all__ = ["Skin", "arch", "louvre", "panel", "rounded", "Outline", "merge"]
